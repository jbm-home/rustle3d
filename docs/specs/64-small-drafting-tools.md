# 64 — Small drafting tools

Provenance: maintainer's functional brief (ROADMAP M82, 2026-12-21: cut
without sewing, duplicate with Ctrl+D, several pleats at once, a line
offset from an edge, a plain grey 3D view to judge the shape); general
garment-making knowledge (a slit or an opening is a cut left open; pleats
are laid out by depth and spacing; hems, facings and pocket placements
are drawn parallel to an edge).

## Status

Approved and done 2026-12-21; tried by the maintainer 2026-12-22 (adjustments later, as change requests).
Five tools, each its own commit, in the order below. No schema change: everything they make already exists in
the document.

## User story

A designer drafts a pleated skirt with a front opening. They cut the
front without sewing it back, duplicate a pocket, lay eight pleats along
the waist in one go, draw the hem's fold 4 cm above the bottom edge, then
turn the cloth grey to judge the volume without the print.

## Behaviour

### 1. Cut without sewing
- `panel.cut` takes `sew` (default `true`). With `false`, the two halves
  are made and placed exactly as today, without the seams along the cut.
  Seams the cut crosses are still split, not removed.
- App: while Cut (K) is active, a **Sew the cut** box, ticked at first.
  The choice holds until the app closes.

### 2. Duplicate
- Ctrl+D (⌘D on macOS) copies the selected pieces beside the pattern and
  selects the copies, as copy then paste does (`panel.copy`,
  `panel.paste`: no new command), but leaves the clipboard alone.
- As with paste, a copy made beside its original is not placed around
  the body. One undo step. D alone is still the Draw tool.
- What is on the pieces comes and moves with the copy: buttons and
  buttonholes, zippers, notches, lines, details, seams between the
  copied pieces. A button or zipper that joins a piece left out cannot
  come: it stays the original's, and the message counts them.
- The copy of a template's piece is a piece of its own: it is not
  drafted again with the template.
- Also a **Duplicate** button in the action bar, for one or more pieces.

### 3. A row of pleats
- `pleat.add` takes `count` (default 1) and `gap_mm` (default 0): the
  flat cloth left between the end of one pleat and the start of the next.
  All have the same depth, kind and stitching, and turn the same way.
- The row must fit on the edge from `at_mm`; otherwise nothing is made
  and the error gives the length needed and the length available.
- App: the Pleat window gets **Number** and **Gap between pleats**, and
  shows the edge's length once pleated, updated as one types.

### 4. A line offset from an edge
- New command `internal_line.offset`: `edge`, `distance_mm` (> 0, into
  the piece). It makes one internal line parallel to the edge, extended
  or trimmed to end on the outline.
- A straight edge gives a straight line; a curve is fitted with curves
  (`r3d-geom::fit`).
- The line is an ordinary one afterwards: it does not follow the edge.
- Refused when the line would leave the piece, cross a hole or itself.
- App: with an edge picked, **Offset line** in the action bar asks for
  the distance.

### 5. A plain grey 3D view
- **Plain grey** joins Fabric colours, Strain and Gap in the 3D view's
  menu: every garment in one matt grey, without colour, print, relief or
  sheerness, and without the selection's tint, as on a fit map. The
  body, buttons and zippers keep theirs.
- A view setting for the session: not saved, not undone, and ignored by
  photos and exports, like the eye (spec 60).

## Left out

A cut that removes a strip, pleats spread evenly over a whole edge, an
offset line that follows its edge, an offset outside the piece.

## Acceptance criteria

- A 400×600 rectangle cut unsewn at x = 150 gives two pieces and no
  seam; the same cut without `sew` gives one 600 mm seam, as before.
- Duplicating two pieces sewn together gives two more, sewn together;
  the clipboard's text is unchanged; one undo removes them.
- Four 30 mm knife pleats with 20 mm gaps take 300 mm of the edge
  (4 × 60 + 3 × 20); on a 290 mm edge they are refused and the document
  is unchanged.
- A line 40 mm from the bottom of a 400 mm wide rectangle is 400 mm long
  and 40 mm from it all along; from a curved hem, it stays within 0.5 mm
  of the distance.
- Each changed or new command has an apply, undo, redo test.
- In plain grey, a printed sheer skirt is drawn opaque and grey; back on
  Fabric colours, it is as before.
- The user guide (English and French) gains each tool in its commit.
