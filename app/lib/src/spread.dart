// Slash and spread (spec 83): the dialog that opens a piece along lines from
// one edge to another, its new outline and the lines shown on the board.

part of 'shell.dart';

const _spreadMm = (5.0, 200.0);
const _spreadTypedMm = (1.0, 1000.0);
const _spreadCounts = (1.0, 12.0);
const _spreadTypedCounts = (1.0, 30.0);

/// The edge that opens, the one that stays, and by how much.
class _SpreadPicking extends _Picking {
  _SpreadPicking({
    required super.engine,
    required super.asks,
    required super.said,
  }) {
    _work();
  }

  double _mm = 50;
  double get mm => _mm;
  set mm(double mm) {
    _mm = mm;
    _changed();
  }

  int _count = 3;
  int get count => _count;
  set count(int count) {
    _count = count;
    _changed();
  }

  bool _parallel = false;
  bool get parallel => _parallel;
  set parallel(bool parallel) {
    _parallel = parallel;
    _changed();
  }

  /// A single slash is where the edges were clicked, a corner near one when
  /// hinged; several are shared evenly.
  Map<String, Object?> _end(Pick p, {required bool corners}) {
    const near = 10.0;
    final at = switch (p.atMm) {
      final at when corners && at < near => 0.0,
      final at when corners && at > p.lengthMm - near => p.lengthMm,
      final at => at.clamp(min(1.0, p.lengthMm), max(1.0, p.lengthMm - 1)),
    };
    return {'edge': p.id, if (_count == 1) 'at_mm': at};
  }

  Map<String, Object?> get _step => {
    'type': 'panel.spread',
    'panel': picks.first.piece,
    'open': _end(picks.first, corners: false),
    'stay': _end(of(1).first, corners: !_parallel),
    'mode': _parallel ? 'parallel' : 'hinged',
    'mm': _mm,
    if (_count > 1) 'count': _count,
  };

  /// Why it cannot be spread so.
  String? get why => _why;
  String? _why;

  /// What it does (`panel.spread`).
  Map<String, dynamic> get report => _report;
  Map<String, dynamic> _report = const {};
  List<List<Offset>> _outlines = const [];

  /// The step to run; null while there is nothing to do.
  Map<String, Object?>? get answer => complete && _why == null ? _step : null;

  void _work() {
    _why = null;
    _outlines = const [];
    _report = const {};
    if (!complete) return;
    try {
      final preview = engine.stepPreview(stepJson: jsonEncode(_step));
      _report = jsonDecode(preview.report) as Map<String, dynamic>;
      _outlines = [
        ..._lines(preview),
        for (final slash in _report['slashes'] as List)
          if ((slash as List).cast<num>() case [
            final x1,
            final y1,
            final x2,
            final y2,
          ])
            [
              Offset(x1.toDouble(), y1.toDouble()),
              Offset(x2.toDouble(), y2.toDouble()),
            ],
      ];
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

  /// Where the edges were clicked, until the slashes themselves show.
  @override
  Iterable<(Offset, bool)> get spots =>
      _outlines.isEmpty || _count == 1 ? super.spots : const [];
}

/// The edges, the opening, how many slashes and how they open; gives the
/// step that does it.
class _SpreadDialog extends StatelessWidget {
  const _SpreadDialog({required this.picking});

  final _SpreadPicking picking;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: picking,
    builder: (context, _) {
      final l = context.l;
      final step = picking.answer;
      final done = step == null ? null : () => closeDialog(context, step);
      final muted = ts(
        fontSize: 12.5,
        height: 1.4,
        color: Tokens.of(context).textMuted,
      );
      Widget note(String text, {Key? key}) => Padding(
        padding: const EdgeInsets.only(top: Space.s),
        child: Text(text, key: key, style: muted),
      );
      final off = [
        for (final d in picking.report['differences'] as List? ?? const [])
          (d['mm'] as num).abs().toDouble(),
      ];
      return AppDialog(
        title: l.spreadTitle,
        width: 340,
        onConfirm: done,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _PickButtons(picking: picking, problem: picking.why),
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                for (final (parallel, name) in [
                  (false, l.spreadHinged),
                  (true, l.spreadParallel),
                ])
                  ChoiceChip(
                    key: Key('spread-${parallel ? 'parallel' : 'hinged'}'),
                    showCheckmark: false,
                    label: Text(name),
                    selected: parallel == picking.parallel,
                    onSelected: (_) => picking.parallel = parallel,
                  ),
              ],
            ),
            const SizedBox(height: Space.s),
            _SliderRow(
              fieldKey: const Key('spread-mm'),
              label: l.spreadOpening,
              value: picking.mm,
              min: _spreadMm.$1,
              max: _spreadMm.$2,
              typedMin: _spreadTypedMm.$1,
              typedMax: _spreadTypedMm.$2,
              unit: Quantity.mm,
              enabled: true,
              onChanged: (v) => picking.mm = v,
            ),
            _SliderRow(
              fieldKey: const Key('spread-count'),
              label: l.spreadCount,
              value: picking.count.toDouble(),
              min: _spreadCounts.$1,
              max: _spreadCounts.$2,
              typedMin: _spreadTypedCounts.$1,
              typedMax: _spreadTypedCounts.$2,
              unit: Quantity.count,
              enabled: true,
              onChanged: (v) => picking.count = v.round(),
            ),
            note(picking.parallel ? l.spreadParallelHint : l.spreadHingedHint),
            if (off.isNotEmpty)
              note(
                l.easeDiffer(
                  off.length,
                  context.measure(Quantity.mm, off.reduce(max), 1),
                ),
                key: const Key('spread-differ'),
              ),
            if (picking.report['template'] == true) note(l.easeTemplate),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => closeDialog(context),
            child: Text(l.cancel),
          ),
          FilledButton(
            key: const Key('spread-apply'),
            onPressed: done,
            child: Text(l.apply),
          ),
        ],
      );
    },
  );
}

extension _Spreads on _ShellState {
  /// Open a piece from one edge to another: those selected, the first
  /// opening.
  Future<void> _spread() async {
    final l = context.l;
    final first = [
      for (final p in _asPicks(_edges.take(2)))
        Pick(
          id: p.id,
          piece: p.piece,
          atMm: p.lengthMm / 2,
          lengthMm: p.lengthMm,
        ),
    ];
    final picking = _SpreadPicking(
      engine: widget.engine,
      said: context.error,
      asks: [
        _Ask(l.spreadOpens, PickKind.spot, first: first.take(1).toList()),
        _Ask(l.spreadStays, PickKind.spot, first: first.skip(1).toList()),
      ],
    );
    await _useTool(picking, (_) => _SpreadDialog(picking: picking));
  }
}
