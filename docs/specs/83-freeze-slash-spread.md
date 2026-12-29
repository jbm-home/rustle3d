# 83 — Freeze a piece, slash and spread

Provenance: maintainer's functional brief (ROADMAP M83: a draped bodice is
frozen while the skirt is worked on; a panel is slashed and spread into a
flare); general pattern-making knowledge (slash and spread: a piece is cut
from one edge towards another, the parts turn about a hinge point or part
evenly, and the opened edge is redrawn smooth); our own specs 04, 13, 16,
60, 64 and 72.

## Status

Proposed 2026-12-29; the maintainer's choices of the same day are in. Two independent parts,
in this order.

## User story

As a designer, once my bodice hangs well, I freeze it and work on the skirt
without waiting for it or seeing it move. And I add flare to a panel by
opening it at the hem, without redrawing it.

## Part 1: freeze

### Behavior

- **Freeze** a piece or a garment, from its settings or the action bar. Its
  cloth stays where it is; the rest goes on draping against it and hangs
  from its seams.
- A frozen piece is marked in the list and in the 3D view.
- **While the body moves**, it follows the body as it was when frozen, tied
  to the skin as spec 75's pins are.
- **What wakes it**: a change of its outline, its cloth, its seams or the
  body. The app says so rather than draping something false.
- Frozen or not is saved with the project, with the position it had, so
  that a project opens as it was left.

### Simulation

- Particles of infinite mass: the solvers have them already (pins). They
  leave out the frozen piece's own constraints, which is where the time is
  gained.
- To measure: the ball gown with its bodice frozen, against 32 ms a frame.
- A seam between a frozen and a free piece pulls on one side only.

## Part 2: slash and spread

### Behavior

- **Spread** a piece: click the line, from an edge to the edge or point that
  stays; type the opening.
- Two ways: **hinged** (an angle or a width at the opened end, 0 at the
  other: a flare) and **parallel** (the same width all along: fullness for
  gathers or pleats).
- **Several lines at once**: a number of slashes shared evenly between two
  points, each opened by the same amount.
- The opened edge is redrawn as one smooth curve; the hinge keeps its
  length, so its seam still matches. For a parallel opening the edges get
  longer: the seams they no longer match are listed.
- Shown on the board while typing, like **Ease** (spec 77). One undo step.
- The grain stays that of the part that does not move.

### Commands

- `panel.spread { panel, from, to, mode, amount, count? }`.
- `panel.freeze`, `panel.unfreeze`, `garment.freeze`, `garment.unfreeze`.

## Not in this spec

Closing a dart by turning it elsewhere (dart rotation), which uses the same
geometry and may come next; freezing part of a piece.

## Choices (maintainer, 2026-12-29)

- Freezing first, then spreading.
- Not answered, so as proposed: a frozen piece follows the body as it
  moves.

## Acceptance criteria

- A frozen bodice does not move, to the bit, over 5 s of drape; its seam
  with the skirt stays closed within tolerance, on both solvers.
- Unfrozen, it goes on from where it is, without a jump over 1 mm in the
  first frame.
- A skirt panel opened by 3 slashes of 5 cm: its hem is 15 cm longer within
  1 mm, its waist unchanged within 0.1 mm, its area positive and its outline
  not crossing itself (property test).
- It follows in every size; every command round-trips.
