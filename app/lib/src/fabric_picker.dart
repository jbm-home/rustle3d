// A garment's fabric: a button showing the one it has, which unfolds the
// fabrics by family under it, each as a picture (docs/specs/05).

import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';
import 'i18n.dart';
import 'picture_tile.dart';
import 'rust/api/engine.dart';

/// A fabric's name and blurb.
(String, String) _text(L l, String id) => switch (id) {
  'cotton' => (l.fabricCotton, l.fabricCottonBlurb),
  'denim' => (l.fabricDenim, l.fabricDenimBlurb),
  'jersey' => (l.fabricJersey, l.fabricJerseyBlurb),
  'silk' => (l.fabricSilk, l.fabricSilkBlurb),
  'wool' => (l.fabricWool, l.fabricWoolBlurb),
  'tulle' => (l.fabricTulle, l.fabricTulleBlurb),
  'stiff_net' => (l.fabricStiffNet, l.fabricStiffNetBlurb),
  'organza' => (l.fabricOrganza, l.fabricOrganzaBlurb),
  'satin' => (l.fabricSatin, l.fabricSatinBlurb),
  'taffeta' => (l.fabricTaffeta, l.fabricTaffetaBlurb),
  'brocade' => (l.fabricBrocade, l.fabricBrocadeBlurb),
  'linen' => (l.fabricLinen, l.fabricLinenBlurb),
  'viscose' => (l.fabricViscose, l.fabricViscoseBlurb),
  'gabardine' => (l.fabricGabardine, l.fabricGabardineBlurb),
  'sweatshirting' => (l.fabricSweatshirting, l.fabricSweatshirtingBlurb),
  'stretch_knit' => (l.fabricStretchKnit, l.fabricStretchKnitBlurb),
  'chiffon' => (l.fabricChiffon, l.fabricChiffonBlurb),
  'crepe' => (l.fabricCrepe, l.fabricCrepeBlurb),
  'corduroy' => (l.fabricCorduroy, l.fabricCorduroyBlurb),
  'velvet' => (l.fabricVelvet, l.fabricVelvetBlurb),
  'lace' => (l.fabricLace, l.fabricLaceBlurb),
  'lambskin' => (l.fabricLambskin, l.fabricLambskinBlurb),
  'cowhide' => (l.fabricCowhide, l.fabricCowhideBlurb),
  'suede' => (l.fabricSuede, l.fabricSuedeBlurb),
  'imitation_leather' => (
    l.fabricImitationLeather,
    l.fabricImitationLeatherBlurb,
  ),
  'patent' => (l.fabricPatent, l.fabricPatentBlurb),
  _ => (id, ''),
};

String _familyName(L l, String family) => switch (family) {
  'everyday' => l.fabricFamilyEveryday,
  'knit' => l.fabricFamilyKnit,
  'flowing' => l.fabricFamilyFlowing,
  'dressy' => l.fabricFamilyDressy,
  'sheer' => l.fabricFamilySheer,
  'leather' => l.fabricFamilyLeather,
  _ => family,
};

/// The fabrics' pictures, the same for every project: drawn once, off the
/// UI thread. Empty without a graphics card: the tiles keep their colour.
Future<Map<String, Uint8List>>? _drawn;

Future<Map<String, Uint8List>> _pictures() => _drawn ??= () async {
  try {
    final all = await Engine.fabricPreviews(size: 176);
    return {for (final f in all) f.fabric: f.png};
  } on ApiError {
    return <String, Uint8List>{};
  }
}();

class FabricPicker extends StatefulWidget {
  const FabricPicker({
    super.key,
    required this.current,
    required this.onPick,
    this.title,
  });

  /// Whose fabric it is, over the button; else "Fabric".
  final String? title;

  final String current;
  final ValueChanged<String> onPick;

  @override
  State<FabricPicker> createState() => _FabricPickerState();
}

class _FabricPickerState extends State<FabricPicker> {
  Map<String, Uint8List> _images = const {};
  bool _open = false;

  /// Tiles to a row.
  static const _perRow = 3;

  @override
  void initState() {
    super.initState();
    _pictures().then((images) {
      if (mounted) setState(() => _images = images);
    });
  }

  /// The families in order, each with its fabrics. In the side panel, it
  /// hides nothing of the garment, which changes as they are tried.
  Widget _list(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final families = <String, List<FabricSwatch>>{};
    for (final f in Engine.fabrics()) {
      (families[f.family] ??= []).add(f);
    }
    return LayoutBuilder(
      key: const Key('fabric-list'),
      builder: (context, box) {
        final side = ((box.maxWidth - (_perRow - 1) * Space.s) / _perRow)
            .floorToDouble();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final MapEntry(key: family, value: fabrics)
                in families.entries) ...[
              const SizedBox(height: Space.m),
              Text(
                _familyName(l, family),
                style: ts(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: p.textMuted,
                ),
              ),
              const SizedBox(height: Space.xs),
              Wrap(
                spacing: Space.s,
                runSpacing: Space.s,
                children: [for (final f in fabrics) _tile(l, f, side)],
              ),
            ],
          ],
        );
      },
    );
  }

  Widget _tile(L l, FabricSwatch f, double side) {
    final (name, blurb) = _text(l, f.id);
    return Tooltip(
      message: '$name · $blurb',
      child: PictureTile(
        key: Key('fabric_${f.id}'),
        name: name,
        picture: _images[f.id],
        chosen: f.id == widget.current,
        onTap: () => widget.onPick(f.id),
        side: side,
        nameLines: 2,
        placeholder: ColoredBox(color: Color(f.argb)),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final (name, blurb) = _text(l, widget.current);
    final image = _images[widget.current];
    final radius = BorderRadius.circular(kRadius);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          widget.title ?? l.fabric,
          style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
        ),
        const SizedBox(height: Space.s),
        Material(
          color: p.surfaceMuted,
          borderRadius: radius,
          child: InkWell(
            key: const Key('fabric'),
            borderRadius: radius,
            onTap: () => setState(() => _open = !_open),
            child: Padding(
              padding: const EdgeInsets.all(Space.s),
              child: Row(
                children: [
                  ClipRRect(
                    borderRadius: BorderRadius.circular(kRadius * 0.7),
                    child: SizedBox.square(
                      dimension: 44,
                      child: image == null
                          ? ColoredBox(color: p.border)
                          : Image.memory(
                              image,
                              fit: BoxFit.cover,
                              gaplessPlayback: true,
                            ),
                    ),
                  ),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          name,
                          style: ts(
                            fontSize: 13.5,
                            fontWeight: FontWeight.w600,
                            color: p.text,
                          ),
                        ),
                        Text(
                          blurb,
                          style: ts(fontSize: 12, color: p.textMuted),
                        ),
                      ],
                    ),
                  ),
                  Icon(
                    _open
                        ? Icons.expand_less_rounded
                        : Icons.expand_more_rounded,
                    color: p.textMuted,
                  ),
                ],
              ),
            ),
          ),
        ),
        if (_open) _list(context),
      ],
    );
  }
}
