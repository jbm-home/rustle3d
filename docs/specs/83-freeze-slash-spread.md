# 83 — Slash and spread

Provenance: maintainer's functional brief (ROADMAP M83: a draped bodice is
frozen while the skirt is worked on; a panel is slashed and spread into a
flare); general pattern-making knowledge (slash and spread: a piece is cut
from one edge towards another, the parts turn about a hinge point or part
evenly, and the opened edge is redrawn smooth); our own specs 04, 13, 16,
60, 64 and 72.

## Status

Slash and spread done 2026-12-29, tried in the app on 2026-12-31. Freezing a piece,
the other half of the first brief, was measured and dropped the same day.

## User story

As a designer, I add flare to a panel by opening it at the hem, without
redrawing it.

## Freezing: measured and dropped

The brief: a draped bodice frozen while the skirt is worked on, its particles
of infinite mass and its own constraints left out. Tried on the ball gown
(29 194 particles):

- Bodice and leggings frozen (19 % of the particles): 60 ms a frame on the
  GPU against 66, and 1 316 ms on the CPU against 1 632. The veils' layers
  against each other are what takes the time, and those stay.
- The veils frozen: 165 ms a frame, and the dress between them thrown by
  811 mm in the first one; the CPU solver stops on a blow-up. The same
  happens with cloth pinned all over, without any change to the solvers: a
  layer held between two that cannot move has nowhere to go.
- Unfrozen, the bodice moved by 4.8 mm in the first frame (1 mm was asked).

The maintainer's decision: little gained, regressions risked, so not done.

## Behavior

- **Spread** a piece: click the edge that opens, then the one that stays;
  type the opening. One slash runs between the two places clicked and may end
  at a corner; several are shared evenly along both edges.
- Two ways: **hinged** (the parts turn about the slash's end on the edge that
  stays: a flare) and **parallel** (the same width all along: fullness for
  gathers or pleats).
- The two edges are redrawn as one smooth curve each, with the directions
  they had at their ends, and keep their seams, notches and details. Hinged,
  the edge that stays keeps its length, so its seam still matches, and the
  edge that opens gets longer by the openings, whatever their width. For a
  parallel opening both get longer: the seams that no longer match are
  counted, with the largest difference.
- The other edges, and what lies on the piece (lines, pins, buttons, holes),
  move with their part, unbent.
- What does not move, and keeps the grain: the axis of a symmetric piece,
  whose halves open alike; the larger part for a single slash; the middle for
  several.
- Every size opens by the same amount, worked out on its own outline. Linked
  mirror copies and facings follow.
- Shown on the board while typing, like **Ease** (spec 77). One undo step.
- Refused: a slash that goes through a hole or leaves the piece, an opening
  that turns a part by more than 90°, an outline that would cross itself, a
  constraint that would no longer hold.

## Commands

- `panel.spread { panel, open: { edge, at_mm? }, stay: { edge, at_mm? },
  mode, mm, count? }`; its `report` gives the slashes, how much longer each
  edge is, and the seams whose sides now differ.

## Not in this spec

Closing a dart by turning it elsewhere (dart rotation), which uses the same
geometry and may come next.

## Choices (maintainer, 2026-12-29)

- Freezing dropped once measured; slash and spread kept.

## Acceptance criteria

- A skirt panel opened by 3 slashes of 5 cm: its hem is 15 cm longer within
  1 mm, its waist unchanged within 0.1 mm, its area positive and its outline
  not crossing itself (property test).
- It follows in every size; every command round-trips.
