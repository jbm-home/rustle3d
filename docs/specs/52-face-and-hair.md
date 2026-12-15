# 52 — The avatar's face and hair

Provenance: maintainer's functional brief (2026-12-08: the textured
skin is fine, but the face is frightening: give the body hair, a
gentler expression and better eyes, and the skin's images in the 3D
exports; every hairstyle offered, a slight smile, the exports with the
skin, eyes and hair); MakeHuman's CC0 assets (hairstyles, eyebrows,
eyelashes and eye images from its system assets; the face pose units
from its repository, `data/poseunits`; see `assets/avatars/README.md`);
"Real-Time Collision Detection" (Ericson 2005) for the closest point on
a triangle; general knowledge of hair colours (the six colours and the
expression's blend are our own picks).

## Status (2026-12-08)

Done: on the built-in body in a skin tone, a relaxed face (a slight
smile), dark brown eyes, eyebrows and eyelashes, and a hairstyle chosen
among ten (or none) in six colours, from the Body panel or
`avatar.set_hair`; in the 3D view, photos, the tech pack and the 3D
exports (GLB, OBJ, game), which now carry the skin's, eyes' and hair's
images. Project files: schema v36 (`avatar.hair`).

Open: the maintainer judges the face, the hair and the exports on
screen and in another program. Hair is not simulated: a hood passes
through it.

## User story

A designer shows a client the garment on a body that looks like a
person, with hair of the client's choice, instead of a bald head whose
stare frightens; and sends the client a GLB that looks the same.

## Behavior

- **Seen** only on the built-in body in a skin tone (spec 51): the
  dress form and an imported body have no face nor hair.
- **The face** smiles slightly: the corners of the mouth up, the cheeks
  with them, the upper lids a little lower than wide open. It follows
  the head's shape, size and pose. The body's shape for the drape does
  not change.
- **The eyes**: dark brown irises (MakeHuman's light brown, the iris
  darkened; its brown read red).
- **Eyebrows**: thin for a woman or a child, natural for a man; the
  hair's colour, a little darker. **Eyelashes**: dark, the same for all.
- **Hair**: `none` (the default), `afro`, `bob1`, `bob2`, `braid`,
  `long`, `ponytail`, `short1` to `short4` (MakeHuman's ten; 32 more
  since spec 61), in
  `black`, `dark_brown` (the default), `brown`, `auburn`, `blonde` or
  `grey`. Each strand's image is tinted: its median brightness becomes
  the colour, the strands keep their contrast; its transparent texels
  are cut out, both sides drawn. The hair moves, turns and grows with
  the head; below the chin (long hair, the braid) it lies on the back
  and shoulders and follows them, so a broad back does not go through
  it. It is not simulated and garments pass through it.
- **Saved** with the avatar (`hair`, left out when it is the default);
  kept when the measurements change, a body is imported, the skin or a
  size changes.
- **Exports**: the GLB's avatar node has a child per part (Avatar,
  Eye, Eye, Hair, Eyebrows, Eyelashes), each with its image (PNG), the
  hair's alpha mode `MASK`, double-sided; the OBJ's materials name the
  images (`map_Kd`, the hair's alpha as `map_d`); the game export skins
  each point of a part to the body vertex it hangs from (the head's for
  the eyes).

## Data

- The body pack (`R3DBODY4`) adds to the look: the head's frame (the
  temples and the crown: three body vertices), the expression (body
  vertices and offsets in that frame, in head widths), and the proxies
  (hairstyles, eyebrows, eyelashes): each point on a body triangle with
  weights, plus an offset in the head's frame, with its image
  coordinates and triangles. A point the MakeHuman fitting ties to
  helper geometry is tied to the nearest head triangle, below the chin
  to the nearest body triangle. Hair on the head is kept 3 mm above the
  scalp: fitted to MakeHuman's head, it dipped under ours and the skin
  showed through in patches. The hair within 2 cm of a point lifted is
  lifted with it, less with distance, so its layers of strands do not
  part.
- `assets/avatars/hair/`: 13 images (grey and alpha PNG, the grey
  scaled in linear light and its highlights compressed, s / (1 + s),
  so the median of the texels its mesh shows is mid-grey: the braid's
  image is opaque all over, on a black ground, and its painted light is
  evened out first, spec 61), written by `cargo xtask fetch-makehuman`.

## Commands

- `avatar.set_hair {style, colour?}`: one undo step; the colour left
  out stays; refused without an avatar (`invalid.no_body`).
- `avatar.get` adds `hair`.

## UX

- The Body panel, under **Skin** (both under the body model, above
  adult/child and the gender), when a tone is chosen: **Hair**, a
  list of the styles, and six round swatches of the colours, the
  current one ringed; a tooltip names each. A change shows at once.
  Since spec 61 (2026-12-15): on the Body panel's appearance side, the
  styles as a grid of pictures.

## Acceptance criteria

- A body in a skin tone has eyebrows, eyelashes, brown eyes and a slight
  smile; a style chosen shows on its head, in the 3D view and a photo,
  for a woman, a man and a child; undo takes it off.
- Walking or turning, the hair, eyebrows and eyelashes stay on the
  head.
- A GLB exported with the avatar opens in another viewer with the skin,
  eyes, eyebrows, eyelashes and hair as in the app (the Khronos
  validator finds no error).
- Files of v35 open without hair; the v36 golden file loads.
