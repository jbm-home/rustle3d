// The panel on the right (spec 63): the body and the garments, and the
// settings of what is picked.

part of 'shell.dart';

/// The right panel: the garments on top, and under them the settings of
/// what is picked (the selected pieces, else the garment or the body picked
/// in the list, else the project).
class _RightPanel extends StatelessWidget {
  const _RightPanel({
    super.key,
    required this.engine,
    required this.body,
    required this.bodyEdit,
    required this.revision,
    required this.onBody,
    required this.onBodyChanged,
    required this.selection,
    required this.picked,
    required this.onPick,
    required this.onSelect,
    required this.unfolded,
    required this.onUnfolded,
    required this.listKey,
    required this.listHeight,
    required this.onListHeight,
    required this.tabs,
    required this.onTab,
    required this.points,
    required this.edges,
    required this.constraints,
    required this.constraintGroups,
    required this.onArc,
    required this.panel,
    required this.images,
    required this.image,
    required this.onImage,
    required this.summary,
    required this.edge,
    required this.seams,
    required this.pins,
    required this.refusedPins,
    required this.onUnpin,
    required this.run,
    required this.runLive,
    required this.query,
    required this.showSizes,
    required this.onShowSizes,
    required this.onLibrary,
    required this.onBlank,
    required this.onKeys,
    required this.onEase,
    required this.onRefit,
  });

  /// For the prints' previews and images.
  final Engine engine;

  /// The body's line, and its settings being typed.
  final _BodyLook body;
  final BodyEdit bodyEdit;

  /// Another one each time the project may have changed.
  final int revision;

  /// An entry of the body's menu.
  final ValueChanged<String> onBody;
  final VoidCallback onBodyChanged;

  /// Opens the pattern library; adds a garment without pieces.
  final VoidCallback onLibrary;
  final VoidCallback onBlank;

  /// Gives the keys back to the tools: a press in the list, as on a view.
  final VoidCallback onKeys;

  /// Opens the ease of a garment.
  final ValueChanged<String> onEase;

  /// Alters a garment for another body.
  final ValueChanged<String> onRefit;
  final List<String> selection;

  /// The garment picked in the list, or [_bodyLine]; none while a piece is
  /// selected.
  final String? picked;
  final ValueChanged<String?> onPick;
  final ValueChanged<List<String>> onSelect;

  /// The garments showing their pieces.
  final Set<String> unfolded;
  final ValueChanged<Set<String>> onUnfolded;

  final GlobalKey listKey;

  /// The list's height once its divider was dragged; null: as its lines.
  final double? listHeight;
  final void Function(double? to, {required bool done}) onListHeight;

  /// The tab last chosen for the project, the body, a garment and a piece.
  final Map<String, String> tabs;
  final void Function(String kind, String tab) onTab;
  final List<PickedPoint> points;

  /// Every edge picked, and the selected piece's constraints.
  final List<String> edges;
  final List<dynamic> constraints;
  final List<dynamic> constraintGroups;

  /// Make an edge an arc (asks how much it bulges): edge id, length (mm).
  final ValueChanged<String> onArc;
  final Map<String, dynamic>? panel;

  /// The images on the selected piece, and the one picked.
  final List<_ImageBox> images;
  final String? image;
  final ValueChanged<String?> onImage;
  final Map<String, dynamic> summary;
  final String? edge;
  final List<dynamic> seams;
  final List<dynamic> pins;

  /// The ids of those that keep the drape from going on.
  final Set<String> refusedPins;
  final ValueChanged<String> onUnpin;
  final ValueChanged<Map<String, Object?>> run;
  final _RunLive runLive;

  /// Run a query and return its result (null on error).
  final dynamic Function(Map<String, Object?>) query;

  /// Whether the board shows the other sizes' outlines.
  final bool showSizes;
  final ValueChanged<bool> onShowSizes;

  List<Map<String, dynamic>> _maps(String key) =>
      ((summary[key] as List?) ?? const []).cast<Map<String, dynamic>>();

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final garments = _maps('garments');
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: p.surface,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
        border: Border.all(color: p.border),
      ),
      child: LayoutBuilder(
        builder: (context, box) {
          final most = max(_listMin, box.maxHeight - _settingsMin);
          final set = listHeight?.clamp(_listMin, most);
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              // As tall as its lines, up to a part of the panel, until its
              // divider is dragged.
              ConstrainedBox(
                constraints: set == null
                    ? BoxConstraints(
                        maxHeight: max(_listMin, box.maxHeight * 0.45),
                      )
                    : BoxConstraints.tightFor(height: set),
                child: Listener(
                  onPointerDown: (_) => onKeys(),
                  child: _GarmentList(
                    key: listKey,
                    engine: engine,
                    body: body,
                    onBody: onBody,
                    garments: garments,
                    panels: _maps('panels'),
                    selection: selection,
                    picked: picked,
                    unfolded: unfolded,
                    onUnfolded: onUnfolded,
                    onPick: onPick,
                    onSelect: onSelect,
                    onLibrary: onLibrary,
                    onBlank: onBlank,
                    run: run,
                  ),
                ),
              ),
              _DragEdge(
                key: const ValueKey('listEdge'),
                axis: Axis.vertical,
                thickness: 7,
                line: true,
                start: () => listKey.currentContext?.size?.height ?? _listMin,
                onMove: (from, by) => onListHeight(
                  (from + by).clamp(_listMin, most),
                  done: false,
                ),
                onDone: () => onListHeight(listHeight, done: true),
                onReset: () => onListHeight(null, done: true),
              ),
              Expanded(child: _settings(garments)),
            ],
          );
        },
      ),
    );
  }

  /// The list's header and three of its lines.
  static const _listMin = 154.0;

  /// What the divider leaves to the settings: their name, their tabs and a
  /// few rows.
  static const _settingsMin = 228.0;

  /// `production.indicators`' entry for each garment.
  List<Map<String, dynamic>> _figures() =>
      switch (query({'type': 'production.indicators'})) {
        final Map<String, dynamic> f =>
          (f['garments'] as List).cast<Map<String, dynamic>>(),
        _ => const [],
      };

  List<Map<String, dynamic>> _panels() =>
      switch (query({'type': 'panel.list'})) {
        final List<dynamic> all => all.cast<Map<String, dynamic>>(),
        _ => const [],
      };

  Widget _settings(List<Map<String, dynamic>> garments) {
    final garment = garments.where((g) => g['id'] == picked).firstOrNull;
    return switch (selection.length) {
      0 when garment != null => _GarmentSettings(
        key: ValueKey(garment['id']),
        engine: engine,
        garment: garment,
        figures: _figures,
        run: run,
        runLive: runLive,
        onEase: onEase,
        onRefit: onRefit,
        tab: tabs['garment'],
        onTab: (t) => onTab('garment', t),
      ),
      0 when picked == _bodyLine && body.object => _ObjectSettings(
        stuffing:
            ((summary['object'] as Map?)?['stuffing'] as num?)?.toDouble() ?? 0,
        run: run,
      ),
      0 when picked == _bodyLine => _BodySettings(
        engine: engine,
        edit: bodyEdit,
        check: body.check,
        revision: revision,
        onChanged: onBodyChanged,
        onImport: () => onBody('import'),
        tab: tabs[_bodyLine],
        onTab: (t) => onTab(_bodyLine, t),
      ),
      0 => _ProjectSettings(
        summary: summary,
        run: run,
        query: query,
        showSizes: showSizes,
        onShowSizes: onShowSizes,
        pins: pins,
        refusedPins: refusedPins,
        onUnpin: onUnpin,
        tab: tabs['project'],
        onTab: (t) => onTab('project', t),
      ),
      1 when panel != null => _PieceSettings(
        key: ValueKey(selection.first),
        engine: engine,
        panels: _panels(),
        runLive: runLive,
        panel: panel!,
        images: images,
        image: image,
        onImage: onImage,
        query: query,
        figures: _figures,
        garment: garments
            .where((g) => g['id'] == panel!['garment'])
            .firstOrNull,
        onGarment: () => onPick(panel!['garment'] as String),
        grading: summary['grading'] as Map<String, dynamic>?,
        points: points,
        constraints: constraints,
        constraintGroups: constraintGroups,
        onArc: onArc,
        edge: edge,
        seams: seams,
        run: run,
        tab: tabs['piece'],
        onTab: (t) => onTab('piece', t),
      ),
      _ => _PiecesSettings(
        key: ValueKey(selection.join(',')),
        engine: engine,
        garments: garments,
        panels: _panels(),
        runLive: runLive,
        tab: tabs['pieces'],
        onTab: (t) => onTab('pieces', t),
        pieces: selection,
        query: query,
        figures: _figures,
        seams: seams,
        run: run,
      ),
    };
  }
}

/// What is picked, in the settings' first line.
class _SettingsTitle extends StatelessWidget {
  const _SettingsTitle(this.text);

  final String text;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 28,
    child: Align(
      alignment: Alignment.centerLeft,
      child: Text(
        text,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: ts(
          fontSize: 13.5,
          fontWeight: FontWeight.w500,
          color: Tokens.of(context).text,
        ),
      ),
    ),
  );
}

/// The body picked in the list. What is typed waits for Apply, at the
/// foot of the panel, and stays while another line is looked at.
class _BodySettings extends StatelessWidget {
  const _BodySettings({
    required this.engine,
    required this.edit,
    required this.check,
    required this.revision,
    required this.onChanged,
    required this.onImport,
    required this.tab,
    required this.onTab,
  });

  final Engine engine;
  final BodyEdit edit;

  /// An imported body's check.
  final Map<String, dynamic>? check;
  final int revision;
  final VoidCallback onChanged;

  /// Ask for a body's file.
  final VoidCallback onImport;
  final String? tab;
  final ValueChanged<String> onTab;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    _Tab part(String id, IconData icon, String label, BodyPart part) => (
      id: id,
      icon: icon,
      label: label,
      rows: () => [BodySettings(edit: edit, state: revision, part: part)],
    );
    return _Tabs(
      header: _SettingsTitle(l.body),
      current: tab,
      onTab: onTab,
      tabs: [
        (
          id: 'size',
          icon: Icons.straighten_rounded,
          label: l.tabSize,
          rows: () => [
            BodySettings(edit: edit, state: revision, part: BodyPart.size),
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton.icon(
                key: const Key('bodyImport'),
                onPressed: onImport,
                icon: const Icon(Icons.file_open_outlined, size: 18),
                label: Text(l.bodyMenuImport),
              ),
            ),
          ],
        ),
        part(
          'measures',
          Icons.square_foot_rounded,
          l.tabMeasures,
          BodyPart.measures,
        ),
        part(
          'look',
          Icons.face_retouching_natural_rounded,
          l.bodyAppearance,
          BodyPart.look,
        ),
        if (check case final check?)
          (
            id: 'check',
            icon: Icons.fact_check_outlined,
            label: l.tabCheck,
            rows: () => [
              BodyCheck(engine: engine, check: check, onChanged: onChanged),
            ],
          ),
      ],
      footer: BodyApplyBar(edit: edit),
    );
  }
}

/// A project without a body: how firmly the object is stuffed.
class _ObjectSettings extends StatefulWidget {
  const _ObjectSettings({required this.stuffing, required this.run});

  final double stuffing;
  final ValueChanged<Map<String, Object?>> run;

  @override
  State<_ObjectSettings> createState() => _ObjectSettingsState();
}

class _ObjectSettingsState extends State<_ObjectSettings> {
  /// Where the slider is while it is dragged.
  double? _dragged;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    return _Tabs(
      header: _SettingsTitle(l.objectTitle),
      current: null,
      onTab: (_) {},
      tabs: [
        (
          id: 'object',
          icon: Icons.view_in_ar_outlined,
          label: l.objectTitle,
          rows: () => [
            Text(
              l.objectSubtitle,
              style: ts(fontSize: 12.5, color: p.textMuted, height: 1.4),
            ),
            const SizedBox(height: Space.l),
            StuffingSlider(
              value: _dragged ?? widget.stuffing,
              onChanged: (v) => setState(() => _dragged = v),
              onChangeEnd: (v) {
                setState(() => _dragged = null);
                widget.run({'type': 'object.set', 'stuffing': v});
              },
            ),
          ],
        ),
      ],
    );
  }
}

/// With nothing picked: the project's sizes, variables, arrangement and
/// pins.
class _ProjectSettings extends StatelessWidget {
  const _ProjectSettings({
    required this.summary,
    required this.run,
    required this.query,
    required this.showSizes,
    required this.onShowSizes,
    required this.pins,
    required this.refusedPins,
    required this.onUnpin,
    required this.tab,
    required this.onTab,
  });

  final Map<String, dynamic> summary;
  final ValueChanged<Map<String, Object?>> run;
  final dynamic Function(Map<String, Object?>) query;
  final bool showSizes;
  final ValueChanged<bool> onShowSizes;
  final List<dynamic> pins;

  /// The ids of those that keep the drape from going on.
  final Set<String> refusedPins;
  final ValueChanged<String> onUnpin;
  final String? tab;
  final ValueChanged<String> onTab;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return _Tabs(
      header: _SettingsTitle(l.settingsProject),
      current: tab,
      onTab: onTab,
      tabs: [
        (
          id: 'sizes',
          icon: Icons.straighten_rounded,
          label: l.sizes,
          rows: () => [
            _SizeRange(
              grading: summary['grading'] as Map<String, dynamic>?,
              garments: summary['garments'] as List<dynamic>,
              run: run,
              query: query,
              showOnBoard: showSizes,
              onShowOnBoard: onShowSizes,
            ),
          ],
        ),
        (
          id: 'variables',
          icon: Icons.functions_rounded,
          label: l.variables,
          rows: () => [_VariablesCard(query: query, run: run)],
        ),
        (
          id: 'drape',
          icon: Icons.push_pin_outlined,
          label: l.tabDrape,
          rows: () => [
            Tooltip(
              message: l.arrangeHint,
              child: OutlinedButton.icon(
                onPressed: () => run({'type': 'garment.arrange'}),
                icon: const Icon(Icons.threesixty_rounded, size: 18),
                label: Text(l.arrange),
              ),
            ),
            const SizedBox(height: Space.l),
            _PinList(
              pins: pins,
              refusedPins: refusedPins,
              onUnpin: onUnpin,
              run: run,
              body: summary['avatar'] != null,
            ),
          ],
        ),
      ],
    );
  }
}

/// The pins holding the cloth, each with what it holds and removable.
class _PinList extends StatelessWidget {
  const _PinList({
    required this.run,
    required this.body,
    required this.pins,
    required this.refusedPins,
    required this.onUnpin,
  });

  final List<dynamic> pins;

  /// The ids of those that keep the drape from going on.
  final Set<String> refusedPins;
  final ValueChanged<Map<String, Object?>> run;

  /// Whether there is a body for a pin to follow.
  final bool body;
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
        for (final pin in pins) ...[
          Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Row(
              children: [
                Icon(
                  pin['follows'] == true
                      ? Icons.accessibility_new_rounded
                      : Icons.push_pin_rounded,
                  size: 16,
                  color: refusedPins.contains(pin['id']) ? p.danger : p.accent,
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    '${pin['panel_name'] ?? pin['panel']}',
                    style: ts(
                      fontSize: 13,
                      color: refusedPins.contains(pin['id'])
                          ? p.danger
                          : p.text,
                    ),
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
          if (body)
            Tooltip(
              message: context.l.pinFollowsHint,
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      context.l.pinFollows,
                      style: ts(fontSize: 13, color: p.text),
                    ),
                  ),
                  Switch(
                    key: Key('pin-follows-${pin['id']}'),
                    value: pin['follows'] == true,
                    onChanged: (on) => run({
                      'type': 'pin.set',
                      'pin': pin['id'],
                      'follows': on,
                    }),
                  ),
                ],
              ),
            ),
          _SliderRow(
            fieldKey: Key('pin-radius-${pin['id']}'),
            label: context.l.pinRadius,
            value: (pin['radius_mm'] as num).toDouble(),
            min: 5,
            max: 100,
            unit: Quantity.mm,
            enabled: true,
            onChanged: (v) =>
                run({'type': 'pin.set', 'pin': pin['id'], 'radius_mm': v}),
          ),
        ],
      ],
    );
  }
}

/// Several pieces selected: what they add up to, and what can be set on
/// all of them, in one undo step.
class _PiecesSettings extends StatelessWidget {
  const _PiecesSettings({
    super.key,
    required this.engine,
    required this.garments,
    required this.panels,
    required this.runLive,
    required this.tab,
    required this.onTab,
    required this.pieces,
    required this.query,
    required this.figures,
    required this.seams,
    required this.run,
  });

  final Engine engine;
  final List<Map<String, dynamic>> garments;
  final List<dynamic> seams;

  /// All the project's pieces (`panel.list`).
  final List<Map<String, dynamic>> panels;
  final _RunLive runLive;
  final String? tab;
  final ValueChanged<String> onTab;
  final List<String> pieces;
  final dynamic Function(Map<String, Object?>) query;
  final List<Map<String, dynamic>> Function() figures;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final panels = [
      for (final id in pieces)
        if (query({'type': 'panel.get', 'panel': id})
            case final Map<String, dynamic> panel)
          panel,
    ];
    final area = panels.fold(0.0, (sum, x) => sum + (x['area_mm2'] as num));
    final mass = [
      for (final g in figures())
        for (final f in g['pieces'] as List)
          if (pieces.contains(f['panel'])) f['mass_g'] as num,
    ].fold(0.0, (sum, g) => sum + g);
    // Pieces of one garment choose among its fabrics.
    final of = {for (final x in panels) x['garment']};
    final garment = of.length == 1
        ? garments.where((g) => g['id'] == of.first).firstOrNull
        : null;
    // A mirror copy follows its source.
    final own = [
      for (final x in panels)
        if (x['mirror_of'] == null) x,
    ];
    // The value they share, null when they differ.
    double? shared(String key) {
      final all = {for (final x in own) (x[key] as num).toDouble()};
      return all.length == 1 ? all.first : null;
    }

    void set(String command, String key, double value) => run({
      'type': 'batch',
      'label': command,
      'commands': [
        for (final x in own) {'type': command, 'panel': x['id'], key: value},
      ],
    });
    return _Tabs(
      header: _SettingsTitle(l.piecesPicked(pieces.length)),
      current: tab,
      onTab: onTab,
      tabs: [
        (
          id: 'pieces',
          icon: Icons.layers_outlined,
          label: l.piecesTab,
          rows: () => [
            _SliderRow(
              fieldKey: const Key('seam-allowance'),
              label: l.seamAllowance,
              value: shared('seam_allowance_mm'),
              min: 0,
              max: 30,
              unit: Quantity.mm,
              enabled: own.isNotEmpty,
              live: false,
              onChanged: (v) => set('panel.set_seam_allowance', 'mm', v),
            ),
            _SliderRow(
              label: l.grainline,
              value: shared('grain_angle_deg'),
              min: 0,
              max: 180,
              unit: Quantity.degrees,
              enabled: own.isNotEmpty,
              live: false,
              onChanged: (v) => set('panel.set_grain', 'angle_deg', v),
            ),
            if (garment != null)
              _PieceLayer(
                pieces: panels,
                panels: this.panels,
                seams: seams,
                run: run,
              ),
            const SizedBox(height: Space.m),
            _GroupTitle(l.pieceFigures),
            _ValueRow(
              label: l.area,
              value: context.measure(Quantity.m2, area / 1e6, 3),
            ),
            _ValueRow(
              label: l.pieceMass,
              value: '${context.number(mass, 1)} g',
            ),
          ],
        ),
        if (garment != null)
          (
            id: 'fabric',
            icon: Icons.texture_rounded,
            label: l.fabric,
            rows: () => [
              _PieceCloth(
                engine: engine,
                garment: garment,
                pieces: panels,
                panels: this.panels,
                run: run,
                runLive: runLive,
              ),
            ],
          ),
      ],
    );
  }
}

/// The selected piece's settings.
class _PieceSettings extends StatelessWidget {
  const _PieceSettings({
    super.key,
    required this.engine,
    required this.panels,
    required this.runLive,
    required this.panel,
    required this.images,
    required this.image,
    required this.onImage,
    required this.query,
    required this.figures,
    required this.garment,
    required this.onGarment,
    required this.grading,
    required this.points,
    required this.constraints,
    required this.constraintGroups,
    required this.onArc,
    required this.edge,
    required this.seams,
    required this.run,
    required this.tab,
    required this.onTab,
  });

  final Engine engine;
  final Map<String, dynamic> panel;

  /// The images on it, and the one picked.
  final List<_ImageBox> images;
  final String? image;
  final ValueChanged<String?> onImage;

  /// All the project's pieces (`panel.list`).
  final List<Map<String, dynamic>> panels;
  final _RunLive runLive;
  final dynamic Function(Map<String, Object?>) query;

  /// `production.indicators`' garments, with each piece's cut area and
  /// mass.
  final List<Map<String, dynamic>> Function() figures;

  /// The garment it belongs to, and how to show its settings.
  final Map<String, dynamic>? garment;
  final VoidCallback onGarment;

  /// The project's size range (`project.summary`), if any.
  final Map<String, dynamic>? grading;
  final List<PickedPoint> points;
  final List<dynamic> constraints;
  final List<dynamic> constraintGroups;
  final ValueChanged<String> onArc;
  final String? edge;
  final List<dynamic> seams;
  final ValueChanged<Map<String, Object?>> run;
  final String? tab;
  final ValueChanged<String> onTab;

  String get _id => panel['id'] as String;
  bool get _linked => panel['mirror_of'] != null;

  /// Its outline follows another piece's.
  bool get _follows => _linked || panel['facing_of'] != null;

  Map<String, dynamic> _list(String type) => switch (query({'type': type})) {
    final Map<String, dynamic> found => found,
    _ => const {},
  };

  /// `Bodice › Back left`: the garment's name leads to its settings.
  Widget _header(BuildContext context) {
    final p = Tokens.of(context);
    return LayoutBuilder(
      builder: (context, box) => Row(
        children: [
          if (garment case final g?) ...[
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: box.maxWidth * 0.4),
              child: InkWell(
                key: const Key('piece-garment'),
                canRequestFocus: false,
                onTap: onGarment,
                child: Text(
                  g['name'] as String,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: ts(fontSize: 13, color: p.textMuted),
                ),
              ),
            ),
            Icon(Icons.chevron_right_rounded, size: 16, color: p.textMuted),
          ],
          Expanded(
            child: _PieceName(
              name: panel['name'] as String,
              onRename: (name) =>
                  run({'type': 'panel.rename', 'panel': _id, 'name': name}),
            ),
          ),
        ],
      ),
    );
  }

  /// The corner or the edge picked first, then what the whole piece has.
  List<Widget> _pieceRows(BuildContext context) {
    final l = context.l;
    final symmetric = panel['symmetry'] != null;
    final f = [
      for (final g in figures())
        for (final f in g['pieces'] as List)
          if (f['panel'] == _id) f as Map<String, dynamic>,
    ].firstOrNull;
    return [
      if ((panel['edges'] as List).firstWhere(
            (e) => e['id'] == edge,
            orElse: () => null,
          )
          case final Map<String, dynamic> e) ...[
        _EdgeCard(
          edge: e,
          seams: seams,
          run: run,
          // A straight edge of a whole piece can be its axis.
          unfold: _follows || symmetric || e['curve']?['kind'] != 'line'
              ? null
              : () => run({
                  'type': 'panel.unfold',
                  'panel': _id,
                  'edge': e['id'],
                }),
          onArc: e['derived'] == true || _follows
              ? null
              : () => onArc(e['id'] as String),
        ),
        const SizedBox(height: Space.m),
      ],
      if (points.isNotEmpty) ...[
        _PointsCard(
          points: points,
          run: run,
          grading: _follows ? null : grading,
          panel: panel,
        ),
        const SizedBox(height: Space.m),
      ],
      if (panel['facing_of'] != null)
        _FacingCard(
          panel: panel,
          panels: panels,
          details: _list('detail.list'),
          run: run,
        ),
      if (panel['lapel'] != null) _LapelCard(panel: panel, run: run),
      if (_linked || symmetric) ...[
        _Badge(
          icon: Icons.flip_rounded,
          text: _linked ? l.mirrorCopy : l.symmetricPiece,
          action: _linked ? l.unlink : l.unlinkHalves,
          onAction: () => run({'type': 'panel.unlink', 'panel': _id}),
        ),
        const SizedBox(height: Space.s),
      ],
      _SliderRow(
        fieldKey: const Key('seam-allowance'),
        label: l.seamAllowance,
        value: (panel['seam_allowance_mm'] as num).toDouble(),
        min: 0,
        max: 30,
        unit: Quantity.mm,
        enabled: !_follows,
        onChanged: (v) =>
            run({'type': 'panel.set_seam_allowance', 'panel': _id, 'mm': v}),
      ),
      _SliderRow(
        label: l.grainline,
        value: (panel['grain_angle_deg'] as num).toDouble().clamp(0, 180),
        min: 0,
        max: 180,
        unit: Quantity.degrees,
        enabled: !_linked,
        onChanged: (v) => run({
          'type': 'panel.set_grain',
          'panel': _id,
          'angle_deg': v.roundToDouble(),
        }),
      ),
      if (panel['keeps_width'] case final bool keeps)
        Row(
          children: [
            Expanded(
              child: Text(
                l.keepsWidth,
                style: ts(fontSize: 13, color: Tokens.of(context).text),
              ),
            ),
            Switch(
              key: const Key('keeps-width'),
              value: keeps,
              onChanged: (on) => run({
                'type': 'garment.grade',
                'garment': panel['garment'],
                'panels': [_id],
                'keep': [if (on) _id],
                'replace': true,
              }),
            ),
          ],
        ),
      if (query({'type': 'flounce.get', 'panel': _id})
          case final Map<String, dynamic> flounce) ...[
        const SizedBox(height: Space.m),
        _FlounceCard(flounce: flounce, run: run),
      ],
      if (query({'type': 'strap.get', 'panel': _id})
          case final Map<String, dynamic> strap) ...[
        const SizedBox(height: Space.m),
        _StrapCard(strap: strap, run: run),
      ],
      // With an edge picked, the action bar says it of its seam.
      if (edge == null)
        _PieceLayer(pieces: [panel], panels: panels, seams: seams, run: run),
      if (!_follows) ...[
        const SizedBox(height: Space.m),
        _ConstraintsCard(
          constraints: constraints,
          groups: constraintGroups,
          run: run,
        ),
      ],
      const SizedBox(height: Space.m),
      _GroupTitle(l.pieceFigures),
      _ValueRow(
        label: l.area,
        value: context.measure(
          Quantity.m2,
          (panel['area_mm2'] as num) / 1e6,
          3,
        ),
      ),
      _ValueRow(
        label: l.perimeter,
        value: context.measure(
          Quantity.cm,
          (panel['perimeter_mm'] as num) / 10,
          1,
        ),
      ),
      if (f != null) ...[
        _ValueRow(
          label: l.cutArea,
          value: context.measure(
            Quantity.m2,
            (f['cut_area_mm2'] as num) / 1e6,
            3,
          ),
        ),
        _ValueRow(
          label: l.pieceMass,
          value: '${context.number(f['mass_g'] as num, 1)} g',
        ),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final trims = _list('trim.list');
    final details = _list('detail.list');
    final hasTrims = _TrimsCard.on(trims, _id);
    final hasDetails = _DetailsCard.on(details, _id);
    final bindings = _BindingsCard.on(_list('binding.list'), _id);
    return _Tabs(
      header: _header(context),
      current: tab,
      onTab: onTab,
      // The length of the edge just picked, ready to change.
      openRow: edge == null ? null : const Key('edge-length'),
      tabs: [
        (
          id: 'piece',
          icon: Icons.dashboard_customize_outlined,
          label: l.piece,
          rows: () => _pieceRows(context),
        ),
        if (garment case final g?)
          (
            id: 'fabric',
            icon: Icons.texture_rounded,
            label: l.fabric,
            rows: () => [
              _PieceCloth(
                engine: engine,
                garment: g,
                pieces: [panel],
                panels: panels,
                run: run,
                runLive: runLive,
              ),
              if (_hasMotif(_clothOf(g, panel['cloth'] as String?))) ...[
                const SizedBox(height: Space.l),
                _PiecePrint(panel: panel, panels: panels, run: run),
              ],
              const SizedBox(height: Space.l),
              _PieceImages(
                engine: engine,
                panel: panel,
                images: images,
                picked: image,
                onPick: onImage,
                run: run,
                query: query,
              ),
            ],
          ),
        if (hasTrims || hasDetails || bindings.isNotEmpty)
          (
            id: 'details',
            icon: Icons.radio_button_checked_rounded,
            label: l.tabDetails,
            rows: () => [
              if (garment case final g? when bindings.isNotEmpty)
                _BindingsCard(
                  engine: engine,
                  bindings: bindings,
                  garment: g,
                  panels: panels,
                  run: run,
                  runLive: runLive,
                ),
              if (hasTrims) _TrimsCard(panel: _id, trims: trims, run: run),
              if (hasTrims && hasDetails) const SizedBox(height: Space.m),
              if (hasDetails)
                _DetailsCard(panel: _id, details: details, run: run),
            ],
          ),
        (
          id: 'placement',
          icon: Icons.accessibility_new_rounded,
          label: l.tabPlacement,
          rows: () => [
            _PlacementCard(
              placement: panel['placement'] as Map<String, dynamic>?,
              place: (place) =>
                  run({'type': 'panel.place', 'panel': _id, ...place}),
            ),
          ],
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
    ('neck', l.aroundNeck),
    ('head', l.aroundHead),
    ('flat', l.aroundFlat),
  ];

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final current = placement;
    final l = context.l;
    final header = _GroupTitle(l.onTheBody);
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
        _SliderRow(
          label: around.endsWith('_arm') ? l.aroundArmAngle : l.aroundAngle,
          value: angle.clamp(0, 359),
          min: 0,
          max: 359,
          unit: Quantity.degrees,
          enabled: true,
          onChanged: (v) => update(angleDeg: v),
        ),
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

/// A row whose value is typed, in the user's units, or set with a slider
/// that shows under it while it is the one being changed. The value, its
/// range and [onChanged] stay in [unit]'s own unit, rounded to what is
/// shown.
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
    this.live = true,
  });

  final String label;

  /// Null: several values, none shown.
  final double? value;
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

  /// The slider applies as it moves; else only once let go.
  final bool live;

  @override
  State<_SliderRow> createState() => _SliderRowState();
}

class _SliderRowState extends State<_SliderRow> {
  final _text = TextEditingController();
  final _focus = FocusNode();

  /// The row whose slider shows, among those around this one.
  ValueNotifier<Object?>? _open;

  /// Where the slider is while it applies only once let go.
  double? _dragged;

  /// Asked for, and not back in [_SliderRow.value] yet: Enter then leaves
  /// the field, which would ask for it twice.
  double? _asked;

  Object get _id => widget.fieldKey ?? widget.label;

  String _shown(double? v) =>
      v == null ? '' : context.fieldText(widget.unit, v, widget.digits);

  double _rounded(double v) =>
      context.region.rounded(widget.unit, v, widget.digits);

  @override
  void initState() {
    super.initState();
    // Leaving the field applies what was typed.
    _focus.addListener(() {
      if (_focus.hasFocus) {
        _open?.value = _id;
      } else {
        _submit();
      }
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _open = _Rows.of(context);
    // The units changed (or the first build).
    if (!_focus.hasFocus) _text.text = _shown(widget.value);
  }

  @override
  void didUpdateWidget(_SliderRow old) {
    super.didUpdateWidget(old);
    _asked = null;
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
    if (v == widget.value || v == _asked) return;
    _asked = v;
    widget.onChanged(v);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final open = _open;
    final at = _dragged ?? widget.value ?? widget.min;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: InkWell(
                  canRequestFocus: false,
                  onTap: open == null || !widget.enabled
                      ? null
                      : () => open.value = open.value == _id ? null : _id,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(vertical: 6),
                    child: Text(
                      widget.label,
                      style: ts(fontSize: 13, color: p.text),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: Space.s),
              SizedBox(
                width: 80,
                child: _NumberField(
                  key: widget.fieldKey,
                  controller: _text,
                  focus: _focus,
                  unit: context.unitOf(widget.unit),
                  enabled: widget.enabled,
                  hint: widget.value == null ? '…' : null,
                  onSubmitted: _submit,
                ),
              ),
            ],
          ),
          if (widget.enabled && (open == null || open.value == _id))
            SizedBox(
              height: 28,
              child: SliderTheme(
                data: SliderTheme.of(context).copyWith(
                  overlayShape: const RoundSliderOverlayShape(
                    overlayRadius: 12,
                  ),
                  thumbShape: const RoundSliderThumbShape(
                    enabledThumbRadius: 7,
                  ),
                ),
                child: Slider(
                  value: at.clamp(widget.min, widget.max),
                  min: widget.min,
                  max: widget.max,
                  onChanged: (v) {
                    final to = _rounded(v);
                    if (widget.live) return widget.onChanged(to);
                    setState(() => _dragged = to);
                    _text.text = _shown(to);
                  },
                  onChangeEnd: widget.live
                      ? null
                      : (v) {
                          setState(() => _dragged = null);
                          widget.onChanged(_rounded(v));
                        },
                ),
              ),
            ),
        ],
      ),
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

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return TextField(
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
        contentPadding: const EdgeInsets.symmetric(horizontal: 8, vertical: 7),
        border: const OutlineInputBorder(),
      ),
    );
  }
}

/// The piece's name; the pencil or a double click turns it into a field.
class _PieceName extends StatefulWidget {
  const _PieceName({required this.name, required this.onRename, this.tip});

  final String name;
  final ValueChanged<String> onRename;

  /// Of the pencil; none: that it renames the piece.
  final String? tip;

  @override
  State<_PieceName> createState() => _PieceNameState();
}

class _PieceNameState extends State<_PieceName> {
  var _editing = false;

  void _edit() => setState(() => _editing = true);

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final style = ts(fontSize: 16, fontWeight: FontWeight.w600, color: p.text);
    if (_editing) {
      return _NameField(
        name: widget.name,
        style: style,
        onDone: (name) {
          setState(() => _editing = false);
          if (name != null) widget.onRename(name);
        },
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
        _LineButton(
          key: const Key('piece-rename'),
          icon: Icons.edit_outlined,
          tip: widget.tip ?? context.l.renamePiece,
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

/// The garment picked in the list: its fabric, its look, what it takes of
/// fabric and its notes.
class _GarmentSettings extends StatefulWidget {
  const _GarmentSettings({
    super.key,
    required this.engine,
    required this.garment,
    required this.figures,
    required this.run,
    required this.runLive,
    required this.onEase,
    required this.onRefit,
    required this.tab,
    required this.onTab,
  });

  final Engine engine;
  final Map<String, dynamic> garment;

  /// `production.indicators`' garments: fabric details and totals.
  final List<Map<String, dynamic>> Function() figures;
  final ValueChanged<Map<String, Object?>> run;
  final _RunLive runLive;
  final ValueChanged<String> onEase;

  /// Alters a garment for another body.
  final ValueChanged<String> onRefit;
  final String? tab;
  final ValueChanged<String> onTab;

  @override
  State<_GarmentSettings> createState() => _GarmentSettingsState();
}

class _GarmentSettingsState extends State<_GarmentSettings> {
  /// The contrast fabric its tabs set; null: the main one.
  String? _picked;

  @override
  Widget build(BuildContext context) {
    final _GarmentSettings(
      :engine,
      :garment,
      :figures,
      :run,
      :runLive,
      :tab,
      :onTab,
    ) = widget;
    final p = Tokens.of(context);
    final l = context.l;
    final id = garment['id'] as String;
    // Gone when it was removed, or its making undone.
    final picked = _contrasts(garment).any((c) => c['id'] == _picked)
        ? _picked
        : null;
    final cloth = _clothOf(garment, picked);
    final choice = _ClothChoice(
      garment: garment,
      current: picked,
      onPick: (id) => setState(() => _picked = id),
    );
    return _Tabs(
      header: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _SettingsTitle(garment['name'] as String),
          if (garment['source'] case final String file)
            Text(
              l.garmentSource(file.split('/').last),
              style: ts(fontSize: 12, color: p.textMuted),
            ),
          const SizedBox(height: Space.s),
          SizedBox(
            width: double.infinity,
            child: OutlinedButton.icon(
              key: const Key('garment-ease'),
              onPressed: () => widget.onEase(id),
              icon: const Icon(Icons.swap_horiz_rounded, size: 18),
              label: Text(l.easeButton),
            ),
          ),
          const SizedBox(height: Space.xs),
          SizedBox(
            width: double.infinity,
            child: OutlinedButton.icon(
              key: const Key('garment-refit'),
              onPressed: () => widget.onRefit(id),
              icon: const Icon(Icons.accessibility_new_rounded, size: 18),
              label: Text(l.refitButton),
            ),
          ),
        ],
      ),
      current: tab,
      onTab: onTab,
      tabs: [
        (
          id: 'fabric',
          icon: Icons.texture_rounded,
          label: l.fabric,
          rows: () => [
            choice,
            FabricPicker(
              current: cloth['fabric'] as String? ?? 'cotton',
              onPick: (fabric) => run({
                'type': 'garment.set_fabric',
                ..._on(cloth),
                'fabric': fabric,
              }),
            ),
            const SizedBox(height: Space.s),
            _MeasuredFabric(garment: cloth, run: run),
          ],
        ),
        (
          id: 'look',
          icon: Icons.palette_outlined,
          label: l.tabLook,
          rows: () => [
            choice,
            _ClothLook(
              key: ValueKey(picked),
              engine: engine,
              cloth: cloth,
              run: run,
              runLive: runLive,
            ),
          ],
        ),
        (
          id: 'buying',
          icon: Icons.shopping_bag_outlined,
          label: l.tabBuying,
          rows: () => [
            choice,
            if (figures().where((f) => f['id'] == id).firstOrNull
                case final f?) ...[
              _FabricDetails(
                key: ValueKey(picked),
                cloth: cloth,
                figures: _clothOf(f, picked),
                run: run,
              ),
              const SizedBox(height: Space.l),
            ],
            _GarmentNotes(
              garment: id,
              notes: garment['notes'] as String? ?? '',
              run: run,
            ),
          ],
        ),
      ],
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
        _GroupTitle(l.garmentNotes),
        const SizedBox(height: Space.xs),
        TextField(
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
      ],
    );
  }
}

/// A cloth as bought (weight, width, price per metre), each
/// typed in a field, and what its pieces take of it.
class _FabricDetails extends StatefulWidget {
  const _FabricDetails({
    super.key,
    required this.cloth,
    required this.figures,
    required this.run,
  });

  /// As [_clothOf] gives it.
  final Map<String, dynamic> cloth;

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
      ..._on(widget.cloth),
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
    }) => Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: Row(
        children: [
          Expanded(
            child: Text(label, style: ts(fontSize: 13, color: p.text)),
          ),
          const SizedBox(width: Space.s),
          SizedBox(
            width: 96,
            child: _NumberField(
              key: Key(key),
              controller: c,
              focus: f,
              unit: unit,
              hint: hint,
              onSubmitted: _submit,
            ),
          ),
        ],
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(l.fabricBought),
        field(
          l.fabricWeight,
          _weight,
          _focus[0],
          'g/m²',
          'fabric-weight',
          hint: usual == null ? null : context.decimal(usual, 0),
        ),
        field(
          l.fabricWidth,
          _width,
          _focus[1],
          context.unitOf(Quantity.cm),
          'fabric-width',
        ),
        field(l.fabricPrice, _price, _focus[2], '', 'fabric-price'),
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

/// Previews of prints already drawn, by what they show (cloth, print,
/// colour), so rebuilding the inspector does not draw them again.
final _printPreviews = <String, Uint8List?>{};

/// The last one shown for each cloth and print.
final _lastPreviews = <String, Uint8List?>{};

/// Whether something is repeated over `cloth`: a print, or a lace's motif.
bool _hasMotif(Map<String, dynamic> cloth) =>
    (cloth['lace'] ?? cloth['print']) != null;

/// A cloth's print (spec 25): none, a built-in drawn in its colour,
/// or an image the user adds; one repeat's size and the angle to the
/// grainline. On a lace, its motif instead (spec 84): the flowers or an
/// image, and one repeat's size.
class _PrintPicker extends StatelessWidget {
  const _PrintPicker({
    required this.engine,
    required this.garment,
    required this.run,
    required this.still,
  });

  /// Shows the last previews rather than drawing them again: tens of
  /// milliseconds, too long for each move of a drag.
  final bool still;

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
    'floral' => l.laceFloral,
    _ => id,
  };

  String get _id => (garment['cloth'] ?? garment['id']) as String;
  bool get _isLace => garment['lace'] != null;
  Map<String, dynamic>? get _print =>
      (garment['lace'] ?? garment['print']) as Map<String, dynamic>?;

  /// One repeat of `builtin` in the cloth's colour, or of its own
  /// print; null when there is none or it cannot be read.
  Uint8List? _preview(String? builtin) {
    final key = [
      _id,
      builtin ?? jsonEncode(_print?['source']),
      garment['color'],
      garment['fabric'],
    ].join('|');
    final what = '$_id|$builtin';
    if (still) return _lastPreviews[what];
    if (_printPreviews.length > 64) _printPreviews.clear();
    return _lastPreviews[what] = _printPreviews.putIfAbsent(key, () {
      try {
        final png = engine.printPreview(
          garment: garment['id'] as String,
          cloth: garment['cloth'] as String?,
          builtin: builtin,
        );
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
      'type': _isLace ? 'garment.set_lace' : 'garment.set_print',
      ..._on(garment),
      _isLace ? 'motif' : 'print': source ?? now?['source'],
      if (width != null)
        'width_mm': width
      else if (keepSize && now?['width_mm'] != null)
        'width_mm': now!['width_mm'],
      if (keepSize && now?['height_mm'] != null && width == null)
        'height_mm': now!['height_mm'],
      if (!_isLace)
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
    // Seen through a lace: tells a white one and a black one apart.
    final behind = _isLace ? const Color(0xFF8A8A8A) : Colors.transparent;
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
          child: ClipOval(
            child: ColoredBox(color: behind, child: child),
          ),
        ),
      ),
    );
    final tile = print == null ? null : _preview(null);
    final width = (print?['width_mm'] as num?)?.toDouble() ?? 20;
    final angle = (print?['angle_deg'] as num?)?.toDouble() ?? 0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(
          _isLace ? l.laceTitle : l.printTitle,
          tip: _isLace ? l.laceHint : l.printHint,
        ),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          children: [
            if (!_isLace)
              swatch(
                key: const ValueKey('print-none'),
                tip: l.printNone,
                on: print == null,
                onTap: () =>
                    run({'type': 'garment.remove_print', ..._on(garment)}),
                child: Icon(Icons.block_rounded, size: 18, color: p.textMuted),
              ),
            for (final b in _isLace ? const ['floral'] : builtins)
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
                color: _isLace ? Colors.white : p.textMuted,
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
                  color: behind,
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
          if (!_isLace)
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

/// A cloth's relief (spec 40): its fabric's weave, another weave,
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

  static const weaves = [
    'plain',
    'twill',
    'satin',
    'knit',
    'corduroy',
    'fine_grain',
    'pebbled',
  ];

  static String _name(L l, String id) => switch (id) {
    'plain' => l.reliefPlain,
    'twill' => l.reliefTwill,
    'satin' => l.reliefSatin,
    'knit' => l.reliefKnit,
    'corduroy' => l.reliefCorduroy,
    'fine_grain' => l.reliefFineGrain,
    'pebbled' => l.reliefPebbled,
    _ => id,
  };

  Map<String, dynamic> get _relief =>
      garment['relief'] as Map<String, dynamic>? ?? const {};
  bool get _own => garment['own_relief'] as bool? ?? false;

  /// The weave the garment's fabric shows on its own.
  static String _fabricWeave(String fabric) => switch (fabric) {
    'denim' || 'wool' || 'gabardine' => 'twill',
    'jersey' || 'sweatshirting' || 'stretch_knit' => 'knit',
    'silk' || 'satin' || 'brocade' => 'satin',
    'corduroy' => 'corduroy',
    'lambskin' || 'suede' || 'imitation_leather' => 'fine_grain',
    'cowhide' => 'pebbled',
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
      ..._on(garment),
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
        _GroupTitle(l.reliefTitle, tip: l.reliefHint),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: 6,
          runSpacing: 6,
          children: [
            chip(
              'fabric',
              l.reliefFabric(
                garment['fabric'] == 'patent'
                    ? l.reliefNone
                    : _name(l, fabricWeave),
              ),
              !_own,
              () => run({'type': 'garment.remove_relief', ..._on(garment)}),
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
  const _PiecePrint({
    required this.panel,
    required this.panels,
    required this.run,
  });

  /// As `panel.get` returns it.
  final Map<String, dynamic> panel;

  /// All the project's (`panel.list`).
  final List<dynamic> panels;
  final ValueChanged<Map<String, Object?>> run;

  String _nameOf(String id) {
    final named = panels.where((p) => p['id'] == id).firstOrNull;
    return '${named?['name'] ?? id}';
  }

  @override
  Widget build(BuildContext context) {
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
        _GroupTitle(l.piecePrint),
        const SizedBox(height: Space.s),
        // It is shifted as the piece it follows wants.
        if (print['follows'] case final Map follows)
          _PrintFollows(
            panel: panel['id'] as String,
            to: _nameOf(follows['panel'] as String),
            run: run,
          )
        else ...[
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
        ],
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
      if ((z['panels'] as List).contains(panel)) z,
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
                if (z['above'] case final above?)
                  IconButton(
                    key: ValueKey('zipper-join-${z['id']}'),
                    tooltip: l.zipperJoin,
                    visualDensity: VisualDensity.compact,
                    icon: const Icon(Icons.link_rounded, size: 16),
                    onPressed: () => run({
                      'type': 'zipper.join',
                      'zippers': [z['id'], above],
                    }),
                  ),
                remove({'type': 'zipper.remove', 'zipper': z['id']}),
              ],
            ),
            for (final mm in unevenSeams(z))
              Text(
                l.zipperUneven(context.measure(Quantity.mm, mm)),
                style: ts(fontSize: 12.5, height: 1.4, color: p.textMuted),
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

/// How far apart seams that should meet at a zipper are, those over 2 mm.
Iterable<num> unevenSeams(Map<String, dynamic> zipper) => [
  for (final c in zipper['crosses'] as List)
    if (c['apart_mm'] as num > 2) c['apart_mm'] as num,
];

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

  /// The hoops that run through `panel`.
  static List<Map<String, dynamic>> _hoops(
    Map<String, dynamic> d,
    String panel,
  ) => [
    for (final h in (d['hoops'] as List? ?? const []))
      if ((h['panels'] as List).contains(panel)) h as Map<String, dynamic>,
  ];

  /// Whether `panel` has any detail.
  static bool on(Map<String, dynamic> d, String panel) =>
      _elastics(d, panel).isNotEmpty ||
      _of(d, 'topstitches', panel).isNotEmpty ||
      _of(d, 'bones', panel).isNotEmpty ||
      _hoops(d, panel).isNotEmpty ||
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
          for (final b in _of(details, 'bones', panel))
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.detailBone(
                      b['material'] == 'steel' ? l.boneSteel : l.bonePlastic,
                      context.measure(
                        Quantity.cm,
                        (b['length_mm'] as num? ?? 0) / 10,
                        1,
                      ),
                    ),
                    style: label,
                  ),
                ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () =>
                      run({'type': 'bone.remove', 'bone': b['id']}),
                ),
              ],
            ),
          for (final h in _hoops(details, panel))
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.detailHoop(
                      h['material'] == 'tape' ? l.hoopTape : l.boneSteel,
                      context.measure(
                        Quantity.cm,
                        (h['length_mm'] as num? ?? 0) / 10,
                        1,
                      ),
                    ),
                    style: label,
                  ),
                ),
                if (h['closed'] == false)
                  Tooltip(
                    message: l.hoopOpen,
                    child: Icon(
                      Icons.warning_amber_rounded,
                      size: 16,
                      color: p.danger,
                    ),
                  ),
                IconButton(
                  tooltip: l.trimRemove,
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close_rounded, size: 16),
                  onPressed: () =>
                      run({'type': 'hoop.remove', 'hoop': h['id']}),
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
    final sewn = [
      for (final s in seams)
        if (s['a']['edge'] == id || s['b']['edge'] == id) s,
    ];
    String other(dynamic seam) {
      final side = seam['a']['edge'] == id ? seam['b'] : seam['a'];
      return '${side['panel_name'] ?? side['panel']}';
    }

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
              sewn.isEmpty
                  ? l.edgeOpen
                  : [
                      for (final seam in sewn)
                        l.edgeSewn(
                          other(seam),
                          context.measure(
                            Quantity.mm,
                            seam['mismatch_mm'] as num,
                            1,
                          ),
                        ),
                    ].join('\n'),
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
          for (final seam in sewn) ...[
            if (sewn.length > 1) ...[
              const SizedBox(height: Space.s),
              _GroupTitle(other(seam)),
            ],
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
            if (seam['gathered'] != true && (seam['mismatch_mm'] as num) >= 0.5)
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
class _SizeRange extends StatefulWidget {
  const _SizeRange({
    required this.grading,
    required this.garments,
    required this.run,
    required this.query,
    required this.showOnBoard,
    required this.onShowOnBoard,
  });

  /// As `project.summary` gives it: `sizes`, `base`, `shown`, `ungraded`;
  /// or null.
  final Map<String, dynamic>? grading;

  /// The project's garments, as `project.summary` lists them.
  final List<dynamic> garments;
  final ValueChanged<Map<String, Object?>> run;
  final dynamic Function(Map<String, Object?>) query;

  /// Whether the board shows the other sizes' outlines around each piece.
  final bool showOnBoard;
  final ValueChanged<bool> onShowOnBoard;

  @override
  State<_SizeRange> createState() => _SizeRangeState();
}

class _SizeRangeState extends State<_SizeRange> {
  /// What came of the garments just graded here.
  String? _outcome;

  /// The built-in chart [sizes] come from: the one dressing the body if
  /// it has them all (women's and men's share 44 to 56), else the first
  /// that does; none for a range of the user's own.
  String? _chartOf(List<String> sizes) {
    final charts =
        (widget.query({'type': 'grading.charts'}) as List<dynamic>?) ?? [];
    bool all(dynamic c) =>
        sizes.every((s) => (c['sizes'] as List).any((x) => x['name'] == s));
    final fits = charts.where(all).toList();
    final c =
        fits.where((c) => c['nearest'] != null).firstOrNull ?? fits.firstOrNull;
    return c?['chart'] as String?;
  }

  Future<void> _pick(BuildContext context) async {
    final charts = widget.query({'type': 'grading.charts'}) as List<dynamic>?;
    if (charts == null) return;
    final step = await showAppDialog<Map<String, Object?>>(
      context: context,
      builder: (_) => _SizeChartDialog(charts: charts, current: widget.grading),
    );
    if (step != null) widget.run(step);
  }

  /// Grade every garment that has no grade, and say what came of it.
  void _grade(List<dynamic> garments) {
    for (final g in garments) {
      widget.run({'type': 'garment.grade', 'garment': g['id']});
    }
    final l = context.l;
    final check = widget.query({'type': 'grading.check'});
    final panels = widget.query({'type': 'panel.list'});
    if (check is! Map || panels is! List) return;
    final asked = {for (final g in garments) g['id']}
      ..removeAll(check['ungraded'] as List);
    if (asked.isEmpty) return;
    final pieces = {
      for (final x in panels)
        if (asked.contains(x['garment'])) x['id'],
    };
    int among(String list) =>
        (check[list] as List).where(pieces.contains).length;
    final (kept, out) = (among('kept'), among('left_out'));
    final open = [
      for (final s in check['sizes'] as List)
        if ((s['seams'] as List).isNotEmpty) s['name'] as String,
    ];
    setState(() {
      _outcome = [
        l.sizesGraded(pieces.length - kept - out),
        if (kept > 0) l.sizesKept(kept),
        if (out > 0) l.sizesLeftOut(out),
        if (open.isNotEmpty) l.sizesSeamsOff(open.join(', ')),
      ].join(' ');
    });
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final g = widget.grading;
    final run = widget.run;
    if (g == null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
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
    final ungraded = [
      for (final x in widget.garments)
        if ((g['ungraded'] as List).contains(x['id'])) x,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (ungraded.isNotEmpty) ...[
          Text(
            l.sizesUngraded(
              ungraded.length,
              [for (final x in ungraded) x['name']].join(', '),
            ),
            key: const Key('sizes-ungraded'),
            style: ts(fontSize: 12.5, height: 1.45, color: p.danger),
          ),
          const SizedBox(height: Space.s),
          OutlinedButton.icon(
            key: const Key('sizes-grade'),
            onPressed: () => _grade(ungraded),
            icon: const Icon(Icons.open_in_full_rounded, size: 18),
            label: Text(l.sizesGrade),
          ),
          const SizedBox(height: Space.m),
        ] else if (_outcome case final outcome?) ...[
          Text(
            outcome,
            key: const Key('sizes-graded'),
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
          const SizedBox(height: Space.m),
        ],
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
              value: widget.showOnBoard,
              onChanged: widget.onShowOnBoard,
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
    return AppDialog(
      title: l.sizes,
      width: 440,
      content: Column(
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
              Expanded(child: pick(l.sizeFrom, _from, names, (v) => _from = v)),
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

/// An edge to drag, between two parts of the window. A double click puts
/// it back where it was at first.
class _DragEdge extends StatefulWidget {
  const _DragEdge({
    super.key,
    required this.axis,
    required this.thickness,
    required this.start,
    required this.onMove,
    required this.onDone,
    required this.onReset,
    this.line = false,
  });

  /// The way it moves.
  final Axis axis;
  final double thickness;

  /// The size it sets, as a drag starts; [onMove] gets it back with how
  /// far the pointer went since.
  final double Function() start;
  final void Function(double from, double by) onMove;
  final VoidCallback onDone;
  final VoidCallback onReset;

  /// It is drawn as a line; else it shows only under the pointer.
  final bool line;

  @override
  State<_DragEdge> createState() => _DragEdgeState();
}

class _DragEdgeState extends State<_DragEdge> {
  bool _hover = false;

  /// The size and the pointer's place as the drag started.
  (double, double)? _from;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final w = widget;
    final across = w.axis == Axis.horizontal;
    double at(Offset o) => across ? o.dx : o.dy;
    void start(DragStartDetails d) =>
        setState(() => _from = (w.start(), at(d.globalPosition)));
    void move(DragUpdateDetails d) {
      if (_from case (final size, final pointer)) {
        w.onMove(size, at(d.globalPosition) - pointer);
      }
    }

    void end([DragEndDetails? _]) {
      if (_from == null) return;
      setState(() => _from = null);
      w.onDone();
    }

    final lit = _hover || _from != null;
    return MouseRegion(
      cursor: across
          ? SystemMouseCursors.resizeLeftRight
          : SystemMouseCursors.resizeUpDown,
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        // From where it is pressed, not from where the drag is recognized.
        dragStartBehavior: DragStartBehavior.down,
        onDoubleTap: w.onReset,
        onHorizontalDragStart: across ? start : null,
        onHorizontalDragUpdate: across ? move : null,
        onHorizontalDragEnd: across ? end : null,
        onHorizontalDragCancel: across ? end : null,
        onVerticalDragStart: across ? null : start,
        onVerticalDragUpdate: across ? null : move,
        onVerticalDragEnd: across ? null : end,
        onVerticalDragCancel: across ? null : end,
        child: SizedBox(
          width: across ? w.thickness : null,
          height: across ? null : w.thickness,
          child: Center(
            child: Container(
              width: across ? 2 : null,
              height: across ? null : (lit ? 2 : 1),
              color: lit
                  ? p.accent
                  : w.line
                  ? p.border
                  : Colors.transparent,
            ),
          ),
        ),
      ),
    );
  }
}

/// A strap's values, set again in place with its pair (spec 69).
class _StrapCard extends StatelessWidget {
  const _StrapCard({required this.strap, required this.run});

  /// `strap.get`'s answer.
  final Map<String, dynamic> strap;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final panels = strap['panels'] as List;
    Widget row(String key, String label, double max, double typedMin) =>
        _SliderRow(
          fieldKey: Key('strap-$key'),
          label: label,
          value: (strap[key] as num).toDouble() / 10,
          min: typedMin,
          max: max,
          typedMax: key == 'length_mm' ? 200 : null,
          digits: 1,
          unit: Quantity.cm,
          enabled: true,
          live: false,
          onChanged: (v) =>
              run({'type': 'strap.set', 'panels': panels, key: v * 10}),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(
          panels.length > 1 ? l.strapPair : l.strapTitle,
          tip: l.strapHint,
        ),
        row('width_mm', l.strapWidth, 10, 0.3),
        row('back_width_mm', l.strapBackWidth, 10, 0.3),
        row('length_mm', l.strapLength, 80, 2),
        Align(
          alignment: Alignment.centerLeft,
          child: Tooltip(
            message: l.strapOnBodyTip,
            child: TextButton(
              key: const Key('strap-on-body'),
              onPressed: () =>
                  run({'type': 'strap.set', 'panels': panels, 'on_body': true}),
              child: Text(l.strapOnBody),
            ),
          ),
        ),
      ],
    );
  }
}

/// A flounce's values, set again in place with the flounces made with it
/// (spec 69).
class _FlounceCard extends StatelessWidget {
  const _FlounceCard({required this.flounce, required this.run});

  /// `flounce.get`'s answer.
  final Map<String, dynamic> flounce;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final panels = flounce['panels'] as List;
    void set(String key, double value) =>
        run({'type': 'flounce.set', 'panels': panels, key: value});
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(
          panels.length > 1 ? l.flounceTogether(panels.length) : l.flounceTitle,
          tip: l.flounceHint,
        ),
        _SliderRow(
          fieldKey: const Key('flounce-depth'),
          label: l.flounceDepth,
          value: (flounce['depth_mm'] as num).toDouble() / 10,
          min: 2,
          max: 60,
          typedMax: 100,
          digits: 1,
          unit: Quantity.cm,
          enabled: true,
          live: false,
          onChanged: (v) => set('depth_mm', v * 10),
        ),
        if (flounce['kind'] == 'circular')
          _SliderRow(
            fieldKey: const Key('flounce-flare'),
            label: l.flounceFlare,
            value: (flounce['sweep_deg'] as num).toDouble(),
            min: 90,
            max: 360,
            unit: Quantity.degrees,
            enabled: true,
            live: false,
            onChanged: (v) => set('sweep_deg', v),
          )
        else
          _SliderRow(
            fieldKey: const Key('flounce-fullness'),
            label: l.flounceFullness,
            value: (flounce['ratio'] as num).toDouble() * 100,
            min: 100,
            max: 300,
            unit: Quantity.percent,
            enabled: true,
            live: false,
            onChanged: (v) => set('ratio', v / 100),
          ),
      ],
    );
  }
}
