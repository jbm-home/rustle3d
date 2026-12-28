// The right panel's list (spec 63): the body, then the garments from it
// out, each with its pieces when unfolded, and a menu on every line.

part of 'shell.dart';

/// A cloth's colour: its own, else its fabric's.
Color _garmentColour(Map<String, dynamic> garment) {
  final own = garment['color'] as String?;
  final rgb = own == null ? null : int.tryParse(own.substring(1), radix: 16);
  if (rgb != null) return Color(0xFF000000 | rgb);
  final fabric = garment['fabric'];
  return Color(
    _fabrics.where((f) => f.id == fabric).firstOrNull?.argb ?? 0xFFFFFFFF,
  );
}

final _fabrics = Engine.fabrics();

/// One entry of a line's menu.
typedef _MenuEntry = ({
  Key? key,
  IconData icon,
  String label,
  String? tip,
  VoidCallback onTap,
});

/// Opens a line's menu at [at] (global); entries greyed out are left out
/// by the caller.
Future<void> _openMenu(
  BuildContext context,
  Offset at,
  List<_MenuEntry> entries,
) async {
  final p = Tokens.of(context);
  final overlay = Overlay.of(context).context.findRenderObject() as RenderBox;
  final picked = await showMenu<_MenuEntry>(
    context: context,
    position: RelativeRect.fromRect(
      overlay.globalToLocal(at) & Size.zero,
      Offset.zero & overlay.size,
    ),
    items: [
      for (final e in entries)
        PopupMenuItem(
          key: e.key,
          value: e,
          height: 38,
          child: Tooltip(
            message: e.tip ?? '',
            child: Row(
              children: [
                Icon(e.icon, size: 18, color: p.textMuted),
                const SizedBox(width: Space.m),
                Flexible(child: Text(e.label, style: ts(fontSize: 13.5))),
              ],
            ),
          ),
        ),
    ],
  );
  picked?.onTap();
}

/// The body's line, as an id beside the garments'.
const _bodyLine = 'body';

/// What the body's line shows.
typedef _BodyLook = ({
  /// `project.summary`'s `avatar`, none in a project without a body.
  Map<String, dynamic>? avatar,

  /// The project makes an object: there is no body.
  bool object,

  /// An imported body's check, and whether its points are drawn in 3D.
  Map<String, dynamic>? check,
  bool points,
});

/// A line being dragged: a garment to another place among them, or a
/// piece to another garment.
typedef _Dragged = ({String id, bool garment});

class _GarmentList extends StatefulWidget {
  const _GarmentList({
    super.key,
    required this.engine,
    required this.body,
    required this.onBody,
    required this.garments,
    required this.panels,
    required this.selection,
    required this.picked,
    required this.unfolded,
    required this.onUnfolded,
    required this.onPick,
    required this.onSelect,
    required this.onLibrary,
    required this.onBlank,
    required this.run,
  });

  final Engine engine;
  final _BodyLook body;

  /// An entry of the body's menu: `import`, `object`, `points`, `builtin`
  /// or `wear`.
  final ValueChanged<String> onBody;

  /// As `project.summary` lists them, next to the body first.
  final List<Map<String, dynamic>> garments;
  final List<Map<String, dynamic>> panels;

  /// The selected pieces.
  final List<String> selection;

  /// The garment whose settings show, or [_bodyLine]; none while a piece
  /// is selected.
  final String? picked;

  /// The garments showing their pieces.
  final Set<String> unfolded;
  final ValueChanged<Set<String>> onUnfolded;

  /// Show a garment's settings, or the body's; null: the project's.
  final ValueChanged<String?> onPick;

  /// Select these pieces.
  final ValueChanged<List<String>> onSelect;

  /// Add a garment from the pattern library, or without pieces.
  final VoidCallback onLibrary;
  final VoidCallback onBlank;
  final ValueChanged<Map<String, Object?>> run;

  @override
  State<_GarmentList> createState() => _GarmentListState();
}

class _GarmentListState extends State<_GarmentList> {
  /// The line whose name is being typed.
  String? _renaming;

  /// Where the line being dragged would go: over a garment, and for a
  /// garment's line, before it or after it.
  ({String over, bool? before})? _drop;

  /// Each line, to scroll to it.
  final _lines = <String, GlobalKey>{};

  GlobalKey _line(String id) => _lines.putIfAbsent(id, GlobalKey.new);

  @override
  void initState() {
    super.initState();
    _reveal();
  }

  @override
  void didUpdateWidget(_GarmentList old) {
    super.didUpdateWidget(old);
    if (!listEquals(old.selection, widget.selection) ||
        old.picked != widget.picked) {
      _reveal();
    }
    final ids = {
      _bodyLine,
      for (final g in widget.garments) g['id'],
      for (final p in widget.panels) p['id'],
    };
    _lines.removeWhere((id, _) => !ids.contains(id));
  }

  /// Scroll to what is picked, on the board or in 3D as well.
  void _reveal() {
    final id = widget.selection.lastOrNull ?? widget.picked;
    if (id == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final line = _lines[id]?.currentContext;
      if (line == null || !line.mounted) return;
      for (final policy in [
        ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
        ScrollPositionAlignmentPolicy.keepVisibleAtStart,
      ]) {
        Scrollable.ensureVisible(line, alignmentPolicy: policy);
      }
    });
  }

  void _toggle(String garment) => widget.onUnfolded(
    widget.unfolded.contains(garment)
        ? ({...widget.unfolded}..remove(garment))
        : {...widget.unfolded, garment},
  );

  /// Click a piece: select it alone, or with Ctrl (⌘) add it or take it
  /// away. Clicking the only one selected goes back to the project.
  void _tapPiece(String id) {
    final keys = HardwareKeyboard.instance;
    final now = widget.selection;
    if (isMac ? keys.isMetaPressed : keys.isControlPressed) {
      widget.onSelect(
        now.contains(id) ? [...now.where((p) => p != id)] : [...now, id],
      );
    } else {
      widget.onSelect(now.length == 1 && now.first == id ? const [] : [id]);
    }
  }

  /// The place of the garment dragged, [before] or after the one at
  /// [layer]; null when it would not move.
  int? _layerAt(String dragged, int layer, bool before) {
    final from = widget.garments.indexWhere((g) => g['id'] == dragged);
    if (from < 0) return null;
    final slot = before ? layer : layer + 1;
    final to = slot > from ? slot - 1 : slot;
    return to == from ? null : to;
  }

  /// A garment with its pieces: a garment's line drops before or after it,
  /// a piece on it.
  Widget _dropOn(int layer, Widget child) {
    final p = Tokens.of(context);
    final id = widget.garments[layer]['id'] as String;
    final drop = _drop?.over == id ? _drop : null;
    return Builder(
      builder: (at) {
        /// Whether the pointer is over its upper half.
        bool before(DragTargetDetails<_Dragged> d) {
          final box = at.findRenderObject() as RenderBox;
          return box.globalToLocal(d.offset).dy < box.size.height / 2;
        }

        int? target(DragTargetDetails<_Dragged> d) =>
            _layerAt(d.data.id, layer, before(d));
        bool takes(_Dragged dragged) =>
            dragged.garment ||
            widget.panels.any(
              (x) => x['id'] == dragged.id && x['garment'] != id,
            );
        return DragTarget<_Dragged>(
          onWillAcceptWithDetails: (d) => takes(d.data),
          onMove: (d) {
            final now = !takes(d.data)
                ? null
                : !d.data.garment
                ? (over: id, before: null)
                : target(d) == null
                ? null
                : (over: id, before: before(d));
            if (now != _drop) setState(() => _drop = now);
          },
          onLeave: (_) => setState(() => _drop = null),
          onAcceptWithDetails: (d) {
            setState(() => _drop = null);
            if (!d.data.garment) {
              widget.run({
                'type': 'panel.set_garment',
                'panel': d.data.id,
                'garment': id,
              });
            } else if (target(d) case final to?) {
              widget.run({
                'type': 'garment.set_layer',
                'garment': d.data.id,
                'layer': to,
              });
            }
          },
          builder: (_, _, _) => DecoratedBox(
            position: DecorationPosition.foreground,
            decoration: BoxDecoration(
              color: drop != null && drop.before == null
                  ? p.accent.withValues(alpha: 0.12)
                  : null,
              border: Border(
                top: drop?.before == true
                    ? BorderSide(color: p.accent, width: 2)
                    : BorderSide.none,
                bottom: drop?.before == false
                    ? BorderSide(color: p.accent, width: 2)
                    : BorderSide.none,
              ),
            ),
            child: child,
          ),
        );
      },
    );
  }

  /// A line that can be dragged; its name goes along with the pointer.
  Widget _draggable(_Dragged data, String name, Widget line) {
    // Not while its name is typed: a drag there selects its text.
    if (_renaming == data.id) return line;
    final p = Tokens.of(context);
    return Draggable<_Dragged>(
      data: data,
      dragAnchorStrategy: pointerDragAnchorStrategy,
      onDragEnd: (_) {
        if (mounted && _drop != null) setState(() => _drop = null);
      },
      feedback: Transform.translate(
        offset: const Offset(12, 8),
        child: Material(
          color: p.surface,
          elevation: 3,
          borderRadius: BorderRadius.circular(6),
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: Space.s,
              vertical: Space.xs,
            ),
            child: Text(name, style: ts(fontSize: 13, color: p.text)),
          ),
        ),
      ),
      child: line,
    );
  }

  void _rename(String id, String? name) {
    setState(() => _renaming = null);
    if (name == null) return;
    widget.run(
      id.startsWith('garment:')
          ? {'type': 'garment.rename', 'garment': id, 'name': name}
          : {'type': 'panel.rename', 'panel': id, 'name': name},
    );
  }

  Future<void> _save(Map<String, dynamic> garment) async {
    final said = await saveToLibrary(context, widget.engine, garment);
    if (said == null || !mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(content: Text(said), behavior: SnackBarBehavior.floating),
      );
  }

  List<_MenuEntry> _garmentMenu(L l, Map<String, dynamic> garment, int layer) {
    final id = garment['id'] as String;
    final draped = garment['draped'] as bool? ?? true;
    final count = widget.garments.length;
    void setLayer(int to) =>
        widget.run({'type': 'garment.set_layer', 'garment': id, 'layer': to});
    return [
      (
        key: ValueKey('renameGarment:$id'),
        icon: Icons.edit_outlined,
        label: l.rename,
        tip: null,
        onTap: () => setState(() => _renaming = id),
      ),
      if (layer > 0)
        (
          key: ValueKey('wearUnder:$id'),
          icon: Icons.arrow_upward_rounded,
          label: l.garmentMoveIn,
          tip: null,
          onTap: () => setLayer(layer - 1),
        ),
      if (layer < count - 1)
        (
          key: ValueKey('wearOver:$id'),
          icon: Icons.arrow_downward_rounded,
          label: l.garmentMoveOut,
          tip: null,
          onTap: () => setLayer(layer + 1),
        ),
      (
        key: ValueKey('saveToLibrary:$id'),
        icon: Icons.bookmark_add_outlined,
        label: l.librarySave,
        tip: null,
        onTap: () => _save(garment),
      ),
      if (garment['source'] != null)
        (
          key: ValueKey('redraft:$id'),
          icon: Icons.autorenew_rounded,
          label: l.garmentRedraft,
          tip: l.garmentRedraftTip,
          onTap: () => widget.run({'type': 'garment.redraft', 'garment': id}),
        ),
      if (count > 1) ...[
        (
          key: ValueKey('drapeGarment:$id'),
          icon: draped ? Icons.layers_clear_outlined : Icons.layers_outlined,
          label: draped ? l.garmentTakeOut : l.garmentPutBack,
          tip: null,
          onTap: () => widget.run({
            'type': 'garment.set_draped',
            'garment': id,
            'draped': !draped,
          }),
        ),
        (
          key: ValueKey('removeGarment:$id'),
          icon: Icons.delete_outline_rounded,
          label: l.garmentRemove,
          tip: null,
          onTap: () => widget.run({
            'type': 'garment.remove',
            'garment': id,
            'confirm': true,
          }),
        ),
      ],
    ];
  }

  List<_MenuEntry> _pieceMenu(L l, Map<String, dynamic> piece) {
    final id = piece['id'] as String;
    return [
      (
        key: ValueKey('renamePiece:$id'),
        icon: Icons.edit_outlined,
        label: l.rename,
        tip: null,
        onTap: () => setState(() => _renaming = id),
      ),
      for (final g in widget.garments)
        if (g['id'] != piece['garment'])
          (
            key: ValueKey('moveTo:${g['id']}'),
            icon: Icons.drive_file_move_outlined,
            label: l.pieceMoveTo(g['name'] as String),
            tip: null,
            onTap: () => widget.run({
              'type': 'panel.set_garment',
              'panel': id,
              'garment': g['id'],
            }),
          ),
    ];
  }

  List<_MenuEntry> _bodyMenu(L l) {
    final body = widget.body;
    _MenuEntry entry(String id, IconData icon, String label) => (
      key: ValueKey('body_$id'),
      icon: icon,
      label: label,
      tip: null,
      onTap: () => widget.onBody(id),
    );
    if (body.object) {
      return [entry('wear', Icons.accessibility_new_rounded, l.objectWear)];
    }
    return [
      entry('import', Icons.file_open_outlined, l.bodyMenuImport),
      if (body.check != null) ...[
        entry(
          'points',
          body.points
              ? Icons.check_box_outlined
              : Icons.check_box_outline_blank_rounded,
          l.bodyMenuPoints,
        ),
        entry('builtin', Icons.restart_alt_rounded, l.bodyMenuBuiltin),
      ],
      entry('object', Icons.view_in_ar_outlined, l.bodyMenuObject),
    ];
  }

  Widget _body(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final body = widget.body;
    final size = switch (body.avatar?['body']) {
      final Map<String, dynamic> b when body.check == null => nearestSizeName(
        context,
        b,
      ),
      _ => null,
    };
    return _ListLine(
      key: _line(_bodyLine),
      lineKey: const ValueKey('bodyLine'),
      name: body.object ? l.objectTitle : l.body,
      picked: widget.picked == _bodyLine,
      onTap: () => widget.onPick(widget.picked == _bodyLine ? null : _bodyLine),
      menu: () => _bodyMenu(l),
      menuKey: const ValueKey('bodyMenu'),
      leading: [
        const SizedBox(width: 25),
        if (body.object)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 3),
            child: Icon(
              Icons.view_in_ar_outlined,
              size: 18,
              color: p.textMuted,
            ),
          )
        else
          _BodyPortrait(engine: widget.engine, look: body.avatar),
        const SizedBox(width: Space.s - 3),
      ],
      trailing: [
        if (checkConcern(body.check) != null)
          Tooltip(
            message: l.bodyHasWarnings,
            child: Container(
              key: const ValueKey('bodyConcern'),
              width: 8,
              height: 8,
              margin: const EdgeInsets.all(5),
              decoration: BoxDecoration(
                color: p.danger,
                shape: BoxShape.circle,
              ),
            ),
          ),
        if (size != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 5),
            child: Text(
              size,
              style: ts(fontSize: 12.5, color: p.textMuted, tabular: true),
            ),
          ),
      ],
    );
  }

  Widget _garmentLine(BuildContext context, int layer) {
    final l = context.l;
    final garment = widget.garments[layer];
    final id = garment['id'] as String;
    final draped = garment['draped'] as bool? ?? true;
    final open = widget.unfolded.contains(id);
    // Hidden in the 3D view, for this session (spec 60).
    final hidden = widget.engine.garmentHidden(garment: id);
    // Folded over a selected piece: its name says so.
    final holds =
        !open &&
        widget.panels.any(
          (x) => x['garment'] == id && widget.selection.contains(x['id']),
        );
    return _ListLine(
      key: _line(id),
      lineKey: ValueKey('garmentLine:$id'),
      name: garment['name'] as String,
      picked: widget.picked == id,
      strong: holds,
      faded: !draped,
      renaming: _renaming == id,
      onRename: (name) => _rename(id, name),
      onTap: () => widget.onPick(widget.picked == id ? null : id),
      menu: () => _garmentMenu(l, garment, layer),
      menuKey: ValueKey('garmentMenu:$id'),
      leading: [
        _LineButton(
          key: ValueKey('garmentFold:$id'),
          icon: open ? Icons.expand_more_rounded : Icons.chevron_right_rounded,
          tip: open ? l.garmentFold : l.garmentUnfold,
          onTap: () => _toggle(id),
        ),
        // One square per fabric, up to three.
        for (final c in [garment, ..._contrasts(garment)].take(3))
          Padding(
            padding: const EdgeInsets.only(right: 3),
            child: _ClothSquare(c),
          ),
        const SizedBox(width: Space.s - 3),
      ],
      trailing: [
        if (!draped)
          _LineButton(
            icon: Icons.layers_clear_outlined,
            tip: l.garmentOutOfDrape,
            onTap: null,
          )
        else
          _LineButton(
            key: ValueKey('garmentHide:$id'),
            icon: hidden
                ? Icons.visibility_off_outlined
                : Icons.visibility_outlined,
            tip: hidden ? l.garmentShow3d : l.garmentHide3d,
            onTap: () => setState(
              () =>
                  widget.engine.setGarmentHidden(garment: id, hidden: !hidden),
            ),
          ),
      ],
    );
  }

  Widget _pieceLine(BuildContext context, Map<String, dynamic> piece) {
    final p = Tokens.of(context);
    final l = context.l;
    final id = piece['id'] as String;
    return _ListLine(
      key: _line(id),
      lineKey: ValueKey('pieceLine:$id'),
      name: piece['name'] as String,
      small: true,
      picked: widget.selection.contains(id),
      renaming: _renaming == id,
      onRename: (name) => _rename(id, name),
      onTap: () => _tapPiece(id),
      menu: () => _pieceMenu(l, piece),
      menuKey: ValueKey('pieceMenu:$id'),
      leading: const [SizedBox(width: 54)],
      trailing: [
        if (piece['mirrored'] == true)
          Tooltip(
            message: l.mirrorCopy,
            child: Icon(Icons.flip_rounded, size: 15, color: p.textMuted),
          ),
        if (piece['facing_of'] != null)
          Tooltip(
            message: l.facingLinked,
            child: Icon(Icons.link_rounded, size: 15, color: p.textMuted),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final garments = widget.garments;
    final allFolded = widget.unfolded.isEmpty;
    // One out of the drape is not in the 3D view, whatever its eye says.
    final inView = garments.where((g) => g['draped'] as bool? ?? true);
    final someHidden = inView.any(
      (g) => widget.engine.garmentHidden(garment: g['id'] as String),
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.xs, 0),
          child: Row(
            children: [
              Expanded(
                child: Tooltip(
                  message: l.garmentsHint,
                  child: Text(
                    l.items,
                    key: const ValueKey('itemsTitle'),
                    style: ts(
                      fontSize: 14,
                      fontWeight: FontWeight.w600,
                      color: p.text,
                    ),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
              _LineButton(
                key: const ValueKey('hideAll'),
                icon: someHidden
                    ? Icons.visibility_off_outlined
                    : Icons.visibility_outlined,
                tip: someHidden ? l.garmentsShowAll : l.garmentsHideAll,
                accent: true,
                onTap: inView.isEmpty
                    ? null
                    : () => setState(() {
                        for (final g in garments) {
                          widget.engine.setGarmentHidden(
                            garment: g['id'] as String,
                            hidden: !someHidden,
                          );
                        }
                      }),
              ),
              Builder(
                builder: (at) => _LineButton(
                  key: const ValueKey('addGarment'),
                  icon: Icons.add_rounded,
                  tip: l.addGarment,
                  accent: true,
                  onTap: () {
                    final box = at.findRenderObject() as RenderBox;
                    _openMenu(
                      context,
                      box.localToGlobal(box.size.bottomLeft(Offset.zero)),
                      [
                        (
                          key: const ValueKey('openPatternLibrary'),
                          icon: Icons.collections_bookmark_outlined,
                          label: l.libraryOpen,
                          tip: null,
                          onTap: widget.onLibrary,
                        ),
                        (
                          key: const ValueKey('blankGarment'),
                          icon: Icons.add_rounded,
                          label: l.garmentBlank,
                          tip: null,
                          onTap: widget.onBlank,
                        ),
                      ],
                    );
                  },
                ),
              ),
              _LineButton(
                key: const ValueKey('foldAll'),
                icon: allFolded
                    ? Icons.unfold_more_rounded
                    : Icons.unfold_less_rounded,
                tip: allFolded ? l.garmentsUnfoldAll : l.garmentsFoldAll,
                accent: true,
                onTap: garments.isEmpty
                    ? null
                    : () => widget.onUnfolded({
                        if (allFolded)
                          for (final g in garments) g['id'] as String,
                      }),
              ),
            ],
          ),
        ),
        Flexible(
          child: GestureDetector(
            // The empty part of the list: the project.
            behavior: HitTestBehavior.opaque,
            onTap: () => widget.onPick(null),
            child: SingleChildScrollView(
              key: const Key('garment-list'),
              padding: const EdgeInsets.only(top: Space.xs, bottom: Space.s),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _body(context),
                  for (final (i, g) in garments.indexed)
                    _dropOn(
                      i,
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          _draggable(
                            (id: g['id'] as String, garment: true),
                            g['name'] as String,
                            _garmentLine(context, i),
                          ),
                          if (widget.unfolded.contains(g['id']))
                            for (final x in widget.panels)
                              if (x['garment'] == g['id'])
                                _draggable(
                                  (id: x['id'] as String, garment: false),
                                  x['name'] as String,
                                  _pieceLine(context, x),
                                ),
                        ],
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

/// The body's head as it looks, its face, skin and hair, as small as a
/// garment's swatch: drawn again, off the UI thread, when [look] changes.
class _BodyPortrait extends StatefulWidget {
  const _BodyPortrait({required this.engine, required this.look});

  final Engine engine;

  /// `project.summary`'s `avatar`.
  final Map<String, dynamic>? look;

  @override
  State<_BodyPortrait> createState() => _BodyPortraitState();
}

class _BodyPortraitState extends State<_BodyPortrait> {
  Uint8List? _picture;

  /// The look drawn, or being drawn.
  String? _drawn;
  bool _drawing = false;

  @override
  void initState() {
    super.initState();
    _draw();
  }

  @override
  void didUpdateWidget(_BodyPortrait old) {
    super.didUpdateWidget(old);
    _draw();
  }

  /// One picture at a time: a look changed meanwhile is drawn after it.
  Future<void> _draw() async {
    if (_drawing) return;
    _drawing = true;
    try {
      while (mounted) {
        final look = jsonEncode(widget.look);
        if (look == _drawn) return;
        _drawn = look;
        final picture = await widget.engine.bodyPortrait(size: 96);
        if (mounted) setState(() => _picture = picture);
      }
    } on ApiError {
      // No picture (no graphics card): the icon stays.
    } finally {
      _drawing = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final picture = _picture;
    if (picture == null) {
      return SizedBox.square(
        dimension: 24,
        child: Icon(Icons.person_outline_rounded, size: 20, color: p.textMuted),
      );
    }
    return Container(
      key: const ValueKey('bodyPortrait'),
      width: 24,
      height: 24,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: p.surfaceMuted,
        borderRadius: BorderRadius.circular(6),
      ),
      foregroundDecoration: BoxDecoration(
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: p.textMuted.withValues(alpha: 0.35)),
      ),
      child: Image.memory(
        picture,
        fit: BoxFit.cover,
        filterQuality: FilterQuality.medium,
        gaplessPlayback: true,
      ),
    );
  }
}

/// A line of the list: its name, what stands on either side of it, and
/// its menu, on ⋯ or a right click.
class _ListLine extends StatefulWidget {
  const _ListLine({
    super.key,
    required this.lineKey,
    required this.name,
    required this.picked,
    required this.onTap,
    required this.menu,
    required this.menuKey,
    this.renaming = false,
    this.onRename,
    this.leading = const [],
    this.trailing = const [],
    this.strong = false,
    this.faded = false,
    this.small = false,
  });

  final Key lineKey;
  final String name;

  /// Its settings show.
  final bool picked;
  final VoidCallback onTap;
  final List<_MenuEntry> Function() menu;
  final Key menuKey;

  /// Its name is being typed; [onRename] gets it, or null to keep it.
  final bool renaming;
  final ValueChanged<String?>? onRename;
  final List<Widget> leading;
  final List<Widget> trailing;

  /// Its name in the accent colour, without being picked.
  final bool strong;

  /// Greyed: out of the drape.
  final bool faded;

  /// A piece: a lower line, its ⋯ only under the pointer or when picked.
  final bool small;

  @override
  State<_ListLine> createState() => _ListLineState();
}

class _ListLineState extends State<_ListLine> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final w = widget;
    final style = ts(
      fontSize: w.small ? 12.5 : 13.5,
      fontWeight: w.picked ? FontWeight.w600 : FontWeight.w400,
      color: w.picked || w.strong
          ? p.accent
          : w.faded
          ? p.textMuted
          : p.text,
    );
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: Material(
        color: w.picked ? p.accentSoft : Colors.transparent,
        child: InkWell(
          key: w.lineKey,
          canRequestFocus: false,
          onTap: w.onTap,
          onSecondaryTapUp: (d) =>
              _openMenu(context, d.globalPosition, w.menu()),
          child: Container(
            constraints: BoxConstraints(minHeight: w.small ? 28 : 34),
            padding: const EdgeInsets.symmetric(horizontal: Space.xs),
            child: Row(
              children: [
                ...w.leading,
                Expanded(
                  child: w.renaming
                      ? _NameField(
                          name: w.name,
                          style: style,
                          onDone: (name) => w.onRename?.call(name),
                        )
                      : Text(
                          w.name,
                          style: style,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                ),
                if (!w.renaming) ...w.trailing,
                Visibility.maintain(
                  visible: !w.small || w.picked || _hover,
                  child: Builder(
                    builder: (at) => _LineButton(
                      key: w.menuKey,
                      icon: Icons.more_horiz_rounded,
                      tip: context.l.lineMenu,
                      onTap: () {
                        final box = at.findRenderObject() as RenderBox;
                        _openMenu(
                          context,
                          box.localToGlobal(box.size.bottomLeft(Offset.zero)),
                          w.menu(),
                        );
                      },
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A small icon button on a line of the list.
class _LineButton extends StatelessWidget {
  const _LineButton({
    super.key,
    required this.icon,
    required this.tip,
    required this.onTap,
    this.accent = false,
  });

  final IconData icon;
  final String tip;

  /// `null`: a plain sign.
  final VoidCallback? onTap;
  final bool accent;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Tooltip(
      message: tip,
      child: InkWell(
        canRequestFocus: false,
        customBorder: const CircleBorder(),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.all(5),
          child: Icon(
            icon,
            size: 18,
            color: accent && onTap != null ? p.accent : p.textMuted,
          ),
        ),
      ),
    );
  }
}

/// A name being typed. Enter, the tick, a click elsewhere or leaving the
/// field gives it to [onDone]; Esc, nothing or the same name gives null.
class _NameField extends StatefulWidget {
  const _NameField({
    required this.name,
    required this.style,
    required this.onDone,
  });

  final String name;
  final TextStyle style;
  final ValueChanged<String?> onDone;

  @override
  State<_NameField> createState() => _NameFieldState();
}

class _NameFieldState extends State<_NameField> {
  late final _text = TextEditingController.fromValue(
    TextEditingValue(
      text: widget.name,
      selection: TextSelection(baseOffset: 0, extentOffset: widget.name.length),
    ),
  );
  final _focus = FocusNode();
  var _done = false;

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) _commit();
    });
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _finish(String? name) {
    if (_done) return;
    _done = true;
    widget.onDone(name);
  }

  void _commit() {
    final name = _text.text.trim();
    _finish(name.isEmpty || name == widget.name ? null : name);
  }

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      _finish(null);
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    onKeyEvent: _key,
    child: TextField(
      key: const Key('piece-name-field'),
      controller: _text,
      focusNode: _focus,
      autofocus: true,
      style: widget.style,
      onSubmitted: (_) => _commit(),
      // A click anywhere else renames too, as leaving the field does.
      onTapOutside: (_) => _commit(),
      decoration: InputDecoration(
        isDense: true,
        contentPadding: const EdgeInsets.symmetric(horizontal: 6, vertical: 5),
        border: const OutlineInputBorder(),
        suffixIconConstraints: const BoxConstraints(),
        suffixIcon: _LineButton(
          key: const Key('piece-name-ok'),
          icon: Icons.check_rounded,
          tip: context.l.renamePieceOk,
          onTap: _commit,
        ),
      ),
    ),
  );
}
