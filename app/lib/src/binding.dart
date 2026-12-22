// Bias bindings (spec 69): the dialog that adds one to the picked edges,
// and its values in the right panel.

part of 'shell.dart';

/// The two folds, as `binding.add` names them.
const _folds = ['double', 'single'];

Widget _foldChoice(
  BuildContext context,
  String fold,
  ValueChanged<String> onPick,
) => SegmentedButton<String>(
  segments: [
    for (final (f, label) in _folds.indexed.map(
      (e) => (e.$2, [context.l.bindingDouble, context.l.bindingSingle][e.$1]),
    ))
      ButtonSegment(value: f, label: Text(label)),
  ],
  selected: {fold},
  onSelectionChanged: (s) => onPick(s.first),
);

/// A new binding's edges, cloth, fold, width and length; gives the step
/// that adds it.
class _BindingDialog extends StatefulWidget {
  const _BindingDialog({
    required this.picking,
    required this.garments,
    required this.pieceOf,
  });

  final _Picking picking;
  final List<Map<String, dynamic>> garments;

  /// A piece (`panel.get`), by its id.
  final Map<String, dynamic>? Function(String panel) pieceOf;

  @override
  State<_BindingDialog> createState() => _BindingDialogState();
}

class _BindingDialogState extends State<_BindingDialog> {
  /// The first edge's piece, and its garment: the cloths to choose from.
  Map<String, dynamic>? _piece;
  late Map<String, dynamic> _garment;

  /// The cloth, its piece's until another is chosen; null: the main one.
  String? _cloth;
  bool _chosen = false;
  String _fold = _folds.first;
  double _width = 12;
  double _length = 100;
  bool _follow = true;

  /// The new fabric's kind and colour, as a garment's entry has them, while
  /// it is the one picked: a copy of the main one until its kind is chosen.
  Map<String, dynamic>? _new;

  @override
  void initState() {
    super.initState();
    _garment = widget.garments.first;
    _onPiece();
    widget.picking.addListener(_repicked);
  }

  @override
  void dispose() {
    widget.picking.removeListener(_repicked);
    super.dispose();
  }

  void _repicked() => setState(_onPiece);

  /// The garment and the cloth of the first edge picked; none is: as they
  /// were.
  void _onPiece() {
    final id = widget.picking.picks.firstOrNull?.piece;
    if (id == null || id == _piece?['id']) return;
    final piece = _piece = widget.pieceOf(id);
    final garment = widget.garments
        .where((g) => g['id'] == piece?['garment'])
        .firstOrNull;
    if (garment != null && garment['id'] != _garment['id']) {
      _garment = garment;
      _chosen = false;
    }
    if (!_chosen) _cloth = piece?['cloth'] as String?;
  }

  Map<String, Object?> _step(L l) => {
    'type': 'binding.add',
    'sides': [
      for (final e in widget.picking.ids) {'edge': e},
    ],
    'cloth': switch (_new) {
      final cloth? => {
        'name': _newClothName(l, _garment),
        if (cloth['picked'] == true) 'fabric': cloth['fabric'],
        'color': ?cloth['color'],
      },
      null => _cloth ?? 'main',
    },
    'fold': _fold,
    'width_mm': _width,
    'length_pct': _length,
    'follow': _follow,
  };

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final step = widget.picking.complete ? _step(l) : null;
    final problem = step == null ? null : widget.picking.problem(step);
    final add = step == null || problem != null
        ? null
        : () => closeDialog(context, step);
    return AppDialog(
      onConfirm: add,
      title: l.bindingTitle,
      width: 340,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _PickButtons(picking: widget.picking, problem: problem),
          _ClothChoice(
            garment: _garment,
            current: _cloth,
            onPick: (c) => setState(() {
              _cloth = c;
              _chosen = true;
              _new = null;
            }),
            making: _new != null,
            onNew: () => setState(() => _new ??= {..._garment}),
          ),
          if (_new case final cloth?) ...[
            FabricPicker(
              current: cloth['fabric'] as String? ?? 'cotton',
              onPick: (fabric) =>
                  setState(() => _new = {'fabric': fabric, 'picked': true}),
            ),
            const SizedBox(height: Space.m),
            _ColourPicker(
              garment: cloth,
              run: (step, {required done}) => setState(
                () => _new = {
                  ...cloth,
                  'color': step['color'],
                  // Back to its kind's colour: a plain one, not a copy.
                  if (step['color'] == null) 'picked': true,
                },
              ),
              onDragging: (_) {},
            ),
            const SizedBox(height: Space.m),
          ],
          _foldChoice(context, _fold, (f) => setState(() => _fold = f)),
          const SizedBox(height: Space.m),
          _BindingSliders(
            width: _width,
            length: _length,
            onWidth: (v) => setState(() => _width = v),
            onLength: (v) => setState(() => _length = v),
          ),
          CheckboxListTile(
            key: const Key('binding-follow'),
            contentPadding: EdgeInsets.zero,
            controlAffinity: ListTileControlAffinity.leading,
            value: _follow,
            title: Text(l.bindingFollow),
            onChanged: (v) => setState(() => _follow = v ?? true),
          ),
          const SizedBox(height: Space.s),
          Text(
            l.bindingHint,
            style: ts(fontSize: 12.5, color: Tokens.of(context).textMuted),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => closeDialog(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('binding-add'),
          onPressed: add,
          child: Text(l.bindingAdd),
        ),
      ],
    );
  }
}

/// A binding's finished width and its strip's length over the edge's.
class _BindingSliders extends StatelessWidget {
  const _BindingSliders({
    required this.width,
    required this.length,
    required this.onWidth,
    required this.onLength,
    this.of = 'new',
  });

  final double width;
  final double length;
  final ValueChanged<double> onWidth;
  final ValueChanged<double> onLength;

  /// The binding they are of, in the fields' keys.
  final String of;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      _SliderRow(
        fieldKey: Key('binding-width-$of'),
        label: context.l.bindingWidth,
        value: width,
        min: 3,
        max: 40,
        unit: Quantity.mm,
        enabled: true,
        live: false,
        onChanged: onWidth,
      ),
      _SliderRow(
        fieldKey: Key('binding-length-$of'),
        label: context.l.bindingLength,
        value: length,
        min: 90,
        max: 100,
        unit: Quantity.percent,
        enabled: true,
        live: false,
        onChanged: onLength,
      ),
    ],
  );
}

/// The bindings along a piece's edges, set again or removed.
class _BindingsCard extends StatelessWidget {
  const _BindingsCard({
    required this.engine,
    required this.bindings,
    required this.garment,
    required this.panels,
    required this.run,
    required this.runLive,
  });

  final Engine engine;

  /// `binding.list`'s entries for the piece.
  final List<Map<String, dynamic>> bindings;
  final Map<String, dynamic> garment;

  /// All the project's pieces (`panel.list`).
  final List<Map<String, dynamic>> panels;
  final ValueChanged<Map<String, Object?>> run;
  final _RunLive runLive;

  static List<Map<String, dynamic>> on(
    Map<String, dynamic> d,
    String panel,
  ) => [
    for (final b in (d['bindings'] as List?) ?? const [])
      if (b is Map<String, dynamic> && (b['panels'] as List).contains(panel)) b,
  ];

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final b in bindings) ...[
          Row(
            children: [
              Expanded(child: _GroupTitle(l.bindingTitle, tip: l.bindingHint)),
              IconButton(
                key: ValueKey('binding-remove-${b['id']}'),
                tooltip: l.trimRemove,
                visualDensity: VisualDensity.compact,
                icon: const Icon(Icons.close_rounded, size: 16),
                onPressed: () =>
                    run({'type': 'binding.remove', 'binding': b['id']}),
              ),
            ],
          ),
          ..._values(context, b),
          const SizedBox(height: Space.m),
        ],
      ],
    );
  }

  List<Widget> _values(BuildContext context, Map<String, dynamic> b) {
    void set(String key, Object value) =>
        run({'type': 'binding.set', 'binding': b['id'], key: value});
    final strip = b['strip'] as Map;
    return [
      _ClothChoice(
        garment: garment,
        current: b['cloth'] as String?,
        onPick: (c) => set('cloth', c ?? 'main'),
        onNew: () => set('cloth', {'name': _newClothName(context.l, garment)}),
      ),
      // The main fabric is set with the garment.
      if (b['cloth'] case final String cloth) ...[
        _ClothSettings(
          engine: engine,
          garment: garment,
          current: cloth,
          panels: panels,
          run: run,
          runLive: runLive,
        ),
        const SizedBox(height: Space.m),
      ],
      _foldChoice(context, b['fold'] as String, (f) => set('fold', f)),
      const SizedBox(height: Space.s),
      _BindingSliders(
        of: b['id'] as String,
        width: (b['width_mm'] as num).toDouble(),
        length: (b['length_pct'] as num).toDouble(),
        onWidth: (v) => set('width_mm', v),
        onLength: (v) => set('length_pct', v),
      ),
      _ValueRow(
        label: context.l.bindingStrip,
        value:
            '${context.length(strip['length_mm'] as num)} × '
            '${context.measure(Quantity.mm, strip['width_mm'] as num)}',
      ),
    ];
  }
}
