// Facings (spec 78): the dialog that makes one along the picked edges, its
// outline shown on the board, and its values in the right panel.

part of 'shell.dart';

const _facingWidths = (20.0, 200.0);

/// How stiff a facing is made, as `facing.add` names it.
const _facingInterfacings = ['none', 'light', 'medium', 'heavy'];

/// The edges a facing is made along, and its values.
class _FacingPicking extends _Picking {
  _FacingPicking({
    required super.engine,
    required super.asks,
    required super.said,
  }) {
    _work();
  }

  double _width = 60;
  double get width => _width;
  set width(double mm) {
    _width = mm;
    _changed();
  }

  String _interfacing = 'medium';
  String get interfacing => _interfacing;
  set interfacing(String weight) {
    _interfacing = weight;
    _changed();
  }

  /// The cloth, its piece's until another is chosen; `main`: the main one.
  String? _cloth;
  String? get cloth => _cloth;
  set cloth(String? cloth) {
    _cloth = cloth;
    _changed();
  }

  Map<String, Object?> get _step => {
    'type': 'facing.add',
    'edges': ids,
    'width_mm': _width,
    'cloth': ?_cloth,
    'interfacing': _interfacing,
  };

  /// Why there can be no such facing.
  String? get why => _why;
  String? _why;
  List<List<Offset>> _outlines = const [];

  /// The step to run; null while there is nothing to make.
  Map<String, Object?>? get answer => complete && _why == null ? _step : null;

  void _work() {
    _why = null;
    _outlines = const [];
    if (!complete) return;
    try {
      _outlines = _lines(engine.stepPreview(stepJson: jsonEncode(_step)));
    } on ApiError catch (e) {
      _why = said(e);
    }
  }

  @override
  void _changed() {
    _work();
    super._changed();
  }

  @override
  List<List<Offset>> get outlines => _outlines;
}

/// The outlines a step would give, to draw on the board.
List<List<Offset>> _lines(StepPreview preview) => [
  for (final line in preview.outlines)
    [for (var i = 0; i + 1 < line.length; i += 2) Offset(line[i], line[i + 1])],
];

Widget _facingWidth(
  BuildContext context,
  double width,
  ValueChanged<double> onChanged, {
  bool live = true,
}) => _SliderRow(
  fieldKey: const Key('facing-width'),
  label: context.l.facingWidth,
  value: width,
  min: _facingWidths.$1,
  max: _facingWidths.$2,
  unit: Quantity.mm,
  enabled: true,
  live: live,
  onChanged: onChanged,
);

Widget _facingInterfacing(
  BuildContext context,
  String? weight,
  ValueChanged<String> onPick,
) {
  final l = context.l;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      _GroupTitle(l.interfacingTitle),
      Wrap(
        spacing: 6,
        runSpacing: 6,
        children: [
          for (final w in _facingInterfacings)
            ChoiceChip(
              key: Key('facing-interfacing-$w'),
              showCheckmark: false,
              label: Text(switch (w) {
                'none' => l.facingNoInterfacing,
                'light' => l.interfacingLight,
                'heavy' => l.interfacingHeavy,
                _ => l.interfacingMedium,
              }),
              selected: w == weight,
              onSelected: (_) => onPick(w),
            ),
        ],
      ),
    ],
  );
}

/// A new facing's edges, width, cloth and interfacing; gives the step that
/// makes it.
class _FacingDialog extends StatefulWidget {
  const _FacingDialog({
    required this.picking,
    required this.garments,
    required this.pieceOf,
  });

  final _FacingPicking picking;
  final List<Map<String, dynamic>> garments;

  /// A piece (`panel.get`), by its id.
  final Map<String, dynamic>? Function(String panel) pieceOf;

  @override
  State<_FacingDialog> createState() => _FacingDialogState();
}

class _FacingDialogState extends State<_FacingDialog> {
  /// The first edge's piece: its garment has the cloths to choose from.
  Map<String, dynamic>? _piece;

  @override
  void initState() {
    super.initState();
    _onPiece();
    widget.picking.addListener(_picked);
  }

  @override
  void dispose() {
    widget.picking.removeListener(_picked);
    super.dispose();
  }

  void _picked() => setState(_onPiece);

  void _onPiece() {
    final id = widget.picking.picks.firstOrNull?.piece;
    if (id != null && id != _piece?['id']) _piece = widget.pieceOf(id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final picking = widget.picking;
    final step = picking.answer;
    final add = step == null ? null : () => closeDialog(context, step);
    final garment = widget.garments
        .where((g) => g['id'] == _piece?['garment'])
        .firstOrNull;
    return AppDialog(
      onConfirm: add,
      title: l.facingTitle,
      width: 340,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _PickButtons(picking: picking, problem: picking.why),
          if (garment != null)
            _ClothChoice(
              garment: garment,
              current: switch (picking.cloth) {
                null => _piece?['cloth'] as String?,
                'main' => null,
                final cloth => cloth,
              },
              onPick: (c) => picking.cloth = c ?? 'main',
            ),
          _facingWidth(context, picking.width, (v) => picking.width = v),
          const SizedBox(height: Space.s),
          _facingInterfacing(
            context,
            picking.interfacing,
            (w) => picking.interfacing = w,
          ),
          const SizedBox(height: Space.m),
          Text(
            l.facingHint,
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
          key: const Key('facing-add'),
          onPressed: add,
          child: Text(l.bindingAdd),
        ),
      ],
    );
  }
}

/// A linked facing: the piece it follows, its width and its interfacing.
class _FacingCard extends StatelessWidget {
  const _FacingCard({
    required this.panel,
    required this.panels,
    required this.details,
    required this.run,
  });

  /// The facing (`panel.get`).
  final Map<String, dynamic> panel;

  /// All the project's pieces (`panel.list`).
  final List<Map<String, dynamic>> panels;

  /// `detail.list`.
  final Map<String, dynamic> details;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final id = panel['id'];
    void set(String key, Object value) =>
        run({'type': 'facing.set', 'facing': id, key: value});
    final source = panels
        .where((p) => p['id'] == panel['facing_of'])
        .firstOrNull;
    final whole = [
      for (final i in details['interfacings'] as List? ?? const [])
        if (i['panel'] == id && i['area']?['kind'] == 'whole') i,
    ].firstOrNull;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Badge(
          icon: Icons.link_rounded,
          text: l.facingOf('${source?['name'] ?? ''}'),
          action: l.unlink,
          onAction: () => run({'type': 'facing.unlink', 'facing': id}),
        ),
        const SizedBox(height: Space.s),
        _facingWidth(
          context,
          (panel['facing_width_mm'] as num).toDouble(),
          (v) => set('width_mm', v),
          live: false,
        ),
        _facingInterfacing(
          context,
          whole?['weight'] as String? ?? 'none',
          (w) => set('interfacing', w),
        ),
        const SizedBox(height: Space.m),
      ],
    );
  }
}

extension _Facings on _ShellState {
  /// Make a facing along edges in a row of a piece.
  Future<void> _addFacing() async {
    final picking = _FacingPicking(
      engine: widget.engine,
      said: context.error,
      asks: [
        _Ask(
          context.l.pickedEdgesLabel,
          PickKind.edge,
          several: true,
          first: _asPicks(_edges),
        ),
      ],
    );
    final garments = ((_summary['garments'] as List?) ?? const [])
        .cast<Map<String, dynamic>>();
    // The facing made is then the piece selected.
    await _useTool(
      picking,
      select: false,
      (_) => _FacingDialog(
        picking: picking,
        garments: garments,
        pieceOf: (panel) =>
            _run({'type': 'panel.get', 'panel': panel})
                as Map<String, dynamic>?,
      ),
    );
  }

  /// Say which facings the last change unlinked: their piece has no room for
  /// them any more. A drag that comes back links them again.
  void _noteFacings() {
    final pieces = {
      for (final p in _summary['panels'] as List? ?? const [])
        p['id'] as String: p as Map<String, dynamic>,
    };
    final now = {
      for (final p in pieces.values)
        if (p['facing_of'] case final String of)
          p['id'] as String: '${pieces[of]?['name'] ?? ''}',
    };
    final asked =
        _historyAt > 0 &&
        _historyAt <= _history.length &&
        _history[_historyAt - 1] == 'facing.unlink';
    final lost = [
      for (final MapEntry(key: id, value: of) in _facings.entries)
        if (!now.containsKey(id) && pieces.containsKey(id)) (id, of),
    ];
    if (_unlinked.any(now.containsKey)) {
      ScaffoldMessenger.of(context).hideCurrentSnackBar();
    }
    if (lost.isNotEmpty) _unlinked = {for (final (id, _) in lost) id};
    if (lost.isNotEmpty && !asked) {
      final (id, of) = lost.first;
      _toast(context.l.facingUnlinked('${pieces[id]?['name']}', of));
    }
    _facings = now;
  }
}
