// Picking from a tool's dialog (spec 71): what the tool asks for, what is
// picked, and the buttons that show it over the dialog's values.

part of 'shell.dart';

/// One thing a tool asks for.
class _Ask {
  const _Ask(this.label, this.kind, {this.several = false, this.first});

  final String label;
  final PickKind kind;
  final bool several;

  /// What was picked before the dialog opened.
  final List<Pick>? first;
}

/// What a tool's dialog picks: the views' clicks go to the active button's
/// things. The selection is not touched, so cancelling finds it as it was.
class _Picking extends ChangeNotifier {
  _Picking({
    required this.engine,
    required this.asks,
    required this.said,
    this.alone,
  }) : _picked = [
         for (final ask in asks) [...?ask.first],
       ] {
    final missing = _picked.indexWhere((picks) => picks.isEmpty);
    _active = missing < 0 ? 0 : missing;
    _show();
  }

  final Engine engine;
  final List<_Ask> asks;

  /// An error in the user's words.
  final String Function(ApiError) said;

  /// The step that makes the tool's thing on `pick` alone, with values that
  /// ask the least of it: refused, `pick` can never be taken.
  final Map<String, Object?> Function(Pick pick)? alone;

  final List<List<Pick>> _picked;
  late int _active;
  String? _pointed;

  /// Where the pointer last was, asked about once a frame.
  (int, double, double)? _pointer;
  bool _closed = false;

  /// Why the last click picked nothing.
  String? get refused => _refused;
  String? _refused;

  /// The last step checked, and why it is refused.
  (String, String?)? _checked;

  int get active => _active;
  List<Pick> of(int ask) => _picked[ask];

  /// What the first button picked.
  List<Pick> get picks => _picked.first;
  List<String> get ids => [for (final p in picks) p.id];
  bool get complete => _picked.every((picks) => picks.isNotEmpty);

  void activate(int ask) {
    _active = ask;
    _changed();
  }

  void empty(int ask) {
    _picked[ask].clear();
    activate(ask);
  }

  void click(int view, double x, double y) {
    final ask = asks[_active];
    final mine = _picked[_active];
    final pick = _at(view, x, y);
    if (pick == null) return _changed();
    final had = mine.indexWhere((p) => p.id == pick.id);
    if (had >= 0 && ask.kind != PickKind.spot) {
      mine.removeAt(had);
      return _changed();
    }
    if (alone case final alone?) {
      if (_try(alone(pick)) case final reason?) {
        _changed();
        _refused = reason;
        return;
      }
    }
    if (!ask.several) mine.clear();
    mine.add(pick);
    final missing = _picked.indexWhere((picks) => picks.isEmpty);
    if (missing >= 0 && !ask.several) _active = missing;
    _changed();
  }

  void hover(int view, double x, double y) {
    final waiting = _pointer != null;
    _pointer = (view, x, y);
    if (waiting) return;
    WidgetsBinding.instance.scheduleFrameCallback((_) {
      final at = _pointer;
      _pointer = null;
      if (at == null || _closed) return;
      _point(_at(at.$1, at.$2, at.$3)?.id);
    });
  }

  void leave() {
    _pointer = null;
    _point(null);
  }

  /// What was picked and is no more (an agent works on the project) goes.
  void prune() {
    try {
      for (final picks in _picked) {
        final left = [
          for (final p in picks)
            if (engine.pickOf(id: p.id) case final now?)
              Pick(
                id: p.id,
                piece: now.piece,
                atMm: p.atMm,
                lengthMm: now.lengthMm,
              ),
        ];
        picks
          ..clear()
          ..addAll(left);
      }
    } on ApiError {
      return;
    }
    _checked = null;
    _changed();
  }

  /// Why `step` would be refused; null: it would not.
  String? problem(Map<String, Object?> step) {
    final json = jsonEncode(step);
    if (_checked case (final last, final why) when last == json) return why;
    final why = _try(step);
    _checked = (json, why);
    return why;
  }

  String? _try(Map<String, Object?> step) {
    try {
      engine.run(stepJson: jsonEncode({'type': 'try', 'step': step}));
      return null;
    } on ApiError catch (e) {
      return said(e);
    }
  }

  Pick? _at(int view, double x, double y) {
    try {
      return engine.pickAt(view: view, x: x, y: y, what: asks[_active].kind);
    } on ApiError {
      return null;
    }
  }

  void _point(String? id) {
    if (id == _pointed) return;
    _pointed = id;
    _show();
  }

  void _changed() {
    _refused = null;
    _show();
    notifyListeners();
  }

  /// The views light up what is picked and pointed at.
  void _show() {
    List<String> lit(PickKind kind, {required bool active}) => [
      for (final (i, ask) in asks.indexed)
        if (ask.kind == kind && (i == _active) == active)
          for (final p in _picked[i]) p.id,
    ];
    engine.showPicks(
      picks: Picks(
        edges: lit(PickKind.edge, active: true),
        pieces: lit(PickKind.piece, active: true),
        paler: lit(PickKind.piece, active: false),
        pointed: _pointed,
      ),
    );
  }

  /// The places picked on the board (mm), the active button's marked.
  Iterable<(Offset, bool)> get spots sync* {
    for (final (i, ask) in asks.indexed) {
      if (ask.kind != PickKind.spot) continue;
      for (final p in _picked[i]) {
        final at = engine.alongEdge(edge: p.id, atMm: p.atMm);
        if (at != null) yield (Offset(at[0], at[1]), i == _active);
      }
    }
  }

  /// Outlines drawn on the board over the pattern (mm).
  List<List<Offset>> get outlines => const [];

  @override
  void dispose() {
    _closed = true;
    engine.showPicks();
    super.dispose();
  }
}

/// A dialog's picking buttons, one per thing asked, and under them why the
/// last click or the whole is refused.
class _PickButtons extends StatelessWidget {
  const _PickButtons({required this.picking, required this.problem});

  final _Picking picking;

  /// Why what is picked cannot be used as it is.
  final String? problem;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final why = picking.refused ?? problem;
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.l),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (i, ask) in picking.asks.indexed) ...[
            if (i > 0) const SizedBox(height: Space.s),
            _button(context, p, i, ask),
          ],
          if (why != null)
            Padding(
              padding: const EdgeInsets.only(top: Space.s),
              child: Text(
                why,
                key: const Key('pick-problem'),
                style: ts(fontSize: 12.5, height: 1.4, color: p.danger),
              ),
            ),
        ],
      ),
    );
  }

  Widget _button(BuildContext context, Palette p, int i, _Ask ask) {
    final l = context.l;
    final count = picking.of(i).length;
    final active = i == picking.active;
    final text = switch (ask.kind) {
      _ when count > 0 =>
        ask.kind == PickKind.piece
            ? l.pickedPieces(count)
            : l.pickedEdges(count),
      PickKind.edge => ask.several ? l.pickEdges : l.pickEdge,
      PickKind.piece => ask.several ? l.pickPieces : l.pickPiece,
      PickKind.spot => l.pickSpot,
    };
    return Row(
      children: [
        SizedBox(width: 90, child: Text(ask.label)),
        Expanded(
          child: OutlinedButton(
            key: Key('pick-$i'),
            style: OutlinedButton.styleFrom(
              foregroundColor: active ? p.accent : p.textMuted,
              side: BorderSide(
                color: active ? p.accent : p.border,
                width: active ? 1.5 : 1,
              ),
              padding: const EdgeInsets.symmetric(horizontal: Space.m),
              alignment: Alignment.centerLeft,
            ),
            onPressed: () => picking.activate(i),
            child: Text(text),
          ),
        ),
        if (count > 0)
          IconButton(
            key: Key('pick-empty-$i'),
            tooltip: l.pickClear,
            visualDensity: VisualDensity.compact,
            icon: Icon(Icons.close_rounded, size: 16, color: p.textMuted),
            onPressed: () => picking.empty(i),
          ),
      ],
    );
  }
}

extension _Tools on _ShellState {
  /// Open a tool's dialog, whose answer is the step it makes, and run it.
  /// What it was made on is then selected; its output, null when cancelled.
  Future<dynamic> _useTool(
    _Picking picking,
    WidgetBuilder dialog, {
    bool select = true,
  }) async {
    final step = await _askTool(picking, dialog);
    if (step == null || !mounted) return null;
    final out = _run(step);
    if (out != null && select) {
      _guard(
        () => picking.asks.first.kind == PickKind.piece
            ? widget.engine.select(
                panels: [
                  for (final id in picking.ids)
                    if (widget.engine.pickOf(id: id) != null) id,
                ],
              )
            : widget.engine.selectEdges(edges: picking.ids),
      );
    }
    _refresh();
    return out;
  }

  /// [_useTool] for a dialog of numbers and choices: `step` is what they
  /// make on what is picked.
  Future<dynamic> _useNumbers(
    _Picking picking, {
    required String title,
    List<_Field> Function()? fields,
    List<String> choices = const [],
    int choice = 0,
    String? hint,
    String Function(List<double> values, int choice)? result,
    String? confirm,
    bool select = true,
    required Map<String, Object?> Function(List<double> values, int choice)
    step,
  }) => _useTool(
    picking,
    select: select,
    (_) => _NumbersDialog(
      title: title,
      fields: fields ?? () => const [],
      choices: choices,
      choice: choice,
      hint: hint,
      result: result,
      confirm: confirm,
      picking: picking,
      step: step,
    ),
  );

  _Picking _pickingOf(
    List<_Ask> asks, {
    Map<String, Object?> Function(Pick pick)? alone,
  }) => _Picking(
    engine: widget.engine,
    asks: asks,
    said: context.error,
    alone: alone,
  );

  /// The picking of a tool that takes edges, those selected in it.
  _Picking _pickEdges({
    bool several = true,
    List<Pick>? first,
    required Map<String, Object?> Function(Pick edge) alone,
  }) => _pickingOf([
    _Ask(
      several ? context.l.pickedEdgesLabel : context.l.pickedEdgeLabel,
      PickKind.edge,
      several: several,
      first: first ?? _asPicks(_edges.take(several ? _edges.length : 1)),
    ),
  ], alone: alone);

  /// The picking of a tool that takes pieces, those selected in it.
  _Picking _pickPieces(Map<String, Object?> Function(Pick piece) alone) =>
      _pickingOf([
        _Ask(
          context.l.pickedPiecesLabel,
          PickKind.piece,
          several: true,
          first: _asPicks(_selection),
        ),
      ], alone: alone);

  List<Pick> _asPicks(Iterable<String> ids) => [
    for (final id in ids) ?_guard<Pick?>(() => widget.engine.pickOf(id: id)),
  ];

  /// Several commands as one undo step, one alone as itself.
  Map<String, Object?> _together(List<Map<String, Object?>> commands) =>
      commands.length == 1
      ? commands.first
      : {
          'type': 'batch',
          'label': commands.first['type'],
          'commands': commands,
        };

  /// Sew an elastic along edges, its relaxed length and width asked.
  Future<void> _addElastic() async {
    final l = context.l;
    Map<String, Object?> on(String edge, double ratio, double width) => {
      'type': 'elastic.add',
      'side': {'edge': edge},
      'ratio': ratio / 100,
      'width_mm': width,
    };
    final picking = _pickEdges(alone: (e) => on(e.id, 75, 10));
    await _useNumbers(
      picking,
      title: l.elasticTitle,
      fields: () => [
        (l.elasticRatio, Quantity.percent, 75),
        (l.elasticWidth, Quantity.mm, 10),
      ],
      step: (v, _) =>
          _together([for (final e in picking.ids) on(e, v[0], v[1])]),
    );
  }

  /// Add a flounce to edges (spec 69): gathered or circular, its depth
  /// suggested from the edges, its fullness and flare as last time.
  Future<void> _addFlounce() async {
    final l = context.l;
    final last = _lastFlounce;
    final picking = _pickEdges(
      alone: (e) => {
        'type': 'flounce.add',
        'sides': [
          {'edge': e.id},
        ],
      },
    );
    var used = last;
    final out = await _useNumbers(
      picking,
      title: l.flounceTitle,
      fields: () => [
        (l.flounceDepth, Quantity.cm, _flounceDepthCm(picking.ids)),
        (l.flounceFullness, Quantity.percent, last.fullness),
        (l.flounceFlare, Quantity.degrees, last.flare),
      ],
      choices: [l.flounceGathered, l.flounceCircular],
      choice: last.kind,
      hint: l.flounceHint,
      step: (v, kind) {
        final [depth, fullness, flare] = v;
        used = (kind: kind, fullness: fullness, flare: flare);
        return {
          'type': 'flounce.add',
          'sides': [
            for (final e in picking.ids) {'edge': e},
          ],
          'kind': kind == 1 ? 'circular' : 'straight',
          'depth_mm': depth * 10,
          if (kind == 1) 'sweep_deg': flare else 'ratio': fullness / 100,
        };
      },
    );
    if (out != null) _lastFlounce = used;
  }

  /// Bind edges with a bias strip (spec 69), its cloth and values asked.
  Future<void> _addBinding() async {
    final picking = _pickEdges(
      alone: (e) => {
        'type': 'binding.add',
        'sides': [
          {'edge': e.id},
        ],
        'follow': false,
      },
    );
    final garments = ((_summary['garments'] as List?) ?? const [])
        .cast<Map<String, dynamic>>();
    await _useTool(
      picking,
      (_) => _BindingDialog(
        picking: picking,
        garments: garments,
        pieceOf: (panel) =>
            _run({'type': 'panel.get', 'panel': panel})
                as Map<String, dynamic>?,
      ),
    );
  }

  /// A zipper between two sides of one or more edges each (spec 76), those
  /// selected in it: two are one a side. Its bottom stop is at the lower
  /// end on the board, or the upper one.
  Future<void> _addZipper() async {
    final l = context.l;
    final selected = _asPicks(_edges);
    final facing = selected.length == 2;
    final picking = _pickingOf([
      _Ask(
        l.zipperSide,
        PickKind.edge,
        several: true,
        first: facing ? [selected.first] : selected,
      ),
      _Ask(
        l.zipperOtherSide,
        PickKind.edge,
        several: true,
        first: facing ? [selected.last] : null,
      ),
    ]);
    final out = await _useNumbers(
      picking,
      title: l.toolZipper,
      choices: [l.zipperBottomLow, l.zipperBottomHigh],
      hint: l.zipperHint,
      confirm: l.bindingAdd,
      step: (_, from) => {
        'type': 'zipper.add',
        'a': _zipperSide(picking.of(0), fromTop: from == 1),
        'b': _zipperSide(picking.of(1), fromTop: from == 1),
      },
    );
    if (out == null || !mounted) return;
    final id = (out['created'] as List).first;
    final trims = _run({'type': 'trim.list'}) as Map<String, dynamic>?;
    _toast(
      [
        l.toastZipperAdded,
        for (final z in trims?['zippers'] as List? ?? const [])
          if (z['id'] == id)
            for (final mm in unevenSeams(z as Map<String, dynamic>))
              l.zipperUneven(context.measure(Quantity.mm, mm)),
      ].join(' '),
    );
  }

  /// A zipper's side on `edges`, the one its bottom stop is on first: the
  /// lowest on the board, or the highest.
  List<Map<String, Object?>> _zipperSide(
    List<Pick> edges, {
    required bool fromTop,
  }) {
    final up = fromTop ? -1 : 1;
    double height(Pick e, double atMm) =>
        up * (widget.engine.alongEdge(edge: e.id, atMm: atMm)?[1] ?? 0);
    final ends = [
      for (final e in edges) (e, height(e, 0), height(e, e.lengthMm)),
    ]..sort((a, b) => min(a.$2, a.$3).compareTo(min(b.$2, b.$3)));
    return [
      for (final (i, (e, start, end)) in ends.indexed)
        // The others go on from it, whichever way that is.
        {'edge': e.id, if (i == 0) 'reversed': start > end},
    ];
  }

  /// A strap from a point of the front's edge to one of the back's: from
  /// where the edge picked was clicked. The strap, or the pair, is then
  /// selected.
  Future<void> _addStrap() async {
    final l = context.l;
    final picking = _pickingOf([
      _Ask(l.strapFront, PickKind.spot, first: [?_pressedSpot()]),
      _Ask(l.strapBack, PickKind.spot),
    ]);
    Map<String, Object?> end(int i) => {
      'edge': picking.of(i).first.id,
      'at_mm': picking.of(i).first.atMm,
    };
    final out = await _useNumbers(
      picking,
      title: l.strapTitle,
      fields: () => [
        (l.strapWidth, Quantity.cm, 1),
        (l.strapBackWidth, Quantity.cm, 1),
      ],
      hint: l.strapDialogHint,
      confirm: l.bindingAdd,
      select: false,
      step: (v, _) => {
        'type': 'strap.add',
        'front': end(0),
        'back': end(1),
        'width_mm': v[0] * 10,
        'back_width_mm': v[1] * 10,
      },
    );
    if (out != null) _selectPieces([(out['created'] as List).first as String]);
  }

  /// Where the edge picked was clicked; its middle, picked otherwise.
  Pick? _pressedSpot() {
    final edge = _asPicks(_edges.take(1)).firstOrNull;
    if (edge == null) return null;
    final spot = switch (_pressed) {
      (final mm, final k) => _spot(mm, k),
      null => null,
    };
    return _placeOn(
      edge,
      spot?.edge == edge.id ? spot!.offsetMm : edge.lengthMm / 2,
    );
  }

  Pick _placeOn(Pick edge, double atMm) =>
      Pick(id: edge.id, piece: edge.piece, atMm: atMm, lengthMm: edge.lengthMm);

  /// Join a piece with another (`union`), or cut that one out of it
  /// (`difference`).
  Future<void> _combine(String op) async {
    final l = context.l;
    final title = op == 'union' ? l.join : l.cutOut;
    List<Pick> selected(int i) => _asPicks(_selection.skip(i).take(1));
    final picking = _pickingOf([
      _Ask(l.pieceKept, PickKind.piece, first: selected(0)),
      _Ask(l.pieceOther, PickKind.piece, first: selected(1)),
    ]);
    await _useNumbers(
      picking,
      title: title,
      hint: op == 'union' ? l.barJoinHint : l.barCutOutHint,
      confirm: title,
      step: (_, _) => {
        'type': 'panel.boolean',
        'panel': picking.of(0).first.id,
        'with': picking.of(1).first.id,
        'op': op,
      },
    );
  }

  /// Fuse an interfacing on whole pieces, or in a band inside edges (its
  /// width asked); its weight picked.
  Future<void> _interface({required bool band}) async {
    final l = context.l;
    Map<String, Object?> bandOn(String piece, List<String> edges, double cm) =>
        {
          'type': 'interfacing.add',
          'panel': piece,
          'area': {'kind': 'band', 'edges': edges, 'width_mm': cm * 10},
        };
    final picking = band
        ? _pickEdges(alone: (e) => bandOn(e.piece, [e.id], 0.1))
        : _pickPieces((p) => {'type': 'interfacing.add', 'panel': p.id});
    await _useNumbers(
      picking,
      title: l.interfacingTitle,
      fields: () => [if (band) (l.interfacingWidth, Quantity.cm, 4)],
      choices: [l.interfacingLight, l.interfacingMedium, l.interfacingHeavy],
      step: (v, weight) => _together([
        for (final add in [
          if (band)
            for (final (piece, edges) in _runs(picking.picks))
              bandOn(piece, edges, v.first)
          else
            for (final p in picking.ids)
              {'type': 'interfacing.add', 'panel': p},
        ])
          {
            ...add,
            'weight': const ['light', 'medium', 'heavy'][weight],
          },
      ]),
    );
  }

  /// `edges` by piece, in the runs that follow each other on its outline.
  List<(String, List<String>)> _runs(List<Pick> edges) {
    final runs = <(String, List<String>)>[];
    for (final piece in {for (final e in edges) e.piece}) {
      final picked = {
        for (final e in edges)
          if (e.piece == piece) e.id,
      };
      final got = _run({'type': 'panel.get', 'panel': piece});
      final outline = [
        for (final e in got?['edges'] as List? ?? const []) e['id'] as String,
      ];
      final n = outline.length;
      bool on(int i) => picked.contains(outline[i % n]);
      final starts = [
        for (var i = 0; i < n; i++)
          if (on(i) && !on(i + n - 1)) i,
      ];
      // The whole outline: once round, from its first edge.
      if (starts.isEmpty && n > 0 && on(0)) starts.add(0);
      for (final s in starts) {
        runs.add((
          piece,
          [for (var i = s; i < s + n && on(i); i++) outline[i % n]],
        ));
      }
      // Off the outline (a hole's): the command says why not.
      for (final e in picked.difference(outline.toSet())) {
        runs.add((piece, [e]));
      }
    }
    return runs;
  }

  /// Quilt pieces: spacing and padding asked, diamonds or channels picked.
  Future<void> _quilt() async {
    final l = context.l;
    final picking = _pickPieces((p) => {'type': 'quilting.add', 'panel': p.id});
    await _useNumbers(
      picking,
      title: l.quiltingTitle,
      fields: () => [
        (l.quiltingSpacing, Quantity.cm, 5),
        (l.quiltingLoft, Quantity.mm, 8),
      ],
      choices: [l.quiltingDiamonds, l.quiltingChannels],
      step: (v, pattern) => _together([
        for (final p in picking.ids)
          {
            'type': 'quilting.add',
            'panel': p,
            'pattern': pattern == 1 ? 'channels' : 'diamonds',
            'spacing_mm': v[0] * 10,
            'loft_mm': v[1],
          },
      ]),
    );
  }

  /// The stitch length suggested along `edges`: longer on a leather
  /// (spec 87), as the command's own.
  double _stitchMm(List<Pick> edges) {
    final piece = edges.firstOrNull?.piece;
    final panel = (_summary['panels'] as List? ?? const [])
        .cast<Map<String, dynamic>>()
        .where((p) => p['id'] == piece)
        .firstOrNull;
    final garment = (_summary['garments'] as List? ?? const [])
        .cast<Map<String, dynamic>>()
        .where((g) => g['id'] == panel?['garment'])
        .firstOrNull;
    if (panel == null || garment == null) return 3;
    final fabric = _clothOf(garment, panel['cloth'] as String?)['fabric'];
    return _fabrics.any((f) => f.id == fabric && f.family == 'leather')
        ? 3.5
        : 3;
  }

  /// Topstitch along edges: rows, distance, stitch length and thread asked.
  Future<void> _addTopstitch() async {
    final l = context.l;
    Map<String, Object?> on(String edge) => {
      'type': 'topstitch.add',
      'side': {'edge': edge},
    };
    final picking = _pickEdges(alone: (e) => {...on(e.id), 'offset_mm': 1});
    await _useNumbers(
      picking,
      title: l.topstitchTitle,
      fields: () => [
        (l.topstitchRows, Quantity.count, 1),
        (l.topstitchDistance, Quantity.mm, 6),
        (l.topstitchGap, Quantity.mm, 6),
        (l.topstitchStitch, Quantity.mm, _stitchMm(picking.picks)),
      ],
      choices: [l.threadNormal, l.threadHeavy],
      step: (v, thread) => _together([
        for (final e in picking.ids)
          {
            ...on(e),
            'rows': v[0].round(),
            'offset_mm': v[1],
            'gap_mm': v[2],
            'stitch_mm': v[3],
            'thread': thread == 1 ? 'heavy' : 'normal',
          },
      ]),
    );
  }

  /// Bones along edges (spec 82): how far they stop from the ends asked,
  /// plastic or steel picked.
  Future<void> _addBone() async {
    final l = context.l;
    Map<String, Object?> on(String edge) => {
      'type': 'bone.add',
      'side': {'edge': edge},
    };
    final picking = _pickEdges(alone: (e) => on(e.id));
    await _useNumbers(
      picking,
      title: l.boneTitle,
      fields: () => [(l.boneEnd, Quantity.mm, 10)],
      choices: [l.bonePlastic, l.boneSteel],
      step: (v, material) => _together([
        for (final e in picking.ids)
          {
            ...on(e),
            'end_mm': v[0],
            'material': material == 1 ? 'steel' : 'plastic',
          },
      ]),
    );
  }

  /// A line inside the piece, parallel to each edge (spec 64).
  Future<void> _offsetLine() async {
    final l = context.l;
    Map<String, Object?> on(String edge, double mm) => {
      'type': 'internal_line.offset',
      'edge': edge,
      'distance_mm': mm,
    };
    final picking = _pickEdges(alone: (e) => on(e.id, 1));
    final out = await _useNumbers(
      picking,
      title: l.barOffsetLine,
      fields: () => [(l.offsetLineDistance, Quantity.cm, 4)],
      hint: l.barOffsetLineHint,
      step: (v, _) =>
          _together([for (final e in picking.ids) on(e, v.first * 10)]),
    );
    if (out != null) _toast(l.toastLineAdded);
  }

  /// Shirr a piece: rows of elastic parallel to an edge.
  Future<void> _shirr() async {
    final l = context.l;
    Map<String, Object?> on(Pick edge, int rows, double first, double gap) => {
      'type': 'elastic.shirr',
      'panel': edge.piece,
      'edge': edge.id,
      'rows': rows,
      'first_mm': first,
      'gap_mm': gap,
    };
    final picking = _pickEdges(several: false, alone: (e) => on(e, 1, 5, 5));
    await _useNumbers(
      picking,
      title: l.shirringTitle,
      fields: () => [
        (l.shirringRows, Quantity.count, 5),
        (l.shirringFirst, Quantity.cm, 1.5),
        (l.shirringGap, Quantity.cm, 1.5),
        (l.elasticRatio, Quantity.percent, 75),
      ],
      step: (v, _) => {
        ...on(picking.picks.first, v[0].round(), v[1] * 10, v[2] * 10),
        'ratio': v[3] / 100,
      },
    );
  }

  /// The picking of a tool that takes a place on an edge, `at` in it.
  _Picking _pickPlace(EdgeSpot at) => _pickingOf([
    _Ask(
      context.l.pickedSpotLabel,
      PickKind.spot,
      first: [
        for (final edge in _asPicks([at.edge])) _placeOn(edge, at.offsetMm),
      ],
    ),
  ]);

  /// Dart: drawn, folded and sewn where the edge was clicked.
  Future<void> _dartTap(Offset mm, double mmPerPx) async {
    final spot = _spot(mm, mmPerPx);
    if (spot == null) return;
    final l = context.l;
    final picking = _pickPlace(spot);
    await _useNumbers(
      picking,
      title: l.toolDart,
      fields: () => [
        (l.dartWidth, Quantity.cm, 2),
        (l.dartLength, Quantity.cm, 10),
      ],
      select: false,
      step: (v, _) => {
        'type': 'dart.add',
        'edge': picking.picks.first.id,
        'at_mm': picking.picks.first.atMm,
        'width_mm': v[0] * 10,
        'length_mm': v[1] * 10,
      },
    );
  }

  /// Pleats: folded and sewn from where the edge was clicked.
  Future<void> _pleatTap(Offset mm, double mmPerPx) async {
    final spot = _spot(mm, mmPerPx);
    if (spot == null) return;
    final l = context.l;
    final picking = _pickPlace(spot);
    await _useNumbers(
      picking,
      title: l.toolPleat,
      fields: () => [
        (l.pleatDepth, Quantity.cm, 3),
        (l.pleatStitched, Quantity.cm, 0),
        (l.pleatCount, Quantity.count, 1),
        (l.pleatGap, Quantity.cm, 2),
      ],
      choices: [l.pleatKnife, l.pleatBox],
      result: (v, kind) {
        final at = picking.picks.firstOrNull;
        if (at == null) return '';
        final takeUp = v[2].round() * v[0] * 10 * (kind == 0 ? 2 : 4);
        return l.pleatedLength(
          context.length(at.lengthMm),
          context.length(at.lengthMm - takeUp),
        );
      },
      select: false,
      step: (v, kind) {
        final [depth, stitched, count, gap] = v;
        return {
          'type': 'pleat.add',
          'edge': picking.picks.first.id,
          'at_mm': picking.picks.first.atMm,
          'depth_mm': depth * 10,
          'kind': kind == 0 ? 'knife' : 'box',
          if (stitched > 0) 'stitched_mm': stitched * 10,
          if (count.round() != 1) ...{
            'count': count.round(),
            'gap_mm': gap * 10,
          },
        };
      },
    );
  }

  /// Arc: an edge clicked becomes a circular arc, bulging as typed.
  Future<void> _arcTap(Offset mm, double mmPerPx) async {
    final spot = _spot(mm, mmPerPx);
    if (spot != null) await _askArc(spot.edge);
  }

  Future<void> _askArc(String edge) async {
    final l = context.l;
    Map<String, Object?> on(String edge, double mm) => {
      'type': 'edge.set_arc',
      'edge': edge,
      'bulge_mm': mm,
    };
    final picking = _pickEdges(
      several: false,
      first: _asPicks([edge]),
      alone: (e) => on(e.id, 1),
    );
    await _useNumbers(
      picking,
      title: l.arcTitle,
      fields: () => [
        (
          l.arcBulge,
          Quantity.cm,
          ((picking.picks.firstOrNull?.lengthMm ?? 0) / 80).clamp(0.5, 20),
        ),
      ],
      hint: l.arcHint,
      step: (v, _) => on(picking.ids.first, v.first * 10),
    );
  }
}
