// Project versions (spec 44): the user saves the project as it is now,
// named or by its date, and later goes back to a saved version. Going back
// keeps the state left as a version too.

import 'dart:convert';

import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';
import 'i18n.dart';
import 'rust/api/engine.dart';

/// Show the project's versions. Returns the label of the version gone
/// back to, or `null` when the user did not go back.
Future<String?> showVersions(BuildContext context, Engine engine) =>
    showDialog<String>(
      context: context,
      builder: (_) => _VersionsDialog(engine: engine),
    );

class _VersionsDialog extends StatefulWidget {
  const _VersionsDialog({required this.engine});

  final Engine engine;

  @override
  State<_VersionsDialog> createState() => _VersionsDialogState();
}

class _VersionsDialogState extends State<_VersionsDialog> {
  final _name = TextEditingController();
  List<Map<String, dynamic>> _versions = const [];
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  dynamic _run(Map<String, Object?> step) {
    try {
      final out = jsonDecode(widget.engine.run(stepJson: jsonEncode(step)));
      _error = null;
      return out;
    } on ApiError catch (e) {
      setState(() => _error = context.error(e));
      return null;
    }
  }

  void _load() {
    final out = _run({'type': 'version.list'}) as Map<String, dynamic>?;
    setState(() {
      _versions = [
        for (final v in (out?['versions'] as List<dynamic>? ?? const []))
          v as Map<String, dynamic>,
      ];
    });
  }

  void _save() {
    final name = _name.text.trim();
    if (_run({'type': 'version.save', if (name.isNotEmpty) 'name': name}) ==
        null) {
      return;
    }
    _name.clear();
    _load();
  }

  String _date(Map<String, dynamic> v) {
    final t = DateTime.tryParse(v['saved_at'] as String? ?? '')?.toLocal();
    if (t == null) return v['id'] as String;
    final locale = Localizations.localeOf(context).toString();
    return DateFormat.yMMMd(locale).add_Hm().format(t);
  }

  /// A version's name; one kept on going back is named after the version
  /// gone back to; else its date.
  String _label(Map<String, dynamic> v) {
    if (v['name'] case final String name) return name;
    if (v['before'] case final String before) {
      final other = _versions.where((o) => o['id'] == before).firstOrNull;
      return context.l.versionBefore(other == null ? before : _label(other));
    }
    return _date(v);
  }

  Future<void> _restore(Map<String, dynamic> v) async {
    final l = context.l;
    final label = _label(v);
    final go = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        content: Text(l.versionRestoreConfirm(label)),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(l.cancel),
          ),
          FilledButton(
            key: const ValueKey('versionRestoreConfirm'),
            onPressed: () => Navigator.pop(c, true),
            child: Text(l.versionRestore),
          ),
        ],
      ),
    );
    if (go != true || !mounted) return;
    if (_run({'type': 'version.restore', 'id': v['id']}) == null) return;
    Navigator.pop(context, label);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final error = _error;
    return AlertDialog(
      title: Text(l.versions),
      content: SizedBox(
        width: 440,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.versionsHint, style: ts(fontSize: 13, color: p.textMuted)),
            const SizedBox(height: Space.m),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    key: const ValueKey('versionName'),
                    controller: _name,
                    autofocus: true,
                    decoration: InputDecoration(labelText: l.versionName),
                    onSubmitted: (_) => _save(),
                  ),
                ),
                const SizedBox(width: Space.s),
                FilledButton(
                  key: const ValueKey('versionSave'),
                  onPressed: _save,
                  child: Text(l.versionSave),
                ),
              ],
            ),
            if (error != null) ...[
              const SizedBox(height: Space.s),
              Text(error, style: ts(fontSize: 13, color: p.danger)),
            ],
            const SizedBox(height: Space.m),
            if (_versions.isEmpty)
              Text(l.versionsNone, style: ts(fontSize: 13, color: p.textMuted))
            else
              ConstrainedBox(
                constraints: const BoxConstraints(maxHeight: 360),
                child: ListView(
                  shrinkWrap: true,
                  children: [
                    for (final v in _versions)
                      ListTile(
                        key: ValueKey('version:${v['id']}'),
                        contentPadding: EdgeInsets.zero,
                        title: Text(_label(v)),
                        subtitle: v['name'] == null && v['before'] == null
                            ? null
                            : Text(_date(v)),
                        trailing: TextButton(
                          key: ValueKey('versionRestore:${v['id']}'),
                          onPressed: () => _restore(v),
                          child: Text(l.versionRestore),
                        ),
                      ),
                  ],
                ),
              ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.close),
        ),
      ],
    );
  }
}
