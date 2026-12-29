// The neckline a template starts with (docs/specs/67-necklines.md): its
// shape and its depth, chosen in the new-project window and when a
// template is added from the library.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'design/dialog.dart';
import 'design/tokens.dart';
import 'i18n.dart';
import 'region.dart';

/// A neckline's shape, in the UI language.
String _shapeText(L l, String shape) => switch (shape) {
  'round' => l.neckRound,
  'v' => l.neckV,
  'square' => l.neckSquare,
  'sweetheart' => l.neckSweetheart,
  'straight' => l.neckStraight,
  _ => shape,
};

/// The neckline being chosen.
class NecklineChoice {
  /// The necklines the template can have, each shape with its usual depth
  /// (cm) for the body (null: a strapless top has none), the template's
  /// own first; empty when it has no choice.
  Map<String, double?> usual = const {};
  String? shape;
  final depth = TextEditingController();

  /// Whether the depth was typed: until then it is the shape's usual one.
  bool typed = false;

  /// Take the `necklines` of a `template.list` entry (none: no choice);
  /// what was chosen or typed stays.
  void offer(Object? necklines, Region region) {
    usual = {
      for (final n in (necklines as List? ?? const []))
        n['shape'] as String: (n['depth_cm'] as num?)?.toDouble(),
    };
    if (!usual.containsKey(shape)) shape = usual.keys.firstOrNull;
    if (!typed) _showUsual(region);
  }

  bool get hasDepth => usual[shape] != null;

  void choose(String shape, Region region) {
    this.shape = shape;
    typed = false;
    _showUsual(region);
  }

  void _showUsual(Region region) {
    final cm = usual[shape];
    if (cm != null) depth.text = cmText(region, cm, digits: 1);
  }

  double? _depthCm(Region region) => typed ? cmOf(region, depth.text) : null;

  /// What is wrong with the depth typed, if anything.
  String? problem(BuildContext context) {
    final cm = _depthCm(context.region);
    if (!typed || (cm != null && cm > 0)) return null;
    final l = context.l;
    return l.sizeMustBePositive(l.neckDepth, context.region.cmUnit(l));
  }

  /// The `neckline` to ask `template.apply` for, null for the template's
  /// own as it is.
  Map<String, Object?>? step(Region region) {
    final cm = _depthCm(region);
    if (shape == null) return null;
    if (cm == null && shape == usual.keys.first) return null;
    return {'shape': shape, 'depth_cm': ?cm};
  }

  void dispose() => depth.dispose();
}

/// The shapes to choose from, and the depth.
class NecklineField extends StatefulWidget {
  const NecklineField({
    super.key,
    required this.choice,
    this.enabled = true,
    required this.onSubmitted,
  });

  final NecklineChoice choice;
  final bool enabled;

  /// Enter in the depth.
  final VoidCallback onSubmitted;

  @override
  State<NecklineField> createState() => _NecklineFieldState();
}

class _NecklineFieldState extends State<NecklineField> {
  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final choice = widget.choice;
    return Wrap(
      spacing: Space.s,
      runSpacing: Space.m,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (final shape in choice.usual.keys)
          ChoiceChip(
            key: Key('neck_$shape'),
            label: Text(_shapeText(l, shape)),
            selected: choice.shape == shape,
            onSelected: (_) =>
                setState(() => choice.choose(shape, context.region)),
          ),
        if (choice.hasDepth)
          SizedBox(
            width: 130,
            child: Tooltip(
              message: l.neckDepthHint,
              child: TextField(
                key: const Key('neckDepth'),
                controller: choice.depth,
                enabled: widget.enabled,
                keyboardType: const TextInputType.numberWithOptions(
                  decimal: true,
                ),
                inputFormatters: [
                  FilteringTextInputFormatter.allow(RegExp(r'[0-9.,]')),
                ],
                onChanged: (_) => choice.typed = true,
                onSubmitted: (_) => widget.onSubmitted(),
                decoration: InputDecoration(
                  labelText: l.neckDepth,
                  suffixText: context.region.cmUnit(l),
                  isDense: true,
                  border: const OutlineInputBorder(),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// Ask for the neckline of the template called [title], among
/// [necklines] (of its `template.list` entry): the `template.apply`
/// arguments to add, null when cancelled.
Future<Map<String, Object?>?> askNeckline(
  BuildContext context, {
  required String title,
  required Object? necklines,
}) => showAppDialog<Map<String, Object?>>(
  context: context,
  builder: (_) => _NecklineDialog(title: title, necklines: necklines),
);

class _NecklineDialog extends StatefulWidget {
  const _NecklineDialog({required this.title, required this.necklines});

  final String title;
  final Object? necklines;

  @override
  State<_NecklineDialog> createState() => _NecklineDialogState();
}

class _NecklineDialogState extends State<_NecklineDialog> {
  final _choice = NecklineChoice();
  String? _error;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _choice.offer(widget.necklines, context.region);
  }

  @override
  void dispose() {
    _choice.dispose();
    super.dispose();
  }

  void _add() {
    final problem = _choice.problem(context);
    if (problem != null) {
      setState(() => _error = problem);
      return;
    }
    Navigator.pop(context, {'neckline': ?_choice.step(context.region)});
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return AppDialog(
      title: '${widget.title} · ${l.neckline}',
      width: 540,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          NecklineField(choice: _choice, onSubmitted: _add),
          if (_error case final error?) ...[
            const SizedBox(height: Space.m),
            Text(
              error,
              style: ts(fontSize: 13, color: Tokens.of(context).danger),
            ),
          ],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('neckAdd'),
          autofocus: true,
          onPressed: _add,
          child: Text(l.libraryAddPattern),
        ),
      ],
    );
  }
}
