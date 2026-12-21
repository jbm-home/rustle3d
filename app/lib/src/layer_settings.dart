// Which side of another piece a piece lies on (spec 68): under it, as a
// facing or a lining, over it, or with its garment's main cloth.

part of 'shell.dart';

/// The piece `ids` are put under or over: one they are sewn to, of the
/// main cloth if there is one; none when they are sewn to no other piece.
Map<String, dynamic>? _layerNeighbour(
  Set<String> ids,
  List<dynamic> seams,
  List<Map<String, dynamic>> panels,
) {
  final beside = <String>{
    for (final s in seams)
      for (final (mine, other) in [(s['a'], s['b']), (s['b'], s['a'])])
        if (ids.contains(mine['panel']) && !ids.contains(other['panel']))
          other['panel'] as String,
  };
  final found = [
    for (final x in panels)
      if (beside.contains(x['id'])) x,
  ];
  return found.where((x) => x['from_main'] == null).firstOrNull ??
      found.firstOrNull;
}

/// The step that puts `ids` `goes` (`under`, `over`; null: neither) of
/// piece `other`.
Map<String, Object?> _setLayer(
  Iterable<String> ids,
  String? goes,
  String other,
) => {'type': 'panel.set_layer', 'panels': ids.toList(), ?goes: other};

/// The choice for the pieces picked, of one garment.
class _PieceLayer extends StatelessWidget {
  const _PieceLayer({
    required this.pieces,
    required this.panels,
    required this.seams,
    required this.run,
  });

  /// The selected pieces, as `panel.get` gives them.
  final List<Map<String, dynamic>> pieces;

  /// All the project's (`panel.list`).
  final List<Map<String, dynamic>> panels;
  final List<dynamic> seams;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final ids = {for (final x in pieces) x['id'] as String};
    final other = _layerNeighbour(ids, seams, panels);
    final at = {for (final x in pieces) x['from_main'] as String?};
    if (other == null) return const SizedBox.shrink();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SizedBox(height: Space.m),
        _GroupTitle(l.layerTitle, tip: l.layerHint(other['name'] as String)),
        const SizedBox(height: Space.s),
        SegmentedButton<String>(
          key: const Key('piece-layer'),
          showSelectedIcon: false,
          emptySelectionAllowed: true,
          style: const ButtonStyle(
            visualDensity: VisualDensity.compact,
            padding: WidgetStatePropertyAll(
              EdgeInsets.symmetric(horizontal: Space.xs),
            ),
          ),
          segments: [
            for (final (value, name) in [
              ('under', l.layerUnder),
              ('main', l.layerMain),
              ('over', l.layerOver),
            ])
              ButtonSegment(
                value: value,
                label: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(name, maxLines: 1, style: ts(fontSize: 13)),
                ),
              ),
          ],
          selected: at.length == 1 ? {at.first ?? 'main'} : const {},
          onSelectionChanged: (s) {
            // Clicked again, a choice stays.
            if (s.firstOrNull case final value?) {
              run(
                _setLayer(
                  ids,
                  value == 'main' ? null : value,
                  other['id'] as String,
                ),
              );
            }
          },
        ),
      ],
    );
  }
}
