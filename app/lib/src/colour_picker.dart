// A garment's colour (spec 65): ready colours, a field of shades with its
// hue bar, a code to type, or the fabric's own.

part of 'shell.dart';

/// Runs a step that follows the pointer; all of them, up to the one that is
/// `done`, are one undo step.
typedef _RunLive = void Function(
  Map<String, Object?> step, {
  required bool done,
});

/// The ready colours, from the plainest to the brightest.
const _readyColours = {
  'white': 0xFFFFFF,
  'ivory': 0xF6F0DF,
  'beige': 0xD9C7A8,
  'grey': 0x8C8F94,
  'black': 0x1E1E20,
  'navy': 0x1F2A4A,
  'blue': 0x2F5FB3,
  'sky': 0x9CC4E8,
  'teal': 0x1F7A7F,
  'green': 0x3E7D4F,
  'khaki': 0x7C7A52,
  'yellow': 0xF0C945,
  'orange': 0xE0803A,
  'red': 0xC4303A,
  'burgundy': 0x6E2233,
  'pink': 0xEBAFBF,
  'lilac': 0xB7A3D6,
  'brown': 0x6B4A35,
};

String _hex(int rgb) =>
    '#${rgb.toRadixString(16).padLeft(6, '0').toUpperCase()}';

/// A typed colour code, with or without its #; null when it is not one.
int? _parseHex(String text) {
  final digits = text.trim().replaceFirst('#', '');
  return RegExp(r'^[0-9a-fA-F]{6}$').hasMatch(digits)
      ? int.parse(digits, radix: 16)
      : null;
}

class _ColourPicker extends StatefulWidget {
  const _ColourPicker({
    required this.garment,
    required this.run,
    required this.onDragging,
  });

  /// The cloth, as [_clothOf] gives it.
  final Map<String, dynamic> garment;
  final _RunLive run;

  /// A drag begins (true) or ends.
  final ValueChanged<bool> onDragging;

  @override
  State<_ColourPicker> createState() => _ColourPickerState();
}

class _ColourPickerState extends State<_ColourPicker> {
  final _code = TextEditingController();
  final _codeFocus = FocusNode();
  bool _open = false;
  bool _dragging = false;

  /// Typed, and not back in the garment yet: Enter then leaves the field,
  /// which would ask for it twice.
  int? _asked;

  /// What the field and the bar show: kept apart from the garment's
  /// colour, as a grey has no hue of its own.
  late HSVColor _hsv;

  int get _rgb => _garmentColour(widget.garment).toARGB32() & 0xFFFFFF;

  static int _rgbOf(HSVColor c) => c.toColor().toARGB32() & 0xFFFFFF;

  @override
  void initState() {
    super.initState();
    _hsv = HSVColor.fromColor(_garmentColour(widget.garment));
    _code.text = _hex(_rgb);
    _codeFocus.addListener(() {
      if (!_codeFocus.hasFocus) _submitCode();
    });
  }

  @override
  void didUpdateWidget(_ColourPicker old) {
    super.didUpdateWidget(old);
    _asked = null;
    if (_dragging) return;
    if (_rgbOf(_hsv) != _rgb) {
      _hsv = HSVColor.fromColor(_garmentColour(widget.garment));
    }
    if (!_codeFocus.hasFocus) _code.text = _hex(_rgb);
  }

  @override
  void dispose() {
    _code.dispose();
    _codeFocus.dispose();
    super.dispose();
  }

  void _set(int? rgb, {bool done = true}) => widget.run({
    'type': 'garment.set_color',
    ..._on(widget.garment),
    if (rgb != null) 'color': _hex(rgb),
  }, done: done);

  void _pick(int rgb) {
    if (widget.garment['color'] != _hex(rgb)) _set(rgb);
  }

  void _submitCode() {
    final rgb = _parseHex(_code.text);
    if (rgb == null || rgb == _rgb) {
      _code.text = _hex(_rgb);
      return;
    }
    _code.text = _hex(rgb);
    if (rgb == _asked) return;
    _asked = rgb;
    _set(rgb);
  }

  void _drag(HSVColor to) {
    if (!_dragging) widget.onDragging(true);
    _dragging = true;
    setState(() => _hsv = to);
    _code.text = _hex(_rgbOf(to));
    _set(_rgbOf(to), done: false);
  }

  void _dragEnd() {
    if (!_dragging) return;
    _dragging = false;
    widget.onDragging(false);
    _set(_rgbOf(_hsv));
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final own = widget.garment['color'] as String?;
    // A lace takes the colour, whatever its motif.
    final print = widget.garment['lace'] == null
        ? widget.garment['print']
        : null;
    final source = (print as Map?)?['source'] as Map?;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        InkWell(
          key: const ValueKey('colour-open'),
          canRequestFocus: false,
          onTap: () => setState(() => _open = !_open),
          child: Row(
            children: [
              Expanded(child: _GroupTitle(l.colourTitle)),
              Text(
                own ?? l.colourOfFabric,
                style: ts(fontSize: 12.5, color: p.textMuted),
              ),
              const SizedBox(width: Space.s),
              Container(
                width: 34,
                height: 22,
                decoration: BoxDecoration(
                  color: _garmentColour(widget.garment),
                  borderRadius: BorderRadius.circular(5),
                  border: Border.all(color: p.border),
                ),
              ),
              Icon(
                _open ? Icons.expand_less_rounded : Icons.expand_more_rounded,
                size: 18,
                color: p.textMuted,
              ),
            ],
          ),
        ),
        if (source?['image'] != null)
          Padding(
            padding: const EdgeInsets.only(top: Space.xs),
            child: Text(
              l.colourFromImage,
              style: ts(fontSize: 12, color: p.textMuted),
            ),
          ),
        if (_open) ...[
          const SizedBox(height: Space.s),
          Wrap(
            runSpacing: Space.s,
            children: [
              for (final MapEntry(key: name, value: rgb)
                  in _readyColours.entries)
                Swatch(
                  key: ValueKey('colour-$name'),
                  color: Color(0xFF000000 | rgb),
                  name: l.colourName(name),
                  chosen: own == _hex(rgb),
                  onTap: () => _pick(rgb),
                ),
            ],
          ),
          const SizedBox(height: Space.m),
          _ShadeField(hsv: _hsv, onChanged: _drag, onDone: _dragEnd),
          const SizedBox(height: Space.s),
          _HueBar(hsv: _hsv, onChanged: _drag, onDone: _dragEnd),
          const SizedBox(height: Space.m),
          Row(
            children: [
              SizedBox(
                width: 96,
                child: Semantics(
                  label: l.colourCode,
                  child: TextField(
                    key: const ValueKey('colour-code'),
                    controller: _code,
                    focusNode: _codeFocus,
                    style: ts(fontSize: 13, color: p.text, tabular: true),
                    inputFormatters: [
                      FilteringTextInputFormatter.allow(RegExp('[#0-9a-fA-F]')),
                      LengthLimitingTextInputFormatter(7),
                    ],
                    onSubmitted: (_) => _submitCode(),
                    decoration: const InputDecoration(
                      isDense: true,
                      contentPadding: EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 7,
                      ),
                      border: OutlineInputBorder(),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Align(
                  alignment: Alignment.centerRight,
                  child: TextButton(
                    key: const ValueKey('colour-fabric'),
                    onPressed: own == null ? null : () => _set(null),
                    child: Text(l.colourOfFabric),
                  ),
                ),
              ),
            ],
          ),
        ],
      ],
    );
  }
}

/// Where a press or a drag is in its child, from 0 to 1 both ways.
class _DragArea extends StatelessWidget {
  const _DragArea({
    super.key,
    required this.label,
    required this.height,
    required this.onChanged,
    required this.onDone,
    required this.child,
  });

  final String label;
  final double height;
  final ValueChanged<Offset> onChanged;
  final VoidCallback onDone;
  final Widget child;

  @override
  Widget build(BuildContext context) => Semantics(
    label: label,
    child: LayoutBuilder(
      builder: (context, box) {
        void at(Offset to) => onChanged(
          Offset(
            (to.dx / box.maxWidth).clamp(0, 1),
            (to.dy / height).clamp(0, 1),
          ),
        );
        return GestureDetector(
          // Not the trackpad's two fingers, which scroll the panel.
          supportedDevices: const {
            PointerDeviceKind.mouse,
            PointerDeviceKind.touch,
            PointerDeviceKind.stylus,
          },
          onPanDown: (d) => at(d.localPosition),
          onPanUpdate: (d) => at(d.localPosition),
          onPanEnd: (_) => onDone(),
          onPanCancel: onDone,
          child: SizedBox(height: height, child: child),
        );
      },
    ),
  );
}

/// A hue's shades: greyer to the left, darker to the bottom.
class _ShadeField extends StatelessWidget {
  const _ShadeField({
    required this.hsv,
    required this.onChanged,
    required this.onDone,
  });

  final HSVColor hsv;
  final ValueChanged<HSVColor> onChanged;
  final VoidCallback onDone;

  @override
  Widget build(BuildContext context) => _DragArea(
    key: const ValueKey('colour-shade'),
    label: context.l.colourShade,
    height: 130,
    onChanged: (at) =>
        onChanged(hsv.withSaturation(at.dx).withValue(1 - at.dy)),
    onDone: onDone,
    child: DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(6),
        gradient: LinearGradient(
          colors: [Colors.white, HSVColor.fromAHSV(1, hsv.hue, 1, 1).toColor()],
        ),
      ),
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(6),
          gradient: const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0x00000000), Color(0xFF000000)],
          ),
        ),
        child: Align(
          alignment: Alignment(hsv.saturation * 2 - 1, 1 - hsv.value * 2),
          child: _Knob(color: hsv.toColor()),
        ),
      ),
    ),
  );
}

class _HueBar extends StatelessWidget {
  const _HueBar({
    required this.hsv,
    required this.onChanged,
    required this.onDone,
  });

  final HSVColor hsv;
  final ValueChanged<HSVColor> onChanged;
  final VoidCallback onDone;

  @override
  Widget build(BuildContext context) => _DragArea(
    key: const ValueKey('colour-hue'),
    label: context.l.colourHue,
    height: 16,
    onChanged: (at) => onChanged(hsv.withHue(at.dx * 360)),
    onDone: onDone,
    child: DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(8),
        gradient: LinearGradient(
          colors: [
            for (var h = 0; h <= 360; h += 60)
              HSVColor.fromAHSV(1, h.toDouble(), 1, 1).toColor(),
          ],
        ),
      ),
      child: Align(
        alignment: Alignment(hsv.hue / 180 - 1, 0),
        child: _Knob(color: HSVColor.fromAHSV(1, hsv.hue, 1, 1).toColor()),
      ),
    ),
  );
}

/// Marks the colour taken in a field or a bar.
class _Knob extends StatelessWidget {
  const _Knob({required this.color});

  final Color color;

  @override
  Widget build(BuildContext context) => Container(
    width: 16,
    height: 16,
    decoration: BoxDecoration(
      color: color,
      shape: BoxShape.circle,
      border: Border.all(color: Colors.white, width: 2),
      boxShadow: const [BoxShadow(color: Color(0x66000000), blurRadius: 3)],
    ),
  );
}
