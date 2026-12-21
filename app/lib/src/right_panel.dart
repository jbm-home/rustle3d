// The panel on the right (spec 63): the garments, and the settings of
// what is picked.

part of 'shell.dart';

class _Inspector extends StatelessWidget {
  const _Inspector({
    super.key,
    required this.engine,
    required this.selection,
    required this.points,
    required this.edges,
    required this.constraints,
    required this.constraintGroups,
    required this.onArc,
    required this.panel,
    required this.summary,
    required this.edge,
    required this.seams,
    required this.pins,
    required this.onUnpin,
    required this.run,
    required this.query,
    required this.showSizes,
    required this.onShowSizes,
    required this.onLibrary,
  });

  /// For the prints' previews and images.
  final Engine engine;

  /// Opens the pattern library.
  final VoidCallback onLibrary;
  final List<String> selection;
  final List<PickedPoint> points;

  /// Every edge picked, and the selected piece's constraints.
  final List<String> edges;
  final List<dynamic> constraints;
  final List<dynamic> constraintGroups;

  /// Make an edge an arc (asks how much it bulges): edge id, length (mm).
  final void Function(String edge, double lengthMm) onArc;
  final Map<String, dynamic>? panel;
  final Map<String, dynamic> summary;
  final String? edge;
  final List<dynamic> seams;
  final List<dynamic> pins;
  final ValueChanged<String> onUnpin;
  final ValueChanged<Map<String, Object?>> run;

  /// Run a query and return its result (null on error).
  final dynamic Function(Map<String, Object?>) query;

  /// Whether the board shows the other sizes' outlines.
  final bool showSizes;
  final ValueChanged<bool> onShowSizes;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final garments = (summary['garments'] as List<dynamic>?) ?? const [];
    final grading = summary['grading'] as Map<String, dynamic>?;
    final figures = query({'type': 'production.indicators'});
    final indicators = [
      if (figures is Map<String, dynamic>)
        for (final g in figures['garments'] as List) g as Map<String, dynamic>,
    ];
    return Container(
      decoration: BoxDecoration(
        color: p.surface,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
        border: Border.all(color: p.border),
      ),
      padding: const EdgeInsets.all(Space.l),
      child: AnimatedSwitcher(
        duration: Motion.normal,
        child: KeyedSubtree(
          key: ValueKey(selection.join(',')),
          child: switch (selection.length) {
            0 => _EmptyInspector(
              engine: engine,
              summary: summary,
              indicators: indicators,
              run: run,
              onLibrary: onLibrary,
              query: query,
              showSizes: showSizes,
              onShowSizes: onShowSizes,
              onArrange: () => run({'type': 'garment.arrange'}),
              pins: pins,
              onUnpin: onUnpin,
            ),
            1 when panel != null => _PanelInspector(
              panel: panel!,
              trims: switch (query({'type': 'trim.list'})) {
                final Map<String, dynamic> t => t,
                _ => const {},
              },
              details: switch (query({'type': 'detail.list'})) {
                final Map<String, dynamic> d => d,
                _ => const {},
              },
              figures: [
                for (final g in indicators)
                  for (final f in g['pieces'] as List)
                    if (f['panel'] == panel!['id']) f as Map<String, dynamic>,
              ].firstOrNull,
              garments: garments,
              grading: grading,
              points: points,
              edges: edges,
              constraints: constraints,
              constraintGroups: constraintGroups,
              onArc: onArc,
              edge: edge,
              seams: seams,
              run: run,
            ),
            _ => _MultiInspector(count: selection.length),
          },
        ),
      ),
    );
  }
}

class _EmptyInspector extends StatelessWidget {
  const _EmptyInspector({
    required this.engine,
    required this.summary,
    required this.indicators,
    required this.run,
    required this.onLibrary,
    required this.query,
    required this.showSizes,
    required this.onShowSizes,
    required this.onArrange,
    required this.pins,
    required this.onUnpin,
  });

  final Engine engine;
  final Map<String, dynamic> summary;

  /// `production.indicators`' garments: fabric details and totals.
  final List<Map<String, dynamic>> indicators;
  final ValueChanged<Map<String, Object?>> run;
  final VoidCallback onLibrary;
  final dynamic Function(Map<String, Object?>) query;
  final bool showSizes;
  final ValueChanged<bool> onShowSizes;
  final VoidCallback onArrange;
  final List<dynamic> pins;
  final ValueChanged<String> onUnpin;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final count = (summary['counts']?['panels'] as int?) ?? 0;
    return ListView(
      children: [
        Text(
          l.inspector,
          style: ts(fontSize: 19, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xl),
        Center(
          child: Container(
            width: 64,
            height: 64,
            decoration: BoxDecoration(
              color: p.accentSoft,
              shape: BoxShape.circle,
            ),
            child: Icon(Icons.touch_app_outlined, color: p.accent, size: 28),
          ),
        ),
        const SizedBox(height: Space.l),
        Center(
          child: Text(
            l.selectPanel,
            style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
          ),
        ),
        const SizedBox(height: Space.xs),
        Center(
          child: Text(
            l.selectPanelHint(count),
            textAlign: TextAlign.center,
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
        ),
        const SizedBox(height: Space.xl),
        Divider(color: p.border, height: 1),
        const SizedBox(height: Space.l),
        _GarmentList(
          engine: engine,
          garments: (summary['garments'] as List<dynamic>?) ?? const [],
          indicators: indicators,
          run: run,
          onLibrary: onLibrary,
        ),
        const SizedBox(height: Space.xl),
        Divider(color: p.border, height: 1),
        const SizedBox(height: Space.l),
        _SizeRange(
          grading: summary['grading'] as Map<String, dynamic>?,
          run: run,
          query: query,
          showOnBoard: showSizes,
          onShowOnBoard: onShowSizes,
        ),
        const SizedBox(height: Space.l),
        OutlinedButton.icon(
          onPressed: onArrange,
          icon: const Icon(Icons.threesixty_rounded, size: 18),
          label: Text(l.arrange),
        ),
        const SizedBox(height: Space.xs),
        Text(
          l.arrangeHint,
          style: ts(fontSize: 12, height: 1.4, color: p.textMuted),
        ),
        const SizedBox(height: Space.l),
        Divider(color: p.border, height: 1),
        const SizedBox(height: Space.l),
        _VariablesCard(query: query, run: run),
        const SizedBox(height: Space.l),
        Divider(color: p.border, height: 1),
        const SizedBox(height: Space.l),
        _PinList(pins: pins, onUnpin: onUnpin),
      ],
    );
  }
}

/// The pins holding the cloth, each removable.
class _PinList extends StatelessWidget {
  const _PinList({required this.pins, required this.onUnpin});

  final List<dynamic> pins;
  final ValueChanged<String> onUnpin;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          context.l.pins,
          style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Text(
          context.keys(pins.isEmpty ? context.l.pinsEmpty : context.l.pinsAdd),
          style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
        ),
        for (final pin in pins)
          Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Row(
              children: [
                Icon(Icons.push_pin_rounded, size: 16, color: p.accent),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    '${pin['panel_name'] ?? pin['panel']}',
                    style: ts(fontSize: 13, color: p.text),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                _IconAction(
                  icon: Icons.close_rounded,
                  tip: context.l.removePin,
                  onTap: () => onUnpin(pin['id'] as String),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

class _MultiInspector extends StatelessWidget {
  const _MultiInspector({required this.count});

  final int count;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          context.l.wholeGarment,
          style: ts(fontSize: 15, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.s),
        Text(
          context.l.piecesSelected(count),
          style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
        ),
      ],
    );
  }
}

class _PanelInspector extends StatelessWidget {
  const _PanelInspector({
    required this.panel,
    required this.trims,
    required this.details,
    required this.garments,
    required this.grading,
    required this.points,
    required this.edges,
    required this.constraints,
    required this.constraintGroups,
    required this.onArc,
    required this.edge,
    required this.seams,
    required this.run,
    required this.figures,
  });

  /// Its `production.indicators` entry: cut area and mass.
  final Map<String, dynamic>? figures;

  /// Every button and zipper (`trim.list`).
  final Map<String, dynamic> trims;

  /// Every construction detail (`detail.list`).
  final Map<String, dynamic> details;

  final Map<String, dynamic> panel;

  /// The project's garments, to move the piece to another.
  final List<dynamic> garments;

  /// The project's size range (`project.summary`), if any.
  final Map<String, dynamic>? grading;
  final List<PickedPoint> points;
  final List<String> edges;
  final List<dynamic> constraints;
  final List<dynamic> constraintGroups;
  final void Function(String edge, double lengthMm) onArc;
  final String? edge;
  final List<dynamic> seams;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final id = panel['id'] as String;
    final linked = panel['mirror_of'] != null;
    final symmetric = panel['symmetry'] != null;
    final area = (panel['area_mm2'] as num) / 1e6;
    final perimeter = (panel['perimeter_mm'] as num) / 10;
    final allowance = (panel['seam_allowance_mm'] as num).toDouble();
    final grain = (panel['grain_angle_deg'] as num).toDouble();
    final l = context.l;
    return ListView(
      children: [
        Text(l.piece, style: ts(fontSize: 12, color: p.textMuted)),
        const SizedBox(height: Space.xs),
        _PieceName(
          key: ValueKey('piece-name-$id'),
          name: panel['name'] as String,
          onRename: (name) =>
              run({'type': 'panel.rename', 'panel': id, 'name': name}),
        ),
        if (linked) ...[
          const SizedBox(height: Space.s),
          _Badge(
            icon: Icons.flip_rounded,
            text: l.mirrorCopy,
            action: l.unlink,
            onAction: () => run({'type': 'panel.unlink', 'panel': id}),
          ),
        ],
        if (symmetric) ...[
          const SizedBox(height: Space.s),
          _Badge(
            icon: Icons.flip_rounded,
            text: l.symmetricPiece,
            action: l.unlinkHalves,
            onAction: () => run({'type': 'panel.unlink', 'panel': id}),
          ),
        ],
        if ((panel['edges'] as List).firstWhere(
              (e) => e['id'] == edge,
              orElse: () => null,
            )
            case final Map<String, dynamic> e) ...[
          const SizedBox(height: Space.m),
          _EdgeCard(
            edge: e,
            seams: seams,
            run: run,
            // A straight edge of a whole piece can be its axis.
            unfold: linked || symmetric || e['curve']?['kind'] != 'line'
                ? null
                : () => run({
                    'type': 'panel.unfold',
                    'panel': id,
                    'edge': e['id'],
                  }),
            onArc: e['derived'] == true || linked
                ? null
                : () => onArc(
                    e['id'] as String,
                    (e['length_mm'] as num).toDouble(),
                  ),
          ),
        ],
        if (_TrimsCard.on(trims, id)) ...[
          const SizedBox(height: Space.m),
          _TrimsCard(panel: id, trims: trims, run: run),
        ],
        if (_DetailsCard.on(details, id)) ...[
          const SizedBox(height: Space.m),
          _DetailsCard(panel: id, details: details, run: run),
        ],
        if (points.isNotEmpty) ...[
          const SizedBox(height: Space.m),
          _PointsCard(
            points: points,
            run: run,
            grading: linked ? null : grading,
            panel: panel,
          ),
        ],
        if (!linked) ...[
          const SizedBox(height: Space.l),
          _ConstraintsCard(
            constraints: constraints,
            groups: constraintGroups,
            run: run,
          ),
        ],
        const SizedBox(height: Space.l),
        Row(
          children: [
            Expanded(
              child: _Stat(
                label: l.area,
                value: context.measure(Quantity.m2, area, 3),
              ),
            ),
            const SizedBox(width: Space.s),
            Expanded(
              child: _Stat(
                label: l.perimeter,
                value: context.measure(Quantity.cm, perimeter, 1),
              ),
            ),
          ],
        ),
        if (figures case final f?) ...[
          const SizedBox(height: Space.s),
          Row(
            children: [
              Expanded(
                child: _Stat(
                  label: l.cutArea,
                  value: context.measure(
                    Quantity.m2,
                    (f['cut_area_mm2'] as num) / 1e6,
                    3,
                  ),
                ),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: _Stat(
                  label: l.pieceMass,
                  value: '${context.number(f['mass_g'] as num, 1)} g',
                ),
              ),
            ],
          ),
        ],
        const SizedBox(height: Space.xl),
        _SliderRow(
          fieldKey: const Key('seam-allowance'),
          label: l.seamAllowance,
          value: allowance,
          min: 0,
          max: 30,
          unit: Quantity.mm,
          enabled: !linked,
          onChanged: (v) =>
              run({'type': 'panel.set_seam_allowance', 'panel': id, 'mm': v}),
        ),
        const SizedBox(height: Space.l),
        _SliderRow(
          label: l.grainline,
          value: grain.clamp(0, 180),
          min: 0,
          max: 180,
          unit: Quantity.degrees,
          enabled: !linked,
          onChanged: (v) => run({
            'type': 'panel.set_grain',
            'panel': id,
            'angle_deg': v.roundToDouble(),
          }),
        ),
        // The fabric of the piece's garment, also shown with nothing
        // selected: changing it changes every piece of that garment.
        for (final g in garments)
          if (g['id'] == panel['garment']) ...[
            const SizedBox(height: Space.xl),
            FabricPicker(
              current: g['fabric'] as String? ?? 'cotton',
              onPick: (fabric) => run({
                'type': 'garment.set_fabric',
                'garment': g['id'],
                'fabric': fabric,
              }),
            ),
          ],
        if (garments.any(
          (g) => g['id'] == panel['garment'] && g['print'] != null,
        )) ...[
          const SizedBox(height: Space.xl),
          _PiecePrint(panel: panel, run: run),
        ],
        if (garments.length > 1) ...[
          const SizedBox(height: Space.xl),
          DropdownButtonFormField<String>(
            initialValue: panel['garment'] as String?,
            decoration: InputDecoration(labelText: l.pieceGarment),
            items: [
              for (final g in garments)
                DropdownMenuItem(
                  value: g['id'] as String,
                  child: Text(g['name'] as String),
                ),
            ],
            onChanged: (to) =>
                run({'type': 'panel.set_garment', 'panel': id, 'garment': to}),
          ),
        ],
        const SizedBox(height: Space.xl),
        _PlacementCard(
          placement: panel['placement'] as Map<String, dynamic>?,
          place: (place) => run({'type': 'panel.place', 'panel': id, ...place}),
        ),
      ],
    );
  }
}

/// Where the piece sits for the simulation: around the body, an arm, or
/// flat; at which angle and height.
class _PlacementCard extends StatelessWidget {
  const _PlacementCard({required this.placement, required this.place});

  final Map<String, dynamic>? placement;

  /// Run `panel.place` with these fields.
  final ValueChanged<Map<String, Object?>> place;

  static List<(String, String)> _around(L l) => [
    ('body', l.aroundBody),
    ('left_arm', l.aroundLeftArm),
    ('right_arm', l.aroundRightArm),
    ('left_leg', l.aroundLeftLeg),
    ('right_leg', l.aroundRightLeg),
    ('flat', l.aroundFlat),
  ];

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final current = placement;
    final l = context.l;
    final header = Text(
      l.onTheBody,
      style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
    );
    if (current == null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          header,
          const SizedBox(height: Space.xs),
          Text(l.notSimulated, style: ts(fontSize: 12, color: p.textMuted)),
          const SizedBox(height: Space.s),
          OutlinedButton.icon(
            onPressed: () =>
                place({'around': 'body', 'angle_deg': 0, 'top_cm': 110}),
            icon: const Icon(Icons.accessibility_new_rounded, size: 16),
            label: Text(l.placeOnBody),
          ),
        ],
      );
    }
    final around = current['around'] as String;
    final angle = (current['angle_deg'] as num).toDouble();
    final top = (current['top_cm'] as num).toDouble();
    final offset = (current['offset_mm'] as num).toDouble();
    // Flat pieces are measured from the body's axis, the others from its
    // surface: switching between them takes a sensible distance.
    void update({String? to, double? angleDeg, double? topCm}) {
      final next = to ?? around;
      place({
        'around': next,
        'angle_deg': (angleDeg ?? angle).roundToDouble(),
        'top_cm': (topCm ?? top).roundToDouble(),
        'offset_mm': (next == 'flat') == (around == 'flat')
            ? offset
            : (next == 'flat' ? 420 : 30),
        // A cut piece keeps the whole's reference.
        'centre_x_mm': current['centre_x_mm'],
      });
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        header,
        const SizedBox(height: Space.s),
        // A menu rather than segments: the names fit in any language.
        DropdownButtonFormField<String>(
          initialValue: around,
          isDense: true,
          decoration: const InputDecoration(
            border: OutlineInputBorder(),
            isDense: true,
          ),
          items: [
            for (final (value, label) in _around(l))
              DropdownMenuItem(value: value, child: Text(label)),
          ],
          onChanged: (to) => update(to: to),
        ),
        const SizedBox(height: Space.l),
        _SliderRow(
          label: around.endsWith('_arm') ? l.aroundArmAngle : l.aroundAngle,
          value: angle.clamp(0, 359),
          min: 0,
          max: 359,
          unit: Quantity.degrees,
          enabled: true,
          onChanged: (v) => update(angleDeg: v),
        ),
        const SizedBox(height: Space.l),
        _SliderRow(
          label: l.topHeight,
          value: top.clamp(40, 200),
          min: 40,
          max: 200,
          unit: Quantity.cm,
          enabled: true,
          onChanged: (v) => update(topCm: v),
        ),
      ],
    );
  }
}

class _Stat extends StatelessWidget {
  const _Stat({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: p.surfaceMuted,
        borderRadius: BorderRadius.circular(Tokens.radius(context, 0.75)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: ts(fontSize: 11.5, color: p.textMuted)),
          const SizedBox(height: 2),
          Text(
            value,
            style: ts(
              fontSize: 15,
              fontWeight: FontWeight.w600,
              color: p.text,
              tabular: true,
            ),
          ),
        ],
      ),
    );
  }
}

/// A slider whose value can also be typed, in the user's units: the
/// value, its range and [onChanged] stay in [unit]'s own unit, rounded to
/// what is shown.
class _SliderRow extends StatefulWidget {
  const _SliderRow({
    required this.label,
    required this.value,
    required this.min,
    required this.max,
    required this.unit,
    required this.enabled,
    required this.onChanged,
    this.digits = 0,
    this.typedMin,
    this.typedMax,
    this.fieldKey,
  });

  final String label;
  final double value;
  final double min;
  final double max;
  final Quantity unit;
  final bool enabled;
  final ValueChanged<double> onChanged;

  /// Decimals shown and kept, in the metric units.
  final int digits;

  /// What can be typed, if wider than the slider's range.
  final double? typedMin;
  final double? typedMax;
  final Key? fieldKey;

  @override
  State<_SliderRow> createState() => _SliderRowState();
}

class _SliderRowState extends State<_SliderRow> {
  final _text = TextEditingController();
  final _focus = FocusNode();

  String _shown(double v) => context.fieldText(widget.unit, v, widget.digits);

  double _rounded(double v) =>
      context.region.rounded(widget.unit, v, widget.digits);

  @override
  void initState() {
    super.initState();
    // Leaving the field applies what was typed.
    _focus.addListener(() {
      if (!_focus.hasFocus) _submit();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // The units changed (or the first build).
    if (!_focus.hasFocus) _text.text = _shown(widget.value);
  }

  @override
  void didUpdateWidget(_SliderRow old) {
    super.didUpdateWidget(old);
    if (!_focus.hasFocus) _text.text = _shown(widget.value);
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _submit() {
    final typed = context.fieldValue(widget.unit, _text.text);
    // Left as shown: the value stays exact (not rounded to inches).
    if (typed == null || _text.text == _shown(widget.value)) {
      _text.text = _shown(widget.value);
      return;
    }
    final v = _rounded(
      typed
          .clamp(widget.typedMin ?? widget.min, widget.typedMax ?? widget.max)
          .toDouble(),
    );
    _text.text = _shown(v);
    if (v != widget.value) widget.onChanged(v);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                widget.label,
                style: ts(
                  fontSize: 13,
                  fontWeight: FontWeight.w500,
                  color: p.text,
                ),
              ),
            ),
            SizedBox(
              width: 76,
              child: _NumberField(
                key: widget.fieldKey,
                controller: _text,
                focus: _focus,
                unit: context.unitOf(widget.unit),
                enabled: widget.enabled,
                onSubmitted: _submit,
              ),
            ),
          ],
        ),
        Slider(
          value: widget.value.clamp(widget.min, widget.max),
          min: widget.min,
          max: widget.max,
          onChanged: widget.enabled
              ? (v) => widget.onChanged(_rounded(v))
              : null,
        ),
      ],
    );
  }
}

/// A number typed by the user, with a decimal point or comma.
double? _parseNumber(String text) =>
    double.tryParse(text.trim().replaceAll(',', '.'));

/// A compact field for a number, with its unit after it.
class _NumberField extends StatelessWidget {
  const _NumberField({
    super.key,
    required this.controller,
    required this.unit,
    this.onSubmitted,
    this.focus,
    this.enabled = true,
    this.signed = false,
    this.formula = false,
    this.autofocus = false,
    this.hint,
  });

  /// Shown while the field is empty (the value used then).
  final String? hint;

  final TextEditingController controller;
  final FocusNode? focus;
  final String unit;
  final bool enabled;
  final VoidCallback? onSubmitted;
  final bool autofocus;

  /// Negative numbers may be typed.
  final bool signed;

  /// A formula may be typed instead of a number (`waist / 4 + 10 mm`).
  final bool formula;

  /// Typed characters and Enter go to the field, not to the window's
  /// one-key shortcuts (1–4 would turn the camera, R add a piece, Enter
  /// finish a drawing instead of submitting the field).
  static KeyEventResult _keepTyping(FocusNode _, KeyEvent event) {
    final keys = HardwareKeyboard.instance;
    final enter =
        event.logicalKey == LogicalKeyboardKey.enter ||
        event.logicalKey == LogicalKeyboardKey.numpadEnter;
    return (enter || event.character != null) &&
            !keys.isMetaPressed &&
            !keys.isControlPressed
        ? KeyEventResult.skipRemainingHandlers
        : KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onKeyEvent: _keepTyping,
      child: TextField(
        controller: controller,
        focusNode: focus,
        enabled: enabled,
        autofocus: autofocus,
        textAlign: TextAlign.right,
        style: ts(fontSize: 13, color: p.text, tabular: true),
        keyboardType: formula
            ? TextInputType.text
            : TextInputType.numberWithOptions(decimal: true, signed: signed),
        inputFormatters: [
          if (!formula)
            FilteringTextInputFormatter.allow(
              RegExp(signed ? r'[-0-9.,]' : r'[0-9.,]'),
            ),
        ],
        onSubmitted: (_) => onSubmitted?.call(),
        decoration: InputDecoration(
          isDense: true,
          hintText: hint,
          suffixText: unit,
          suffixStyle: ts(fontSize: 12, color: p.textMuted),
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 8,
            vertical: 7,
          ),
          border: const OutlineInputBorder(),
        ),
      ),
    );
  }
}

/// The piece's name, big; the pencil or a double click turns it into a
/// field. Enter, the tick, a click elsewhere or leaving the field renames
/// the piece; Esc keeps the name.
class _PieceName extends StatefulWidget {
  const _PieceName({super.key, required this.name, required this.onRename});

  final String name;
  final ValueChanged<String> onRename;

  @override
  State<_PieceName> createState() => _PieceNameState();
}

class _PieceNameState extends State<_PieceName> {
  final _text = TextEditingController();
  final _focus = FocusNode();
  var _editing = false;

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus && _editing) _commit();
    });
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _edit() {
    _text.value = TextEditingValue(
      text: widget.name,
      selection: TextSelection(baseOffset: 0, extentOffset: widget.name.length),
    );
    setState(() => _editing = true);
  }

  void _commit() {
    if (!_editing) return;
    final name = _text.text.trim();
    setState(() => _editing = false);
    if (name.isNotEmpty && name != widget.name) widget.onRename(name);
  }

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      setState(() => _editing = false);
      return KeyEventResult.handled;
    }
    return _NumberField._keepTyping(node, event);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final style = ts(fontSize: 24, fontWeight: FontWeight.w600, color: p.text);
    if (_editing) {
      return Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onKeyEvent: _key,
        child: TextField(
          key: const Key('piece-name-field'),
          controller: _text,
          focusNode: _focus,
          autofocus: true,
          style: style,
          onSubmitted: (_) => _commit(),
          // A click anywhere else renames too, as leaving the field does.
          onTapOutside: (_) => _commit(),
          decoration: InputDecoration(
            isDense: true,
            contentPadding: const EdgeInsets.symmetric(
              horizontal: 8,
              vertical: 6,
            ),
            border: const OutlineInputBorder(),
            suffixIcon: _IconAction(
              key: const Key('piece-name-ok'),
              icon: Icons.check_rounded,
              tip: context.l.renamePieceOk,
              onTap: _commit,
            ),
          ),
        ),
      );
    }
    return Row(
      children: [
        Flexible(
          child: GestureDetector(
            onDoubleTap: _edit,
            child: Text(
              widget.name,
              style: style,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ),
        _IconAction(
          key: const Key('piece-rename'),
          icon: Icons.edit_outlined,
          tip: context.l.renamePiece,
          onTap: _edit,
        ),
      ],
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge({
    required this.icon,
    required this.text,
    required this.action,
    required this.onAction,
  });

  final IconData icon;
  final String text;
  final String action;
  final VoidCallback onAction;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      padding: const EdgeInsets.fromLTRB(Space.m, Space.xs, Space.xs, Space.xs),
      decoration: BoxDecoration(
        color: p.accentSoft,
        borderRadius: BorderRadius.circular(Tokens.radius(context, 0.5)),
      ),
      child: Row(
        children: [
          Icon(icon, size: 14, color: p.accent),
          const SizedBox(width: 6),
          Expanded(
            child: Text(text, style: ts(fontSize: 12, color: p.accent)),
          ),
          TextButton(onPressed: onAction, child: Text(action)),
        ],
      ),
    );
  }
}

/// Ways to add a garment, from the pattern library or blank; then the
/// project's garments from the body out: each one's fabric, its layer,
/// and a way to delete it.
class _GarmentList extends StatelessWidget {
  const _GarmentList({
    required this.engine,
    required this.garments,
    required this.indicators,
    required this.run,
    required this.onLibrary,
  });

  final Engine engine;

  /// Opens the pattern library.
  final VoidCallback onLibrary;

  /// As `project.summary` lists them, next to the body first.
  final List<dynamic> garments;

  /// `production.indicators`' garments.
  final List<Map<String, dynamic>> indicators;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final several = garments.length > 1;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          l.garments,
          style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
        ),
        // The ways to add one come first: below the cards, they were out
        // of sight.
        const SizedBox(height: Space.s),
        FilledButton.tonalIcon(
          key: const ValueKey('openPatternLibrary'),
          onPressed: onLibrary,
          icon: const Icon(Icons.collections_bookmark_outlined, size: 18),
          label: Text(l.libraryOpen),
        ),
        const SizedBox(height: Space.s),
        OutlinedButton.icon(
          onPressed: () => run({
            'type': 'garment.add',
            'name': l.garmentNewName(garments.length + 1),
          }),
          icon: const Icon(Icons.add_rounded, size: 18),
          label: Text(l.addGarment),
        ),
        if (several) ...[
          const SizedBox(height: Space.xs),
          Text(
            l.garmentsHint,
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
        ],
        for (final (i, g) in garments.indexed) ...[
          const SizedBox(height: Space.m),
          _GarmentCard(
            key: ValueKey('garmentCard:${g['id']}'),
            engine: engine,
            garment: g as Map<String, dynamic>,
            figures: indicators.where((f) => f['id'] == g['id']).firstOrNull,
            layer: i,
            count: garments.length,
            run: run,
          ),
        ],
      ],
    );
  }
}

/// One garment: its name and layer, moved under or over its neighbours,
/// taken out of the drape or put back, deleted, and its fabric. Its header
/// folds the rest away; the name and the layer arrows stay.
class _GarmentCard extends StatefulWidget {
  const _GarmentCard({
    super.key,
    required this.engine,
    required this.garment,
    required this.figures,
    required this.layer,
    required this.count,
    required this.run,
  });

  final Engine engine;
  final Map<String, dynamic> garment;

  /// Its `production.indicators` entry: fabric details and totals.
  final Map<String, dynamic>? figures;

  /// Its place in the list, 0 next to the body.
  final int layer;
  final int count;
  final ValueChanged<Map<String, Object?>> run;

  @override
  State<_GarmentCard> createState() => _GarmentCardState();
}

class _GarmentCardState extends State<_GarmentCard> {
  /// Kept while the inspector shows a piece instead.
  String get _storageKey => 'garmentOpen:${widget.garment['id']}';

  late bool _open =
      PageStorage.maybeOf(context)?.readState(context, identifier: _storageKey)
          as bool? ??
      true;

  void _toggle() {
    setState(() => _open = !_open);
    PageStorage.maybeOf(context)
        ?.writeState(context, _open, identifier: _storageKey);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final (engine, garment, figures, layer, count, run) = (
      widget.engine,
      widget.garment,
      widget.figures,
      widget.layer,
      widget.count,
      widget.run,
    );
    final id = garment['id'] as String;
    final draped = garment['draped'] as bool? ?? true;
    // Hidden in the 3D view, for this session (spec 60).
    final hidden = engine.garmentHidden(garment: id);
    void setLayer(int to) =>
        run({'type': 'garment.set_layer', 'garment': id, 'layer': to});
    final radius = Radius.circular(Tokens.radius(context));
    return Container(
      decoration: BoxDecoration(
        color: p.surface,
        border: Border.all(color: p.border),
        borderRadius: BorderRadius.all(radius),
        boxShadow: [
          BoxShadow(
            color: p.text.withValues(alpha: 0.06),
            blurRadius: 6,
            offset: const Offset(0, 2),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // The header: a band of its own, folding the card.
          Material(
            color: p.surfaceMuted,
            borderRadius: _open
                ? BorderRadius.vertical(top: radius)
                : BorderRadius.all(radius),
            child: InkWell(
              key: ValueKey('garmentFold:$id'),
              onTap: _toggle,
              borderRadius: _open
                  ? BorderRadius.vertical(top: radius)
                  : BorderRadius.all(radius),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(
                  Space.xs,
                  Space.xs,
                  Space.xs,
                  Space.xs,
                ),
                child: Row(
                  children: [
                    Tooltip(
                      message: _open ? l.garmentFold : l.garmentUnfold,
                      child: Icon(
                        _open
                            ? Icons.expand_more_rounded
                            : Icons.chevron_right_rounded,
                        size: 20,
                        color: p.textMuted,
                      ),
                    ),
                    const SizedBox(width: Space.xs),
                    // The name and the layer on their own lines.
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            garment['name'] as String,
                            style: ts(
                              fontSize: 13.5,
                              fontWeight: FontWeight.w600,
                              color: p.text,
                            ),
                            overflow: TextOverflow.ellipsis,
                          ),
                          if (count > 1)
                            Text(
                              !draped
                                  ? l.garmentOutOfDrape
                                  : layer == 0
                                  ? l.garmentNextToBody
                                  : l.garmentOver,
                              style: ts(fontSize: 12, color: p.textMuted),
                              overflow: TextOverflow.ellipsis,
                            ),
                        ],
                      ),
                    ),
                    // In the header: it stays at hand when the card is
                    // folded.
                    _IconAction(
                      key: ValueKey('garmentHide:$id'),
                      icon: hidden
                          ? Icons.visibility_off_outlined
                          : Icons.visibility_outlined,
                      tip: hidden ? l.garmentShow3d : l.garmentHide3d,
                      onTap: () => setState(
                        () => engine.setGarmentHidden(
                          garment: id,
                          hidden: !hidden,
                        ),
                      ),
                    ),
                    if (count > 1) ...[
                      _IconAction(
                        icon: Icons.arrow_upward_rounded,
                        tip: l.garmentMoveIn,
                        onTap: layer > 0 ? () => setLayer(layer - 1) : null,
                      ),
                      _IconAction(
                        icon: Icons.arrow_downward_rounded,
                        tip: l.garmentMoveOut,
                        onTap: layer < count - 1
                            ? () => setLayer(layer + 1)
                            : null,
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
          if (_open)
            Padding(
              padding: const EdgeInsets.fromLTRB(
                Space.m,
                Space.xs,
                Space.m,
                Space.m,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Wrap(
                    children: [
                      _IconAction(
                        key: ValueKey('saveToLibrary:$id'),
                        icon: Icons.bookmark_add_outlined,
                        tip: l.librarySave,
                        onTap: () async {
                          final said = await saveToLibrary(
                            context,
                            engine,
                            garment,
                          );
                          if (said == null || !context.mounted) return;
                          ScaffoldMessenger.of(context)
                            ..hideCurrentSnackBar()
                            ..showSnackBar(
                              SnackBar(
                                content: Text(said),
                                behavior: SnackBarBehavior.floating,
                              ),
                            );
                        },
                      ),
                      if (count > 1) ...[
                        _IconAction(
                          icon: draped
                              ? Icons.layers_clear_outlined
                              : Icons.layers_outlined,
                          tip: draped ? l.garmentTakeOut : l.garmentPutBack,
                          onTap: () => run({
                            'type': 'garment.set_draped',
                            'garment': id,
                            'draped': !draped,
                          }),
                        ),
                        _IconAction(
                          icon: Icons.delete_outline_rounded,
                          tip: l.garmentRemove,
                          onTap: () => run({
                            'type': 'garment.remove',
                            'garment': id,
                            'confirm': true,
                          }),
                        ),
                      ],
                    ],
                  ),
                  if (garment['source'] case final String file) ...[
                    const SizedBox(height: Space.xs),
                    Text(
                      l.garmentSource(file.split('/').last),
                      style: ts(fontSize: 12, color: p.textMuted),
                    ),
                    const SizedBox(height: Space.xs),
                    Tooltip(
                      message: l.garmentRedraftTip,
                      child: OutlinedButton.icon(
                        onPressed: () =>
                            run({'type': 'garment.redraft', 'garment': id}),
                        icon: const Icon(Icons.autorenew_rounded, size: 18),
                        label: Text(l.garmentRedraft),
                      ),
                    ),
                  ],
                  const SizedBox(height: Space.s),
                  FabricPicker(
                    current: garment['fabric'] as String? ?? 'cotton',
                    onPick: (fabric) => run({
                      'type': 'garment.set_fabric',
                      'garment': id,
                      'fabric': fabric,
                    }),
                  ),
                  _MeasuredFabric(garment: garment, run: run),
                  const SizedBox(height: Space.s),
                  _PrintPicker(engine: engine, garment: garment, run: run),
                  const SizedBox(height: Space.m),
                  _ReliefPicker(engine: engine, garment: garment, run: run),
                  if (figures case final f?) ...[
                    const SizedBox(height: Space.m),
                    _FabricDetails(garment: id, figures: f, run: run),
                  ],
                  const SizedBox(height: Space.m),
                  _GarmentNotes(
                    garment: id,
                    notes: garment['notes'] as String? ?? '',
                    run: run,
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// The garment's notes for the tech pack: free text, saved when the field
/// is left (one undo step per edit).
class _GarmentNotes extends StatefulWidget {
  const _GarmentNotes({
    required this.garment,
    required this.notes,
    required this.run,
  });

  final String garment;
  final String notes;
  final ValueChanged<Map<String, Object?>> run;

  @override
  State<_GarmentNotes> createState() => _GarmentNotesState();
}

class _GarmentNotesState extends State<_GarmentNotes> {
  late final _text = TextEditingController(text: widget.notes);
  final _focus = FocusNode();

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) _submit();
    });
  }

  @override
  void didUpdateWidget(_GarmentNotes old) {
    super.didUpdateWidget(old);
    if (!_focus.hasFocus && _text.text != widget.notes) {
      _text.text = widget.notes;
    }
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _submit() {
    if (_text.text.trimRight() == widget.notes) return;
    widget.run({
      'type': 'garment.set_notes',
      'garment': widget.garment,
      'notes': _text.text,
    });
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.garmentNotes,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Focus(
          canRequestFocus: false,
          skipTraversal: true,
          onKeyEvent: _NumberField._keepTyping,
          child: TextField(
            key: const Key('garment-notes'),
            controller: _text,
            focusNode: _focus,
            minLines: 2,
            maxLines: 6,
            style: ts(fontSize: 13, color: p.text),
            decoration: InputDecoration(
              isDense: true,
              hintText: l.garmentNotesHint,
              hintStyle: ts(fontSize: 12, color: p.textMuted),
              contentPadding: const EdgeInsets.all(8),
              border: const OutlineInputBorder(),
            ),
          ),
        ),
      ],
    );
  }
}

/// The garment's fabric as bought (weight, width, price per metre), each
/// typed in a field, and what its pieces take of it.
class _FabricDetails extends StatefulWidget {
  const _FabricDetails({
    required this.garment,
    required this.figures,
    required this.run,
  });

  final String garment;

  /// Its `production.indicators` entry.
  final Map<String, dynamic> figures;
  final ValueChanged<Map<String, Object?>> run;

  @override
  State<_FabricDetails> createState() => _FabricDetailsState();
}

class _FabricDetailsState extends State<_FabricDetails> {
  final _weight = TextEditingController();
  final _width = TextEditingController();
  final _price = TextEditingController();
  final _focus = [FocusNode(), FocusNode(), FocusNode()];

  Map<String, dynamic> get _details =>
      (widget.figures['fabric_details'] as Map<String, dynamic>?) ?? const {};

  void _fill() {
    String shown(Object? v, double scale, int digits) =>
        v is num ? context.decimal(v / scale, digits) : '';
    _weight.text = shown(_details['weight_gsm'], 1, 0);
    _width.text = _widthShown;
    _price.text = shown(_details['price_per_m'], 1, 2);
  }

  /// The fabric's width as shown, in cm or inches.
  String get _widthShown => switch (_details['width_mm']) {
    final num mm => context.fieldText(Quantity.cm, mm / 10),
    _ => '',
  };

  @override
  void initState() {
    super.initState();
    for (final f in _focus) {
      f.addListener(() {
        if (!f.hasFocus) _submit();
      });
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _fill();
    });
  }

  @override
  void didUpdateWidget(_FabricDetails old) {
    super.didUpdateWidget(old);
    if (!_focus.any((f) => f.hasFocus)) _fill();
  }

  @override
  void dispose() {
    for (final c in [_weight, _width, _price]) {
      c.dispose();
    }
    for (final f in _focus) {
      f.dispose();
    }
    super.dispose();
  }

  void _submit() {
    final weight = _parseNumber(_weight.text);
    // Left as shown, the width stays exact (not rounded to inches).
    final typedCm = context.fieldValue(Quantity.cm, _width.text);
    final width = _width.text == _widthShown
        ? (_details['width_mm'] as num?)?.toDouble()
        : (typedCm == null ? null : typedCm * 10);
    final price = _parseNumber(_price.text);
    final step = <String, Object?>{
      'type': 'garment.set_fabric_details',
      'garment': widget.garment,
      'weight_gsm': ?weight,
      'width_mm': ?width,
      'price_per_m': ?price,
    };
    final now = <String, Object?>{
      'weight_gsm': ?weight,
      'width_mm': ?width,
      'price_per_m': ?price,
    };
    final was = {
      for (final k in ['weight_gsm', 'width_mm', 'price_per_m'])
        if (_details[k] case final num v) k: v.toDouble(),
    };
    if (now.length == was.length &&
        now.entries.every((e) => was[e.key] == e.value)) {
      return;
    }
    widget.run(step);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final totals = widget.figures['totals'] as Map<String, dynamic>?;
    final usual = widget.figures['weight_gsm'] as num?;
    Widget field(
      String label,
      TextEditingController c,
      FocusNode f,
      String unit,
      String key, {
      String? hint,
    }) => Expanded(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: ts(fontSize: 11.5, color: p.textMuted)),
          const SizedBox(height: 2),
          _NumberField(
            key: Key(key),
            controller: c,
            focus: f,
            unit: unit,
            hint: hint,
            onSubmitted: _submit,
          ),
        ],
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.fabricBought,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Row(
          children: [
            field(
              l.fabricWeight,
              _weight,
              _focus[0],
              'g/m²',
              'fabric-weight',
              hint: usual == null ? null : context.decimal(usual, 0),
            ),
            const SizedBox(width: Space.xs),
            field(
              l.fabricWidth,
              _width,
              _focus[1],
              context.unitOf(Quantity.cm),
              'fabric-width',
            ),
            const SizedBox(width: Space.xs),
            field(l.fabricPrice, _price, _focus[2], '', 'fabric-price'),
          ],
        ),
        if (totals != null) ...[
          const SizedBox(height: Space.s),
          Text(
            l.garmentTotals(
              totals['pieces'] as int,
              context.measure(
                Quantity.m2,
                (totals['cut_area_mm2'] as num) / 1e6,
                2,
              ),
              context.number(totals['mass_g'] as num, 0),
            ),
            style: ts(fontSize: 12, height: 1.4, color: p.textMuted),
          ),
        ],
      ],
    );
  }
}

/// Previews of prints already drawn, by what they show (garment, print,
/// colour), so rebuilding the inspector does not draw them again.
final _printPreviews = <String, Uint8List?>{};

/// The garment's print (spec 25): none, a built-in drawn in its colour,
/// or an image the user adds; one repeat's size and the angle to the
/// grainline.
class _PrintPicker extends StatelessWidget {
  const _PrintPicker({
    required this.engine,
    required this.garment,
    required this.run,
  });

  final Engine engine;

  /// As `project.summary` lists it.
  final Map<String, dynamic> garment;
  final ValueChanged<Map<String, Object?>> run;

  static const builtins = ['stripes', 'gingham', 'dots', 'twill'];

  static String _name(L l, String id) => switch (id) {
    'stripes' => l.printStripes,
    'gingham' => l.printGingham,
    'dots' => l.printDots,
    'twill' => l.printTwill,
    _ => id,
  };

  String get _id => garment['id'] as String;
  Map<String, dynamic>? get _print => garment['print'] as Map<String, dynamic>?;

  /// One repeat of `builtin` in the garment's colour, or of its own
  /// print; null when there is none or it cannot be read.
  Uint8List? _preview(String? builtin) {
    final key = [
      _id,
      builtin ?? jsonEncode(_print?['source']),
      garment['color'],
      garment['fabric'],
    ].join('|');
    if (_printPreviews.length > 64) _printPreviews.clear();
    return _printPreviews.putIfAbsent(key, () {
      try {
        final png = engine.printPreview(garment: _id, builtin: builtin);
        return png.isEmpty ? null : png;
      } on ApiError {
        return null;
      }
    });
  }

  /// Set the print: `source` (or the current one), keeping what is not
  /// given.
  void _set({
    Map<String, Object?>? source,
    double? width,
    double? angle,
    bool keepSize = true,
  }) {
    final now = _print;
    run({
      'type': 'garment.set_print',
      'garment': _id,
      'print': source ?? now?['source'],
      if (width != null)
        'width_mm': width
      else if (keepSize && now?['width_mm'] != null)
        'width_mm': now!['width_mm'],
      if (keepSize && now?['height_mm'] != null && width == null)
        'height_mm': now!['height_mm'],
      'angle_deg': angle ?? (now?['angle_deg'] as num?)?.toDouble() ?? 0,
    });
  }

  Future<void> _addImage(BuildContext context) async {
    final l = context.l;
    final messenger = ScaffoldMessenger.of(context);
    final file = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(
          label: l.printImages,
          extensions: const ['png', 'jpg', 'jpeg'],
        ),
      ],
    );
    if (file == null || !context.mounted) return;
    try {
      final path = await engine.adoptTexture(path: file.path);
      _set(source: {'image': path}, keepSize: false);
    } on ApiError catch (e) {
      if (!context.mounted) return;
      messenger.showSnackBar(
        SnackBar(
          content: Text(context.error(e)),
          behavior: SnackBarBehavior.floating,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final print = _print;
    final source = print?['source'] as Map<String, dynamic>?;
    final current = source?['builtin'] as String?;
    final image = source?['image'] as String?;
    Widget swatch({
      required String tip,
      required bool on,
      required VoidCallback onTap,
      required Widget child,
      Key? key,
    }) => Tooltip(
      message: tip,
      child: InkWell(
        key: key,
        onTap: onTap,
        customBorder: const CircleBorder(),
        child: AnimatedContainer(
          duration: Motion.fast,
          width: 34,
          height: 34,
          padding: const EdgeInsets.all(3),
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            border: Border.all(
              color: on ? p.accent : p.border,
              width: on ? 2 : 1,
            ),
          ),
          child: ClipOval(child: child),
        ),
      ),
    );
    final tile = print == null ? null : _preview(null);
    final width = (print?['width_mm'] as num?)?.toDouble() ?? 20;
    final angle = (print?['angle_deg'] as num?)?.toDouble() ?? 0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.printTitle,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Text(l.printHint, style: ts(fontSize: 12, color: p.textMuted)),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          children: [
            swatch(
              key: const ValueKey('print-none'),
              tip: l.printNone,
              on: print == null,
              onTap: () =>
                  run({'type': 'garment.remove_print', 'garment': _id}),
              child: Icon(Icons.block_rounded, size: 18, color: p.textMuted),
            ),
            for (final b in builtins)
              swatch(
                key: ValueKey('print-$b'),
                tip: _name(l, b),
                on: current == b,
                onTap: () => _set(source: {'builtin': b}, keepSize: false),
                child: switch (_preview(b)) {
                  final png? => Image.memory(
                    png,
                    fit: BoxFit.cover,
                    gaplessPlayback: true,
                  ),
                  null => const SizedBox.shrink(),
                },
              ),
            swatch(
              key: const ValueKey('print-image'),
              tip: l.printImage,
              on: image != null,
              onTap: () => _addImage(context),
              child: Icon(
                Icons.add_photo_alternate_outlined,
                size: 18,
                color: p.textMuted,
              ),
            ),
          ],
        ),
        if (print != null) ...[
          const SizedBox(height: Space.m),
          Row(
            children: [
              Container(
                width: 56,
                height: 56,
                decoration: BoxDecoration(
                  border: Border.all(color: p.border),
                  borderRadius: BorderRadius.circular(4),
                ),
                clipBehavior: Clip.antiAlias,
                child: tile == null
                    ? Icon(Icons.broken_image_outlined, color: p.textMuted)
                    : Image.memory(
                        tile,
                        fit: BoxFit.cover,
                        gaplessPlayback: true,
                      ),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  tile == null
                      ? l.printMissing
                      : image?.split('/').last ?? _name(l, current ?? ''),
                  style: ts(fontSize: 12, color: p.textMuted),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.m),
          _SliderRow(
            label: l.printWidth,
            fieldKey: const ValueKey('print-width'),
            value: (width / 10).clamp(0.2, 50),
            min: 0.2,
            max: 50,
            digits: 1,
            typedMin: 0.1,
            typedMax: 500,
            unit: Quantity.cm,
            enabled: true,
            onChanged: (v) => _set(width: v * 10),
          ),
          const SizedBox(height: Space.l),
          _SliderRow(
            label: l.printAngle,
            value: angle.clamp(-90, 90),
            min: -90,
            max: 90,
            typedMin: -180,
            typedMax: 180,
            unit: Quantity.degrees,
            enabled: true,
            onChanged: (v) => _set(angle: v.roundToDouble()),
          ),
        ],
      ],
    );
  }
}

/// The garment's relief (spec 40): its fabric's weave, another weave,
/// smooth, or the user's normal and roughness maps; how strong, and with
/// maps one repeat's size.
class _ReliefPicker extends StatelessWidget {
  const _ReliefPicker({
    required this.engine,
    required this.garment,
    required this.run,
  });

  final Engine engine;

  /// As `project.summary` lists it.
  final Map<String, dynamic> garment;
  final ValueChanged<Map<String, Object?>> run;

  static const weaves = ['plain', 'twill', 'satin', 'knit', 'corduroy'];

  static String _name(L l, String id) => switch (id) {
    'plain' => l.reliefPlain,
    'twill' => l.reliefTwill,
    'satin' => l.reliefSatin,
    'knit' => l.reliefKnit,
    'corduroy' => l.reliefCorduroy,
    _ => id,
  };

  String get _id => garment['id'] as String;
  Map<String, dynamic> get _relief =>
      garment['relief'] as Map<String, dynamic>? ?? const {};
  bool get _own => garment['own_relief'] as bool? ?? false;

  /// The weave the garment's fabric shows on its own.
  static String _fabricWeave(String fabric) => switch (fabric) {
    'denim' || 'wool' || 'gabardine' => 'twill',
    'jersey' || 'sweatshirting' || 'stretch_knit' => 'knit',
    'silk' || 'satin' || 'brocade' => 'satin',
    'corduroy' => 'corduroy',
    _ => 'plain',
  };

  /// Set the garment's own relief: `source` (or the current one), keeping
  /// its repeat with images.
  void _set({Map<String, Object?>? source, double? strength, double? width}) {
    final now = _relief;
    final src = source ?? now['source'] as Map<String, dynamic>?;
    final images = src?['images'] != null;
    run({
      'type': 'garment.set_relief',
      'garment': _id,
      'relief': src,
      if (width != null)
        'width_mm': width
      else if (images && now['width_mm'] != null)
        'width_mm': now['width_mm'],
      if (images && width == null && now['height_mm'] != null)
        'height_mm': now['height_mm'],
      'strength': strength ?? (now['strength'] as num?)?.toDouble() ?? 1,
    });
  }

  Future<void> _addImages(BuildContext context) async {
    final l = context.l;
    final messenger = ScaffoldMessenger.of(context);
    final types = [
      XTypeGroup(
        label: l.printImages,
        extensions: const ['png', 'jpg', 'jpeg'],
      ),
    ];
    final normal = await openFile(
      acceptedTypeGroups: types,
      confirmButtonText: l.reliefNormalPick,
    );
    if (normal == null || !context.mounted) return;
    final roughness = await openFile(
      acceptedTypeGroups: types,
      confirmButtonText: l.reliefRoughnessPick,
    );
    if (!context.mounted) return;
    try {
      final images = <String, Object?>{
        'normal': await engine.adoptTexture(path: normal.path),
        if (roughness != null)
          'roughness': await engine.adoptTexture(path: roughness.path),
      };
      // A scanned fabric's maps usually come with its colour: its repeat.
      final print = garment['print'] as Map<String, dynamic>?;
      final width = (print?['width_mm'] as num?)?.toDouble() ?? 100;
      _set(source: {'images': images}, width: width, strength: 1);
    } on ApiError catch (e) {
      if (!context.mounted) return;
      messenger.showSnackBar(
        SnackBar(
          content: Text(context.error(e)),
          behavior: SnackBarBehavior.floating,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final relief = _relief;
    final source = relief['source'] as Map<String, dynamic>?;
    final weave = source?['weave'] as String?;
    final images = source?['images'] != null;
    final strength = (relief['strength'] as num?)?.toDouble() ?? 1;
    final smooth = strength == 0;
    final fabricWeave = _fabricWeave(garment['fabric'] as String? ?? 'cotton');
    final width = (relief['width_mm'] as num?)?.toDouble() ?? 100;
    Widget chip(String key, String label, bool on, VoidCallback onTap) =>
        ChoiceChip(
          key: ValueKey('relief-$key'),
          label: Text(label),
          selected: on,
          onSelected: (_) => onTap(),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.reliefTitle,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Text(l.reliefHint, style: ts(fontSize: 12, color: p.textMuted)),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: 6,
          runSpacing: 6,
          children: [
            chip(
              'fabric',
              l.reliefFabric(_name(l, fabricWeave)),
              !_own,
              () => run({'type': 'garment.remove_relief', 'garment': _id}),
            ),
            for (final w in weaves)
              chip(
                w,
                _name(l, w),
                _own && !smooth && weave == w,
                () => _set(source: {'weave': w}, strength: 1),
              ),
            chip(
              'none',
              l.reliefNone,
              _own && smooth,
              () => _set(source: {'weave': fabricWeave}, strength: 0),
            ),
            chip(
              'images',
              l.reliefImages,
              _own && !smooth && images,
              () => _addImages(context),
            ),
          ],
        ),
        if (!smooth) ...[
          const SizedBox(height: Space.m),
          _SliderRow(
            label: l.reliefStrength,
            fieldKey: const ValueKey('relief-strength'),
            value: (strength * 100).clamp(0, 200),
            min: 0,
            max: 200,
            typedMin: 0,
            typedMax: 200,
            unit: Quantity.percent,
            enabled: true,
            onChanged: (v) => _set(
              source: _own ? null : {'weave': fabricWeave},
              strength: v.roundToDouble() / 100,
              width: _own ? null : (relief['width_mm'] as num?)?.toDouble(),
            ),
          ),
        ],
        if (_own && images && !smooth) ...[
          const SizedBox(height: Space.l),
          _SliderRow(
            label: l.printWidth,
            fieldKey: const ValueKey('relief-width'),
            value: (width / 10).clamp(0.2, 50),
            min: 0.2,
            max: 50,
            digits: 1,
            typedMin: 0.01,
            typedMax: 500,
            unit: Quantity.cm,
            enabled: true,
            onChanged: (v) => _set(width: v * 10),
          ),
        ],
      ],
    );
  }
}

/// How the selected piece shifts and turns its garment's print, e.g. to
/// centre a motif or match stripes across a seam.
class _PiecePrint extends StatelessWidget {
  const _PiecePrint({required this.panel, required this.run});

  /// As `panel.get` returns it.
  final Map<String, dynamic> panel;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final print = panel['print'] as Map<String, dynamic>? ?? const {};
    final offset = (print['offset_mm'] as List?) ?? const [0, 0];
    final x = (offset[0] as num).toDouble();
    final y = (offset[1] as num).toDouble();
    final angle = (print['angle_deg'] as num?)?.toDouble() ?? 0;
    void set({double? dx, double? dy, double? turn}) => run({
      'type': 'panel.set_print_placement',
      'panel': panel['id'],
      'offset_mm': [dx ?? x, dy ?? y],
      'angle_deg': turn ?? angle,
    });
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.piecePrint,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.s),
        _SliderRow(
          label: l.piecePrintAcross,
          value: (x / 10).clamp(-20, 20),
          min: -20,
          max: 20,
          digits: 1,
          typedMin: -500,
          typedMax: 500,
          unit: Quantity.cm,
          enabled: true,
          onChanged: (v) => set(dx: v * 10),
        ),
        const SizedBox(height: Space.l),
        _SliderRow(
          label: l.piecePrintUp,
          value: (y / 10).clamp(-20, 20),
          min: -20,
          max: 20,
          digits: 1,
          typedMin: -500,
          typedMax: 500,
          unit: Quantity.cm,
          enabled: true,
          onChanged: (v) => set(dy: v * 10),
        ),
        const SizedBox(height: Space.l),
        _SliderRow(
          label: l.piecePrintTurn,
          fieldKey: const ValueKey('piece-print-turn'),
          value: angle.clamp(-90, 90),
          min: -90,
          max: 90,
          typedMin: -180,
          typedMax: 180,
          unit: Quantity.degrees,
          enabled: true,
          onChanged: (v) => set(turn: v.roundToDouble()),
        ),
      ],
    );
  }
}

/// The edge picked in either view: its length and its seam.
/// The buttons, buttonholes and zippers on a piece (spec 26): button or
/// unbutton them, open a zipper part or all the way, remove them. The
/// drape follows while it runs.
class _TrimsCard extends StatelessWidget {
  const _TrimsCard({
    required this.panel,
    required this.trims,
    required this.run,
  });

  final String panel;
  final Map<String, dynamic> trims;
  final ValueChanged<Map<String, Object?>> run;

  static List<Map<String, dynamic>> _list(Map<String, dynamic> t, String k) => [
    for (final x in (t[k] as List?) ?? const []) x as Map<String, dynamic>,
  ];

  static List<Map<String, dynamic>> _buttons(
    Map<String, dynamic> t,
    String panel,
  ) => [
    for (final b in _list(t, 'buttons'))
      if (b['panel'] == panel || b['hole_panel'] == panel) b,
  ];

  static List<Map<String, dynamic>> _zippers(
    Map<String, dynamic> t,
    String panel,
  ) => [
    for (final z in _list(t, 'zippers'))
      if (z['panel_a'] == panel || z['panel_b'] == panel) z,
  ];

  /// Whether `panel` has any trim.
  static bool on(Map<String, dynamic> t, String panel) =>
      _buttons(t, panel).isNotEmpty || _zippers(t, panel).isNotEmpty;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final buttons = _buttons(trims, panel);
    final zippers = _zippers(trims, panel);
    Widget remove(Map<String, Object?> step) => IconButton(
      tooltip: l.trimRemove,
      visualDensity: VisualDensity.compact,
      icon: const Icon(Icons.close_rounded, size: 16),
      onPressed: () => run(step),
    );
    final label = ts(fontSize: 13, fontWeight: FontWeight.w500, color: p.text);
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        border: Border.all(color: p.border),
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            l.trimsTitle,
            style: ts(
              fontSize: 13.5,
              fontWeight: FontWeight.w600,
              color: p.text,
            ),
          ),
          const SizedBox(height: Space.xs),
          for (final b in buttons)
            Row(
              children: [
                Expanded(
                  child: Text(
                    b['panel'] == panel
                        ? l.trimButton(
                            context.measure(
                              Quantity.mm,
                              b['diameter_mm'] as num,
                            ),
                          )
                        : l.trimButtonhole(
                            context.measure(
                              Quantity.mm,
                              b['diameter_mm'] as num,
                            ),
                            '${b['panel_name'] ?? b['panel']}',
                          ),
                    style: label,
                  ),
                ),
                // Its name as a tip: written on every row, it left the
                // button's own label a few letters a line.
                Tooltip(
                  message: l.trimButtoned,
                  child: Switch(
                    key: ValueKey('buttoned-${b['id']}'),
                    value: b['closed'] == true,
                    onChanged: (on) => run({
                      'type': 'button.set_closed',
                      'buttons': [b['id']],
                      'closed': on,
                    }),
                  ),
                ),
                remove({'type': 'button.remove', 'button': b['id']}),
              ],
            ),
          if (buttons.length > 1)
            Wrap(
              children: [
                for (final (closed, text) in [
                  (true, l.buttonAll),
                  (false, l.unbuttonAll),
                ])
                  TextButton(
                    onPressed: () => run({
                      'type': 'button.set_closed',
                      'buttons': [for (final b in buttons) b['id']],
                      'closed': closed,
                    }),
                    child: Text(text),
                  ),
              ],
            ),
          for (final z in zippers) ...[
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.trimZipper(context.length(z['length_mm'] as num? ?? 0)),
                    style: label,
                  ),
                ),
                remove({'type': 'zipper.remove', 'zipper': z['id']}),
              ],
            ),
            KeyedSubtree(
              key: ValueKey('zipper-${z['id']}'),
              child: _SliderRow(
                fieldKey: ValueKey('zipper-open-${z['id']}'),
                label: l.trimOpen,
                value: (z['open_mm'] as num).toDouble() / 10,
                min: 0,
                max: ((z['length_mm'] as num? ?? 0) / 10).toDouble(),
                unit: Quantity.cm,
                digits: 1,
                enabled: true,
                onChanged: (cm) => run({
                  'type': 'zipper.set_open',
                  'zipper': z['id'],
                  'open_mm': cm * 10,
                }),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

/// The piece's construction details (spec 31): each elastic with its
/// relaxed length, to change or remove.
class _DetailsCard extends StatelessWidget {
  const _DetailsCard({
    required this.panel,
    required this.details,
    required this.run,
  });

  final String panel;
  final Map<String, dynamic> details;
  final ValueChanged<Map<String, Object?>> run;

  static List<Map<String, dynamic>> _of(
    Map<String, dynamic> d,
    String kind,
    String panel,
  ) => [
    for (final e in (d[kind] as List?) ?? const [])
      if (e is Map<String, dynamic> && e['panel'] == panel) e,
  ];

  static List<Map<String, dynamic>> _elastics(
    Map<String, dynamic> d,
    String panel,
  ) => _of(d, 'elastics', panel);

  /// Whether `panel` has any detail.
  static bool on(Map<String, dynamic> d, String panel) =>
      _elastics(d, panel).isNotEmpty ||
      _of(d, 'topstitches', panel).isNotEmpty ||
      _of(d, 'interfacings', panel).isNotEmpty ||
      _of(d, 'quiltings', panel).isNotEmpty;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final label = ts(fontSize: 13, fontWeight: FontWeight.w500, color: p.text);
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        border: Border.all(color: p.border),
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            l.detailsTitle,
            style: ts(
              fontSize: 13.5,
              fontWeight: FontWeight.w600,
              color: p.text,
            ),
          ),
          const SizedBox(height: Space.xs),
          for (final e in _elastics(details, panel)) ...[
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.detailElastic(
                      context.length(e['relaxed_mm'] as num? ?? 0),
                      context.measure(Quantity.mm, e['width_mm'] as num),
                    ),
                    style: label,
                  ),
                ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () =>
                      run({'type': 'elastic.remove', 'elastic': e['id']}),
                ),
              ],
            ),
            KeyedSubtree(
              key: ValueKey('elastic-${e['id']}'),
              child: _SliderRow(
                fieldKey: ValueKey('elastic-ratio-${e['id']}'),
                label: l.elasticRatio,
                value: (e['ratio'] as num).toDouble() * 100,
                min: 20,
                max: 100,
                unit: Quantity.percent,
                enabled: true,
                onChanged: (pc) => run({
                  'type': 'elastic.set',
                  'elastic': e['id'],
                  'ratio': pc / 100,
                }),
              ),
            ),
          ],
          for (final q in _of(details, 'quiltings', panel))
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.detailQuilting(
                      q['pattern'] == 'channels'
                          ? l.quiltingChannels
                          : l.quiltingDiamonds,
                      context.length(q['spacing_mm'] as num),
                      context.measure(Quantity.mm, q['loft_mm'] as num),
                    ),
                    style: label,
                  ),
                ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () =>
                      run({'type': 'quilting.remove', 'quilting': q['id']}),
                ),
              ],
            ),
          for (final i in _of(details, 'interfacings', panel))
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.detailInterfacing(
                      switch (i['weight']) {
                        'light' => l.interfacingLight,
                        'heavy' => l.interfacingHeavy,
                        _ => l.interfacingMedium,
                      },
                      context.measure(
                        Quantity.cm2,
                        (i['area_mm2'] as num? ?? 0) / 100,
                      ),
                    ),
                    style: label,
                  ),
                ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () => run({
                    'type': 'interfacing.remove',
                    'interfacing': i['id'],
                  }),
                ),
              ],
            ),
          for (final t in _of(details, 'topstitches', panel))
            Row(
              children: [
                Container(
                  width: 12,
                  height: 12,
                  margin: const EdgeInsets.only(right: Space.s),
                  decoration: BoxDecoration(
                    color: Color(
                      0xFF000000 |
                          int.parse(
                            (t['color'] as String).substring(1),
                            radix: 16,
                          ),
                    ),
                    border: Border.all(color: p.border),
                    borderRadius: BorderRadius.circular(3),
                  ),
                ),
                Expanded(
                  child: Text(
                    l.detailTopstitch(
                      t['rows'] as int,
                      context.measure(Quantity.mm, t['offset_mm'] as num, 1),
                      context.measure(Quantity.mm, t['stitch_mm'] as num, 1),
                    ),
                    style: label,
                  ),
                ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () =>
                      run({'type': 'topstitch.remove', 'topstitch': t['id']}),
                ),
              ],
            ),
        ],
      ),
    );
  }
}

class _EdgeCard extends StatelessWidget {
  const _EdgeCard({
    required this.edge,
    required this.seams,
    required this.run,
    required this.unfold,
    required this.onArc,
  });

  final Map<String, dynamic> edge;
  final List<dynamic> seams;
  final ValueChanged<Map<String, Object?>> run;

  /// Unfold the piece on this edge (null when it cannot be its axis).
  final VoidCallback? unfold;

  /// Make this edge an arc (null when it follows other geometry).
  final VoidCallback? onArc;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final id = edge['id'] as String;
    final length = (edge['length_mm'] as num) / 10;
    final seam = seams.firstWhere(
      (s) => s['a']['edge'] == id || s['b']['edge'] == id,
      orElse: () => null,
    );
    final other = seam == null
        ? null
        : (seam['a']['edge'] == id ? seam['b'] : seam['a']);
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: p.accentSoft,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.timeline_rounded, size: 16, color: p.accent),
              const SizedBox(width: Space.s),
              Text(
                l.edgeLength(context.measure(Quantity.cm, length, 1)),
                style: ts(
                  fontSize: 13.5,
                  fontWeight: FontWeight.w600,
                  color: p.text,
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.xs),
          Text(
            context.keys(
              other == null
                  ? l.edgeOpen
                  : l.edgeSewn(
                      '${other['panel_name'] ?? other['panel']}',
                      context.measure(
                        Quantity.mm,
                        seam['mismatch_mm'] as num,
                        1,
                      ),
                    ),
            ),
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
          const SizedBox(height: Space.m),
          _LengthControl(
            key: ValueKey(id),
            label: l.edgeLengthLabel,
            fieldKey: const Key('edge-length'),
            cm: length,
            onCm: (cm) => run({
              'type': 'edge.set_length',
              'edge': id,
              'length_mm': cm * 10,
            }),
          ),
          Wrap(
            children: [
              if (edge['curve']?['kind'] == 'cubic')
                TextButton.icon(
                  onPressed: () => run({
                    'type': 'edge.set_curve',
                    'edge': id,
                    'curve': {'kind': 'line'},
                  }),
                  icon: const Icon(Icons.horizontal_rule_rounded, size: 16),
                  label: Text(l.straighten),
                ),
              if (onArc case final arc?)
                TextButton.icon(
                  onPressed: arc,
                  icon: const Icon(Icons.looks_rounded, size: 16),
                  label: Text(l.makeArc),
                ),
              if (unfold case final unfold?)
                TextButton.icon(
                  onPressed: unfold,
                  icon: const Icon(Icons.flip_rounded, size: 16),
                  label: Text(l.unfold),
                ),
            ],
          ),
          if (seam != null)
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        l.gathered,
                        style: ts(fontSize: 13, fontWeight: FontWeight.w500),
                      ),
                      if (seam['gathered'] == true)
                        Text(
                          l.gatheredHint(
                            context.number(seam['gathering_ratio'] as num, 1),
                          ),
                          style: ts(fontSize: 12, color: p.textMuted),
                        ),
                    ],
                  ),
                ),
                Switch(
                  value: seam['gathered'] == true,
                  onChanged: (on) => run({
                    'type': 'seam.set_gathered',
                    'seam': seam['id'],
                    'gathered': on,
                  }),
                ),
              ],
            ),
          if (seam != null &&
              seam['gathered'] != true &&
              (seam['mismatch_mm'] as num) >= 0.5)
            Padding(
              padding: const EdgeInsets.only(top: Space.xs),
              child: OutlinedButton.icon(
                onPressed: () => run({
                  'type': 'seam.match_length',
                  'seam': seam['id'],
                  'keep': id,
                }),
                icon: const Icon(Icons.straighten_rounded, size: 16),
                label: Text(l.matchOtherSide),
              ),
            ),
          if (seam != null)
            _SliderRow(
              label: l.ease,
              value: ((seam['ease_mm'] as num?) ?? 0).toDouble() / 10,
              min: -5,
              max: 5,
              unit: Quantity.cm,
              digits: 1,
              enabled: true,
              onChanged: (cm) => run({
                'type': 'seam.set_ease',
                'seam': seam['id'],
                'mm': (cm * 100).roundToDouble() / 10,
              }),
            ),
          if (seam != null)
            Wrap(
              children: [
                TextButton(
                  onPressed: () =>
                      run({'type': 'seam.flip', 'seam': seam['id']}),
                  child: Text(l.flipSeam),
                ),
                TextButton(
                  onPressed: () =>
                      run({'type': 'seam.remove', 'seam': seam['id']}),
                  child: Text(l.unpick),
                ),
              ],
            ),
        ],
      ),
    );
  }
}

/// A length, typed or set with a slider (half to one and a half times
/// what it was when picked).
class _LengthControl extends StatefulWidget {
  const _LengthControl({
    super.key,
    required this.label,
    required this.cm,
    required this.onCm,
    this.fieldKey,
  });

  final String label;
  final double cm;
  final ValueChanged<double> onCm;
  final Key? fieldKey;

  @override
  State<_LengthControl> createState() => _LengthControlState();
}

class _LengthControlState extends State<_LengthControl> {
  /// The slider's range stays put while it is dragged.
  late final double _picked = widget.cm;

  @override
  Widget build(BuildContext context) => _SliderRow(
    label: widget.label,
    value: widget.cm,
    min: (_picked * 0.5).floorToDouble(),
    max: (_picked * 1.5).ceilToDouble(),
    typedMin: 0.1,
    typedMax: 1000,
    unit: Quantity.cm,
    digits: 1,
    enabled: true,
    fieldKey: widget.fieldKey,
    onChanged: widget.onCm,
  );
}

/// The corners picked on the board: with two, their distance, typed or
/// with a slider (the second one moves along the line).
class _PointsCard extends StatelessWidget {
  const _PointsCard({
    required this.points,
    required this.run,
    required this.grading,
    required this.panel,
  });

  final List<PickedPoint> points;
  final ValueChanged<Map<String, Object?>> run;

  /// The project's size range, to grade one point; null without one (or
  /// on a linked mirror copy, which follows its source).
  final Map<String, dynamic>? grading;

  /// The piece, as `panel.get` gives it (with its points' grades).
  final Map<String, dynamic> panel;

  /// The grade of point [id] (an offset per size), empty if none.
  List<Offset> _grade(String id) {
    for (final e in panel['edges'] as List) {
      final start = e['start'] as Map<String, dynamic>;
      if (start['id'] == id) {
        return [
          for (final g in (start['grade'] as List?) ?? const [])
            Offset((g[0] as num).toDouble(), (g[1] as num).toDouble()),
        ];
      }
    }
    return const [];
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final pair = points.length == 2 ? (points[0], points[1]) : null;
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: p.accentSoft,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            context.keys(pair == null ? l.pointPicked : l.pointsPicked),
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
          if ((points.length, grading) case (1, final g?)) ...[
            const SizedBox(height: Space.m),
            _GradeControl(
              key: ValueKey('grade-${points.first.id}'),
              grade: _grade(points.first.id),
              base: (g['sizes'] as List).indexOf(g['base']),
              onStep: (step) => run({
                'type': 'point.set_grade',
                'point': points.first.id,
                'step': [step.dx, step.dy],
              }),
            ),
          ],
          if (pair case (final a, final b)) ...[
            const SizedBox(height: Space.m),
            _LengthControl(
              key: ValueKey('${a.id}-${b.id}'),
              label: l.distance,
              fieldKey: const Key('distance'),
              cm: (Offset(b.xMm, b.yMm) - Offset(a.xMm, a.yMm)).distance / 10,
              onCm: (cm) => run({
                'type': 'point.set_distance',
                'from': a.id,
                'point': b.id,
                'distance_mm': cm * 10,
              }),
            ),
          ],
        ],
      ),
    );
  }
}

/// The project's size range: the sizes, the base one the pattern is drawn
/// in, the one shown in 3D; a chart to set or change it.
class _SizeRange extends StatelessWidget {
  const _SizeRange({
    required this.grading,
    required this.run,
    required this.query,
    required this.showOnBoard,
    required this.onShowOnBoard,
  });

  /// As `project.summary` gives it: `sizes`, `base`, `shown`; or null.
  final Map<String, dynamic>? grading;
  final ValueChanged<Map<String, Object?>> run;
  final dynamic Function(Map<String, Object?>) query;

  /// Whether the board shows the other sizes' outlines around each piece.
  final bool showOnBoard;
  final ValueChanged<bool> onShowOnBoard;

  /// The built-in chart [sizes] come from: the one dressing the body if
  /// it has them all (women's and men's share 44 to 56), else the first
  /// that does; none for a range of the user's own.
  String? _chartOf(List<String> sizes) {
    final charts = (query({'type': 'grading.charts'}) as List<dynamic>?) ?? [];
    bool all(dynamic c) =>
        sizes.every((s) => (c['sizes'] as List).any((x) => x['name'] == s));
    final fits = charts.where(all).toList();
    final c =
        fits.where((c) => c['nearest'] != null).firstOrNull ?? fits.firstOrNull;
    return c?['chart'] as String?;
  }

  Future<void> _pick(BuildContext context) async {
    final charts = query({'type': 'grading.charts'}) as List<dynamic>?;
    if (charts == null) return;
    final step = await showDialog<Map<String, Object?>>(
      context: context,
      builder: (_) => _SizeChartDialog(charts: charts, current: grading),
    );
    if (step != null) run(step);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final g = grading;
    final title = Text(
      l.sizes,
      style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
    );
    if (g == null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          title,
          const SizedBox(height: Space.xs),
          Text(
            l.sizesHint,
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
          const SizedBox(height: Space.m),
          OutlinedButton.icon(
            onPressed: () => _pick(context),
            icon: const Icon(Icons.straighten_rounded, size: 18),
            label: Text(l.addSizes),
          ),
        ],
      );
    }
    final sizes = [for (final s in g['sizes'] as List) s as String];
    final base = g['base'] as String?;
    final chart = _chartOf(sizes);
    String name(String s) => chart == null ? s : sizeName(context, chart, s);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        title,
        const SizedBox(height: Space.s),
        Wrap(
          spacing: Space.xs,
          runSpacing: Space.xs,
          children: [
            for (final s in sizes)
              Chip(
                label: Text(
                  s == base ? '${name(s)} · ${l.sizeBaseTag}' : name(s),
                ),
                visualDensity: VisualDensity.compact,
                side: BorderSide(color: s == base ? p.accent : p.border),
              ),
          ],
        ),
        const SizedBox(height: Space.m),
        DropdownButtonFormField<String>(
          key: ValueKey('shown-${g['shown']}'),
          initialValue: g['shown'] as String?,
          decoration: InputDecoration(labelText: l.sizeShown),
          items: [
            for (final s in sizes)
              DropdownMenuItem(value: s, child: Text(name(s))),
          ],
          onChanged: (to) => run({'type': 'grading.show_size', 'size': to}),
        ),
        const SizedBox(height: Space.s),
        Row(
          children: [
            Expanded(
              child: Text(
                l.sizesOnBoard,
                style: ts(fontSize: 13, color: p.text),
              ),
            ),
            Switch(
              key: const Key('sizes-on-board'),
              value: showOnBoard,
              onChanged: onShowOnBoard,
            ),
          ],
        ),
        const SizedBox(height: Space.s),
        Row(
          children: [
            Expanded(
              child: OutlinedButton(
                onPressed: () => _pick(context),
                child: Text(l.sizesChange),
              ),
            ),
            const SizedBox(width: Space.s),
            _IconAction(
              icon: Icons.delete_outline_rounded,
              tip: l.sizesRemove,
              onTap: () => run({'type': 'grading.clear', 'confirm': true}),
            ),
          ],
        ),
      ],
    );
  }
}

/// A size range from a built-in chart: the chart, the smallest and
/// largest sizes and the base size. Pops a `grading.use_chart` step.
class _SizeChartDialog extends StatefulWidget {
  const _SizeChartDialog({required this.charts, required this.current});

  /// As `grading.charts` gives them.
  final List<dynamic> charts;

  /// The range in use (`project.summary`), to start from.
  final Map<String, dynamic>? current;

  @override
  State<_SizeChartDialog> createState() => _SizeChartDialogState();
}

class _SizeChartDialogState extends State<_SizeChartDialog> {
  late String _chart;
  late String _from;
  late String _to;
  late String _base;

  List<String> _names(String chart) => [
    for (final c in widget.charts)
      if (c['chart'] == chart)
        for (final s in c['sizes'] as List) s['name'] as String,
  ];

  @override
  void initState() {
    super.initState();
    final current = widget.current;
    final sizes = [
      for (final s in (current?['sizes'] as List?) ?? const []) s as String,
    ];
    // The range in use; else the chart dressing the body, around its
    // size.
    // The body's chart first: women's and men's share 44 to 56.
    final byBody = [...widget.charts]
      ..sort(
        (a, b) =>
            (a['nearest'] == null ? 1 : 0) - (b['nearest'] == null ? 1 : 0),
      );
    final chart = byBody
        .map((c) => c['chart'] as String)
        .firstWhere(
          (c) => sizes.isNotEmpty && sizes.every(_names(c).contains),
          orElse: () =>
              (widget.charts.firstWhere(
                    (c) => c['nearest'] != null,
                    orElse: () => widget.charts.first,
                  ) as Map)['chart']
                  as String,
        );
    _choose(chart);
    if (sizes.isNotEmpty && _names(chart).contains(sizes.first)) {
      _from = sizes.first;
      _to = sizes.last;
      _base = current?['base'] as String? ?? _base;
    }
  }

  /// Switch to [chart], with a range around the body's size on it (the
  /// size nearest the body's measurements), else around its middle.
  void _choose(String chart) {
    final names = _names(chart);
    _chart = chart;
    final nearest =
        widget.charts.firstWhere((c) => c['chart'] == chart)['nearest']
            as String?;
    final base = nearest != null && names.contains(nearest)
        ? names.indexOf(nearest)
        : names.length ~/ 2;
    _from = names[(base - 2).clamp(0, names.length - 1)];
    _to = names[(base + 3).clamp(0, names.length - 1)];
    _base = names[base];
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final names = _names(_chart);
    final (lo, hi) = (names.indexOf(_from), names.indexOf(_to));
    final at = names.indexOf(_base);
    final valid = lo < hi && at >= lo && at <= hi;
    Widget pick(
      String label,
      String value,
      List<String> options,
      ValueChanged<String> onPick,
    ) => DropdownButtonFormField<String>(
      key: ValueKey('$label-$_chart-${options.length}'),
      initialValue: options.contains(value) ? value : null,
      decoration: InputDecoration(labelText: label),
      // The menu says what each size is in other systems.
      selectedItemBuilder: (context) => [
        for (final s in options) Text(sizeName(context, _chart, s)),
      ],
      items: [
        for (final s in options)
          DropdownMenuItem(value: s, child: sizeItem(context, _chart, s)),
      ],
      onChanged: (v) {
        if (v != null) setState(() => onPick(v));
      },
    );
    final between = lo <= hi && lo >= 0
        ? names.sublist(lo, hi + 1)
        : const <String>[];
    return AlertDialog(
      title: Text(l.sizes),
      content: SizedBox(
        width: 440,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.sizeChart, style: ts(fontSize: 12.5, color: p.textMuted)),
            const SizedBox(height: Space.xs),
            SegmentedButton<String>(
              showSelectedIcon: false,
              segments: [
                ButtonSegment(value: 'women', label: Text(l.chartWomen)),
                ButtonSegment(value: 'men', label: Text(l.chartMen)),
                ButtonSegment(value: 'girls', label: Text(l.chartGirls)),
                ButtonSegment(value: 'boys', label: Text(l.chartBoys)),
                ButtonSegment(value: 'babies', label: Text(l.chartBabies)),
              ],
              selected: {_chart},
              onSelectionChanged: (s) => setState(() => _choose(s.first)),
            ),
            const SizedBox(height: Space.m),
            Row(
              children: [
                Expanded(
                  child: pick(l.sizeFrom, _from, names, (v) => _from = v),
                ),
                const SizedBox(width: Space.s),
                Expanded(child: pick(l.sizeTo, _to, names, (v) => _to = v)),
                if (_chart == 'women' || _chart == 'men') ...[
                  const SizedBox(width: Space.xs),
                  const SizeSystemButton(),
                ],
              ],
            ),
            const SizedBox(height: Space.m),
            pick(l.sizeBase, _base, between, (v) => _base = v),
            const SizedBox(height: Space.m),
            Text(
              l.sizesDialogHint,
              style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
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
          onPressed: valid
              ? () => Navigator.pop(context, <String, Object?>{
                  'type': 'grading.use_chart',
                  'chart': _chart,
                  'from': _from,
                  'to': _to,
                  'base': _base,
                })
              : null,
          child: Text(l.apply),
        ),
      ],
    );
  }
}

/// How one point moves from size to size: the same step (mm) from each
/// size to the next.
class _GradeControl extends StatefulWidget {
  const _GradeControl({
    super.key,
    required this.grade,
    required this.base,
    required this.onStep,
  });

  /// The point's offset in each size, empty if it is not graded.
  final List<Offset> grade;

  /// The base size's index.
  final int base;
  final ValueChanged<Offset> onStep;

  @override
  State<_GradeControl> createState() => _GradeControlState();
}

class _GradeControlState extends State<_GradeControl> {
  final _x = TextEditingController();
  final _y = TextEditingController();

  /// The step to the next size up (or from the one below, at the top).
  Offset get _step {
    final g = widget.grade;
    final b = widget.base;
    if (g.length < 2 || b < 0 || b >= g.length) return Offset.zero;
    return b + 1 < g.length ? g[b + 1] - g[b] : g[b] - g[b - 1];
  }

  /// Every size moves by the same step.
  bool get _uniform {
    final g = widget.grade;
    for (var i = 1; i < g.length; i++) {
      if ((g[i] - g[i - 1] - _step).distance > 0.05) return false;
    }
    return true;
  }

  String _shown(double mm) => context.fieldText(Quantity.mm, mm, 1);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _x.text = _shown(_step.dx);
    _y.text = _shown(_step.dy);
  }

  @override
  void dispose() {
    _x.dispose();
    _y.dispose();
    super.dispose();
  }

  void _submit() {
    // A value left as shown stays exact (not rounded to inches).
    double? typed(TextEditingController c, double mm) =>
        c.text == _shown(mm) ? mm : context.fieldValue(Quantity.mm, c.text);
    final (x, y) = (typed(_x, _step.dx), typed(_y, _step.dy));
    if (x == null || y == null) return;
    widget.onStep(Offset(x, y));
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    Widget field(String axis, TextEditingController c) => Expanded(
      child: Row(
        children: [
          Text(axis, style: ts(fontSize: 12.5, color: p.textMuted)),
          const SizedBox(width: Space.xs),
          Expanded(
            child: _NumberField(
              key: Key('grade-$axis'),
              controller: c,
              unit: context.unitOf(Quantity.mm),
              signed: true,
              onSubmitted: _submit,
            ),
          ),
        ],
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l.gradeStep,
          style: ts(fontSize: 13, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.xs),
        Text(
          _uniform ? l.gradeStepHint : l.gradeCustom,
          style: ts(fontSize: 12, height: 1.4, color: p.textMuted),
        ),
        const SizedBox(height: Space.s),
        Row(
          children: [
            field('x', _x),
            const SizedBox(width: Space.s),
            field('y', _y),
          ],
        ),
      ],
    );
  }
}
