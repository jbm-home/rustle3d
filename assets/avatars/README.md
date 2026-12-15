# Avatars

Body data shipped with Rustle3D. Every file here must have a license that
allows commercial redistribution, and an entry below.

| File | Source | License | Changes |
|------|--------|---------|---------|
| `makehuman-body.r3dbody` | MakeHuman assets, https://github.com/makehumancommunity/makehuman, commit `a8bc2d54ff0ac92e78ff71431b1023eda42bf482`: `3dobjs/base.obj`, 60 targets (`macrodetails`, `macrodetails/height`, `measure`, and from `breast` the adult feminine body's smaller and larger cups at average weight and muscle, firm), the default skeleton `rigs/default.mhskel` and its weights `rigs/default_weights.mhw` | CC0 1.0 Universal (MakeHuman `LICENSE.md` §C and `LICENSE.ASSETS.md`; the skeleton and weight files also carry `"license": "CC0"`) | Body group only (helper geometry removed), quads split into triangles, decimetres → metres, feet moved to y = 0; the feminine and masculine targets are the average of MakeHuman's african/asian/caucasian targets, for each of its ages "young" (25 years), "child" (11) and "baby" (1), with their weight and height targets (M39); the skeleton reduced to 24 bones (fingers, toes, face and twist bones merged into the bone they hang from), its joints moved by the targets like the skin, four skin weights per vertex; packed into our binary format (`r3d_avatar::pack`). |

| `skins/{african,asian,caucasian}-{female,male}.jpg`, `skins/eye.jpg`, and the look in `makehuman-body.r3dbody` (texture coordinates, eyes) | MakeHuman system assets, http://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip (SHA-256 `b542127a8e25547c7c29c19f2d1d2adb9a664c80396ecd694095dbc8028a0107`): `skins/young_{african,asian,caucasian}_{female,male}/*.png`, `eyes/materials/brown_eye.png`, `eyes/high-poly/high-poly.{obj,mhclo}`; texture coordinates from `3dobjs/base.obj` | CC0 1.0 Universal (each material file states "explicitly released as CC0 in september 2020"; the archive's name) | Skins: the hair painted on the groin filled with the skin around it, halved to 1024 pixels, JPEG; recoloured to the chosen tone in the app. Eyes: placed on the base mesh by their proxy file, corneas removed, each carried by the 24 body vertices nearest its centre. |
| `hair/hair-{afro01,bob01,bob02,braid01,long01,ponytail01,short01,short02,short03,short04}.png`, `hair/eyebrows-{feminine,masculine}.png`, `hair/eyelashes.png`, and the hair, eyebrows and eyelashes in `makehuman-body.r3dbody` | The same MakeHuman system assets archive (SHA-256 above): `hair/<style>/<style>.{obj,mhclo,mhmat}` and their images, `eyebrows/eyebrow006`, `eyebrows/eyebrow001`, `eyelashes/eyelashes01` | CC0 1.0 Universal (as above) | Meshes fitted to our head by their proxy files, scalp hair lifted 3 mm (spec 52). Images to grey and alpha, averaged down to 1024 pixels, graded so the median of what the mesh shows is mid-grey (spec 52); the braid's painted light evened out first (spec 61). Tinted to the chosen colour in the app. |

Rebuild with `cargo xtask fetch-makehuman` (network; the system assets
are 280 MB, kept in `target/`). The exact list of
source files is stored in the pack's provenance text.

Only MakeHuman's **assets** are used. Its source code is AGPL and is not used:
the body model, the measurements, the fitting, the posing and skinning, and
the motions (walk, turn, raise arms) in `crates/r3d-avatar` are our own. No
motion capture data is shipped: a user can import a BVH file into a
project (spec 22), under that file's own licence.

Forbidden: SMPL, SMPL-X and any body model with a non-commercial license.
