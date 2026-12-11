# 01 — 2D pattern editor

Provenance: maintainer's functional brief (2026-11-14); general garment-making knowledge (panels, notches, grainline, seam allowance); open SVG path semantics for cubic Béziers.

## Status (2026-11-18, M27)

M27 added constraints and dimensions, symmetric half pieces,
construction lines, snapping, ellipses, circle skirt sectors, arcs,
smooth and corner points and Delete on a corner: see
[19-constraints](19-constraints.md). The rest of this status is M12's.

Implemented in the app's board: Rectangle (R); **Polygon** (P: click the
corners, close on the first one or with Enter, Esc cancels); **Curve**
(C: draws a piece like Polygon, click = corner, drag = smooth point whose
curve leaves towards the pointer, `panel.create_path`); the **Edit
curves** group (one rail button with a small corner, a menu of its tools,
the last one used shown on the button): **Bend** (B: click an edge, a
straight one gets handles on its line, drag the handles; Straighten in
the edge card), **Straighten** (L: click a curved edge), **Add point**
(A: click an edge, `edge.split`); **Cut** (K, see
[16-cut](16-cut.md)); **Notch** (N: click an edge where the notch goes);
with Select, drag a corner (`point.move`) or an edge (`edge.move`), type
an edge's length (`edge.set_length`), click a corner and ⇧-click another
to see and set their distance (`point.set_distance`: the second corner
moves along the line). Tools draw over the board in pattern coordinates
(the polygon or path being drawn with its handles, the dashed line
between two corners). Not yet: editing a point's handles after drawing,
smooth/corner point toggle, removing a point from the board, picking
points in 3D, notches and points on edges as distance targets,
construction lines that stay fixed (dimensions).

## User story
As a designer, I draw and edit flat pattern panels precisely and quickly, so
that they can later be sewn and draped.

## Behavior
- **Create panels**: rectangle (drag or typed W×H), polygon (click points),
  free contour with cubic Bézier segments (click = corner, drag = smooth).
- **Edit**: select and move points/edges/panels; convert an edge between line
  and curve; edit Bézier handles; insert/delete points; split an edge.
- **Move, turn, scale a whole piece**: `panel.translate` (a displacement),
  `panel.rotate` (degrees, counter-clockwise) and `panel.scale` (a factor
  across and one up and down), the last two about a point, by default the
  centre of the piece's bounding box. Everything the piece owns follows:
  outline, holes, curve handles, grades, internal lines, pins, buttons,
  grainline, print, symmetry axis. Its constraints follow when they can:
  a quarter turn swaps horizontal and vertical ones, scaling scales its
  dimensions; a change they cannot follow (30° with a horizontal edge,
  stretching one way with a length or an angle, any scaling of a
  dimension with a formula) is refused. A linked mirror copy is turned
  and scaled through its source. Moving moves that piece alone
  (2026-12-11): a linked copy carries its buttons, buttonholes, pins and
  placement abscissa with it, and a source moved leaves its copies where
  they are (their link's offset takes the reflected move back);
  `pattern.arrange` moves each piece this way. In the app (Select): dragging a piece
  away from its corners and edges moves it (the board pans from an
  empty spot); a selected piece has a frame whose corners scale it from
  the opposite corner and whose round handle turns it about its middle
  (⇧: uniform scale, 15° steps), each drag one undo step; the inspector's
  Rotate and Scale take typed values.
- **Fit and arrange the board** (M55, 2026-12-03): two buttons at the
  bottom left of the board. *Show every piece* zooms and pans so every
  piece shows, with a margin (a view change, not a command). *Arrange*
  (`pattern.arrange`, one undo step) lays every piece out without
  overlap in a shape the user picks: a square, the window's shape or an
  A4 page's shape (portrait or landscape), then shows them all. Pieces
  keep their orientation; their boxes (cutting lines) go in rows,
  tallest first, 20 mm apart (the PDF export's row layout); every row
  width that changes the rows is tried, and the one whose layout fits
  the smallest rectangle of the shape wins. The layout's top-left
  corner stays where the pieces' was. Only the board changes: a piece's
  place on it does not change the drape.
- **Seam numbers** (2026-12-11): a toggle button beside these two writes
  each seam's number (its rank in `seam.list`, from 1) in a disc of the
  seam's board colour, inside the piece by the middle of each of its two
  sides, so both sides carry the same number. Hidden by default; a view
  setting, not saved. `seam.list` gives each side's middle (`mid`) and
  the direction into its piece there (`inward`).
- **Symmetry**: a linked mirror copy of a panel (`panel.mirror`) follows
  every change of its source, including notches, internal lines, grainline
  and seam allowance. It cannot be edited directly, but it can be moved
  (`panel.translate`) or made independent (`panel.unlink`). Deleting the
  source unlinks its copies. When the source's outline changes topology
  (a split, a point removed), the copy keeps the points and edges that
  still mirror the same source ones, and the seams on them; an edge whose
  mirror on a copy is sewn cannot be split, like a sewn edge. A new
  copy's placement abscissa is the source's, reflected. *Later*: "cut on fold" (one panel symmetric
  about an edge).
- **Points**: insert a point on an edge at a distance along it
  (`edge.split`, shape kept), or remove a point and join its edges
  (`point.remove`, at least 3 points remain).
- **Notches** on edges, positioned in mm from the edge's start point. If
  the edge gets shorter, the notch sits at its end and `panel.get` reports
  it as `clamped`. They move with splits and point removals. **Internal
  lines**: open paths of straight and cubic segments inside a panel, usable
  later as fold or seam lines.
- **Seam allowance** per panel (mm), drawn as the cutting line on export.
- **Grainline** per panel (an angle) that sets the warp direction for the
  simulation.
- **Grid and snapping**: grid (adjustable), snap to points, edges, midpoints,
  grid and angles (15° steps with Shift).
- **Measurements**: edge length, panel area, distance between two points;
  units mm/cm/in (display only, storage is mm).
- **Undo/redo** of every action (through the command layer).

## UX
- One default selection tool. Other tools return to selection after one use;
  double-clicking a tool locks it.
- While dragging, the length/angle appears next to the cursor; `Tab` lets you
  type an exact value.
- Hover highlights what a click will select; the status bar shows the hint
  for the current tool.

## Acceptance criteria
- A 500×700 mm rectangle can be created by typing its size, and its edges
  measure exactly 500 and 700 mm.
- Moving a point of a linked symmetric panel updates the mirror in the same
  undo step.
- Every editing command has an apply/undo/redo round-trip test.
- Snapping to points and edges works at any zoom level (pixel tolerance, not mm).
- 10 panels with 200 points total edit at 60 fps.
