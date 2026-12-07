// The user's own fabric, measured (docs/specs/49-measured-fabric.md): the
// garment card's line and button, and the dialog where the readings of
// the workshop tests are typed.

part of 'shell.dart';

/// A reading's field: its key in the command and what it measures.
enum _Unit { length, thickness, grams, degrees }

/// One test: its key in `measurements`, and its fields.
class _Test {
  const _Test(this.key, this.fields, {this.loads = false});

  final String key;
  final List<(String, _Unit)> fields;

  /// A strip test: three loads after the fields.
  final bool loads;
}

const _tests = [
  _Test('weighed', [
    ('length_mm', _Unit.length),
    ('width_mm', _Unit.length),
    ('mass_g', _Unit.grams),
  ]),
  _Test('thickness_mm', [('', _Unit.thickness)]),
  _Test('stretch_warp', [
    ('width_mm', _Unit.length),
    ('length_mm', _Unit.length),
  ], loads: true),
  _Test('stretch_weft', [
    ('width_mm', _Unit.length),
    ('length_mm', _Unit.length),
  ], loads: true),
  _Test('stretch_bias', [
    ('width_mm', _Unit.length),
    ('length_mm', _Unit.length),
  ], loads: true),
  _Test('bend_warp', [
    ('overhang_mm', _Unit.length),
    ('drop_mm', _Unit.length),
  ]),
  _Test('bend_weft', [
    ('overhang_mm', _Unit.length),
    ('drop_mm', _Unit.length),
  ]),
  _Test('slide_angle_deg', [('', _Unit.degrees)]),
];

/// Loads a strip test takes in the dialog.
const _loadCount = 3;

/// A test's name and how to do it.
(String, String) _testText(L l, String key) => (
  measuredTestName(l, key),
  switch (key) {
    'weighed' => l.measureWeighedHow,
    'thickness_mm' => l.measureThicknessHow,
    'stretch_warp' || 'stretch_weft' || 'stretch_bias' => l.measureStretchHow,
    'bend_warp' || 'bend_weft' => l.measureBendHow,
    _ => l.measureFrictionHow,
  },
);

/// The readings last sent for a garment (as the command takes them) and
/// the fields' text then: the dialog opens with that text again unless
/// the garment took them.
final _tried = <String, (String, Map<String, String>)>{};

/// The garment card's line: measured or not, and the button that opens
/// the dialog.
class _MeasuredFabric extends StatelessWidget {
  const _MeasuredFabric({required this.garment, required this.run});

  final Map<String, dynamic> garment;
  final ValueChanged<Map<String, Object?>> run;

  Future<void> _open(BuildContext context) async {
    final step = await showDialog<Map<String, Object?>>(
      context: context,
      builder: (_) => _MeasureFabricDialog(garment: garment),
    );
    if (step != null) run(step);
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final measured = garment['measured'] != null;
    return Row(
      children: [
        if (measured) ...[
          Icon(Icons.straighten_rounded, size: 16, color: p.accent),
          const SizedBox(width: Space.xs),
          Expanded(
            child: Text(
              l.measuredFabricInUse,
              style: ts(fontSize: 12.5, color: p.textMuted),
            ),
          ),
        ] else
          const Spacer(),
        TextButton(
          key: const Key('measure-fabric'),
          onPressed: () => _open(context),
          child: Text(l.measureFabric),
        ),
      ],
    );
  }
}

/// The readings of each test, typed in fields; pops the
/// `garment.measure_fabric` step, or nothing.
class _MeasureFabricDialog extends StatefulWidget {
  const _MeasureFabricDialog({required this.garment});

  final Map<String, dynamic> garment;

  @override
  State<_MeasureFabricDialog> createState() => _MeasureFabricDialogState();
}

class _MeasureFabricDialogState extends State<_MeasureFabricDialog> {
  /// A field's controller by its path: `weighed.mass_g`,
  /// `stretch_bias.loads.1.length_mm`, `thickness_mm.`.
  final _fields = <String, TextEditingController>{};

  String get _id => widget.garment['id'] as String;

  Map<String, dynamic> get _measured =>
      ((widget.garment['measured'] as Map?)?['measurements'] as Map?)
          ?.cast<String, dynamic>() ??
      const {};

  /// Every field's path and unit.
  Iterable<(String, _Unit)> _paths(_Test t) sync* {
    for (final (f, u) in t.fields) {
      yield ('${t.key}.$f', u);
    }
    if (t.loads) {
      for (var i = 0; i < _loadCount; i++) {
        yield ('${t.key}.loads.$i.mass_g', _Unit.grams);
        yield ('${t.key}.loads.$i.length_mm', _Unit.length);
      }
    }
  }

  /// A stored reading (mm, g, °) as typed in its field.
  String _shown(_Unit u, Object? v) => switch (v) {
    // Without trailing zeros: "9", not "9.00".
    final num n =>
      switch (u) {
            _Unit.length => context.fieldText(Quantity.cm, n / 10, 2),
            _Unit.thickness => context.fieldText(Quantity.mm, n, 2),
            _ => context.decimal(n, 2),
          }
          .replaceFirstMapped(RegExp(r'([.,]\d*?)0+$'), (m) => m[1] ?? '')
          .replaceFirst(RegExp(r'[.,]$'), ''),
    _ => '',
  };

  /// A field back as stored (mm, g, °); null if empty or not a number.
  double? _value(_Unit u, String text) => switch (u) {
    _Unit.length => switch (context.fieldValue(Quantity.cm, text)) {
      final cm? => cm * 10,
      null => null,
    },
    _Unit.thickness => context.fieldValue(Quantity.mm, text),
    _ => _parseNumber(text),
  };

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_fields.isNotEmpty) return;
    // Refused readings come back; taken ones are the garment's now.
    var tried = _tried[_id];
    if (tried != null && tried.$1 == jsonEncode(_measured)) {
      _tried.remove(_id);
      tried = null;
    }
    for (final t in _tests) {
      for (final (path, u) in _paths(t)) {
        final parts = path.split('.');
        Object? v = _measured[parts[0]];
        for (final part in parts.skip(1).where((p) => p.isNotEmpty)) {
          v = switch (v) {
            final Map m => m[part],
            final List list => list.elementAtOrNull(int.parse(part)),
            _ => null,
          };
        }
        _fields[path] = TextEditingController(
          text: tried?.$2[path] ?? _shown(u, v),
        )..addListener(() => setState(() {}));
      }
    }
  }

  @override
  void dispose() {
    for (final c in _fields.values) {
      c.dispose();
    }
    super.dispose();
  }

  /// A test's reading as the command takes it; null if left empty; the
  /// test's name in [_incomplete] if partly filled.
  Object? _reading(_Test t, List<String> incomplete) {
    double? read(String path, _Unit u) => _value(u, _fields[path]!.text);
    bool typed(String path) => _fields[path]!.text.trim().isNotEmpty;
    final paths = _paths(t).toList();
    if (!paths.any((p) => typed(p.$1))) return null;
    // A load row is optional; every other field is needed.
    final needed = paths.where((p) => !p.$1.contains('.loads.'));
    final loads = <Map<String, double>>[];
    var ok = needed.every((p) => read(p.$1, p.$2) != null);
    for (var i = 0; t.loads && i < _loadCount; i++) {
      final m = read('${t.key}.loads.$i.mass_g', _Unit.grams);
      final len = read('${t.key}.loads.$i.length_mm', _Unit.length);
      if (m != null && len != null) {
        loads.add({'mass_g': m, 'length_mm': len});
      } else if (typed('${t.key}.loads.$i.mass_g') ||
          typed('${t.key}.loads.$i.length_mm')) {
        ok = false;
      }
    }
    if (!ok || (t.loads && loads.isEmpty)) {
      incomplete.add(_testText(context.l, t.key).$1);
      return null;
    }
    if (t.fields case [('', final u)]) return read('${t.key}.', u);
    return {
      for (final (f, u) in t.fields) f: read('${t.key}.$f', u),
      if (t.loads) 'loads': loads,
    };
  }

  /// The fitted values, in plain words.
  String? _fit() {
    final fit = (widget.garment['measured'] as Map?)?['fit'] as Map?;
    if (fit == null) return null;
    final l = context.l;
    String n(Object? v, int digits) => context.decimal(v as num, digits);
    final warp = fit['stretch_warp_n_m'];
    final weft = fit['stretch_weft_n_m'];
    return [
      if (fit['thickness_mm'] != null)
        '${l.measureThickness} ${n(fit['thickness_mm'], 2)} mm',
      if (warp != null || weft != null)
        '${l.measureFitStretch} ${warp == null ? '–' : n(warp, 0)}'
            ' / ${weft == null ? '–' : n(weft, 0)} N/m',
      if (fit['shear_n_m'] != null)
        '${l.measureFitShear} ${n(fit['shear_n_m'], 1)} N/m',
      if (fit['bending_un_m'] != null)
        '${l.measureFitBending} ${n(fit['bending_un_m'], 1)} µN·m',
      if (fit['friction'] != null)
        '${l.measureFriction} ${n(fit['friction'], 2)}',
    ].join(' · ');
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final incomplete = <String>[];
    final measurements = <String, Object?>{
      for (final t in _tests) t.key: ?_reading(t, incomplete),
    };
    String unit(_Unit u) => switch (u) {
      _Unit.length => context.unitOf(Quantity.cm),
      _Unit.thickness => context.unitOf(Quantity.mm),
      _Unit.grams => 'g',
      _Unit.degrees => '°',
    };
    Widget field(String label, String path, _Unit u) => Expanded(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: ts(fontSize: 11.5, color: p.textMuted)),
          const SizedBox(height: 2),
          _NumberField(
            key: Key('measure-$path'),
            controller: _fields[path]!,
            unit: unit(u),
          ),
        ],
      ),
    );
    String label(String f) => switch (f) {
      'length_mm' => l.measureLength,
      'width_mm' => l.measureWidth,
      'mass_g' => l.measureMass,
      'overhang_mm' => l.measureOverhang,
      'drop_mm' => l.measureDrop,
      _ => l.measureValue,
    };
    Widget row(List<Widget> fields) => Padding(
      padding: const EdgeInsets.only(top: Space.xs),
      child: Row(
        children: [
          for (final (i, f) in fields.indexed) ...[
            if (i > 0) const SizedBox(width: Space.xs),
            f,
          ],
          // Rows of one or two fields keep the widths of three.
          for (var i = fields.length; i < 3; i++) ...[
            const SizedBox(width: Space.xs),
            const Expanded(child: SizedBox()),
          ],
        ],
      ),
    );
    final fit = _fit();
    return AlertDialog(
      title: Text(l.measureFabricTitle),
      content: SizedBox(
        width: 520,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                l.measureFabricIntro,
                style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
              ),
              if (fit != null && fit.isNotEmpty) ...[
                const SizedBox(height: Space.s),
                Text(
                  l.measureFitted(fit),
                  style: ts(fontSize: 12.5, height: 1.45, color: p.text),
                ),
              ],
              for (final t in _tests) ...[
                const SizedBox(height: Space.m),
                Text(
                  _testText(l, t.key).$1,
                  style: ts(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: p.text,
                  ),
                ),
                Text(
                  _testText(l, t.key).$2,
                  style: ts(fontSize: 12, height: 1.4, color: p.textMuted),
                ),
                row([
                  for (final (f, u) in t.fields)
                    field(
                      t.loads && f == 'length_mm' ? l.measureMarks : label(f),
                      '${t.key}.$f',
                      u,
                    ),
                ]),
                for (var i = 0; t.loads && i < _loadCount; i++)
                  row([
                    field(
                      l.measureLoad(i + 1),
                      '${t.key}.loads.$i.mass_g',
                      _Unit.grams,
                    ),
                    field(
                      l.measureMarks,
                      '${t.key}.loads.$i.length_mm',
                      _Unit.length,
                    ),
                  ]),
              ],
              if (incomplete.isNotEmpty) ...[
                const SizedBox(height: Space.m),
                Text(
                  l.measureIncomplete(incomplete.join(', ')),
                  style: ts(fontSize: 12.5, color: p.danger),
                ),
              ],
            ],
          ),
        ),
      ),
      actions: [
        if (_measured.isNotEmpty)
          TextButton(
            key: const Key('measure-forget'),
            onPressed: () {
              _tried.remove(_id);
              Navigator.pop(context, {
                'type': 'garment.measure_fabric',
                'garment': _id,
              });
            },
            child: Text(l.measureForget),
          ),
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('measure-use'),
          onPressed: incomplete.isEmpty && measurements.isNotEmpty
              ? () {
                  _tried[_id] = (
                    jsonEncode(measurements),
                    {for (final e in _fields.entries) e.key: e.value.text},
                  );
                  Navigator.pop(context, {
                    'type': 'garment.measure_fabric',
                    'garment': _id,
                    'measurements': measurements,
                  });
                }
              : null,
          child: Text(l.measureUse),
        ),
      ],
    );
  }
}
