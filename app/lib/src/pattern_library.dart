// The pattern library (spec 32): the built-in patterns and the user's own,
// by kind, each with a picture of its pieces; one click adds a pattern to
// the project as a new garment drafted for the body. The user's patterns
// are renamed, exported, deleted and imported here; a garment is saved to
// the library from its card. The Online tab (spec 47) lists the site's
// catalogue, asked only once the tab is opened; one click downloads a
// pattern into My patterns and adds it.

import 'dart:convert';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';
import 'i18n.dart';
import 'neckline.dart';
import 'region.dart' show sizeName;
import 'rust/api/engine.dart';
import 'rust/api/library.dart';
import 'rust/api/templates.dart';
import 'start_screen.dart' show templateText;
import 'tiers.dart';

/// The kinds the library sorts patterns by, in order.
const _kinds = [
  'tops',
  'bottoms',
  'dresses_and_skirts',
  'accessories',
  'children',
];

String _kindName(L l, String kind) => switch (kind) {
  'tops' => l.libraryKindTops,
  'bottoms' => l.libraryKindBottoms,
  'dresses_and_skirts' => l.libraryKindDresses,
  'accessories' => l.libraryKindAccessories,
  'children' => l.libraryKindChildren,
  _ => kind,
};

/// Show the library; [add] runs the step that adds a pattern
/// (`template.apply` or `library.add`). Without a project (the start
/// screen: no [engine] nor [add]), only the user's patterns, to rename,
/// export, delete or import. [onlineSource] replaces the site's catalogue
/// (a folder, in tests).
Future<void> showPatternLibrary(
  BuildContext context, {
  Engine? engine,
  required String libraryDir,
  Future<void> Function(Map<String, Object?> step)? add,
  String? onlineSource,
}) {
  return showDialog<void>(
    context: context,
    builder: (_) => Dialog(
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(kRadius * 1.4),
      ),
      child: SizedBox(
        width: 760,
        child: _PatternLibrary(
          engine: engine,
          libraryDir: libraryDir,
          add: add,
          onlineSource: onlineSource,
        ),
      ),
    ),
  );
}

class _PatternLibrary extends StatefulWidget {
  const _PatternLibrary({
    required this.engine,
    required this.libraryDir,
    required this.add,
    required this.onlineSource,
  });

  final Engine? engine;
  final String libraryDir;
  final Future<void> Function(Map<String, Object?> step)? add;
  final String? onlineSource;

  @override
  State<_PatternLibrary> createState() => _PatternLibraryState();
}

class _PatternLibraryState extends State<_PatternLibrary>
    with SingleTickerProviderStateMixin {
  late final TabController _tabs = TabController(length: 2, vsync: this)
    ..addListener(_tabChanged);

  /// The online catalogue, asked when its tab is first opened.
  Future<List<Map<String, dynamic>>>? _catalogue;

  /// Online patterns being downloaded, by id.
  final Set<String> _downloading = {};
  final Map<String, Future<Uint8List>> _onlinePictures = {};

  /// `template.list`: the built-in patterns.
  List<Map<String, dynamic>> _builtin = const [];

  /// The user's patterns.
  List<Map<String, dynamic>> _mine = const [];
  String? _error;
  final Map<String, Future<Uint8List>> _thumbs = {};

  @override
  void initState() {
    super.initState();
    try {
      final engine = widget.engine;
      _builtin = engine == null || widget.add == null
          ? const []
          : (jsonDecode(
              engine.run(stepJson: jsonEncode({'type': 'template.list'})),
            ) as List).cast<Map<String, dynamic>>();
    } on ApiError {
      _builtin = const [];
    }
    _reload();
  }

  @override
  void dispose() {
    _tabs.dispose();
    super.dispose();
  }

  void _tabChanged() => setState(() {
    if (_tabs.index == 1) _catalogue ??= _loadCatalogue();
  });

  /// The catalogue; its error is shown by the tab, even when it comes
  /// before the tab is built.
  Future<List<Map<String, dynamic>>> _loadCatalogue() {
    final load = onlinePatterns(
      libraryDir: widget.libraryDir,
      source: widget.onlineSource,
    ).then((json) => (jsonDecode(json) as List).cast<Map<String, dynamic>>());
    load.ignore();
    return load;
  }

  void _reload({String? error}) => setState(() {
    try {
      _mine = (jsonDecode(
        libraryPatterns(libraryDir: widget.libraryDir),
      ) as List).cast<Map<String, dynamic>>();
      _error = error;
    } on ApiError catch (e) {
      _error = context.error(e);
    }
    _thumbs.clear();
  });

  CanvasColors get _colors =>
      (Theme.of(context).brightness == Brightness.dark
              ? Palette.dark
              : Palette.light)
          .toCanvas();

  Future<Uint8List> _thumb(String key, Future<Uint8List> Function() draw) =>
      _thumbs.putIfAbsent(key, draw);

  /// Adding needs a project: `null` without one.
  VoidCallback? _adder(Map<String, Object?> step) {
    final add = widget.add;
    if (add == null) return null;
    return () async {
      Navigator.pop(context);
      await add(step);
    };
  }

  /// What a click on a built-in pattern does: a T-shirt or a dress asks
  /// for its neckline first, a straight or an A-line skirt for its tiers.
  VoidCallback? _builtinAdder(Map<String, dynamic> t, String title) {
    final step = {'type': 'template.apply', 'template': t['template']};
    final necklines = t['necklines'];
    final add = _adder(step);
    final tiers = t['tiers'] == true;
    if (add == null || (necklines == null && !tiers)) return add;
    return () async {
      final chosen = tiers
          ? await askTiers(context, title: title)
          : await askNeckline(context, title: title, necklines: necklines);
      if (chosen == null || !mounted) return;
      _adder({...step, ...chosen})?.call();
    };
  }

  Future<void> _import() async {
    final file = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(
          label: context.l.libraryPatternFiles,
          extensions: const ['r3dp'],
        ),
      ],
    );
    if (file == null || !mounted) return;
    try {
      await importLibraryPattern(
        libraryDir: widget.libraryDir,
        archive: file.path,
      );
      _reload();
    } on ApiError catch (e) {
      if (mounted) _reload(error: context.error(e));
    }
  }

  Future<void> _export(String name) async {
    final to = await getSaveLocation(
      suggestedName: '$name.r3dp',
      acceptedTypeGroups: [
        XTypeGroup(
          label: context.l.libraryPatternFiles,
          extensions: const ['r3dp'],
        ),
      ],
    );
    if (to == null || !mounted) return;
    try {
      await exportLibraryPattern(
        libraryDir: widget.libraryDir,
        name: name,
        archive: to.path,
      );
    } on ApiError catch (e) {
      if (mounted) _reload(error: context.error(e));
    }
  }

  Future<void> _rename(String name) async {
    final to = await _askName(context, context.l.rename, name);
    if (to == null || !mounted) return;
    try {
      renameLibraryPattern(libraryDir: widget.libraryDir, name: name, to: to);
      _reload();
    } on ApiError catch (e) {
      _reload(error: context.error(e));
    }
  }

  Future<void> _delete(String name) async {
    final l = context.l;
    final sure = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        content: Text(l.libraryDeleteConfirm(name)),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(l.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(l.delete),
          ),
        ],
      ),
    );
    if (sure != true || !mounted) return;
    try {
      deleteLibraryPattern(libraryDir: widget.libraryDir, name: name);
      _reload();
    } on ApiError catch (e) {
      _reload(error: context.error(e));
    }
  }

  Widget _tile({
    required Key key,
    required String title,
    required Future<Uint8List> picture,
    required VoidCallback? onAdd,
    Widget? menu,
    String? subtitle,
    bool busy = false,
  }) {
    final p = Tokens.of(context);
    return SizedBox(
      key: key,
      width: 164,
      child: Material(
        color: p.surface,
        shape: RoundedRectangleBorder(
          side: BorderSide(color: p.border),
          borderRadius: BorderRadius.circular(Tokens.radius(context)),
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onAdd,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              AspectRatio(
                aspectRatio: 1.6,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    FutureBuilder<Uint8List>(
                      future: picture,
                      builder: (_, s) => s.hasData
                          ? Image.memory(s.data!, fit: BoxFit.cover)
                          : ColoredBox(color: p.border.withValues(alpha: 0.3)),
                    ),
                    if (busy)
                      const Center(
                        child: SizedBox.square(
                          dimension: 28,
                          child: CircularProgressIndicator(strokeWidth: 3),
                        ),
                      ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.only(
                  left: Space.s,
                  top: Space.xs,
                  bottom: Space.xs,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            title,
                            overflow: TextOverflow.ellipsis,
                            style: ts(
                              fontSize: 13,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                          if (subtitle != null)
                            Text(
                              subtitle,
                              overflow: TextOverflow.ellipsis,
                              style: ts(fontSize: 11, color: p.textMuted),
                            ),
                        ],
                      ),
                    ),
                    menu ?? const SizedBox(height: 32),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _builtinTile(Map<String, dynamic> t) {
    final id = t['template'] as String;
    final title = templateText(context.l, id).$1;
    final dark = Theme.of(context).brightness == Brightness.dark;
    return _tile(
      key: ValueKey('libraryBuiltin:$id'),
      title: title,
      picture: _thumb(
        'template:$id:$dark',
        () => templateThumbnail(
          template: id,
          width: 328,
          height: 205,
          colors: _colors,
        ),
      ),
      onAdd: _builtinAdder(t, title),
    );
  }

  Widget _mineTile(Map<String, dynamic> m) {
    final l = context.l;
    final name = m['name'] as String;
    final path = m['path'] as String;
    final dark = Theme.of(context).brightness == Brightness.dark;
    return _tile(
      key: ValueKey('libraryMine:$name'),
      title: name,
      picture: _thumb(
        'mine:$path:$dark',
        () => projectThumbnail(
          path: path,
          width: 328,
          height: 205,
          colors: _colors,
        ),
      ),
      onAdd: _adder({'type': 'library.add', 'name': name}),
      menu: PopupMenuButton<String>(
        key: ValueKey('libraryMenu:$name'),
        icon: const Icon(Icons.more_vert_rounded, size: 18),
        onSelected: (choice) => switch (choice) {
          'rename' => _rename(name),
          'export' => _export(name),
          _ => _delete(name),
        },
        itemBuilder: (_) => [
          PopupMenuItem(value: 'rename', child: Text(l.rename)),
          PopupMenuItem(value: 'export', child: Text(l.libraryExport)),
          PopupMenuItem(value: 'delete', child: Text(l.delete)),
        ],
      ),
    );
  }

  /// What a click on an online pattern does: download it (or its update)
  /// into My patterns, then add it to the project; one already downloaded
  /// is added from My patterns. `null` when it cannot be added.
  VoidCallback? _onlineTap(Map<String, dynamic> m) {
    final id = m['id'] as String;
    if (m['newer_app'] == true || _downloading.contains(id)) return null;
    final added = m['added'] as String?;
    if (added != null && m['update'] != true) {
      return _adder({'type': 'library.add', 'name': added});
    }
    return () async {
      setState(() => _downloading.add(id));
      try {
        final name = await downloadOnlinePattern(
          libraryDir: widget.libraryDir,
          source: widget.onlineSource,
          id: id,
        );
        if (!mounted) return;
        _downloading.remove(id);
        final add = widget.add;
        if (add != null) {
          Navigator.pop(context);
          await add({'type': 'library.add', 'name': name});
          return;
        }
        _catalogue = _loadCatalogue();
        _reload();
      } on ApiError catch (e) {
        if (!mounted) return;
        _downloading.remove(id);
        _reload(error: context.error(e));
      }
    };
  }

  Widget _onlineTile(Map<String, dynamic> m) {
    final l = context.l;
    final id = m['id'] as String;
    final picture = m['picture'] as String;
    final sizes = (m['sizes'] as List).cast<String>();
    final chart = m['chart'] as String?;
    String size(String s) => chart == null ? s : sizeName(context, chart, s);
    final range = sizes.isEmpty
        ? null
        : sizes.length == 1
        ? size(sizes.first)
        : '${size(sizes.first)}–${size(sizes.last)}';
    final status = m['newer_app'] == true
        ? l.libraryOnlineNewer
        : m['update'] == true
        ? l.libraryOnlineUpdate
        : m['added'] != null
        ? l.libraryOnlineAdded
        : null;
    final tile = _tile(
      key: ValueKey('libraryOnline:$id'),
      title: m['name'] as String,
      subtitle: [?range, ?status].join(' · '),
      picture: _onlinePictures.putIfAbsent(
        picture,
        () =>
            onlinePatternPicture(source: widget.onlineSource, picture: picture),
      ),
      onAdd: _onlineTap(m),
      busy: _downloading.contains(id),
    );
    return m['newer_app'] == true ? Opacity(opacity: 0.5, child: tile) : tile;
  }

  Widget _onlineBody() {
    final p = Tokens.of(context);
    final l = context.l;
    final muted = ts(fontSize: 13, color: p.textMuted, height: 1.4);
    return FutureBuilder<List<Map<String, dynamic>>>(
      future: _catalogue,
      builder: (context, s) {
        if (s.hasError) {
          final e = s.error;
          return Padding(
            padding: const EdgeInsets.only(top: Space.l),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    e is ApiError ? context.error(e) : l.errOnlineUnreachable,
                    style: muted,
                  ),
                ),
                TextButton(
                  key: const ValueKey('libraryOnlineRetry'),
                  onPressed: () =>
                      setState(() => _catalogue = _loadCatalogue()),
                  child: Text(l.libraryOnlineRetry),
                ),
              ],
            ),
          );
        }
        final all = s.data;
        if (all == null) {
          return const Padding(
            padding: EdgeInsets.all(Space.xl),
            child: Center(child: CircularProgressIndicator()),
          );
        }
        if (all.isEmpty) {
          return Padding(
            padding: const EdgeInsets.only(top: Space.l),
            child: Text(l.libraryOnlineEmpty, style: muted),
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final k in _kinds)
              if (all.any((m) => m['kind'] == k))
                _section(_kindName(l, k), [
                  for (final m in all)
                    if (m['kind'] == k) _onlineTile(m),
                ]),
          ],
        );
      },
    );
  }

  Widget _section(String title, List<Widget> tiles) {
    final p = Tokens.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: Space.l),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            title,
            style: ts(
              fontSize: 13,
              fontWeight: FontWeight.w600,
              color: p.textMuted,
            ),
          ),
          const SizedBox(height: Space.s),
          Wrap(spacing: Space.m, runSpacing: Space.m, children: tiles),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final kinds = [
      for (final k in _kinds)
        if (_builtin.any((t) => t['kind'] == k)) k,
    ];
    final mineKinds = [
      for (final k in _kinds)
        if (_mine.any((m) => m['kind'] == k)) k,
    ];
    return Padding(
      padding: const EdgeInsets.all(Space.xl),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.collections_bookmark_outlined, color: p.accent),
              const SizedBox(width: Space.s),
              Text(
                l.libraryTitle,
                style: ts(fontSize: 20, fontWeight: FontWeight.w700),
              ),
              const Spacer(),
              TextButton.icon(
                key: const ValueKey('libraryImport'),
                onPressed: _import,
                icon: const Icon(Icons.file_open_outlined, size: 18),
                label: Text(l.libraryImport),
              ),
              IconButton(
                tooltip: l.close,
                onPressed: () => Navigator.pop(context),
                icon: Icon(Icons.close_rounded, color: p.textMuted),
              ),
            ],
          ),
          TabBar(
            controller: _tabs,
            isScrollable: true,
            tabAlignment: TabAlignment.start,
            tabs: [
              Tab(
                key: const ValueKey('libraryTabMine'),
                text: l.libraryTabMine,
              ),
              Tab(
                key: const ValueKey('libraryTabOnline'),
                text: l.libraryTabOnline,
              ),
            ],
          ),
          const SizedBox(height: Space.s),
          Text(switch ((_tabs.index == 1, widget.add == null)) {
            (true, true) => l.libraryOnlineManageSubtitle,
            (true, false) => l.libraryOnlineSubtitle,
            (false, true) => l.libraryManageSubtitle,
            (false, false) => l.librarySubtitle,
          }, style: ts(fontSize: 13, color: p.textMuted, height: 1.4)),
          if (_error != null) ...[
            const SizedBox(height: Space.s),
            Text(_error!, style: ts(fontSize: 13, color: p.danger)),
          ],
          Flexible(
            child: SingleChildScrollView(
              child: _tabs.index == 1
                  ? _onlineBody()
                  : Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        _section(l.libraryMine, [
                          if (_mine.isEmpty)
                            Text(
                              l.libraryMineEmpty,
                              style: ts(
                                fontSize: 13,
                                color: p.textMuted,
                                height: 1.4,
                              ),
                            ),
                        ]),
                        for (final k in mineKinds)
                          _section('${l.libraryMine} · ${_kindName(l, k)}', [
                            for (final m in _mine)
                              if (m['kind'] == k) _mineTile(m),
                          ]),
                        for (final k in kinds)
                          _section(_kindName(l, k), [
                            for (final t in _builtin)
                              if (t['kind'] == k) _builtinTile(t),
                          ]),
                      ],
                    ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Ask for a name, starting from [initial]; `null` if cancelled.
Future<String?> _askName(
  BuildContext context,
  String title,
  String initial,
) async {
  final name = TextEditingController(text: initial);
  final out = await showDialog<String>(
    context: context,
    builder: (c) => AlertDialog(
      title: Text(title),
      content: TextField(
        controller: name,
        autofocus: true,
        onSubmitted: (v) => Navigator.pop(c, v),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(c), child: Text(c.l.cancel)),
        FilledButton(
          onPressed: () => Navigator.pop(c, name.text),
          child: Text(c.l.save),
        ),
      ],
    ),
  );
  name.dispose();
  return out;
}

/// Save [garment] (as `project.summary` lists it) to the library under a
/// name and a kind the user picks; a name already there is replaced only
/// once the user agrees. Returns a message to show, if any.
Future<String?> saveToLibrary(
  BuildContext context,
  Engine engine,
  Map<String, dynamic> garment,
) async {
  final picked = await showDialog<(String, String, String)>(
    context: context,
    builder: (_) => _SaveDialog(
      title: context.l.librarySaveTitle,
      action: context.l.save,
      garments: [garment],
    ),
  );
  if (picked == null || !context.mounted) return null;
  final (_, name, kind) = picked;
  Map<String, Object?> step(bool replace) => {
    'type': 'library.save',
    'garment': garment['id'],
    'name': name,
    'kind': kind,
    'replace': replace,
  };
  try {
    engine.run(stepJson: jsonEncode(step(false)));
  } on ApiError catch (e) {
    if (e.code != 'library.pattern_exists') return context.error(e);
    final l = context.l;
    final replace = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        content: Text(l.libraryReplaceConfirm(name)),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(l.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(l.libraryReplace),
          ),
        ],
      ),
    );
    if (replace != true || !context.mounted) return null;
    try {
      engine.run(stepJson: jsonEncode(step(true)));
    } on ApiError catch (e) {
      return context.mounted ? context.error(e) : null;
    }
  }
  return context.mounted ? context.l.librarySaved(name) : null;
}

/// Write a garment of the project as a pattern file (`.r3dp`), to share
/// or sell it: which garment (among [garments], as `project.summary`
/// lists them), its name and kind, then where. Returns a message to show,
/// if any.
Future<String?> exportPatternFile(
  BuildContext context,
  Engine engine,
  List<Map<String, dynamic>> garments,
) async {
  final l = context.l;
  if (garments.isEmpty) return l.errPreviewNoPieces;
  final picked = await showDialog<(String, String, String)>(
    context: context,
    builder: (_) => _SaveDialog(
      title: l.exportPatternFileTitle,
      action: l.export,
      garments: garments,
    ),
  );
  if (picked == null || !context.mounted) return null;
  final (garment, name, kind) = picked;
  final to = await getSaveLocation(
    suggestedName: '$name.r3dp',
    acceptedTypeGroups: [
      XTypeGroup(label: l.libraryPatternFiles, extensions: const ['r3dp']),
    ],
  );
  if (to == null || !context.mounted) return null;
  try {
    await engine.exportPatternFile(
      garment: garment,
      name: name,
      kind: kind,
      path: to.path,
    );
  } on ApiError catch (e) {
    return context.mounted ? context.error(e) : null;
  }
  return context.mounted
      ? context.l.exported(to.path.split(RegExp(r'[/\\]')).last)
      : null;
}

/// A garment (when there are several), a name and a kind: to save it to
/// the library or export it as a pattern file.
class _SaveDialog extends StatefulWidget {
  const _SaveDialog({
    required this.title,
    required this.action,
    required this.garments,
  });

  final String title;
  final String action;

  /// The garments to choose from, as `project.summary` lists them.
  final List<Map<String, dynamic>> garments;

  @override
  State<_SaveDialog> createState() => _SaveDialogState();
}

class _SaveDialogState extends State<_SaveDialog> {
  late String _garment = widget.garments.first['id'] as String;
  late final _name = TextEditingController(
    text: widget.garments.first['name'] as String? ?? '',
  );
  String _kind = _kinds.first;

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  void _done() => Navigator.pop(context, (_garment, _name.text.trim(), _kind));

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return AlertDialog(
      title: Text(widget.title),
      content: SizedBox(
        width: 360,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (widget.garments.length > 1) ...[
              DropdownButtonFormField<String>(
                key: const ValueKey('librarySaveGarment'),
                initialValue: _garment,
                decoration: InputDecoration(
                  labelText: l.exportPatternFileGarment,
                ),
                items: [
                  for (final g in widget.garments)
                    DropdownMenuItem(
                      value: g['id'] as String,
                      child: Text(g['name'] as String? ?? ''),
                    ),
                ],
                onChanged: (id) => setState(() {
                  if (id == null) return;
                  _garment = id;
                  _name.text =
                      widget.garments.firstWhere((g) => g['id'] == id)['name']
                          as String? ??
                      '';
                }),
              ),
              const SizedBox(height: Space.m),
            ],
            TextField(
              key: const ValueKey('librarySaveName'),
              controller: _name,
              autofocus: true,
              decoration: InputDecoration(labelText: l.librarySaveName),
              onSubmitted: (_) => _done(),
            ),
            const SizedBox(height: Space.m),
            DropdownButtonFormField<String>(
              key: const ValueKey('librarySaveKind'),
              initialValue: _kind,
              decoration: InputDecoration(labelText: l.librarySaveKind),
              items: [
                for (final k in _kinds)
                  DropdownMenuItem(value: k, child: Text(_kindName(l, k))),
              ],
              onChanged: (k) => setState(() => _kind = k ?? _kind),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const ValueKey('librarySaveDone'),
          onPressed: _done,
          child: Text(widget.action),
        ),
      ],
    );
  }
}
