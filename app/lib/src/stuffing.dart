// How firmly an object's closed parts are stuffed
// (docs/specs/36-objects.md).

import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';
import 'i18n.dart';

/// How firmly the object's closed parts are stuffed (0–1), as a slider
/// from none to firm; [onChangeEnd] gets the value let go.
class StuffingSlider extends StatelessWidget {
  const StuffingSlider({
    super.key,
    required this.value,
    required this.onChanged,
    this.onChangeEnd,
  });

  final double value;
  final ValueChanged<double> onChanged;
  final ValueChanged<double>? onChangeEnd;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final small = ts(fontSize: 12, color: p.textMuted);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          l.stuffing,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        Slider(
          key: const Key('stuffing'),
          value: value,
          divisions: 10,
          label: '${(value * 100).round()} %',
          onChanged: onChanged,
          onChangeEnd: onChangeEnd,
        ),
        Row(
          children: [
            Text(l.stuffingNone, style: small),
            const Spacer(),
            Text(l.stuffingFirm, style: small),
          ],
        ),
        const SizedBox(height: Space.xs),
        Text(l.stuffingHint, style: ts(fontSize: 12, color: p.textMuted)),
      ],
    );
  }
}
