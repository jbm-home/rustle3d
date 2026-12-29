// The body's settings in the right panel (spec 63): choose a preset, enter
// measurements, fit the avatar, and manage the user's own presets; its
// appearance (skin, face, hair, underwear, shoes, spec 61).

import 'dart:convert';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'body_picker.dart' show nearestSizeText;
import 'busy.dart';
import 'design/tokens.dart';
import 'i18n.dart';
import 'measurements.dart';
import 'picture_tile.dart';
import 'region.dart';
import 'rust/api/engine.dart';
import 'rust/api/library.dart';

/// Ranges accepted by the `avatar.set` command (cm).
const _ranges = {
  'height_cm': (50.0, 220.0),
  'bust_cm': (35.0, 170.0),
  'waist_cm': (33.0, 170.0),
  'hips_cm': (35.0, 180.0),
};

/// A child's age accepted by `avatar.set` (years).
const _ages = (0.0, 18.0);

/// Cups by the bust's excess over the underbust (cm) at their middle, 2 cm
/// apart (EN 13402 letters).
const _cups = {
  'AA': 11.0,
  'A': 13.0,
  'B': 15.0,
  'C': 17.0,
  'D': 19.0,
  'E': 21.0,
  'F': 23.0,
  'G': 25.0,
};

/// The avatar's looks, as `avatar.set_skin` names them, with their colour
/// (the skin tones as `r3d_core::Skin::rgb`; the dress form's as the light
/// 3D view draws it).
const bodySkins = {
  'mannequin': Color(0xFFD9DCE3),
  'light': Color(0xFFE1B899),
  'medium': Color(0xFFC69472),
  'tan': Color(0xFFA87B5C),
  'brown': Color(0xFF7A4E35),
  'dark': Color(0xFF4A2E21),
};

String _skinName(L l, String skin) => switch (skin) {
  'light' => l.skinLight,
  'medium' => l.skinMedium,
  'tan' => l.skinTan,
  'brown' => l.skinBrown,
  'dark' => l.skinDark,
  _ => l.skinMannequin,
};

/// The hairstyles, as `avatar.set_hair` names them, by group
/// (`r3d_core::HairGroup`), in `Hairstyle::ALL`'s order.
const _hairGroups = <(String, List<String>)>[
  (
    'short',
    [
      'short1',
      'short2',
      'short3',
      'short4',
      'afro',
      'messy',
      'crew',
      'layered',
      'side_part',
    ],
  ),
  (
    'bob',
    [
      'bob1',
      'bob2',
      'bob_cut',
      'blunt_bob',
      'blunt_bob_fringe',
      'curled_bob',
      'curled_bob_fringe',
      'inverted_bob',
      'inverted_bob_fringe',
      'asymmetric_bob',
      'short_bob',
      'shoulder_bob',
    ],
  ),
  (
    'long',
    [
      'long',
      'long_straight',
      'long_loose',
      'long_side_part',
      'long_fringe',
      'shaggy',
      'tousled',
      'long_flower',
      'feathered',
    ],
  ),
  (
    'tied',
    [
      'ponytail',
      'braid',
      'double_braid',
      'french_braid',
      'braided_bun',
      'loose_braid',
      'bun',
      'headband',
      'updo',
      'half_up',
      'half_up_loose',
      'bun_braids',
    ],
  ),
];

String _hairGroupName(L l, String group) => switch (group) {
  'short' => l.hairGroupShort,
  'bob' => l.hairGroupBob,
  'long' => l.hairGroupLong,
  _ => l.hairGroupTied,
};

/// A hairstyle's name: its group and its rank there.
String _hairstyleName(L l, String style) {
  for (final (group, styles) in _hairGroups) {
    final n = styles.indexOf(style) + 1;
    if (n > 0) {
      return switch (group) {
        'short' => l.hairShort(n),
        'bob' => l.hairBob(n),
        'long' => l.hairLong(n),
        _ => l.hairTied(n),
      };
    }
  }
  return l.hairNone;
}

/// The hair colours, as `avatar.set_hair` names them, with their colour
/// (`r3d_core::HairColour::rgb`).
const _hairColours = {
  'black': Color(0xFF231C18),
  'dark_brown': Color(0xFF3E2A1E),
  'brown': Color(0xFF6B4A33),
  'auburn': Color(0xFF8A4527),
  'blonde': Color(0xFFC8A46E),
  'grey': Color(0xFFA8A39C),
};

String _hairColourName(L l, String colour) => switch (colour) {
  'black' => l.hairBlack,
  'brown' => l.hairBrown,
  'auburn' => l.hairAuburn,
  'blonde' => l.hairBlonde,
  'grey' => l.hairGrey,
  _ => l.hairDarkBrown,
};

/// The underwear's tops and bottoms, as `avatar.set_underwear` names
/// them.
const _underwearTops = ['auto', 'none', 'bra'];
const _underwearBottoms = ['auto', 'none', 'briefs', 'boxers'];

String _underwearName(L l, String piece) => switch (piece) {
  'none' => l.underwearNone,
  'bra' => l.underwearBra,
  'briefs' => l.underwearBriefs,
  'boxers' => l.underwearBoxers,
  _ => l.underwearAuto,
};

/// The underwear's colours, as `avatar.set_underwear` names them, with
/// their colour (`r3d_core::UnderwearColour::rgb`).
const _underwearColours = {
  'charcoal': Color(0xFF3A3D42),
  'black': Color(0xFF1C1C1E),
  'white': Color(0xFFEDEBE6),
  'beige': Color(0xFFCDB49A),
  'navy': Color(0xFF22304A),
  'rose': Color(0xFFC98C93),
};

String _underwearColourName(L l, String colour) => switch (colour) {
  'black' => l.underwearBlack,
  'white' => l.underwearWhite,
  'beige' => l.underwearBeige,
  'navy' => l.underwearNavy,
  'rose' => l.underwearRose,
  _ => l.underwearCharcoal,
};

/// The shoes, as `avatar.set_shoes` names them.
const _shoeStyles = [
  'none',
  'town',
  'plain',
  'trainers',
  'ballet_flats',
  'bow_flats',
  'ankle_boots',
  'long_toe_boots',
];

String _shoeName(L l, String style) => switch (style) {
  'town' => l.shoesTown,
  'plain' => l.shoesPlain,
  'trainers' => l.shoesTrainers,
  'ballet_flats' => l.shoesBalletFlats,
  'bow_flats' => l.shoesBowFlats,
  'ankle_boots' => l.shoesAnkleBoots,
  'long_toe_boots' => l.shoesLongToeBoots,
  _ => l.shoesNone,
};

/// The shoes' colours, as `avatar.set_shoes` names them, with their colour
/// (`r3d_core::ShoeColour::rgb`).
const _shoeColours = {
  'black': Color(0xFF2A2A2C),
  'brown': Color(0xFF5E3A24),
  'tan': Color(0xFFA9764A),
  'white': Color(0xFFDEDCD6),
  'navy': Color(0xFF2B3B5C),
  'red': Color(0xFF8E2B2B),
};

String _shoeColourName(L l, String colour) => switch (colour) {
  'brown' => l.shoesBrown,
  'tan' => l.shoesTan,
  'white' => l.shoesWhite,
  'navy' => l.shoesNavy,
  'red' => l.shoesRed,
  _ => l.shoesBlack,
};

/// The cup nearest the bust's excess over the underbust `cm`.
String _cupOf(double cm) => _cups.entries
    .reduce((a, b) => (a.value - cm).abs() <= (b.value - cm).abs() ? a : b)
    .key;

String _label(L l, String key) => switch (key) {
  'height_cm' => l.measHeight,
  'bust_cm' => l.measBust,
  'waist_cm' => l.sizeWaist,
  'hips_cm' => l.sizeHips,
  _ => key,
};

/// The body as the right panel edits it: what `avatar.get` last said, and
/// what is typed and not applied yet, kept while another line is looked
/// at.
class BodyEdit extends ChangeNotifier {
  BodyEdit({
    required this.engine,
    required this.libraryDir,
    required this.onChanged,
  });

  final Engine engine;
  final String libraryDir;

  /// After each change of the body.
  final VoidCallback onChanged;

  List<Map<String, dynamic>> _presets = const [];
  String? _preset;
  double _masculinity = 0;
  final _fields = {for (final k in _ranges.keys) k: TextEditingController()};

  /// A child's body (`age_years` set), and its age.
  bool _child = false;
  final _age = TextEditingController();
  Map<String, dynamic>? _achieved;
  List<Map<String, dynamic>> _measures = const [];

  /// The cup chosen, applied with the measurements; null: as it is.
  String? _cup;

  /// How the body looks (`avatar.get`'s `skin`).
  String _skin = 'mannequin';

  /// Its hair (`avatar.get`'s `hair`): style and colour.
  String _hairStyle = 'none';
  String _hairColour = 'dark_brown';

  /// Its underwear (`avatar.get`'s `underwear`).
  Map<String, dynamic> _underwear = const {};

  /// Its shoes (`avatar.get`'s `shoes`): style and colour.
  String _shoeStyle = 'none';
  String _shoeColour = 'black';

  /// Its face (`avatar.get`'s `face`), and the faces offered its body:
  /// none for a child.
  int _face = 1;
  List<int> _faces = const [];

  /// The body's head with each face and in each hairstyle, its feet in
  /// each kind of shoes, and the look they were drawn for.
  Map<int, Uint8List> _facePreviews = const {};
  Map<String, Uint8List> _previews = const {};
  Map<String, Uint8List> _shoePreviews = const {};
  String? _previewsOf;

  /// The appearance's sections that are open.
  Set<String> _unfolded = const {'skin'};

  bool _naming = false;
  final _name = TextEditingController();
  String? _error;

  /// Something typed waits for Apply.
  bool get typed => _typed;
  bool _typed = false;

  /// The body of the project as last read, as JSON.
  String? _body;

  /// The state of the project last read.
  Object? _read;

  /// The region the fields are written in, once known.
  Region? _region;

  /// The fields' exact values (cm) until they are typed in: inches show
  /// rounded.
  final _exact = <String, double>{};

  bool _gone = false;

  @override
  void dispose() {
    _gone = true;
    for (final c in [..._fields.values, _name, _age]) {
      c.dispose();
    }
    super.dispose();
  }

  void _change(VoidCallback change) {
    if (_gone) return;
    change();
    notifyListeners();
  }

  /// Reads the body again when [state] of the project is not the one last
  /// read (a step done or undone), and writes the fields in [region]'s
  /// units. Called while the body's settings are built.
  void _sync(Object state, Region region) {
    final was = _region;
    _region = region;
    if (was != null && was != region) {
      convertCmFields(_fields.values, was, region);
    }
    if (state == _read) return;
    _read = state;
    if (_presets.isEmpty) _loadPresets();
    try {
      final got = jsonDecode(engine.run(stepJson: '{"type":"avatar.get"}'));
      if (got is Map<String, dynamic>) _show(got);
    } on ApiError {
      // Its imported file is missing: the Check tab says so.
    }
  }

  /// What `avatar.get` says of the body. Something typed stays, unless
  /// the body itself is another one.
  void _show(Map<String, dynamic> got) {
    final body = got['body'] as Map<String, dynamic>?;
    final now = jsonEncode([body, got['preset']]);
    if (body != null && now != _body) {
      _body = now;
      _preset = got['preset'] as String?;
      _typed = false;
      _cup = null;
      _setBody(body);
    }
    _achieved = got['achieved'] as Map<String, dynamic>?;
    _skin = got['skin'] as String? ?? 'mannequin';
    final hair = got['hair'] as Map<String, dynamic>?;
    _hairStyle = hair?['style'] as String? ?? 'none';
    _hairColour = hair?['colour'] as String? ?? 'dark_brown';
    _underwear = (got['underwear'] as Map<String, dynamic>?) ?? const {};
    final shoes = got['shoes'] as Map<String, dynamic>?;
    _shoeStyle = shoes?['style'] as String? ?? 'none';
    _shoeColour = shoes?['colour'] as String? ?? 'black';
    _face = (got['face'] as num?)?.toInt() ?? 1;
    final masculine = ((body?['masculinity'] as num?) ?? 0) >= 0.5;
    // Twelve faces each: face 6 for men only, 13 for women only.
    _faces = body == null || body['age_years'] != null
        ? const []
        : [
            for (var n = 1; n <= 13; n++)
              if (n != (masculine ? 13 : 6)) n,
          ];
    _measures = ((got['measures'] as List?) ?? const [])
        .cast<Map<String, dynamic>>();
  }

  void _loadPresets() {
    _presets = (jsonDecode(bodyPresets(libraryDir: libraryDir)) as List)
        .cast<Map<String, dynamic>>();
  }

  void _setBody(Map<String, dynamic> body) {
    _masculinity = (body['masculinity'] as num).toDouble();
    for (final e in _fields.entries) {
      final cm = (body[e.key] as num).toDouble();
      e.value.text = cmText(_region ?? const Region(), cm);
      _exact[e.key] = cm;
    }
    final age = body['age_years'] as num?;
    _child = age != null;
    if (age != null) {
      _age.text = age % 1 == 0 ? age.toStringAsFixed(0) : '$age';
    }
  }

  /// Something typed or chosen, applied later.
  void _type(VoidCallback change) => _change(() {
    change();
    _typed = true;
    _preset = null;
    _error = null;
  });

  /// Back to the project's body.
  void cancel() => _change(() {
    _typed = false;
    _cup = null;
    _error = null;
    if (_body case final body?) {
      final [was, preset] = jsonDecode(body) as List;
      _preset = preset as String?;
      _setBody(was as Map<String, dynamic>);
    }
  });

  /// The body typed; null, with the reason in [_error], when a field is
  /// out of its range.
  Map<String, Object>? _readBody(BuildContext context) {
    final l = context.l;
    final body = <String, Object>{'masculinity': _masculinity};
    final region = context.region;
    for (final e in _fields.entries) {
      final v = _exact[e.key] ?? cmOf(region, e.value.text);
      final (min, max) = _ranges[e.key]!;
      // A field that rounds to a bound is within it.
      if (v == null || v < min - 0.05 || v > max + 0.05) {
        _change(
          () => _error = l.measBetween(
            _label(l, e.key),
            cmText(region, min),
            cmText(region, max),
            region.cmUnit(l),
          ),
        );
        return null;
      }
      body[e.key] = v.clamp(min, max);
    }
    if (_child) {
      final v = double.tryParse(_age.text.replaceAll(',', '.'));
      final (min, max) = _ages;
      if (v == null || v < min || v > max) {
        _change(
          () => _error = l.measBetween(
            l.bodyAge,
            '${min.round()}',
            '${max.round()}',
            l.bodyAgeYears,
          ),
        );
        return null;
      }
      body['age_years'] = v;
    }
    return body;
  }

  /// The bust in its field (cm), null while it is not a number.
  double? get _bust =>
      _exact['bust_cm'] ??
      cmOf(_region ?? const Region(), _fields['bust_cm']!.text);

  /// A cup for an adult feminine body only.
  bool get _hasCup => !_child && _masculinity < 0.5;

  /// The bust's excess over the underbust (cm): the chosen cup's, else
  /// the body's.
  double? _cupExcess() {
    if (_cups[_cup] case final excess?) return excess;
    final under = _measures.where((m) => m['name'] == 'underbust').firstOrNull;
    final bust = _bust;
    if (under == null || bust == null) return null;
    return bust - (under['cm'] as num).toDouble();
  }

  /// Fit the body again with [step], off the UI thread, with a card
  /// saying so (seconds). Whether it was done.
  Future<bool> _fit(BuildContext context, Map<String, Object?> step) async {
    try {
      await runBusy(
        context,
        engine,
        context.l.busyBodyTitle,
        () => engine.runLong(stepJson: jsonEncode(step)),
      );
    } on ApiError catch (e) {
      if (context.mounted) _fail(context, e);
      return false;
    }
    if (_gone) return false;
    _change(() => _error = null);
    onChanged();
    return true;
  }

  void _fail(BuildContext context, ApiError e) =>
      _change(() => _error = context.error(e));

  /// Fit the body to what is typed. A chosen cup types the underbust
  /// under the bust, in the same undo step.
  Future<void> apply(BuildContext context) async {
    final body = _readBody(context);
    if (body == null) return;
    final set = {'type': 'avatar.set', 'body': body, 'preset': ?_preset};
    final cup = _hasCup ? _cups[_cup] : null;
    // Read again from the project, even when the body is the same.
    final was = _body;
    _body = null;
    final done = await _fit(
      context,
      cup == null
          ? set
          : {
              'type': 'batch',
              'label': 'avatar.set',
              'commands': [
                set,
                {
                  'type': 'avatar.set_measures',
                  'measures': {
                    'underbust': (body['bust_cm']! as num).toDouble() - cup,
                  },
                },
              ],
            },
    );
    if (!done) _body = was;
  }

  /// Type one of the other measurements (cm), or with null bring its
  /// estimate back.
  Future<void> _setMeasure(BuildContext context, String name, double? cm) =>
      _fit(context, {
        'type': 'avatar.set_measures',
        'measures': {name: cm},
      });

  void _choosePreset(BuildContext context, String? name) {
    final preset = _presets.where((p) => p['name'] == name).firstOrNull;
    if (preset == null) return;
    _change(() {
      _preset = name;
      _cup = null;
      _setBody(preset['body'] as Map<String, dynamic>);
    });
    apply(context);
  }

  void _savePreset(BuildContext context) {
    final body = _readBody(context);
    final name = _name.text.trim();
    if (body == null || name.isEmpty) return;
    try {
      saveBodyPreset(
        libraryDir: libraryDir,
        name: name,
        bodyJson: jsonEncode(body),
      );
    } on ApiError catch (e) {
      _fail(context, e);
      return;
    }
    _change(() {
      _naming = false;
      _preset = name;
      _loadPresets();
    });
    apply(context);
  }

  void _deletePreset() {
    final name = _preset;
    if (name == null) return;
    deleteBodyPreset(libraryDir: libraryDir, name: name);
    _change(() {
      _preset = null;
      _loadPresets();
    });
  }

  bool get _isCustom =>
      _presets.any((p) => p['name'] == _preset && p['builtin'] == false);

  /// The size the fields make on their chart ("40 (Woman)"), none while
  /// one is not a number.
  String? _nearestText(BuildContext context) {
    final body = <String, Object>{'masculinity': _masculinity};
    for (final e in _fields.entries) {
      final v = _exact[e.key] ?? cmOf(context.region, e.value.text);
      if (v == null) return null;
      body[e.key] = v;
    }
    if (_child) {
      final age = double.tryParse(_age.text.replaceAll(',', '.'));
      if (age == null) return null;
      body['age_years'] = age;
    }
    return nearestSizeText(context, body);
  }

  /// Change how the body looks, at once: its shape stays.
  void _look(BuildContext context, Map<String, Object> step) {
    try {
      engine.run(stepJson: jsonEncode(step));
    } on ApiError catch (e) {
      _fail(context, e);
      return;
    }
    _change(() => _error = null);
    onChanged();
  }

  void _setHair(BuildContext context, {String? style, String? colour}) =>
      _look(context, {
        'type': 'avatar.set_hair',
        'style': style ?? _hairStyle,
        'colour': colour ?? _hairColour,
      });

  void _setShoes(BuildContext context, {String? style, String? colour}) =>
      _look(context, {
        'type': 'avatar.set_shoes',
        'style': style ?? _shoeStyle,
        'colour': colour ?? _shoeColour,
      });

  void _toggle(String section) => _change(
    () => _unfolded = _unfolded.contains(section)
        ? ({..._unfolded}..remove(section))
        : {..._unfolded, section},
  );

  /// Draw the faces' pictures, and on a skin the hairstyles' and the
  /// shoes', for the body as it looks now, off the UI thread, while one of
  /// them shows.
  Future<void> _drawPreviews() async {
    if (!const ['face', 'hair', 'shoes'].any(_unfolded.contains)) return;
    final asked =
        '$_body $_skin $_hairColour $_shoeColour ${jsonEncode(_measures)}';
    if (asked == _previewsOf) return;
    _previewsOf = asked;
    // Older answers are dropped.
    bool stale() => _gone || asked != _previewsOf;
    try {
      final faces = await engine.facePreviews(size: 160);
      if (stale()) return;
      _change(() => _facePreviews = {for (final p in faces) p.face: p.png});
      if (_skin == 'mannequin') return;
      final shoes = await engine.shoePreviews(size: 160);
      if (stale()) return;
      _change(() => _shoePreviews = {for (final p in shoes) p.style: p.png});
      final previews = await engine.hairPreviews(size: 160);
      if (stale()) return;
      _change(() => _previews = {for (final p in previews) p.style: p.png});
    } on ApiError {
      // No pictures (no graphics card): the tiles keep their names.
    }
  }
}

/// The part of the body's settings a tab shows.
enum BodyPart { size, measures, look }

/// The body's settings under one tab, for the project in [state] (they
/// are read again when it changes).
class BodySettings extends StatelessWidget {
  const BodySettings({
    super.key,
    required this.edit,
    required this.state,
    required this.part,
  });

  final BodyEdit edit;
  final Object state;
  final BodyPart part;

  @override
  Widget build(BuildContext context) {
    edit._sync(state, context.region);
    return ListenableBuilder(
      listenable: edit,
      builder: (context, _) {
        final p = Tokens.of(context);
        final l = context.l;
        if (part == BodyPart.look) edit._drawPreviews();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ...switch (part) {
              BodyPart.size => _size(context, l),
              BodyPart.measures => [
                Text(
                  l.bodyMoreHint,
                  style: ts(fontSize: 12.5, color: p.textMuted, height: 1.4),
                ),
                Measurements(
                  measures: edit._measures,
                  onSet: (name, cm) => edit._setMeasure(context, name, cm),
                ),
              ],
              BodyPart.look => _look(context, l),
            },
            if (edit._error case final error?) ...[
              const SizedBox(height: Space.m),
              Text(error, style: ts(fontSize: 13, color: p.danger)),
            ],
          ],
        );
      },
    );
  }

  /// A name on the left, a field on the right.
  Widget _row(
    BuildContext context,
    String label,
    Widget field, {
    double width = 96,
  }) => Padding(
    padding: const EdgeInsets.only(top: Space.s),
    child: Row(
      children: [
        Expanded(
          child: Text(
            label,
            style: ts(fontSize: 13, color: Tokens.of(context).text),
          ),
        ),
        const SizedBox(width: Space.s),
        SizedBox(width: width, child: field),
      ],
    ),
  );

  static InputDecoration _dense({String? unit}) => InputDecoration(
    isDense: true,
    contentPadding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
    suffixText: unit == null ? null : ' $unit',
    border: const OutlineInputBorder(),
  );

  Widget _numberField(
    BuildContext context, {
    Key? key,
    required TextEditingController text,
    required String unit,
    VoidCallback? typed,
  }) => TextField(
    key: key,
    controller: text,
    keyboardType: const TextInputType.numberWithOptions(decimal: true),
    inputFormatters: [FilteringTextInputFormatter.allow(RegExp(r'[0-9.,]'))],
    onChanged: (_) => edit._type(typed ?? () {}),
    onSubmitted: (_) => edit.apply(context),
    textAlign: TextAlign.right,
    style: ts(fontSize: 13, tabular: true),
    decoration: _dense(unit: unit),
  );

  /// A choice between two, as wide as the panel.
  Widget _choice<T>(List<(T, String)> choices, T now, ValueChanged<T> onPick) =>
      Padding(
        padding: const EdgeInsets.only(top: Space.s),
        child: SegmentedButton<T>(
          showSelectedIcon: false,
          style: const ButtonStyle(
            visualDensity: VisualDensity.compact,
            padding: WidgetStatePropertyAll(
              EdgeInsets.symmetric(horizontal: Space.xs),
            ),
          ),
          segments: [
            for (final (value, name) in choices)
              ButtonSegment(
                value: value,
                // A long name in a narrow panel: smaller, not cut.
                label: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(name, maxLines: 1, style: ts(fontSize: 13)),
                ),
              ),
          ],
          selected: {now},
          onSelectionChanged: (s) => onPick(s.first),
        ),
      );

  /// The body's model, kind and measurements, and its presets.
  List<Widget> _size(BuildContext context, L l) {
    final p = Tokens.of(context);
    final presets = edit._presets;
    final excess = edit._cupExcess();
    final cup = edit._cup ?? (excess == null ? null : _cupOf(excess));
    final region = context.region;
    return [
      DropdownButtonFormField<String>(
        // A new field when the preset shown changes (undone, typed over).
        key: ValueKey('bodyPreset_${edit._preset}_${presets.length}'),
        isExpanded: true,
        initialValue: presets.any((x) => x['name'] == edit._preset)
            ? edit._preset
            : null,
        decoration: InputDecoration(
          isDense: true,
          labelText: l.bodyPreset,
          border: const OutlineInputBorder(),
        ),
        items: [
          for (final own in [false, true])
            for (final x in presets)
              if ((x['builtin'] == false) == own)
                DropdownMenuItem(
                  value: x['name'] as String,
                  child: Row(
                    children: [
                      if (own) ...[
                        Icon(
                          Icons.person_outline_rounded,
                          size: 16,
                          color: p.accent,
                        ),
                        const SizedBox(width: 6),
                      ],
                      Flexible(
                        child: Text(
                          own ? x['name'] as String : context.presetName(x),
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),
        ],
        onChanged: (name) => edit._choosePreset(context, name),
      ),
      _choice(
        [(false, l.bodyAdult), (true, l.bodyChild)],
        edit._child,
        (child) => edit._type(() {
          edit._child = child;
          if (child && edit._age.text.isEmpty) edit._age.text = '6';
        }),
      ),
      _choice(
        [
          (0.0, edit._child ? l.bodyGirl : l.bodyFeminine),
          (1.0, edit._child ? l.bodyBoy : l.bodyMasculine),
        ],
        edit._masculinity < 0.5 ? 0.0 : 1.0,
        (kind) => edit._type(() => edit._masculinity = kind),
      ),
      if (edit._child)
        _row(
          context,
          l.bodyAge,
          _numberField(
            context,
            key: const Key('body_age'),
            text: edit._age,
            unit: l.bodyAgeYears,
          ),
        ),
      for (final e in edit._fields.entries)
        _row(
          context,
          _label(l, e.key),
          _numberField(
            context,
            key: Key('body_${e.key}'),
            text: e.value,
            unit: region.cmUnit(l),
            typed: () => edit._exact.remove(e.key),
          ),
        ),
      if (edit._hasCup)
        Tooltip(
          message: excess == null
              ? ''
              : l.bodyCupHint('${cmText(region, excess)} ${region.cmUnit(l)}'),
          child: _row(
            context,
            l.bodyCup,
            DropdownButtonFormField<String>(
              // A new field when the cup shown changes.
              key: Key('bodyCup_$cup'),
              initialValue: cup,
              isExpanded: true,
              iconSize: 18,
              style: ts(fontSize: 13, color: p.text),
              decoration: _dense(),
              items: [
                for (final c in _cups.keys)
                  DropdownMenuItem(value: c, child: Text(c)),
              ],
              onChanged: (c) => edit._type(() => edit._cup = c),
            ),
          ),
        ),
      const SizedBox(height: Space.m),
      Row(
        children: [
          Expanded(
            child: Text(
              edit._nearestText(context) ?? '',
              key: const Key('bodyNearestSize'),
              style: ts(fontSize: 12.5, color: p.textMuted),
            ),
          ),
          const SizedBox(width: Space.s),
          const UnitsButton(),
        ],
      ),
      if (edit._achieved case final achieved?) ...[
        const SizedBox(height: Space.m),
        _Achieved(achieved: achieved),
      ],
      const SizedBox(height: Space.m),
      if (edit._naming)
        TextField(
          key: const Key('presetName'),
          controller: edit._name,
          autofocus: true,
          onSubmitted: (_) => edit._savePreset(context),
          decoration: InputDecoration(
            isDense: true,
            labelText: l.presetName,
            border: const OutlineInputBorder(),
            suffixIcon: IconButton(
              tooltip: l.save,
              onPressed: () => edit._savePreset(context),
              icon: const Icon(Icons.check_rounded, size: 18),
            ),
          ),
        )
      else
        Wrap(
          children: [
            TextButton.icon(
              onPressed: () => edit._change(() => edit._naming = true),
              icon: const Icon(Icons.bookmark_add_outlined, size: 18),
              label: Text(l.saveAsPreset),
            ),
            if (edit._isCustom)
              TextButton.icon(
                onPressed: edit._deletePreset,
                style: TextButton.styleFrom(foregroundColor: p.danger),
                icon: const Icon(Icons.delete_outline_rounded, size: 18),
                label: Text(l.deletePreset),
              ),
          ],
        ),
    ];
  }

  /// The skin, an adult's face, then the hair, the underwear and the shoes,
  /// which the dress form does not wear: sections that fold, what is chosen
  /// beside their names.
  List<Widget> _look(BuildContext context, L l) {
    final onSkin = edit._skin != 'mannequin';
    final rank = edit._faces.indexOf(edit._face) + 1;
    Widget section(
      String id,
      String title,
      String? chosen,
      List<Widget> Function() rows,
    ) => _FoldSection(
      key: Key('look_$id'),
      title: title,
      chosen: chosen,
      open: edit._unfolded.contains(id),
      onToggle: () => edit._toggle(id),
      children: rows,
    );
    return [
      section(
        'skin',
        l.bodySkin,
        _skinName(l, edit._skin),
        () => [
          Wrap(
            runSpacing: Space.s,
            children: [
              for (final e in bodySkins.entries)
                Swatch(
                  key: Key('skin_${e.key}'),
                  color: e.value,
                  name: _skinName(l, e.key),
                  chosen: e.key == edit._skin,
                  onTap: () => edit._look(context, {
                    'type': 'avatar.set_skin',
                    'skin': e.key,
                  }),
                  size: 30,
                ),
            ],
          ),
          if (!onSkin) ...[
            const SizedBox(height: Space.m),
            Text(
              l.bodyAppearanceHint,
              style: ts(
                fontSize: 12.5,
                height: 1.45,
                color: Tokens.of(context).textMuted,
              ),
            ),
          ],
        ],
      ),
      if (edit._faces.isNotEmpty)
        section(
          'face',
          l.bodyFace,
          rank > 0 ? l.faceName(rank) : null,
          () => [
            _Pictures(
              tiles: [
                for (final (i, n) in edit._faces.indexed)
                  (side) => PictureTile(
                    key: Key('face_$n'),
                    side: side,
                    name: l.faceName(i + 1),
                    picture: edit._facePreviews[n],
                    chosen: n == edit._face,
                    onTap: () => edit._look(context, {
                      'type': 'avatar.set_face',
                      'face': n,
                    }),
                  ),
              ],
            ),
          ],
        ),
      section(
        'hair',
        l.bodyHair,
        onSkin ? _hairstyleName(l, edit._hairStyle) : null,
        () => _hair(context, l, enabled: onSkin),
      ),
      section(
        'underwear',
        l.bodyUnderwear,
        null,
        () => _worn(context, l, enabled: onSkin),
      ),
      section(
        'shoes',
        l.bodyShoes,
        onSkin ? _shoeName(l, edit._shoeStyle) : null,
        () => _shoes(context, l, enabled: onSkin),
      ),
    ];
  }

  /// The shoes (on a skin, not on the dress form): one round swatch per
  /// colour, then each kind, a picture of the body's feet in it, the
  /// current one ringed.
  List<Widget> _shoes(BuildContext context, L l, {required bool enabled}) => [
    Wrap(
      runSpacing: Space.s,
      children: [
        for (final e in _shoeColours.entries)
          Swatch(
            key: Key('shoeColour_${e.key}'),
            color: e.value,
            name: _shoeColourName(l, e.key),
            chosen: e.key == edit._shoeColour,
            onTap: enabled
                ? () => edit._setShoes(context, colour: e.key)
                : null,
          ),
      ],
    ),
    const SizedBox(height: Space.m),
    _Pictures(
      tiles: [
        for (final style in _shoeStyles)
          (side) => PictureTile(
            key: Key('shoes_$style'),
            side: side,
            name: _shoeName(l, style),
            picture: enabled ? edit._shoePreviews[style] : null,
            chosen: style == edit._shoeStyle,
            onTap: enabled ? () => edit._setShoes(context, style: style) : null,
          ),
      ],
    ),
  ];

  /// The hair (drawn on a skin, not on the dress form): one round swatch
  /// per colour, then no hair and every style group by group, each a
  /// picture of the body's head wearing it, the current one ringed.
  List<Widget> _hair(BuildContext context, L l, {required bool enabled}) {
    Widget Function(double) tile(String style) =>
        (side) => PictureTile(
          key: Key('hair_$style'),
          side: side,
          name: _hairstyleName(l, style),
          picture: enabled ? edit._previews[style] : null,
          chosen: style == edit._hairStyle,
          onTap: enabled ? () => edit._setHair(context, style: style) : null,
        );
    return [
      Wrap(
        runSpacing: Space.s,
        children: [
          for (final e in _hairColours.entries)
            Swatch(
              key: Key('hairColour_${e.key}'),
              color: e.value,
              name: _hairColourName(l, e.key),
              chosen: e.key == edit._hairColour,
              onTap: enabled
                  ? () => edit._setHair(context, colour: e.key)
                  : null,
            ),
        ],
      ),
      const SizedBox(height: Space.m),
      _Pictures(tiles: [tile('none')]),
      for (final (group, styles) in _hairGroups) ...[
        const SizedBox(height: Space.m),
        Text(
          _hairGroupName(l, group),
          style: ts(
            fontSize: 12,
            fontWeight: FontWeight.w600,
            color: Tokens.of(context).textMuted,
          ),
        ),
        const SizedBox(height: Space.s),
        _Pictures(tiles: [for (final style in styles) tile(style)]),
      ],
    ];
  }

  /// The underwear (painted on a skin, not on the dress form): shown or
  /// not, its top and bottom, one round swatch per colour.
  List<Widget> _worn(BuildContext context, L l, {required bool enabled}) {
    final underwear = edit._underwear;
    final shown = underwear['shown'] as bool? ?? true;
    final colour = underwear['colour'] as String? ?? 'charcoal';
    final open = enabled && shown;
    void set(Map<String, Object> change) =>
        edit._look(context, {'type': 'avatar.set_underwear', ...change});
    Widget piece(String field, String label, List<String> choices) => _row(
      context,
      label,
      DropdownButtonFormField<String>(
        key: Key('underwear_$field'),
        isExpanded: true,
        iconSize: 18,
        style: ts(fontSize: 13, color: Tokens.of(context).text),
        initialValue: underwear[field] as String? ?? 'auto',
        decoration: _dense(),
        items: [
          for (final c in choices)
            DropdownMenuItem(
              value: c,
              key: Key('underwear_${field}_$c'),
              child: Text(
                _underwearName(l, c),
                overflow: TextOverflow.ellipsis,
              ),
            ),
        ],
        onChanged: open ? (c) => c == null ? null : set({field: c}) : null,
      ),
      width: 150,
    );
    return [
      Row(
        children: [
          Expanded(
            child: Text(
              l.underwearShow,
              style: ts(fontSize: 13, color: Tokens.of(context).text),
            ),
          ),
          Switch(
            key: const Key('underwearShown'),
            value: shown,
            onChanged: enabled ? (v) => set({'shown': v}) : null,
          ),
        ],
      ),
      piece('top', l.underwearTop, _underwearTops),
      piece('bottom', l.underwearBottom, _underwearBottoms),
      const SizedBox(height: Space.m),
      Wrap(
        runSpacing: Space.s,
        children: [
          for (final e in _underwearColours.entries)
            Swatch(
              key: Key('underwearColour_${e.key}'),
              color: e.value,
              name: _underwearColourName(l, e.key),
              chosen: e.key == colour,
              onTap: open ? () => set({'colour': e.key}) : null,
            ),
        ],
      ),
    ];
  }
}

/// Apply and Cancel, once something is typed.
class BodyApplyBar extends StatelessWidget {
  const BodyApplyBar({super.key, required this.edit});

  final BodyEdit edit;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: edit,
    builder: (context, _) {
      if (!edit.typed) return const SizedBox.shrink();
      final p = Tokens.of(context);
      final l = context.l;
      return Container(
        padding: const EdgeInsets.symmetric(
          horizontal: Space.m,
          vertical: Space.s,
        ),
        decoration: BoxDecoration(
          border: Border(top: BorderSide(color: p.border)),
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            TextButton(
              key: const Key('bodyCancel'),
              onPressed: edit.cancel,
              child: Text(l.cancel),
            ),
            const SizedBox(width: Space.s),
            FilledButton(
              key: const Key('bodyApply'),
              onPressed: () => edit.apply(context),
              child: Text(l.apply),
            ),
          ],
        ),
      );
    },
  );
}

/// Pictures in rows, three at least to a row.
class _Pictures extends StatelessWidget {
  const _Pictures({required this.tiles});

  /// Each tile, for the side of its picture.
  final List<Widget Function(double side)> tiles;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final count = max(3, (box.maxWidth + Space.s) ~/ (88 + Space.s));
      final side = ((box.maxWidth - Space.s * (count - 1)) / count)
          .floorToDouble();
      return Wrap(
        spacing: Space.s,
        runSpacing: Space.s,
        children: [for (final tile in tiles) tile(side)],
      );
    },
  );
}

/// A part of the appearance that folds, with what is chosen beside its
/// name.
class _FoldSection extends StatelessWidget {
  const _FoldSection({
    super.key,
    required this.title,
    required this.chosen,
    required this.open,
    required this.onToggle,
    required this.children,
  });

  final String title;
  final String? chosen;
  final bool open;
  final VoidCallback onToggle;
  final List<Widget> Function() children;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        InkWell(
          canRequestFocus: false,
          onTap: onToggle,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: Space.s),
            child: Row(
              children: [
                Icon(
                  open
                      ? Icons.expand_more_rounded
                      : Icons.chevron_right_rounded,
                  size: 18,
                  color: p.textMuted,
                ),
                const SizedBox(width: Space.xs),
                Text(
                  title,
                  style: ts(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: p.text,
                  ),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    chosen ?? '',
                    textAlign: TextAlign.end,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: ts(fontSize: 12.5, color: p.textMuted),
                  ),
                ),
              ],
            ),
          ),
        ),
        if (open) ...[...children(), const SizedBox(height: Space.m)],
      ],
    );
  }
}

/// One round swatch, ringed when chosen, named by its tooltip.
class Swatch extends StatelessWidget {
  const Swatch({
    super.key,
    required this.color,
    required this.name,
    required this.chosen,
    required this.onTap,
    this.size = 26,
  });

  final Color color;
  final String name;
  final bool chosen;
  final VoidCallback? onTap;
  final double size;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Tooltip(
      message: name,
      child: InkWell(
        customBorder: const CircleBorder(),
        onTap: onTap,
        child: Opacity(
          opacity: onTap == null ? 0.4 : 1,
          child: Container(
            width: size,
            height: size,
            margin: const EdgeInsets.only(right: Space.s),
            decoration: BoxDecoration(
              color: color,
              shape: BoxShape.circle,
              border: Border.all(
                color: chosen ? p.accent : p.textMuted.withValues(alpha: 0.3),
                width: chosen ? 2.5 : 1,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// What the fitted body actually measures.
class _Achieved extends StatelessWidget {
  const _Achieved({required this.achieved});

  final Map<String, dynamic> achieved;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final region = context.region;
    String v(String k) =>
        '${context.number(region.fromCm((achieved[k] as num).toDouble()), 1)} '
        '${region.cmUnit(context.l)}';
    return Text(
      context.l.fittedBody(
        v('height_cm'),
        v('bust_cm'),
        v('waist_cm'),
        v('hips_cm'),
      ),
      style: ts(fontSize: 12, height: 1.4, color: p.textMuted, tabular: true),
    );
  }
}
