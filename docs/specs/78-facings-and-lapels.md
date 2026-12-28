# 78 — Facings and lapels in one piece

Provenance: maintainer's functional brief (ROADMAP M100, 2026-12-28:
facings and lapels in one piece, made from the front's edge) and choices
(2026-12-28: the facing stays linked to the front; it is a piece of its
own, sewn to the front's edge); general garment-making
knowledge (a front facing is a copy of the front along its edge, 5 to
8 cm wide, going up to the shoulder; it finishes the opening from inside;
on a lapel the front folds back along the roll line, from the top button
to the neck, and the facing becomes the side seen; it is interfaced); our
own specs 21, 31, 64 and 68.

## Status

Approved 2026-12-28. Coded the same day: the facing, and the lapel of a
front worn open; the app not yet tried by hand. A buttoned front with
both facings is a milestone apart (M102). What changed on the way is
under "As coded".

## User story

As a designer, I pick my jacket's front edge and ask for a facing. It
comes cut along the front, sewn to it and lying inside. I say that the
lapel folds from the top button, and it drapes folded back, showing the
facing. When I reshape the front, the facing follows.

## Today

- A facing is drawn by hand: a copy of the piece, a line offset from the
  edge (spec 64), a cut, a seam, then **Under** (spec 68).
- Nothing links it to the front: reshape the front and the seam no longer
  matches.
- Nothing folds a piece along a line in the drape. The solver has creases
  (quilting's) that bend easily; none that keeps a fold closed.

## Behavior

### The facing

- **From an edge**: one or more edges in a row on one piece (a front
  edge, then its neckline). It is the front's own shape between those
  edges and a line `width_mm` inside them (60 by default, 20 to 200).
- It goes to the piece's ends: up to the shoulder and down to the hem,
  where its sides are the front's own.
- It is a real piece: sewn along the edges it was made from, under the
  front (spec 68), in the front's cloth, or another of the garment's,
  interfaced by default (spec 31).
- **Both fronts**: made on a front with a linked mirror copy, the other
  side gets its own.
- An edge sewn already (a collar in the neckline) is taken too: several
  pieces share the seam, as in spec 68.

### Linked to the front

- The facing's outline is worked out again from the front after each
  change of it, as a mirror copy's is: same edges, same IDs, so its seam
  and what is on it stay.
- Its outline cannot be edited while it is linked: the app offers
  **Unlink**, after which it is an ordinary piece.
- Its width, cloth and interfacing can be changed at any time.
- If the front no longer allows it (an edge gone, too narrow for the
  width), the change is not refused: the facing is unlinked as it was,
  and the result says so.
- It follows in every size, without grade rules of its own.

### The lapel

- A **roll line** on the front, from its front edge (the break point, at
  the top button) to the neckline or the shoulder. An internal line, given
  by its two ends; the app proposes one from the top button to the neck's
  shoulder point.
- The front and its facing fold together along it, outwards: the facing is
  the side seen on the lapel.
- `folded: false` lays the lapel flat, as a jacket buttoned up.
- A line that does not leave a flap (its ends not both on the outline) is
  refused.

## Commands

- `facing.add { edges, width_mm?, cloth?, interfacing? }`,
  `facing.set`, `facing.unlink`.
- `lapel.add { panel, from, to }`, `lapel.set { folded }`,
  `lapel.remove`.
- `panel.get` says "facing of Front left"; `project.summary` lists them.
- Schema: the link on the piece, and the roll line on the front.

## App

- With an edge picked, **Facing** in the action bar: its width, its
  cloth, the interfacing; the outline shows on the board as one types.
- With a front that has a facing, **Lapel**: the roll line's two ends are
  dragged on the board.
- The facing is laid beside its front on the board, and is not moved with
  the front's every change.

## Production

The facing is a piece like any other: in the marker, the yardage, the
exports. The tech pack names it as the facing of its front. The roll line
is drawn on the patterns, dashed.

## Simulation

A facing without a lapel is spec 68's case, already draped. The lapel is
new, so a trial comes first, on the CPU and the GPU: a jacket's front with
its facing, on the body.

- **Start**: the flap starts folded over, the facing on top. The order of
  the layers is then the other way round on the flap: front, facing
  outside. Spec 68 numbers a whole piece; here the number depends on the
  side of the roll line. This is the main risk.
- **Hold**: at the roll line, hinges whose rest angle is the fold, not
  flat. A real lapel rolls, softly: the angle and its stiffness are to be
  set from the trial.
- **Gate**: the lapel stays folded over a walk, no crossing between front
  and facing beyond a few, on 8 nudged starts. If it fails, steps 1 and 2
  ship without the lapel, and the figures go in docs/physics.md.

## Steps

1. The facing and its link: document, commands, drape, app.
2. The trial of the lapel, without interface.
3. The lapel: commands, drape, app.

## Not in this spec

- **A facing cut in one with the front**, folded at the edge without a
  seam: possible on a straight edge only, a shirt's button band above all.
  It needs the same lasting fold as the lapel: an option for later, if the
  trial of step 2 succeeds.
- The collar that meets the lapel, its notch and its fold.
- Facings of armholes and waists over several pieces; the edges are on
  one piece for now.
- A jacket template.

## As coded

- The link (`Panel::facing`, schema v48) holds the run's two ends, the
  width, the place on the board and what each edge was made from. The
  outline is worked out in `r3d-commands/src/facing_shape.rs`, once per
  size with the same number of curves.
- Each front has a facing of its own, linked to it, rather than a mirror
  copy of the other's; `facing.set` changes both. `mirrored: false` makes
  one side only: a front worn buttoned cannot be faced behind its
  buttonholes yet (spec 68's limit).
- An edge with a zipper is refused, as for any second piece (spec 68).
- The inner line is parallel to the run along it; past the run's ends it
  goes on straight to the piece's outline.
- A point added on a faced edge, or removed inside the run, keeps the
  seam. A cut across the edge unlinks the facing.
- **Trial of the lapel** (step 2; figures in docs/physics.md, "A folded
  lapel"): on a jacket worn open it stays folded over a walk, the gate is
  met. On a buttoned one, both fronts faced, the layers tangle: the
  order facing, front, facing, front is still to be found (spec 68's
  limit, M102).
- **The lapel** (`Panel::lapel`, schema v49) is a straight line between
  two points of the outline, not an internal line: `lapel.add` adds the
  points where they are missing, so that the line follows edits and sizes,
  and the linked facing shares them. Without one of them the lapel is
  dropped. A linked mirror copy has the same lapel.
- Refused, by `lapel.add` or by a later change: a line that leaves no
  flap, a facing narrower than the flap, a folded lapel on a front
  buttoned to another piece (`folded: false` is allowed). A symmetric
  piece has no lapel.
- In the app the line's two ends are clicked on the outline, not dragged,
  and none is proposed. **Lapel folded back** and its removal are in the
  piece's settings.
- Folding or unfolding during a drape takes the flap to its place; the
  rest stays where it hangs.
- A drag that leaves no room and comes back finds the facing linked
  again; it is unlinked for good once let go.

## Acceptance criteria

- A facing made on a curved front edge: its sewn edge is as long as the
  front's, within 0.1 mm, and its inner line 60 mm from it, within
  0.5 mm.
- Move a point of the front: the seam still matches, and undo gives both
  back in one step.
- The facing drapes inside, without crossing the front, on both solvers.
- In sizes 38 to 48 its seam matches, without a grade rule.
- An unlinked facing no longer changes with the front.
- The lapel: the gate above, in the app too.
- Every command round-trips; migration and golden file.
