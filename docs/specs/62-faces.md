# 62 — Several faces for the avatar

Provenance: maintainer's functional brief (2026-12-15: several faces on
the same principle as the hairstyles, all keeping the same slight
smile, no choice of expression; the faces chosen by the maintainer
from two contact sheets of a prototype, all thirteen kept, face 6 for
men only and face 13, a softer face 6, for women only); MakeHuman's
CC0 face targets (https://github.com/makehumancommunity/makehuman,
commit `a8bc2d54`); our own recipes and method; sorted for the
maintainer with published criteria of facial attractiveness:
averageness (Langlois and Roggman, Psychological Science 1990), facial
proportions (Farkas, Anthropometry of the Head and Face, 1994; Pallett,
Link and Lee, Vision Research 2010) and sexual dimorphism; our own
layout and wording.

## Status (2026-12-15)

Done: thirteen faces in the body pack, `avatar.set_face` (schema v39),
the **Face** pictures in the Body panel's appearance side. Not seen in
the app by the maintainer yet.

## User story

A designer dresses an avatar for a client and wants it to look less
like every other project's: in the appearance side, they compare the
faces drawn on the body's own head and click one; the 3D view, the
photos and the exports show it, and the measurements do not move.

## Behaviour

- Thirteen faces, numbered: 1 is the built-in body's own (the default),
  2 to 13 change the head's shape (head outline, nose, mouth, eyes,
  chin, cheeks), by a few millimetres. All keep the slight smile of
  spec 52.
- A woman is offered twelve of them, every face but 6; a man twelve,
  every face but 13. The command accepts any face on any body.
- Faces belong to adult built-in bodies: a child keeps its own face
  (the face chosen is kept, and comes back on an adult body); an
  imported body keeps its shape.
- The face is part of the body's shape, not of its look: it shows on
  the grey dress form too, and the drape collides with it (a hood).
- The measurements stay the same to the bit: the body is fitted to its
  measurements without a face, and the face is added after the fit,
  scaled as the body is.
- `avatar.set_face` (`face`: 1 to 13), one undo step; merged with the
  previous one when repeated. `avatar.get` returns `face`.
- Saved in the project as the avatar's `face` (schema v39; absent: 1).

## The appearance side

Between **Skin** and **Hair**, for an adult body: **Face**, the chosen
face named beside the title, then the faces offered, four to a row,
each an 80 px picture with its name under it (**Face 1**…**Face 12**,
its rank among those offered), the chosen one ringed. A click puts it
on. The pictures (r3d-ffi `Engine::face_previews`) are drawn as the
hairstyles' are (spec 61), when the side opens and after a change of
skin or hair colour: the project's fitted body with each face, its skin
and eyebrows, without hair (a fringe would hide the face), the head and
the top of the neck seen turned about 25° from the front, on the dress
form in its grey. Without a graphics card the tiles keep
a face icon.

## How the faces are made

`cargo xtask fetch-makehuman` writes each face 2 to 13 into the body
pack as a target `face-NN`, the head's vertices and their offsets (no
joint moves). Each is a weighted sum of MakeHuman targets
(`xtask/src/makehuman_face.rs` holds the recipes):

- Faces 2, 3 and 4 are the heads of MakeHuman's african, asian and
  caucasian young adults minus the average of the three (the mean of
  the female and male bodies), so that each is a face of the same
  body; faces 10, 11 and 12 take 70 % of one of them with other
  targets.
- The others mix the `head`, `nose`, `mouth`, `eyes`, `eyebrows`,
  `chin` and `cheek` targets (both sides for the eyes and cheeks).
- The sum is cut to the head. The head's overall move and uniform
  scale are taken out first, by a least-squares similarity fit on the
  vertices that move with the head alone (head skin weight over 0.99):
  without that, the neck changed and the stature fit moved the whole
  body. Each offset is then weighted by a smoothstep of the vertex's
  head skin weight, from 0 at 0.5 to 1 at 1.

The maintainer chose the recipes from contact sheets of a prototype,
sorted by: each face's averageness against its own population's
average, the main facial proportions as relative tolerances (measured
between landmark vertices on the mesh; the mouth corners where the
smile moves most), the jaw-to-cheek width ratio for dimorphism, and
the bumps the mix leaves (a Laplacian). The first sheet's weaker
candidates were replaced or softened before the second.

Cost: the body pack grows by about 0.6 MB (12 targets of 1,500 to
4,100 vertices). Durability: the 38 face targets are read from
MakeHuman's repository like the body's other files; our copy of those
files becomes `makehuman-data-a8bc2d54-2.zip` (115 files, the earlier
archive's 77 and these) in the release `makehuman` of
`jbm-home/rustle3d-resources`, the pack built from it alone bit for bit
the same.

## Tests

- r3d-core: faces numbered 1 to 13 in files, `face-NN` in the pack,
  twelve offered to each; golden file v39.
- r3d-commands: `avatar.set_face` needs a body and refuses 14; with a
  face only the head moves (above 80 % of the stature, under 1 cm), the
  measurements `avatar.get` reports are the same; the face stays with
  new measurements, and a child's body is the same with or without it;
  apply → undo → redo round trip.
- r3d-ffi: one PNG per face offered a man (1 to 12), the faces
  different; none without an avatar or for a child.
- App integration test (measurements_test): a woman is not offered
  face 6; a click on face 13 sets it.

## Acceptance criteria

- Twelve faces can be compared side by side on the client's body and
  one is put on in one click.
- The body's measurements, fit report and drafted patterns are the same
  whatever the face.
