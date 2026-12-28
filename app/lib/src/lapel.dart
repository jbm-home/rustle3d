// Lapels (spec 78): the roll line picked between two points of a front's
// outline, and the lapel's switch in the right panel.

part of 'shell.dart';

/// The two ends of a roll line, the line shown on the board.
class _LapelPicking extends _Picking {
  _LapelPicking({
    required super.engine,
    required super.asks,
    required super.said,
  });

  @override
  List<List<Offset>> get outlines {
    final ends = [
      for (final i in [0, 1])
        if (of(i).firstOrNull case final Pick pick)
          engine.alongEdge(edge: pick.id, atMm: pick.atMm),
    ].nonNulls;
    return ends.length < 2
        ? const []
        : [
            [for (final p in ends) Offset(p[0], p[1])],
          ];
  }
}

/// A piece's lapel: worn folded or flat, or taken away.
class _LapelCard extends StatelessWidget {
  const _LapelCard({required this.panel, required this.run});

  /// The piece (`panel.get`).
  final Map<String, dynamic> panel;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final id = panel['id'];
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.s),
      child: Row(
        children: [
          Expanded(child: Text(l.lapelFolded, style: ts(fontSize: 13))),
          Switch(
            key: const Key('lapel-folded'),
            value: panel['lapel']['folded'] as bool,
            onChanged: (folded) =>
                run({'type': 'lapel.set', 'panel': id, 'folded': folded}),
          ),
          IconButton(
            key: const Key('lapel-remove'),
            tooltip: l.lapelRemove,
            icon: const Icon(Icons.close_rounded, size: 18),
            onPressed: () => run({'type': 'lapel.remove', 'panel': id}),
          ),
        ],
      ),
    );
  }
}

extension _Lapels on _ShellState {
  /// Fold a front back between two points of its outline: from where the
  /// edge picked was clicked.
  Future<void> _addLapel() async {
    final l = context.l;
    final picking = _LapelPicking(
      engine: widget.engine,
      said: context.error,
      asks: [
        _Ask(l.lapelFrom, PickKind.spot, first: [?_pressedSpot()]),
        _Ask(l.lapelTo, PickKind.spot),
      ],
    );
    Map<String, Object?> end(int i) => {
      'edge': picking.of(i).first.id,
      'at_mm': picking.of(i).first.atMm,
    };
    final out = await _useNumbers(
      picking,
      title: l.lapelTitle,
      hint: l.lapelHint,
      confirm: l.bindingAdd,
      select: false,
      step: (_, _) => {
        'type': 'lapel.add',
        'panel': picking.of(0).first.piece,
        'from': end(0),
        'to': end(1),
      },
    );
    if (out != null) _selectPieces([picking.of(0).first.piece]);
  }
}
