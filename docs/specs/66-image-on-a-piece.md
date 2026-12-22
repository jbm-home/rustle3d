# 66 — An image placed on a piece

Provenance: maintainer's functional brief (ROADMAP M81, 2026-12-21: a
logo or an engineered print placed on a piece, apart from the garment's
repeated print); general garment-making knowledge (a placed print is
printed or embroidered on the cut piece, at a distance measured from its
edges; one that crosses a seam is printed in two parts).

## Status

Done 2026-12-21 (schema v42); tried by the maintainer 2026-12-22 (adjustments later, as change requests).

## User story

A designer puts their logo on the chest of a T-shirt: they select the
front, choose **Add an image** in its Fabric tab and pick a PNG with a
transparent background. The logo appears in the middle of the front, on
the board and on the garment. They drag it up to the left of the chest,
pull a corner to make it 8 cm wide, and turn it a little. The tech pack
says where to print it.

## Model (schema v42)

An image is a construction detail of one piece (`detail:1`, like an
elastic or a quilting). A piece may have several; the last one added is
on top. It holds:

- its **file**: a PNG or JPEG in the project's folder, as a print's;
- **where its middle is**, in millimetres on the board;
- its **width**, and its **height** (none: the image's proportions);
- its **turn**: 0 upright on the board, counter-clockwise.

Transparent parts of a PNG let the cloth show. What goes past the
piece's edge is cut off, as cloth is. A motif across a seam is one image
on each side.

An image says nothing of the cloth: weight, stiffness and drape stay the
same. Moving one never drapes the garment again.

Migration: nothing to convert.

## Commands

- `image.add` (`panel`, `file`; `at`, by default the piece's middle;
  `width_mm`, by default 100; `height_mm`; `angle_deg`).
- `image.set`: what is given changes. A whole drag is one undo step.
- `image.remove`. The file stays in the project.
- An image must touch its piece: refused otherwise.
- `detail.list` lists them.

## What follows

- **The piece moves, turns, is graded or drafted again**: the image
  goes with it and keeps its size. Scaling the piece moves the image and
  keeps its size too: a logo has a size of its own.
- **Cut**: each half keeps the image if it touches it, so it still shows
  whole across the cut.
- **Joined to another piece**: the images of both stay.
- **Copied, pasted, duplicated**: the images come along.
- **Linked mirror copy**: has none of its source's images (a word would
  read backwards). Images are added to it on its own.
- **Library, pattern files**: the images' files come with the garment.
- **Drape**: neither the cloth nor the cached drape changes.

## Where it shows

- **Board**: on the piece, under its lines.
- **3D view and photos**: over the cloth's colour and print, lit as the
  cloth and following its relief, on the **outside** only. On a sheer
  cloth it hides what is behind it. The plain grey and the fit maps leave
  it out.
- **3D exports** (GLB, OBJ, USD, FBX) and **game export**: painted into
  the piece's texture. A piece with an image gets a texture and a
  material of its own; the other pieces keep their cloth's. Formats
  have one texture for both sides, so the image also shows inside.
- **Tech pack**: a table with each image, its piece, its file, its size,
  its turn, and how far its middle is from the piece's left and top.

## App

- Piece, **Fabric** tab, after the print: **Images**. Each image has a
  line (a thumbnail and its file's name) and a cross that removes it;
  **Add an image** opens a file.
- The line picked shows its settings: width, height, turn, and how far
  its middle is from the piece's middle, across and up, in the display
  unit. Width and height keep the image's proportions.
- **On the board, with Select**: with the piece selected, a click on the
  image (away from the piece's corners and edges) picks it, and dragging
  it moves it. The picked image has a frame: drag it to move it, a
  corner to resize it, the round handle to turn it (steps of 15° with ⇧).
  Delete removes it. Esc, or a click elsewhere, leaves it.

## Not in this version

- A button to reorder images: remove and add again.
- Images on the PDF, SVG and DXF patterns.
- Embroidery's own relief and stiffness.
- Different proportions than the image's in the app (`height_mm` does it
  from a script or an agent).

## Acceptance

- A logo is put on a T-shirt's chest, moved and scaled on the board, and
  shows in 3D, in photos and in the exports.
- A PNG's transparent parts show the cloth, with no dark fringe.
- Moving it does not disturb a garment being draped.
- Undo takes back a whole drag.
