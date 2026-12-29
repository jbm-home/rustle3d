// The neckline a template starts with (docs/specs/67-necklines.md): its
// shape and its depth, and how a bustier is cut (docs/specs/82-bustier.md),
// chosen in the new-project window and when a template is added from the
// library.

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

/// How a bodice is shaped, in the UI language.
String _shapingText(L l, String shaping) => switch (shaping) {
  'princess' => l.shapingPrincess,
  'darts' => l.shapingDarts,
  _ => shaping,
};

/// The neckline being chosen, and a bustier's cut.
class NecklineChoice {
  /// The necklines the template can have, each shape with its usual depth
  /// (cm) for the body (null: a strapless top has none), the template's
  /// own first; empty when it has no choice.
  Map<String, double?> usual = const {};
  String? shape;

  /// How the template's front can be shaped, its own first; empty when it
  /// has no choice.
  List<String> shapings = const [];
  String? shaping;

  /// Whether a band goes around each arm, on a bustier.
  bool offShoulder = false;
  final depth = TextEditingController();

  /// Whether the depth was typed: until then it is the shape's usual one.
  bool typed = false;

  /// Take what a `template.list` entry lets choose; what was chosen or
  /// typed stays.
  void offer(Map<String, dynamic> entry, Region region) {
    usual = {
      for (final n in (entry['necklines'] as List? ?? const []))
        n['shape'] as String: (n['depth_cm'] as num?)?.toDouble(),
    };
    shapings = (entry['shapings'] as List? ?? const []).cast<String>();
    if (!shapings.contains(shaping)) shaping = shapings.firstOrNull;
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

  /// The arguments to give `template.apply`, none for the template's own
  /// as it is.
  Map<String, Object?> step(Region region) => {
    'neckline': ?_neckline(region),
    'bodice': ?_bodice(),
  };

  Map<String, Object?>? _neckline(Region region) {
    final cm = _depthCm(region);
    if (shape == null) return null;
    if (cm == null && shape == usual.keys.first) return null;
    return {'shape': shape, 'depth_cm': ?cm};
  }

  Map<String, Object?>? _bodice() {
    if (shaping == null) return null;
    if (shaping == shapings.first && !offShoulder) return null;
    return {'shaping': shaping, 'off_shoulder': offShoulder};
  }

  void dispose() => depth.dispose();
}

/// The shapes to choose from, and the depth; then a bustier's cut.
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
    final neckline = Wrap(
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
    if (choice.shapings.isEmpty) return neckline;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        neckline,
        const SizedBox(height: Space.m),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.m,
          children: [
            for (final shaping in choice.shapings)
              ChoiceChip(
                key: Key('shaping_$shaping'),
                label: Text(_shapingText(l, shaping)),
                selected: choice.shaping == shaping,
                onSelected: (_) => setState(() => choice.shaping = shaping),
              ),
            Tooltip(
              message: l.offShoulderHint,
              child: FilterChip(
                key: const Key('offShoulder'),
                label: Text(l.offShoulder),
                selected: choice.offShoulder,
                onSelected: (on) => setState(() => choice.offShoulder = on),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

/// Ask for the neckline (and the cut, for a bustier) of the template called
/// [title], among what its `template.list` [entry] offers: the `template.apply`
/// arguments to add, null when cancelled.
Future<Map<String, Object?>?> askNeckline(
  BuildContext context, {
  required String title,
  required Map<String, dynamic> entry,
}) => showAppDialog<Map<String, Object?>>(
  context: context,
  builder: (_) => _NecklineDialog(title: title, entry: entry),
);

class _NecklineDialog extends StatefulWidget {
  const _NecklineDialog({required this.title, required this.entry});

  final String title;
  final Map<String, dynamic> entry;

  @override
  State<_NecklineDialog> createState() => _NecklineDialogState();
}

class _NecklineDialogState extends State<_NecklineDialog> {
  final _choice = NecklineChoice();
  String? _error;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _choice.offer(widget.entry, context.region);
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
    Navigator.pop(context, _choice.step(context.region));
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
