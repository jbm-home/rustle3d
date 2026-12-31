# 84 — Lace

Provenance: maintainer's functional brief (ROADMAP M89: a lace overlay shows
the body through its motif, in 3D and in photos); general textile knowledge
(lace is a net ground with denser motifs; galloon lace has scalloped edges;
it is often laid over a lining or straight on the skin); our own specs 05,
14, 25, 40, 65 and 68. The motifs are drawn by our own code.

## Status

Done 2026-12-29: the `lace` fabric, its built-in motif and one's own image,
in the views, photos and exports. Tried in the app on 2026-12-31.

## User story

As a designer, I choose lace for a bodice or a sleeve and see the skin or
the lining through the motif, in the 3D view as in a photo.

## Before

- Tulle, organza and chiffon have one openness everywhere
  (`FabricLook::openness`): light crosses them evenly.
- Prints colour a cloth and are opaque.
- Cut-out images exist in the renderers for the hair.

## Behavior

- **Lace** is a fabric of the sheer family, with its own weight, stiffness
  and openness.
- Its **motif** says how open it is at each point: the net shows through,
  the flowers do not. One is built in, **Floral**, drawn by our code.
- **Your own**: a PNG whose transparency is the opening, or, when nothing in
  it is transparent, a black and white image: white threads, black openings.
  It lies along the grain at its real size, like a print (spec 25), and is
  matched across seams the same way (spec 79).
- The cloth's colour colours it.
- The motif takes the place of the print: a lace has none, and
  `garment.set_print` refuses it. A print the cloth had is kept, and shows
  again in another fabric.
- On the board, the motif lies over the piece's plain fill.
- Seams and hems stay visible through it, as on tulle.

## Rendering

- **Photos**: the share of light let through is read at the point the ray
  meets, in place of the fabric's constant. Shadows follow: the motif is
  cast on the skin.
- **3D view**: blended as the other sheer cloths, by the motif's openness at
  each pixel. Its mip-maps average it: from afar, where the motif is finer
  than a pixel, the whole cloth's openness is left, so it does not flicker.
- **Exports**: an image with transparency (glTF, USD, OBJ, FBX), one repeat
  of the motif in the cloth's colour.

## Commands

- `garment.set_fabric` with `lace`; `garment.set_lace { cloth, motif,
  width_mm, height_mm }`, `motif` being `{"builtin": "floral"}` or
  `{"image": "textures/name.png"}`.
- Schema v55: the motif on the cloth (`lace`), beside its print.

## Simulation

A preset only: the motif does not change how the cloth hangs. The values are
our estimates (docs/physics.md §3).

## Not in this spec

A print on a lace; a scalloped edge, more built-in motifs, a second colour
for the ground;
lace cut along its motifs and sewn invisibly over a seam; embroidery and
beads; a stiffness that varies with the motif.

## Choices (maintainer, 2026-12-29)

- As simple as possible: one built-in motif and one's own image, no
  scalloped edge.

## Acceptance criteria

- A lace sleeve over the skin: the share of skin seen is the motif's mean
  openness, within 5 points, in the 3D view and in a photo.
- No flicker over a turn of the camera: the mean brightness of the piece
  changes by less than 3 % from one frame to the next.
- The export opens in Blender with its openings.
- Without lace, photos are the same to the bit.
