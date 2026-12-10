# 56 — Drawing pieces: lines, curves and inference

Provenance: maintainer's functional brief (ROADMAP M66, 2026-12-10:
drawing a piece is not pleasant in use; the ease of a mechanical CAD
sketcher wanted: a Line tool and a Curve tool, the closing found, a
pointer drawn to points, dotted lines to stay level or upright with a
point; decisions on the plan the same day: no separate sketch mode, the
two tools on the rail, and five more ideas taken: length and angle while
drawing with Tab to type them, Backspace removes the last point,
perpendicular and parallel inference, constraints added as drawn, a
tangent arc dragged from the end of a line); general CAD drawing
conventions, described from memory in our own terms and UI (no other
product's documentation, layout, icons or names); Riškus 2006 (a
circular arc as one cubic Bézier, as in spec 19).

## Status (2026-12-10, M66)

Implemented: everything below. Tried through integration tests and
captures of the app on Windows, not yet by hand.

## User story
As a designer, I take Line and click the corners of a yoke: the
segment shows its length and angle as I move; a dotted line tells me
when I am level with the corner of the back piece I passed over, and
the pointer clicks into place there. I press Tab and type 24 cm for the
next side. I take Curve without losing my outline, drag a smooth
armhole, take Line again and come back towards the first point: it
draws the pointer in, the piece shows filled, one click closes it. Its
level sides stay level when I drag a corner later.

## Behavior
- **Two drawing tools, one outline.** **Line** (P; it replaces
  Polygon) places corners joined by straight edges; **Curve** (C) places
  corners on a click and smooth points on a drag, as before. Both add to
  the same outline in progress: switching from one to the other keeps
  it, so a piece mixes straight and curved edges. Any other tool, or Esc,
  drops it. The Half piece option applies to both. The piece is made
  with `panel.create_path` either way; `panel.create_polygon` stays for
  scripts and agents.
- **Closing.** The outline's own points draw the pointer in like the
  corners of other pieces. Once it has two edges, landing on its first
  point shows the piece filled, the first point larger and the hint
  "Close"; a click there closes it. Enter still closes it from anywhere.
- **Backspace** while drawing removes the last point placed (its
  handles with it); with the last point gone, the drawing is dropped.
  Out of a drawing Backspace deletes the selection as before. Applies to
  Line, Curve, Cut, Hole and Construction line.
- **Points picked up.** Passing over a point (a corner of any piece or
  a point of the outline) picks it up: the two last picked up, the first
  point and the last point placed are the points the next one lines up
  with. Moving away from one level or upright with it shows a dotted
  line from it to the pointer, and the pointer lands on that line. Level
  with one point and upright with another, it lands where both dotted
  lines cross (the fourth corner of a rectangle) and both are drawn.
- **Perpendicular and parallel.** From the last point placed, the new
  edge lands square to the previous straight edge of the outline, or
  parallel to another straight edge of the outline, when the pointer is
  near that direction; a small square or two short ticks mark it, and a
  dotted line runs along the direction. Level and upright come first
  when they say the same.
- **Order of landings** (the first that is within reach, 12 px): a
  corner or a point of the outline; an edge's middle; where two lines
  cross; where two inference lines cross; one inference line (level,
  upright, square, parallel), where it crosses an edge or a construction
  line if that is near; an edge, a construction line, an axis; else
  where the pointer is.
- **Length and angle while drawing.** The edge from the last point to
  the pointer shows its length (in the chosen unit) and its angle
  (degrees, counter-clockwise from the right) above the pointer, what it
  landed on below it. **Tab** opens two fields by the pointer, length
  and angle, filled with the values shown, the length selected;
  Enter places the next point at that length and angle from the last
  one (a corner), Esc closes the fields. Tab moves between the two.
- **Tangent arc.** With Line, pressing on the last point placed (with a
  straight edge arriving there) and dragging draws a circular arc
  leaving along that edge, ending under the pointer (which snaps as
  usual); releasing places the end point. A drag shorter than the pick
  radius is a click. Arcs turn at most half a turn: beyond, the preview
  turns to the danger colour and releasing places nothing. Stored as one
  cubic Bézier (Riškus 2006).
- **Constraints as drawn.** Closing a piece adds, in the same undo step,
  the constraints its drawing showed (`constraints` of
  `panel.create_path`): `horizontal` or `vertical` on each straight edge
  drawn exactly level or upright, `perpendicular` or `parallel` between
  two straight edges of the outline when the second one landed so (and
  neither is level or upright), and `tangent` at each smooth point and at
  the start of a tangent arc. They are drawn on the board like any other
  and can be removed; dragging a corner later keeps them. Nothing ties
  the new piece to other pieces.

## Command
`panel.create_path` gains `constraints`: a list of
`{"kind": "horizontal" | "vertical", "segment": i}`,
`{"kind": "perpendicular" | "parallel", "a": i, "b": j}` and
`{"kind": "tangent", "point": i}`, where segment `i` runs from point `i`
to point `i + 1` of the path (point 0 is `start`, point `i + 1` the end
of segment `i`) and point `i` is where segment `i` starts. A segment
that is not on the piece (the axis of a half piece), an index out of
range or a constraint that does not hold is refused; nothing is made.
No change to the document's schema.

## UX
- The rail: Line (P) and Curve (C) in the drawing section, Line
  with its own icon. The hint under the board names Tab, Backspace and
  the drag for an arc.
- Inference lines are dotted in the accent colour; the hint pill
  names what the point landed on (Level, Upright, Square, Parallel,
  Close…).

## Acceptance criteria
- Drawing a rectangle with Line by four clicks near level and upright
  positions gives a piece whose edges are exactly level and upright and
  carry four constraints; dragging one corner keeps it a rectangle.
- With two points picked up, one level and one upright, the pointer
  lands on the crossing of their dotted lines (unit test on the snap).
- Square and parallel landings from the last point (unit test).
- `panel.create_path` with constraints: apply → undo → redo round trip;
  a constraint on the axis of a half piece, or one that does not hold,
  is refused.
- Backspace removes the last point; Tab with 240 mm and 90° places the
  next point 240 mm above the last (widget test or integration test).
- Switching from Line to Curve keeps the outline.
