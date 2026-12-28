// Prints matched across seams (spec 79): the whole garment from its Look
// tab, one seam from the bar over the board, and what a piece follows.

part of 'shell.dart';

/// Match a cloth's print over the garment, and where it does not run on.
class _PrintMatching extends StatefulWidget {
  const _PrintMatching({
    required this.engine,
    required this.cloth,
    required this.run,
    required this.still,
  });

  final Engine engine;

  /// As [_clothOf] gives it.
  final Map<String, dynamic> cloth;
  final ValueChanged<Map<String, Object?>> run;

  /// Nothing is measured again meanwhile (a colour dragged).
  final bool still;

  @override
  State<_PrintMatching> createState() => _PrintMatchingState();
}

class _PrintMatchingState extends State<_PrintMatching> {
  /// The seams of this cloth's pieces (`print.check`).
  List<Map<String, dynamic>> _seams = const [];

  /// Asked for, and nothing could be matched.
  bool _nothing = false;

  /// Off by more than this shows (mm).
  static const _offMm = 0.5;

  /// The places named at most.
  static const _named = 3;

  @override
  void initState() {
    super.initState();
    _measure();
  }

  @override
  void didUpdateWidget(_PrintMatching old) {
    super.didUpdateWidget(old);
    if (!widget.still) _measure();
  }

  void _measure() {
    try {
      final check = jsonDecode(
        widget.engine.run(
          stepJson: jsonEncode({
            'type': 'print.check',
            'garment': widget.cloth['id'],
          }),
        ),
      ) as Map<String, dynamic>;
      _seams = [
        for (final s in check['seams'] as List)
          if (s['cloth'] == widget.cloth['cloth']) s as Map<String, dynamic>,
      ];
    } on ApiError {
      _seams = const [];
    }
    if (_matched) _nothing = false;
  }

  bool get _matched => _seams.any((s) => s['matched'] == true);

  void _match() {
    widget.run({'type': 'garment.match_prints', 'garment': widget.cloth['id']});
    setState(() {
      _nothing = true;
      _measure();
    });
  }

  static double _off(Map<String, dynamic> seam) =>
      switch ((seam['across_mm'], seam['along_mm'])) {
        (final num x, final num y) => sqrt(x * x + y * y),
        _ => 0,
      };

  String? _said(BuildContext context) {
    final l = context.l;
    if (!_matched) return _nothing ? l.printMatchNothing : null;
    final left = _seams.where((s) => _off(s) > _offMm).toList();
    if (left.isEmpty) return l.printMatchAll;
    String place(Map<String, dynamic> s) {
      final names = s['names'] as List;
      final mm = context.measure(Quantity.mm, _off(s), 1);
      return '${names[0]} – ${names[1]} ($mm)';
    }

    final places = left.take(_named).map(place).join(', ');
    return l.printMatchLeft(left.length > _named ? '$places…' : places);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Tooltip(
          message: l.printMatchHint,
          child: OutlinedButton.icon(
            key: const ValueKey('print-match'),
            onPressed: _match,
            icon: const Icon(Icons.grid_on_rounded, size: 18),
            label: Text(l.printMatch),
          ),
        ),
        if (_said(context) case final said?) ...[
          const SizedBox(height: Space.s),
          Text(
            said,
            key: const ValueKey('print-match-said'),
            style: ts(
              fontSize: 12,
              height: 1.4,
              color: Tokens.of(context).textMuted,
            ),
          ),
        ],
      ],
    );
  }
}

/// The piece whose print this one goes on from, and to stop it.
class _PrintFollows extends StatelessWidget {
  const _PrintFollows({
    required this.panel,
    required this.to,
    required this.run,
  });

  final String panel;

  /// Its name.
  final String to;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return Row(
      children: [
        Expanded(child: Text(l.printFollows(to), style: ts(fontSize: 13))),
        IconButton(
          key: const Key('print-unmatch'),
          tooltip: l.printUnmatch,
          icon: const Icon(Icons.close_rounded, size: 18),
          onPressed: () => run({'type': 'panel.unmatch_print', 'panel': panel}),
        ),
      ],
    );
  }
}

extension _PrintMatches on _ShellState {
  /// Match the print across the seam of `edge`, or stop.
  List<_BarAction> _printActions(
    L l,
    String edge,
    _BarAction Function(String, IconData, String, String, VoidCallback) act,
  ) {
    for (final seam in _seams) {
      final sides = [seam['a'] as Map, seam['b'] as Map];
      final there = sides.any(
        (s) =>
            s['edge'] == edge || (s['edges'] as List?)?.contains(edge) == true,
      );
      if (!there || sides[0]['panel'] == sides[1]['panel']) continue;
      final own = _panel?['id'];
      final pieces = [
        for (final s in sides)
          if (_run({'type': 'panel.get', 'panel': s['panel']}) case final p?)
            p as Map<String, dynamic>,
      ]..sort((a, _) => a['id'] == own ? -1 : 1);
      if (pieces.length < 2 || !_onePrint(pieces)) continue;
      Map? follows(Map<String, dynamic> p) => p['print']['follows'] as Map?;
      final matched = pieces
          .where((p) => follows(p)?['seam'] == seam['id'])
          .firstOrNull;
      if (matched != null) {
        return [
          act(
            'unmatch_print',
            Icons.grid_off_rounded,
            l.printUnmatch,
            l.printMarkHint,
            () {
              _run({'type': 'panel.unmatch_print', 'panel': matched['id']});
              _refresh();
            },
          ),
        ];
      }
      return [
        act(
          'match_print',
          Icons.grid_on_rounded,
          l.printMatch,
          l.barMatchPrintHint('${pieces[0]['name']}', '${pieces[1]['name']}'),
          () {
            // The piece that follows none yet, so that no match is lost.
            final first =
                follows(pieces[0]) == null || follows(pieces[1]) != null
                ? pieces
                : pieces.reversed.toList();
            _matchPrint(first, seam['id'] as String);
            _refresh();
          },
        ),
      ];
    }
    return const [];
  }

  /// Whether two pieces are cut in one cloth, printed.
  bool _onePrint(List<Map<String, dynamic>> pieces) {
    final [a, b] = pieces;
    if (a['garment'] != b['garment'] || a['cloth'] != b['cloth']) return false;
    final garment = (_summary['garments'] as List? ?? const [])
        .cast<Map<String, dynamic>>()
        .where((g) => g['id'] == a['garment'])
        .firstOrNull;
    return garment != null &&
        _clothOf(garment, a['cloth'] as String?)['print'] != null;
  }

  /// The first piece's print follows the second's; the other way round when
  /// that one follows it already.
  void _matchPrint(List<Map<String, dynamic>> pieces, String seam) {
    Map<String, Object?> step(int from, int to) => {
      'type': 'panel.match_print',
      'panel': pieces[from]['id'],
      'to': pieces[to]['id'],
      'seam': seam,
    };
    try {
      widget.engine.run(stepJson: jsonEncode(step(0, 1)));
    } on ApiError catch (e) {
      if (e.code == 'invalid.print_loop') {
        _run(step(1, 0));
      } else {
        _toast(context.error(e));
      }
    }
  }
}
