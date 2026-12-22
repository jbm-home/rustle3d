// Sketching on the board (spec 19): constraints and dimensions in the
// inspector and over the pattern, the snap hint, the round shapes.

part of 'shell.dart';

/// Whether a constraint (as `constraint.list` gives it) is a dimension.
bool _isDimension(Map<String, dynamic> c) =>
    c.containsKey('mm') || c.containsKey('deg');

/// A constraint's kind, named for the user (a distance along an axis is a
/// width or a height).
String _kindName(L l, Map<String, dynamic> c) {
  final kind = c['kind'] as String;
  return switch ((kind, c['along'])) {
    ('distance', 'horizontal') => l.constraintKind('width'),
    ('distance', 'vertical') => l.constraintKind('height'),
    _ => l.constraintKind(kind),
  };
}

//// The piece's constraints and dimensions: each removable, a dimension's
/// value typed in; and how constrained the piece is.
class _ConstraintsCard extends StatelessWidget {
  const _ConstraintsCard({
    required this.constraints,
    required this.groups,
    required this.run,
  });

  final List<dynamic> constraints;
  final List<dynamic> groups;
  final ValueChanged<Map<String, Object?>> run;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final freedom = groups.fold<int>(
      0,
      (n, g) => n + ((g['freedom'] as num?)?.toInt() ?? 0),
    );
    final redundant = groups.any(
      (g) => ((g['redundant'] as List?) ?? const []).isNotEmpty,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(l.constraints),
        const SizedBox(height: Space.xs),
        Text(
          constraints.isEmpty
              ? context.keys(l.constraintsEmpty)
              : l.constraintsFreedom(freedom),
          style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
        ),
        if (redundant)
          Padding(
            padding: const EdgeInsets.only(top: Space.xs),
            child: Text(
              l.constraintsRedundant,
              style: ts(fontSize: 12.5, color: p.danger),
            ),
          ),
        for (final c in constraints.cast<Map<String, dynamic>>()) ...[
          Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Row(
              children: [
                SizedBox(
                  width: 22,
                  height: 22,
                  child: CustomPaint(
                    painter: _GlyphPainter(
                      c['kind'] as String,
                      c['holds'] == true ? p.accent : p.danger,
                    ),
                  ),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Tooltip(
                    message: c['holds'] != true
                        ? l.constraintBroken
                        : _isDimension(c)
                        ? l.dimensionRename
                        : '',
                    // A dimension's name (or kind): click to name it.
                    child: InkWell(
                      key: ValueKey('name-${c['id']}'),
                      onTap: !_isDimension(c)
                          ? null
                          : () async {
                              final n = await _askName(
                                context,
                                c['name'] as String? ?? '',
                              );
                              if (n == null) return;
                              run({
                                'type': 'constraint.rename',
                                'constraint': c['id'],
                                if (n.isNotEmpty) 'name': n,
                              });
                            },
                      child: Text(
                        (c['name'] as String?) ?? _kindName(l, c),
                        style: ts(
                          fontSize: 13,
                          color: c['holds'] == true ? p.text : p.danger,
                        ),
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                ),
                if (_isDimension(c)) ...[
                  SizedBox(
                    width: 84,
                    child: _DimensionField(
                      key: ValueKey('${c['id']}-${c['mm'] ?? c['deg']}'),
                      constraint: c,
                      run: run,
                    ),
                  ),
                  _IconAction(
                    key: ValueKey('formula-${c['id']}'),
                    icon: Icons.functions_rounded,
                    tip: l.formulaTip,
                    onTap: () async {
                      final f = await _askFormula(
                        context,
                        c['formula'] as String? ?? '',
                      );
                      if (f == null) return;
                      run({
                        'type': 'constraint.set_formula',
                        'constraint': c['id'],
                        if (f.isNotEmpty) 'formula': f,
                      });
                    },
                  ),
                ],
                _IconAction(
                  icon: Icons.close_rounded,
                  tip: l.removeConstraint,
                  onTap: () =>
                      run({'type': 'constraint.remove', 'constraint': c['id']}),
                ),
              ],
            ),
          ),
          if (c['formula'] case final String f)
            Padding(
              padding: const EdgeInsets.only(left: 30),
              child: Text(
                '= $f',
                style: ts(fontSize: 12, color: p.textMuted),
                overflow: TextOverflow.ellipsis,
              ),
            ),
        ],
      ],
    );
  }
}

/// A dimension's value, typed: cm for lengths, degrees for angles, or a
/// formula (`waist / 4 + 1 cm`).
class _DimensionField extends StatefulWidget {
  const _DimensionField({
    super.key,
    required this.constraint,
    required this.run,
    this.autofocus = false,
    this.onDone,
  });

  final Map<String, dynamic> constraint;
  final ValueChanged<Map<String, Object?>> run;
  final bool autofocus;

  /// Called once the field is left (the value applied, or Esc).
  final VoidCallback? onDone;

  @override
  State<_DimensionField> createState() => _DimensionFieldState();
}

class _DimensionFieldState extends State<_DimensionField> {
  late final _text = TextEditingController();
  final _focus = FocusNode();

  /// Esc leaves the value as it was.
  bool _cancelled = false;

  bool get _angle => widget.constraint['kind'] == 'angle';

  Quantity get _unit => _angle ? Quantity.degrees : Quantity.cm;

  /// The value: degrees, or cm.
  double get _value => _angle
      ? (widget.constraint['deg'] as num).toDouble()
      : (widget.constraint['mm'] as num).toDouble() / 10;

  /// The value as shown: degrees, cm or inches.
  String get _shown => context.fieldText(_unit, _value, 1);

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (_focus.hasFocus) return;
      if (!_cancelled) _submit();
      _cancelled = false;
      widget.onDone?.call();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_focus.hasFocus) _text.text = _shown;
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _submit() {
    final text = _text.text.trim();
    final typed = context.fieldValue(_unit, text);
    if (typed == null && text.isNotEmpty) {
      // Not a number: a formula.
      widget.run({
        'type': 'constraint.set_formula',
        'constraint': widget.constraint['id'],
        'formula': text,
      });
      return;
    }
    // Left as shown, the value stays exact (not rounded to inches).
    if (typed == null || typed <= 0 || typed == _value || text == _shown) {
      _text.text = _shown;
      return;
    }
    widget.run({
      'type': 'constraint.set_value',
      'constraint': widget.constraint['id'],
      'value': _angle ? typed : typed * 10,
    });
  }

  void _leave() =>
      _focus.unfocus(disposition: UnfocusDisposition.previouslyFocusedChild);

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.escape): () {
        _cancelled = true;
        _leave();
      },
    },
    child: _NumberField(
      controller: _text,
      focus: _focus,
      formula: true,
      autofocus: widget.autofocus,
      unit: context.unitOf(_unit),
      // Leaving the field applies the value, and gives the keys back to
      // the board's tools.
      onSubmitted: _leave,
    ),
  );
}

/// A constraint's small sign: drawn, so it reads the same in every font.
class _GlyphPainter extends CustomPainter {
  const _GlyphPainter(this.kind, this.color);

  final String kind;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) =>
      _glyph(canvas, size.center(Offset.zero), kind, color, size.width / 2);

  @override
  bool shouldRepaint(_GlyphPainter old) =>
      old.kind != kind || old.color != color;
}

/// Draw a constraint's sign centred on `at`, `r` its radius.
void _glyph(Canvas canvas, Offset at, String kind, Color color, double r) {
  final pen = Paint()
    ..color = color
    ..strokeWidth = 1.6
    ..strokeCap = StrokeCap.round
    ..style = PaintingStyle.stroke;
  final s = r * 0.5;
  void line(double x0, double y0, double x1, double y1) => canvas.drawLine(
    at + Offset(x0 * s, y0 * s),
    at + Offset(x1 * s, y1 * s),
    pen,
  );
  switch (kind) {
    case 'horizontal':
      line(-1, 0, 1, 0);
    case 'vertical':
      line(0, -1, 0, 1);
    case 'parallel':
      line(-1, 0.8, -0.2, -0.8);
      line(0.2, 0.8, 1, -0.8);
    case 'perpendicular':
      line(-1, 0.8, 1, 0.8);
      line(0, 0.8, 0, -1);
    case 'equal_length':
      line(-1, -0.4, 1, -0.4);
      line(-1, 0.4, 1, 0.4);
    case 'fixed':
      canvas.drawRect(
        Rect.fromCenter(center: at, width: s * 1.6, height: s * 1.6),
        Paint()..color = color,
      );
    case 'tangent':
      canvas.drawCircle(at + Offset(0, -s * 0.4), s * 0.6, pen);
      line(-1, 0.2, 1, 0.2);
    case 'coincident':
      canvas.drawCircle(at, s * 0.9, pen);
      canvas.drawCircle(at, s * 0.3, Paint()..color = color);
    case 'on_edge':
      line(-1, 0.6, 1, 0.6);
      canvas.drawCircle(
        at + Offset(0, s * 0.1),
        s * 0.4,
        Paint()..color = color,
      );
    case 'angle':
      line(-0.9, 0.8, 1, 0.8);
      line(-0.9, 0.8, 0.5, -0.9);
    default:
      // Distances and lengths.
      line(-1, 0, 1, 0);
      line(-1, -0.6, -1, 0.6);
      line(1, -0.6, 1, 0.6);
  }
}

//// Text in a pill over the board, centred on `at`. Returns where it is.
Rect _pill(Canvas canvas, Offset at, String text, Color fg, Color bg) {
  final painter = TextPainter(
    text: TextSpan(
      text: text,
      style: ts(fontSize: 11.5, fontWeight: FontWeight.w600, color: fg),
    ),
    textDirection: TextDirection.ltr,
  )..layout();
  final box = Rect.fromCenter(
    center: at,
    width: painter.width + 12,
    height: painter.height + 6,
  );
  canvas.drawRRect(
    RRect.fromRectAndRadius(box, const Radius.circular(999)),
    Paint()..color = bg,
  );
  painter.paint(canvas, box.topLeft + const Offset(6, 3));
  painter.dispose();
  return box;
}

/// The kinds drawn as a dimension line between two marks.
const _lineDimensions = {'distance', 'notch_distance', 'guide_distance'};

/// The two ends of a dimension line (mm): a distance's points (across or
/// up and down, the second level with the first), a notch's edge end and
/// the notch, a corner and its foot on a line.
(Offset, Offset) _dimensionLine(Map<String, dynamic> c, List<Offset> marks) {
  final (a, b) = (marks[0], marks[1]);
  return switch (c['along']) {
    'horizontal' => (a, Offset(b.dx, a.dy)),
    'vertical' => (a, Offset(a.dx, b.dy)),
    _ => (a, b),
  };
}

/// Where a dimension's label is drawn by default (mm), from its marks:
/// the middle of its line, of its edge, between its two edges.
Offset? _labelAnchor(Map<String, dynamic> c, List<Offset> marks) {
  if (marks.isEmpty) return null;
  final kind = c['kind'] as String;
  if (_lineDimensions.contains(kind) && marks.length == 2) {
    final (a, b) = _dimensionLine(c, marks);
    return Offset.lerp(a, b, 0.5);
  }
  if (kind == 'angle' && marks.length == 2) {
    return Offset.lerp(marks[0], marks[1], 0.5);
  }
  return marks.first;
}

/// A dimension's label: its name, if any, and its value.
String _labelText(BuildContext context, Map<String, dynamic> c) {
  final value = c['kind'] == 'angle'
      ? '${context.number(c['deg'] as num, 1)}°'
      : context.length(c['mm'] as num);
  return switch (c['name']) {
    final String name => '$name  $value',
    _ => value,
  };
}

/// Every piece's constraints over the board (the selected pieces' in
/// full, the others fainter): a sign at each edge or point they name,
/// dimensions with their value where their label is placed. Returns each
/// dimension's label and where it was drawn (board pixels).
List<(Map<String, dynamic>, Rect)> _paintConstraints(
  BuildContext context,
  Canvas canvas,
  Offset Function(Offset mm) toScreen,
  List<dynamic> constraints,
  List<String> selection,
  Palette p,
) {
  final labels = <(Map<String, dynamic>, Rect)>[];
  // Several signs on one spot sit side by side.
  final taken = <Offset, int>{};
  Offset slot(Offset where) {
    final key = Offset(
      (where.dx / 4).roundToDouble(),
      (where.dy / 4).roundToDouble(),
    );
    final n = taken[key] ?? 0;
    taken[key] = n + 1;
    return where + Offset(14.0 + 22 * n, -14);
  }

  for (final c in constraints.cast<Map<String, dynamic>>()) {
    final kind = c['kind'] as String;
    final faint = !selection.contains(c['panel']);
    final color = (c['holds'] == true ? p.accent : p.danger).withValues(
      alpha: faint ? 0.5 : 1,
    );
    final marks = [
      for (final m in (c['marks'] as List? ?? const [])) _ShellState._at(m),
    ];
    if (marks.isEmpty) continue;
    if (!_isDimension(c)) {
      for (final m in marks) {
        final o = slot(toScreen(m));
        canvas.drawCircle(o, 9, Paint()..color = p.surface);
        canvas.drawCircle(
          o,
          9,
          Paint()
            ..color = color
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1,
        );
        _glyph(canvas, o, kind, color, 8);
      }
      continue;
    }
    final anchor = _labelAnchor(c, marks)!;
    final offset = c['label'] == null ? null : _ShellState._at(c['label']);
    final thin = Paint()
      ..color = color.withValues(alpha: 0.7)
      ..strokeWidth = 1;
    void dashed(Offset a, Offset b) {
      final n = ((b - a).distance / 6).floor();
      for (var i = 0; i < n; i += 2) {
        canvas.drawLine(
          Offset.lerp(a, b, i / n)!,
          Offset.lerp(a, b, (i + 1) / n)!,
          thin,
        );
      }
    }

    Offset where;
    if (_lineDimensions.contains(kind) && marks.length == 2) {
      // The line moves out with its label, across itself.
      final (a, b) = _dimensionLine(c, marks);
      var shift = Offset.zero;
      if (offset != null && (b - a).distance > 1e-9) {
        final u = (b - a) / (b - a).distance;
        final n = Offset(-u.dy, u.dx);
        shift = n * (offset.dx * n.dx + offset.dy * n.dy);
      }
      if (shift != Offset.zero) {
        canvas.drawLine(toScreen(marks[0]), toScreen(a + shift), thin);
        canvas.drawLine(toScreen(marks[1]), toScreen(b + shift), thin);
      } else if (kind == 'distance' && c['along'] != 'direct') {
        canvas.drawLine(toScreen(marks[1]), toScreen(b), thin);
      }
      dashed(toScreen(a + shift), toScreen(b + shift));
      where = toScreen(anchor + (offset ?? Offset.zero));
    } else if (offset != null) {
      where = toScreen(anchor + offset);
      dashed(toScreen(anchor), where);
    } else {
      where = slot(toScreen(anchor));
    }
    labels.add((
      c,
      _pill(canvas, where, _labelText(context, c), p.surface, color),
    ));
  }
  return labels;
}

/// Where a drawing tool's pointer landed: a ring, a pill saying on what
/// ([label] instead, e.g. "Close"), a dotted line from each point it is
/// level or upright with, and, square or parallel to an edge from [last]
/// (the point the new edge leaves), a small square in the corner or two
/// ticks on both edges.
void _paintSnap(
  BuildContext context,
  Canvas canvas,
  Offset Function(Offset mm) toScreen,
  Snap s,
  Palette p, {
  Offset? last,
  String? label,
}) {
  if (s.kind == 'free') return;
  final at = toScreen(Offset(s.xMm, s.yMm));
  final pen = Paint()
    ..color = p.accent
    ..strokeWidth = 1
    ..style = PaintingStyle.stroke;
  void dotted(Offset from, Offset to) {
    final n = ((to - from).distance / 6).floor();
    for (var i = 0; i < n; i += 2) {
      canvas.drawLine(
        Offset.lerp(from, to, i / n)!,
        Offset.lerp(from, to, (i + 1) / n)!,
        pen,
      );
    }
  }

  final f = s.from;
  for (var i = 0; i + 1 < f.length; i += 2) {
    dotted(toScreen(Offset(f[i], f[i + 1])), at);
  }
  if ((s.reference, last) case (final r?, final l?) when r.length == 4) {
    final (a, b) = (toScreen(Offset(r[0], r[1])), toScreen(Offset(r[2], r[3])));
    final from = toScreen(l);
    Offset unit(Offset v) => v.distance > 0 ? v / v.distance : Offset.zero;
    if (s.kind == 'perpendicular') {
      // A small square in the corner the two edges make.
      final (u, v) = (unit(a - b) * 9, unit(at - from) * 9);
      canvas.drawPath(
        Path()
          ..moveTo((from + u).dx, (from + u).dy)
          ..lineTo((from + u + v).dx, (from + u + v).dy)
          ..lineTo((from + v).dx, (from + v).dy),
        pen,
      );
    } else if (s.kind == 'parallel') {
      // Two ticks across the middle of each edge.
      for (final (x, y) in [(a, b), (from, at)]) {
        final (m, d) = (Offset.lerp(x, y, 0.5)!, unit(y - x));
        final n = Offset(-d.dy, d.dx) * 5;
        for (final k in const [-2.5, 2.5]) {
          final c = m + d * k;
          canvas.drawLine(c - n, c + n, pen);
        }
      }
    }
  }
  canvas.drawCircle(at, 7, pen..strokeWidth = 1.5);
  _pill(
    canvas,
    at + const Offset(0, 22),
    label ?? context.l.snapKind(s.kind),
    p.surface,
    p.accent,
  );
}

/// The edge being drawn, from `from` to `to` (mm): its length and its
/// angle (counter-clockwise from the right) in a pill above the pointer
/// (what it landed on is said below it).
void _paintRun(
  BuildContext context,
  Canvas canvas,
  Offset Function(Offset mm) toScreen,
  Offset from,
  Offset to,
  Palette p,
) {
  final d = to - from;
  if (d.distance < 1e-6) return;
  _pill(
    canvas,
    toScreen(to) - const Offset(0, 24),
    '${context.length(d.distance)}  ${context.measure(Quantity.degrees, _degrees(d))}',
    p.surface,
    p.accent,
  );
}

/// The direction of `d` in degrees, counter-clockwise from the right,
/// in (−180, 180].
double _degrees(Offset d) => atan2(d.dy, d.dx) * 180 / pi;

/// Whether segment `i` of an outline (from point `i` to the next, the
/// last one back to the first) is straight.
bool _isStraight(List<_Anchor> pts, int i) {
  final n = pts.length;
  final next = pts[(i + 1) % n];
  return pts[i].handle == null && next.handle == null && next.arcIn == null;
}

/// The direction the outline leaves its last point in, for an arc from
/// it: along its smooth handle, the straight edge or the arc arriving
/// there; null after a curve (or with one point).
Offset? _tangentOut(List<_Anchor> pts) {
  if (pts.isEmpty) return null;
  final last = pts.last;
  Offset? unit(Offset v) => v.distance > 1e-9 ? v / v.distance : null;
  if (last.handle case final h?) return unit(h - last.at);
  if (pts.length < 2) return null;
  if (last.arcIn case (_, final c2)) return unit(last.at - c2);
  return _isStraight(pts, pts.length - 2)
      ? unit(last.at - pts[pts.length - 2].at)
      : null;
}

/// A circular arc leaving `p` along the unit direction `t` and ending at
/// `q`, as the handles of one cubic Bézier (Riškus 2006: handles
/// 4/3·tan(φ/4)·r long for a turn φ on a circle of radius r); null when
/// it would turn more than half a turn.
(Offset, Offset)? _tangentArc(Offset p, Offset t, Offset q) {
  final d = q - p;
  final dot = t.dx * d.dx + t.dy * d.dy;
  if (dot < 0) return null;
  // Half the turn, signed (counter-clockwise positive, in mm).
  final half = atan2(t.dx * d.dy - t.dy * d.dx, dot);
  if (half.abs() < 1e-9) return (p + d / 3, p + d * (2 / 3));
  final r = d.distance / (2 * sin(half.abs()));
  final k = 4 / 3 * tan(half.abs() / 2) * r;
  final (c, s) = (cos(2 * half), sin(2 * half));
  final end = Offset(t.dx * c - t.dy * s, t.dx * s + t.dy * c);
  return (p + t * k, q - end * k);
}

/// The constraints a closed outline's drawing shows (spec 56), as
/// `panel.create_path` takes them: its straight edges drawn level or
/// upright, those that landed square or parallel to another straight edge
/// (neither level nor upright), its smooth points and the starts of its
/// arcs. With `symmetric`, nothing on the axis (the closing edge) or at
/// its ends.
List<Map<String, Object>> _drawnConstraints(
  List<_Anchor> pts, {
  required bool symmetric,
}) {
  final n = pts.length;
  final axis = symmetric ? n - 1 : -1;
  String? level(int i) {
    if (i == axis || !_isStraight(pts, i)) return null;
    final d = pts[(i + 1) % n].at - pts[i].at;
    if (d.dy.abs() < 1e-9) return 'horizontal';
    if (d.dx.abs() < 1e-9) return 'vertical';
    return null;
  }

  bool free(int i) => i != axis && _isStraight(pts, i) && level(i) == null;
  return [
    for (var i = 0; i < n; i++)
      if (level(i) case final kind?) {'kind': kind, 'segment': i},
    for (var j = 1; j < n; j++)
      for (final (kind, r) in [
        ('perpendicular', pts[j].square),
        ('parallel', pts[j].parallel),
      ])
        if (r != null && r != j - 1 && free(r) && free(j - 1))
          {'kind': kind, 'a': r, 'b': j - 1},
    for (var i = 0; i < n; i++)
      if ((pts[i].handle != null || pts[(i + 1) % n].arcIn != null) &&
          !(symmetric && (i == 0 || i == n - 1)))
        {'kind': 'tangent', 'point': i},
  ];
}

/// Tab's fields while drawing: the next point's length and angle from
/// the last one, filled with those of the pointer. Enter places it, Tab
/// goes from one field to the other, Esc closes them.
class _NextPointField extends StatefulWidget {
  const _NextPointField({
    required this.from,
    required this.to,
    required this.onPlace,
    required this.onDone,
  });

  /// The last point placed and where the pointer is (mm).
  final Offset from;
  final Offset to;

  /// Called with the length (mm) and the angle (degrees).
  final void Function(double mm, double deg) onPlace;
  final VoidCallback onDone;

  @override
  State<_NextPointField> createState() => _NextPointFieldState();
}

class _NextPointFieldState extends State<_NextPointField> {
  final _length = TextEditingController();
  final _angle = TextEditingController();
  final _lengthFocus = FocusNode();
  final _angleFocus = FocusNode();

  @override
  void initState() {
    super.initState();
    // Autofocus would leave the focus where it is (the board's keys):
    // taken, with the length selected to be typed over.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _lengthFocus.requestFocus();
      _length.selection = TextSelection(
        baseOffset: 0,
        extentOffset: _length.text.length,
      );
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_length.text.isNotEmpty) return;
    final d = widget.to - widget.from;
    _length.text = context.fieldText(Quantity.cm, d.distance / 10, 1);
    _angle.text = context.fieldText(Quantity.degrees, _degrees(d), 1);
  }

  @override
  void dispose() {
    _length.dispose();
    _angle.dispose();
    _lengthFocus.dispose();
    _angleFocus.dispose();
    super.dispose();
  }

  void _submit() {
    final cm = context.fieldValue(Quantity.cm, _length.text);
    final deg = context.fieldValue(Quantity.degrees, _angle.text);
    if (cm == null || cm <= 0 || deg == null) return;
    widget.onPlace(cm * 10, deg);
  }

  void _swap() =>
      (_lengthFocus.hasFocus ? _angleFocus : _lengthFocus).requestFocus();

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    Widget field(String name, Widget child) => Row(
      children: [
        SizedBox(
          width: 72,
          child: Text(name, style: ts(fontSize: 12, color: p.textMuted)),
        ),
        Expanded(child: child),
      ],
    );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): widget.onDone,
        const SingleActivator(LogicalKeyboardKey.tab): _swap,
      },
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: p.surface,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Padding(
          padding: const EdgeInsets.all(Space.s),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              field(
                l.nextPointLength,
                _NumberField(
                  key: const ValueKey('next_length'),
                  controller: _length,
                  focus: _lengthFocus,
                  unit: context.unitOf(Quantity.cm),
                  onSubmitted: _submit,
                ),
              ),
              field(
                l.nextPointAngle,
                _NumberField(
                  key: const ValueKey('next_angle'),
                  controller: _angle,
                  focus: _angleFocus,
                  signed: true,
                  unit: context.unitOf(Quantity.degrees),
                  onSubmitted: _submit,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A number a dialog asks for: its label, unit and value to start from.
typedef _Field = (String, Quantity, double);

/// Ask for numbers, and maybe one choice among a few, in a small blocking
/// dialog. Returns them, or null when cancelled.
Future<(List<double>, int)?> _askNumbers(
  BuildContext context, {
  required String title,
  required List<_Field> fields,
  List<String> choices = const [],
  String? hint,
}) => showAppDialog(
  context: context,
  builder: (_) => _NumbersDialog(
    title: title,
    fields: () => fields,
    choices: choices,
    hint: hint,
  ),
);

/// A field per number, and maybe one choice among a few. A tool's gives
/// the step it makes on what is picked; else the dialog gives the numbers.
class _NumbersDialog extends StatefulWidget {
  const _NumbersDialog({
    required this.title,
    required this.fields,
    this.choices = const [],
    this.choice = 0,
    this.hint,
    this.result,
    this.confirm,
    this.picking,
    this.step,
  });

  final String title;

  /// Asked again when what is picked changes: a value left as it was
  /// follows it.
  final List<_Field> Function() fields;
  final List<String> choices;

  /// The choice picked when the dialog opens.
  final int choice;
  final String? hint;

  /// What the values typed so far give, under the fields.
  final String Function(List<double> values, int choice)? result;

  /// The confirm button's text; null: "Create".
  final String? confirm;
  final _Picking? picking;
  final Map<String, Object?> Function(List<double> values, int choice)? step;

  @override
  State<_NumbersDialog> createState() => _NumbersDialogState();
}

class _NumbersDialogState extends State<_NumbersDialog> {
  late List<_Field> _fields = widget.fields();
  late int _choice = widget.choice;
  List<String> _shown = const [];
  final List<TextEditingController> _controllers = [];

  @override
  void initState() {
    super.initState();
    widget.picking?.addListener(_repicked);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_controllers.isNotEmpty) return;
    _shown = _texts();
    for (final text in _shown) {
      _controllers.add(
        TextEditingController(text: text)..addListener(() => setState(() {})),
      );
    }
  }

  @override
  void dispose() {
    widget.picking?.removeListener(_repicked);
    for (final c in _controllers) {
      c.dispose();
    }
    super.dispose();
  }

  List<String> _texts() => [
    for (final (_, unit, v) in _fields) context.fieldText(unit, v, 1),
  ];

  void _repicked() {
    final before = _shown;
    _fields = widget.fields();
    _shown = _texts();
    for (final (i, c) in _controllers.indexed) {
      // A value typed is kept.
      if (c.text == before[i] && c.text != _shown[i]) c.text = _shown[i];
    }
    setState(() {});
  }

  /// Null while a field is not a number.
  List<double>? _typed() {
    // A value left as shown stays exact (not rounded to inches).
    final values = [
      for (final (i, c) in _controllers.indexed)
        c.text == _shown[i]
            ? _fields[i].$3
            : context.fieldValue(_fields[i].$2, c.text),
    ].nonNulls.toList();
    return values.length == _fields.length ? values : null;
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final values = _typed();
    final picking = widget.picking;
    final step = values != null && (picking?.complete ?? true)
        ? widget.step?.call(values, _choice)
        : null;
    final problem = step == null ? null : picking?.problem(step);
    final Object? answer = picking != null
        ? step
        : values == null
        ? null
        : (values, _choice);
    final done = answer == null || problem != null
        ? null
        : () => closeDialog(context, answer);
    final muted = ts(
      fontSize: 12.5,
      height: 1.4,
      color: Tokens.of(context).textMuted,
    );
    return AppDialog(
      onConfirm: done,
      title: widget.title,
      width: picking == null ? 320 : 360,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (picking != null) _PickButtons(picking: picking, problem: problem),
          if (widget.choices.isNotEmpty) ...[
            SegmentedButton<int>(
              segments: [
                for (final (i, c) in widget.choices.indexed)
                  ButtonSegment(value: i, label: Text(c)),
              ],
              selected: {_choice},
              onSelectionChanged: (s) => setState(() => _choice = s.first),
            ),
            const SizedBox(height: Space.m),
          ],
          for (final (i, (label, unit, _)) in _fields.indexed)
            Padding(
              padding: const EdgeInsets.only(bottom: Space.s),
              child: Row(
                children: [
                  Expanded(child: Text(label)),
                  SizedBox(
                    width: 110,
                    child: _NumberField(
                      controller: _controllers[i],
                      unit: context.unitOf(unit),
                      signed: true,
                      onSubmitted: () => done?.call(),
                    ),
                  ),
                ],
              ),
            ),
          if (widget.hint case final hint?) Text(hint, style: muted),
          if (widget.result case final result?)
            Text(
              values == null ? '' : result(values, _choice),
              key: const ValueKey('numbersResult'),
              style: muted,
            ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => closeDialog(context),
          child: Text(l.cancel),
        ),
        FilledButton(onPressed: done, child: Text(widget.confirm ?? l.create)),
      ],
    );
  }
}

/// Ask for a dimension's name ('' for none; null when cancelled).
Future<String?> _askName(BuildContext context, String current) {
  final text = TextEditingController(text: current);
  return showAppDialog<String>(
    context: context,
    builder: (context) {
      final l = context.l;
      final p = Tokens.of(context);
      return AppDialog(
        title: l.dimensionNameTitle,
        width: 360,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            TextField(
              key: const Key('dimension_name'),
              controller: text,
              autofocus: true,
              decoration: const InputDecoration(
                hintText: 'armhole',
                border: OutlineInputBorder(),
                isDense: true,
              ),
              onSubmitted: (v) => Navigator.pop(context, v.trim()),
            ),
            const SizedBox(height: Space.s),
            Text(
              l.dimensionNameHelp,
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
            onPressed: () => Navigator.pop(context, text.text.trim()),
            child: Text(l.apply),
          ),
        ],
      );
    },
  );
}

/// Ask for a dimension's formula (empty: no formula). Returns it, or null
/// when cancelled.
Future<String?> _askFormula(BuildContext context, String current) {
  final text = TextEditingController(text: current);
  return showAppDialog<String>(
    context: context,
    builder: (context) {
      final l = context.l;
      final p = Tokens.of(context);
      return AppDialog(
        title: l.formulaTitle,
        width: 360,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            TextField(
              key: const Key('formula'),
              controller: text,
              autofocus: true,
              decoration: const InputDecoration(
                hintText: 'waist / 4 + 10 mm',
                border: OutlineInputBorder(),
                isDense: true,
              ),
              onSubmitted: (v) => Navigator.pop(context, v.trim()),
            ),
            const SizedBox(height: Space.s),
            Text(
              l.formulaHelp,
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
            onPressed: () => Navigator.pop(context, text.text.trim()),
            child: Text(l.apply),
          ),
        ],
      );
    },
  );
}

/// The project's named variables for formulas: each with its formula and
/// value, editable.
class _VariablesCard extends StatelessWidget {
  const _VariablesCard({required this.query, required this.run});

  final dynamic Function(Map<String, Object?>) query;
  final ValueChanged<Map<String, Object?>> run;

  /// Ask for a variable's name and formula.
  Future<(String, String)?> _ask(
    BuildContext context, {
    String name = '',
    String formula = '',
  }) {
    final n = TextEditingController(text: name);
    final f = TextEditingController(text: formula);
    return showAppDialog<(String, String)>(
      context: context,
      builder: (context) {
        final l = context.l;
        void done() => Navigator.pop(context, (n.text.trim(), f.text.trim()));
        return AppDialog(
          title: l.variable,
          width: 340,
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                key: const Key('variable-name'),
                controller: n,
                autofocus: name.isEmpty,
                decoration: InputDecoration(
                  labelText: l.variableName,
                  hintText: 'ease',
                  isDense: true,
                ),
              ),
              const SizedBox(height: Space.s),
              TextField(
                key: const Key('variable-formula'),
                controller: f,
                autofocus: name.isNotEmpty,
                decoration: InputDecoration(
                  labelText: l.formulaTitle,
                  hintText: '2 cm',
                  isDense: true,
                ),
                onSubmitted: (_) => done(),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(l.cancel),
            ),
            FilledButton(onPressed: done, child: Text(l.apply)),
          ],
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final list = query({'type': 'variable.list'}) as Map<String, dynamic>?;
    final variables = (list?['variables'] as List?) ?? const [];
    Future<void> edit({String name = '', String formula = ''}) async {
      final got = await _ask(context, name: name, formula: formula);
      if (got == null || got.$1.isEmpty || got.$2.isEmpty) return;
      run({'type': 'variable.set', 'name': got.$1, 'formula': got.$2});
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(
          l.variables,
          // Written out below while there are none.
          tip: variables.isEmpty ? null : l.variablesHint,
          trailing: _IconAction(
            key: const Key('add-variable'),
            icon: Icons.add_rounded,
            tip: l.variableAdd,
            onTap: edit,
          ),
        ),
        if (variables.isEmpty)
          Text(
            l.variablesHint,
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
        for (final v in variables.cast<Map<String, dynamic>>())
          Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Row(
              children: [
                Expanded(
                  child: InkWell(
                    onTap: () => edit(
                      name: v['name'] as String,
                      formula: v['formula'] as String,
                    ),
                    child: Text(
                      '${v['name']} = ${v['formula']}',
                      style: ts(fontSize: 13, color: p.text),
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ),
                if (v['mm'] case final num mm)
                  Text(
                    context.length(mm),
                    style: ts(
                      fontSize: 12.5,
                      color: p.textMuted,
                      tabular: true,
                    ),
                  )
                else if (v['number'] case final num n)
                  Text(
                    context.number(n, 2),
                    style: ts(
                      fontSize: 12.5,
                      color: p.textMuted,
                      tabular: true,
                    ),
                  ),
                _IconAction(
                  icon: Icons.close_rounded,
                  tip: l.removeConstraint,
                  onTap: () =>
                      run({'type': 'variable.remove', 'name': v['name']}),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
