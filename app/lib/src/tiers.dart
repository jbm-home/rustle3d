// The tiers a skirt from the library is cut in
// (docs/specs/69-flounces-straps-bindings.md): how many, and how full
// each one is, chosen when it is added.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';
import 'i18n.dart';

/// The most tiers `template.apply` cuts a skirt in.
const _maxTiers = 4;

/// How full a tier may be, over the one above (%).
const _fullness = (min: 100, usual: 150, max: 300);

/// Ask for the tiers of the skirt called [title]: the `template.apply`
/// arguments to add, null when cancelled.
Future<Map<String, Object?>?> askTiers(
  BuildContext context, {
  required String title,
}) => showDialog<Map<String, Object?>>(
  context: context,
  builder: (_) => _TiersDialog(title: title),
);

class _TiersDialog extends StatefulWidget {
  const _TiersDialog({required this.title});

  final String title;

  @override
  State<_TiersDialog> createState() => _TiersDialogState();
}

class _TiersDialogState extends State<_TiersDialog> {
  int _tiers = 1;
  final _full = TextEditingController(text: '${_fullness.usual}');
  String? _error;

  @override
  void dispose() {
    _full.dispose();
    super.dispose();
  }

  void _add() {
    if (_tiers == 1) {
      Navigator.pop(context, const <String, Object?>{});
      return;
    }
    final percent = double.tryParse(_full.text.replaceAll(',', '.'));
    if (percent == null || percent < _fullness.min || percent > _fullness.max) {
      final l = context.l;
      setState(
        () => _error =
            '${l.flounceFullness}: '
            '${l.errRange('${_fullness.min}', '${_fullness.max}')}',
      );
      return;
    }
    Navigator.pop(context, {'tiers': _tiers, 'tier_ratio': percent / 100});
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    return AlertDialog(
      title: Text('${widget.title} · ${l.tiers}'),
      content: SizedBox(
        width: 380,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SegmentedButton<int>(
              key: const Key('tiers'),
              segments: [
                for (var n = 1; n <= _maxTiers; n++)
                  ButtonSegment(value: n, label: Text('$n')),
              ],
              selected: {_tiers},
              onSelectionChanged: (s) => setState(() {
                _tiers = s.first;
                _error = null;
              }),
            ),
            if (_tiers > 1) ...[
              const SizedBox(height: Space.m),
              SizedBox(
                width: 130,
                child: TextField(
                  key: const Key('tierFullness'),
                  controller: _full,
                  keyboardType: const TextInputType.numberWithOptions(
                    decimal: true,
                  ),
                  inputFormatters: [
                    FilteringTextInputFormatter.allow(RegExp(r'[0-9.,]')),
                  ],
                  onSubmitted: (_) => _add(),
                  decoration: InputDecoration(
                    labelText: l.flounceFullness,
                    suffixText: '%',
                    isDense: true,
                    border: const OutlineInputBorder(),
                  ),
                ),
              ),
            ],
            const SizedBox(height: Space.m),
            Text(
              l.tiersHint,
              style: ts(fontSize: 12.5, height: 1.4, color: p.textMuted),
            ),
            if (_error case final error?) ...[
              const SizedBox(height: Space.m),
              Text(error, style: ts(fontSize: 13, color: p.danger)),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('tiersAdd'),
          autofocus: true,
          onPressed: _add,
          child: Text(l.libraryAddPattern),
        ),
      ],
    );
  }
}
