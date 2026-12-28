// Ease (spec 77): how much wider than the body a garment is at each level,
// and more or less of it typed in, its new outline shown on the board.

part of 'shell.dart';

/// What the Ease dialog adds and to which seams; the board lights them up
/// and a click on one takes it out or puts it in.
class _EasePicking extends _Picking {
  _EasePicking({
    required super.engine,
    required super.said,
    required this.garment,
  }) : super(asks: const [_Ask('', PickKind.edge, several: true)]);

  final String garment;

  /// The level being changed, and by how much (mm).
  String? get at => _level;
  String? _level;
  double _mm = 0;

  /// The hem stays as wide.
  bool get keepHem => _keepHem;
  bool _keepHem = false;

  /// The seams that take it; null: those the command picks.
  List<String>? _named;

  /// The seams used, and what the change does.
  List<String> _used = const [];
  Map<String, dynamic> get report => _report;
  Map<String, dynamic> _report = const {};
  List<List<Offset>> _outlines = const [];

  /// Why the change cannot be made.
  String? get why => _why;
  String? _why;

  int get seams => _used.length;
  List<String> get insideLeg => [
    for (final id in _report['inside_leg'] as List? ?? const []) id as String,
  ];

  /// The step to run; null while there is nothing to do.
  Map<String, Object?>? get answer =>
      _level == null || _mm == 0 || _used.isEmpty ? null : _step(_mm, _named);

  Map<String, Object?> _step(double mm, List<String>? seams) => {
    'type': 'garment.add_ease',
    'garment': garment,
    'at': _level,
    'mm': mm,
    if (_keepHem) 'hem': 'keep',
    'seams': ?seams,
  };

  /// Change the ease at one level by `mm`; another level starts again with
  /// its own seams.
  void change(String at, double mm) {
    if (at == _level && mm == _mm) return;
    if (at != _level) _named = null;
    _level = at;
    _mm = mm;
    _work();
  }

  void setKeepHem(bool keep) {
    _keepHem = keep;
    _work();
  }

  void addInsideLeg() {
    _named = [..._used, ...insideLeg];
    _work();
  }

  /// Before an amount is typed, a small one tells which seams would take it.
  EasePreview _preview(List<String>? seams) => engine.easePreview(
    stepJson: jsonEncode(_step(_mm == 0 ? 10 : _mm, seams)),
  );

  static Map<String, dynamic> _reportOf(EasePreview preview) =>
      jsonDecode(preview.report) as Map<String, dynamic>;

  static List<String> _seamsOf(Map<String, dynamic> report) => [
    for (final id in report['seams'] as List) id as String,
  ];

  void _work() {
    _why = null;
    _used = const [];
    _report = const {};
    _outlines = const [];
    var edges = const <String>[];
    if (_named?.isEmpty ?? false) {
      // Every seam was taken out: a click puts one back.
      _changed();
      return;
    }
    try {
      final preview = _preview(_named);
      edges = preview.edges;
      _report = _reportOf(preview);
      _used = _seamsOf(_report);
      if (_mm != 0) {
        _outlines = [
          for (final line in preview.outlines)
            [
              for (var i = 0; i + 1 < line.length; i += 2)
                Offset(line[i], line[i + 1]),
            ],
        ];
      }
    } on ApiError catch (e) {
      _why = said(e);
    }
    _picked.first
      ..clear()
      ..addAll([
        for (final id in edges) Pick(id: id, piece: '', atMm: 0, lengthMm: 0),
      ]);
    _changed();
  }

  @override
  List<List<Offset>> get outlines => _outlines;

  @override
  void click(int view, double x, double y) {
    if (_level == null) return;
    final edge = _at(view, x, y)?.id;
    if (edge == null) return;
    try {
      final seam = _seamOn(edge);
      if (seam == null) return;
      // The seams that go with it: the rest of its line, its mirror image.
      final group = _seamsOf(_reportOf(_preview([seam]))).toSet();
      _named = group.any(_used.contains)
          ? _used.where((s) => !group.contains(s)).toList()
          : [..._used, ...group];
      if (_named!.isEmpty) _picked.first.clear();
      _work();
    } on ApiError catch (e) {
      final reason = said(e);
      _changed();
      _refused = reason;
      notifyListeners();
    }
  }

  String? _seamOn(String edge) {
    final seams = jsonDecode(
      engine.run(stepJson: jsonEncode({'type': 'seam.list'})),
    ) as List;
    for (final seam in seams) {
      for (final side in [seam['a'], seam['b']]) {
        if (side['edge'] == edge ||
            (side['edges'] as List?)?.contains(edge) == true) {
          return seam['id'] as String;
        }
      }
    }
    return null;
  }

  @override
  void prune() {
    if (_level != null) _work();
  }
}

/// The ease of a garment at each level: the body, the garment, and the
/// ease between them to type in. One level is changed at a time.
class _EaseDialog extends StatefulWidget {
  const _EaseDialog({required this.levels, required this.picking});

  /// As `garment.ease` gives them.
  final List<Map<String, dynamic>> levels;
  final _EasePicking picking;

  @override
  State<_EaseDialog> createState() => _EaseDialogState();
}

class _EaseDialogState extends State<_EaseDialog> {
  final Map<String, TextEditingController> _fields = {};
  final Map<String, FocusNode> _focus = {};

  static String _at(Map<String, dynamic> level) => level['at'] as String;
  static double _mm(Map<String, dynamic> level, String key) =>
      (level[key] as num).toDouble();

  /// The ease as first shown (cm).
  String _shown(Map<String, dynamic> level) =>
      context.fieldText(Quantity.cm, _mm(level, 'ease_mm') / 10, 1);

  @override
  void initState() {
    super.initState();
    widget.picking.addListener(_picked);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_fields.isNotEmpty) return;
    for (final level in widget.levels) {
      final at = _at(level);
      _fields[at] = TextEditingController(text: _shown(level))
        ..addListener(() => _typed(level));
      _focus[at] = FocusNode()
        ..addListener(() {
          if (_focus[at]!.hasFocus && widget.picking.at != at) _typed(level);
        });
    }
  }

  @override
  void dispose() {
    widget.picking.removeListener(_picked);
    for (final c in _fields.values) {
      c.dispose();
    }
    for (final f in _focus.values) {
      f.dispose();
    }
    super.dispose();
  }

  void _picked() {
    if (mounted) setState(() {});
  }

  /// How much was added at a level (mm); null when no number is typed.
  double? _added(Map<String, dynamic> level) {
    final text = _fields[_at(level)]!.text;
    // A value left as shown is no change, however it was rounded.
    if (text == _shown(level)) return 0;
    final cm = context.fieldValue(Quantity.cm, text);
    return cm == null ? null : cm * 10 - _mm(level, 'ease_mm');
  }

  void _typed(Map<String, dynamic> level) {
    final at = _at(level);
    // Another field put back below: nothing was typed.
    if (!_focus[at]!.hasFocus) return;
    final mm = _added(level);
    widget.picking.change(at, mm ?? 0);
    for (final other in widget.levels) {
      final field = _fields[_at(other)]!;
      if (_at(other) != at && field.text != _shown(other)) {
        field.text = _shown(other);
      }
    }
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final picking = widget.picking;
    final at = picking.at;
    final answer = picking.answer;
    final done = answer == null ? null : () => closeDialog(context, answer);
    final muted = ts(fontSize: 12.5, height: 1.4, color: p.textMuted);
    final small = ts(fontSize: 12, color: p.textMuted);
    final onLegs = widget.levels.any((x) => _at(x) == 'thigh');
    final off = [
      for (final d in picking.report['differences'] as List? ?? const [])
        (d['mm'] as num).abs().toDouble(),
    ];
    Widget note(String text, {Key? key, Color? color}) => Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: Text(
        text,
        key: key,
        style: color == null ? muted : muted.copyWith(color: color),
      ),
    );
    return AppDialog(
      title: l.easeTitle,
      width: 400,
      onConfirm: done,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.levels.isEmpty)
            Text(l.easeNone, key: const Key('ease-none'), style: muted)
          else ...[
            Row(
              children: [
                const Spacer(),
                SizedBox(
                  width: 82,
                  child: Text(l.body, textAlign: TextAlign.right, style: small),
                ),
                SizedBox(
                  width: 82,
                  child: Text(
                    l.easeGarment,
                    textAlign: TextAlign.right,
                    style: small,
                  ),
                ),
                const SizedBox(width: Space.m),
                SizedBox(
                  width: 100,
                  child: Text(
                    l.easeColumn,
                    textAlign: TextAlign.right,
                    style: small,
                  ),
                ),
              ],
            ),
            const SizedBox(height: Space.xs),
            for (final level in widget.levels)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.xs),
                child: Row(
                  children: [
                    Expanded(child: Text(l.easeLevel(_at(level)))),
                    SizedBox(
                      width: 82,
                      child: Text(
                        context.length(_mm(level, 'body_mm')),
                        textAlign: TextAlign.right,
                        style: ts(
                          fontSize: 13,
                          color: p.textMuted,
                          tabular: true,
                        ),
                      ),
                    ),
                    SizedBox(
                      width: 82,
                      child: Text(
                        context.length(
                          _mm(level, 'garment_mm') + (_added(level) ?? 0),
                        ),
                        key: Key('ease-garment-${_at(level)}'),
                        textAlign: TextAlign.right,
                        style: ts(
                          fontSize: 13,
                          color: p.textMuted,
                          tabular: true,
                        ),
                      ),
                    ),
                    const SizedBox(width: Space.m),
                    SizedBox(
                      width: 100,
                      child: _NumberField(
                        key: Key('ease-${_at(level)}'),
                        controller: _fields[_at(level)]!,
                        focus: _focus[_at(level)],
                        unit: context.unitOf(Quantity.cm),
                        signed: true,
                        onSubmitted: () => done?.call(),
                      ),
                    ),
                  ],
                ),
              ),
            if (at == null)
              note(l.easeHint)
            else ...[
              note(
                l.easeKept(at == 'hips' && onLegs ? 'hips_legs' : at),
                key: const Key('ease-kept'),
              ),
              if (at == 'hips' && !onLegs)
                CheckboxListTile(
                  key: const Key('ease-hem'),
                  contentPadding: EdgeInsets.zero,
                  dense: true,
                  controlAffinity: ListTileControlAffinity.leading,
                  title: Text(l.easeKeepHem),
                  value: picking.keepHem,
                  onChanged: (keep) => picking.setKeepHem(keep ?? false),
                ),
              if (picking.why == null)
                note(l.easeSeams(picking.seams), key: const Key('ease-seams')),
              if (picking.insideLeg.isNotEmpty) ...[
                note(l.easeInsideLeg),
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton(
                    key: const Key('ease-inside-leg'),
                    onPressed: picking.addInsideLeg,
                    child: Text(l.easeAddInsideLeg),
                  ),
                ),
              ],
              if (off.isNotEmpty)
                note(
                  l.easeDiffer(
                    off.length,
                    context.measure(Quantity.mm, off.reduce(max), 1),
                  ),
                ),
              if (picking.report['template'] == true) note(l.easeTemplate),
              if (picking.refused ?? picking.why case final why?)
                note(why, key: const Key('ease-problem'), color: p.danger),
            ],
          ],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => closeDialog(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('ease-apply'),
          onPressed: done,
          child: Text(l.apply),
        ),
      ],
    );
  }
}

extension _Ease on _ShellState {
  /// Open the ease of a garment, and change it.
  Future<void> _openEase(String garment) async {
    final read = _run({'type': 'garment.ease', 'garment': garment});
    if (read is! Map) return;
    final levels = (read['levels'] as List).cast<Map<String, dynamic>>();
    final picking = _EasePicking(
      engine: widget.engine,
      said: _easeRefused,
      garment: garment,
    );
    final step = await _askTool(
      picking,
      (_) => _EaseDialog(levels: levels, picking: picking),
    );
    if (step == null || !mounted) return;
    _run(step);
    _refresh();
  }

  /// An error in the user's words, the dimensions in the way named.
  String _easeRefused(ApiError e) {
    if (e.code != 'held_by_constraints') return context.error(e);
    final ids = (e.args['constraints'] ?? '').split(', ');
    final names = [
      for (final c in _allConstraints)
        if (ids.contains(c['id']))
          c['name'] as String? ?? context.l.constraintKind(c['kind'] as String),
    ];
    return context.l.errHeldByConstraints(names.toSet().join(', '));
  }
}
