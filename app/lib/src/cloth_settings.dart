// What a garment's pieces are cut in (spec 65): its main fabric and its
// contrast ones, in the garment's settings and in its pieces'.

part of 'shell.dart';

/// A garment's cloth as its settings take it: the main one, listed with
/// the garment in `project.summary`, or the contrast one [cloth], listed
/// the same way with its garment as `id` and itself as `cloth`.
Map<String, dynamic> _clothOf(Map<String, dynamic> garment, String? cloth) {
  final contrast = _contrasts(garment).where((c) => c['id'] == cloth);
  return switch (contrast.firstOrNull) {
    final c? => {...c, 'id': garment['id'], 'cloth': cloth},
    null => garment,
  };
}

List<Map<String, dynamic>> _contrasts(Map<String, dynamic> garment) =>
    (garment['contrasts'] as List? ?? const []).cast<Map<String, dynamic>>();

/// What a `garment.*` step on [cloth] says it is about.
Map<String, Object?> _on(Map<String, dynamic> cloth) => {
  'garment': cloth['id'],
  'cloth': ?cloth['cloth'],
};

/// The square of a cloth's colour, in lists.
class _ClothSquare extends StatelessWidget {
  const _ClothSquare(this.cloth);

  final Map<String, dynamic> cloth;

  @override
  Widget build(BuildContext context) => Container(
    width: 18,
    height: 18,
    decoration: BoxDecoration(
      color: _garmentColour(cloth),
      borderRadius: BorderRadius.circular(5),
      border: Border.all(
        color: Tokens.of(context).textMuted.withValues(alpha: 0.35),
      ),
    ),
  );
}

/// Which of the garment's fabrics its tabs set, the main one first;
/// nothing for a garment cut in one.
class _ClothChoice extends StatelessWidget {
  const _ClothChoice({
    required this.garment,
    required this.current,
    required this.onPick,
  });

  final Map<String, dynamic> garment;

  /// A contrast fabric; null: the main one.
  final String? current;
  final ValueChanged<String?> onPick;

  @override
  Widget build(BuildContext context) {
    final contrasts = _contrasts(garment);
    if (contrasts.isEmpty) return const SizedBox.shrink();
    Widget chip(String? id, String name) => ChoiceChip(
      key: ValueKey('cloth-${id ?? 'main'}'),
      avatar: _ClothSquare(_clothOf(garment, id)),
      showCheckmark: false,
      label: Text(name),
      selected: id == current,
      onSelected: (_) => onPick(id),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.m),
      child: Wrap(
        spacing: 6,
        runSpacing: 6,
        children: [
          chip(null, context.l.clothMain),
          for (final c in contrasts)
            chip(c['id'] as String, c['name'] as String),
        ],
      ),
    );
  }
}

/// How a cloth looks: its colour, its print and its relief.
class _ClothLook extends StatefulWidget {
  const _ClothLook({
    super.key,
    required this.engine,
    required this.cloth,
    required this.run,
    required this.runLive,
  });

  final Engine engine;

  /// As [_clothOf] gives it.
  final Map<String, dynamic> cloth;
  final ValueChanged<Map<String, Object?>> run;
  final _RunLive runLive;

  @override
  State<_ClothLook> createState() => _ClothLookState();
}

class _ClothLookState extends State<_ClothLook> {
  /// The colour follows the pointer: the prints' previews wait for its end.
  bool _dragging = false;

  @override
  Widget build(BuildContext context) {
    final _ClothLook(:engine, :cloth, :run, :runLive) = widget;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _ColourPicker(
          garment: cloth,
          run: runLive,
          onDragging: (on) => setState(() => _dragging = on),
        ),
        const SizedBox(height: Space.l),
        _PrintPicker(
          engine: engine,
          garment: cloth,
          run: run,
          still: _dragging,
        ),
        const SizedBox(height: Space.l),
        _ReliefPicker(engine: engine, garment: cloth, run: run),
      ],
    );
  }
}

/// The fabric of one or several pieces of a garment: as the garment, one
/// of its contrast fabrics or a new one; then that fabric's settings,
/// which change every piece cut in it.
class _PieceCloth extends StatelessWidget {
  const _PieceCloth({
    required this.engine,
    required this.garment,
    required this.pieces,
    required this.panels,
    required this.run,
    required this.runLive,
  });

  final Engine engine;
  final Map<String, dynamic> garment;

  /// The selected pieces, as `panel.get` gives them.
  final List<Map<String, dynamic>> pieces;

  /// All the project's (`panel.list`).
  final List<Map<String, dynamic>> panels;
  final ValueChanged<Map<String, Object?>> run;
  final _RunLive runLive;

  void _add(L l) {
    final taken = {for (final c in _contrasts(garment)) c['name']};
    var n = 1;
    while (taken.contains(l.clothName(n))) {
      n++;
    }
    run({
      'type': 'garment.add_cloth',
      'garment': garment['id'],
      'name': l.clothName(n),
      'panels': [for (final x in pieces) x['id']],
    });
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final cutIn = {for (final x in pieces) x['cloth'] as String?};
    // Settings under the list only when the pieces share one fabric.
    final one = cutIn.length == 1;
    final current = cutIn.first;
    final cloth = _clothOf(garment, current);
    Widget choice(String? id, String name) {
      final on = one && id == current;
      return InkWell(
        key: ValueKey('piece-cloth-${id ?? 'main'}'),
        canRequestFocus: false,
        onTap: on
            ? null
            : () => run({
                'type': 'panel.set_cloth',
                'panels': [for (final x in pieces) x['id']],
                'cloth': ?id,
              }),
        child: SizedBox(
          height: 32,
          child: Row(
            children: [
              Icon(
                on
                    ? Icons.radio_button_checked_rounded
                    : Icons.radio_button_off_rounded,
                size: 18,
                color: on ? p.accent : p.textMuted,
              ),
              const SizedBox(width: Space.s),
              _ClothSquare(_clothOf(garment, id)),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: ts(fontSize: 13, color: p.text),
                ),
              ),
            ],
          ),
        ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        choice(null, l.clothAsGarment),
        for (final c in _contrasts(garment))
          choice(c['id'] as String, c['name'] as String),
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton.icon(
            key: const Key('piece-cloth-new'),
            onPressed: () => _add(l),
            icon: const Icon(Icons.add_rounded, size: 18),
            label: Text(l.clothNew),
          ),
        ),
        if (one) ...[
          Divider(color: p.border, height: Space.l),
          if (current != null)
            _ClothHeader(
              key: ValueKey('cloth-header-$current'),
              cloth: cloth,
              users: [
                for (final x in panels)
                  if (x['cloth'] == current) x['name'] as String,
              ],
              run: run,
            ),
          FabricPicker(
            title: current == null
                ? l.fabricOfGarment(garment['name'] as String)
                : null,
            current: cloth['fabric'] as String? ?? 'cotton',
            onPick: (fabric) => run({
              'type': 'garment.set_fabric',
              ..._on(cloth),
              'fabric': fabric,
            }),
          ),
          const SizedBox(height: Space.l),
          _ClothLook(
            key: ValueKey('look-$current'),
            engine: engine,
            cloth: cloth,
            run: run,
            runLive: runLive,
          ),
        ],
      ],
    );
  }
}

/// A contrast fabric's name, which can be changed, the pieces that share
/// it, and how to remove it.
class _ClothHeader extends StatelessWidget {
  const _ClothHeader({
    super.key,
    required this.cloth,
    required this.users,
    required this.run,
  });

  final Map<String, dynamic> cloth;

  /// The names of the pieces cut in it.
  final List<String> users;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.m),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: _PieceName(
                  name: cloth['name'] as String,
                  tip: l.rename,
                  onRename: (name) => run({
                    'type': 'garment.rename_cloth',
                    'cloth': cloth['cloth'],
                    'name': name,
                  }),
                ),
              ),
              _LineButton(
                key: const Key('cloth-remove'),
                icon: Icons.delete_outline_rounded,
                tip: l.clothRemove,
                onTap: () => run({
                  'type': 'garment.remove_cloth',
                  'cloth': cloth['cloth'],
                }),
              ),
            ],
          ),
          Text(
            l.clothPieces(users.length, users.join(', ')),
            style: ts(fontSize: 12, height: 1.4, color: p.textMuted),
          ),
        ],
      ),
    );
  }
}
