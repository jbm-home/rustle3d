# 68 — Pieces under and over others, several on one edge

Provenance: maintainer's functional brief (ROADMAP M79, 2026-12-21: a
neckline sewn with its facing and its lining; the user says which layer is
over or under; the same abilities in the app and for agents; simple to
use); general garment-making knowledge (a facing finishes an edge from
inside; a lining is most often sewn to the facing's other edge; a skirt,
its lining and its waistband meet in one seam, as a shirt, its collar and
its facing do); our own trial drapes (below).

## Status

Approved by the maintainer, 2026-12-21. Both steps done; tried by the maintainer 2026-12-22 (adjustments later, as change requests).

## User story

As a beginner, I sew a facing or a lining to my dress, say that it goes
under, and it drapes inside the dress, without placing it myself.

## Two needs, in two steps

1. **Under and over.** A facing on a neckline is one ordinary seam: the
   edge is sewn once. What is missing is that the facing lies *under* the
   dress. Alone, this step covers a facing, and a lining sewn to the
   facing's other edge.
2. **Several pieces on one edge.** Needed only where three pieces meet in
   one seam: skirt, lining and waistband; shirt, collar and facing;
   later, a flounce caught in a seam (M87).

## Model

A piece has a place among its garment's layers: with the main cloth
(default), under it or over it. It is kept on the piece, not on the seam:
a piece cannot be under at one seam and over at another. Stored as a
signed number, 0 omitted (schema v44); never shown: the app and the
queries say "under Front".

Mirror copies, symmetric halves and the pieces of a cut keep it.

## Commands

- `panel.set_layer { panels, under | over: <piece> }`, or neither to put them
  back with the main cloth. The pieces sewn side by side (a facing's
  front and back at the shoulder) are given together; none moves unasked.
- `seam.add` takes `b_goes: "under" | "over"`: sews and sets the layer of
  side b's piece in one step, undone in one.
- `panel.get`, `panel.list` and `seam.list` give it in words: agents see
  what the user sees.

Refused, each with a reason in plain words: a piece of another garment
(that is the garments' order); a piece between a button and its
buttonhole (see Limits).

No two pieces sewn to the same stretch lie on the same layer: a piece put
under or over takes the nearest free layer on that side, and a step that
would leave two on one is refused, whatever the command.

Step 2: `seam.add` accepts a stretch already sewn when it is exactly the
same stretch and the new piece is on another layer than the pieces
already there or is said to go under or over. Otherwise it is refused as
today, and the message says that a piece can go under or over, or, given
part of a sewn stretch (`sewn_along_another`), that it takes the whole. A zipper
still refuses a sewn edge.

## App

- Sewing works as today. Once a seam is picked, the action bar has
  **Under** and **Over** for its smaller piece (the facing, whichever was
  picked first); a picked piece has the same
  choice in the right panel. No window, no number.
- Step 2: several seams on one edge are drawn side by side, and the edge's
  card shows the settings of each. Sewing to an edge already sewn asks
  whether the new piece goes under or over the ones there.

## Start of the drape

A piece under or over another starts on the piece it is sewn to, found
from their seam, wherever it was drawn on the board, mirrored or not. The
user does not place it. When the two outlines do not match by a move or a
mirror image (a gathered lining, a strip on a curve), it starts along the
seam, as far from it as on its own pattern. Past 3 cm out of the piece it
is sewn to (a facing in one piece across the front and the back), the
user's own placement is used.
Such pieces do not count in the garment's width around the body.

A piece added to a garment already draped, or moved to another layer,
starts in the same way on the cloth as it hangs.

## Simulation

Each layer of a garment gets its own number in the scene, so that the
contacts between garments (physics.md, "Several garments") hold the
layers in order. A layer counts only where the pieces cover each other: a
lining under its facing, sewn along the facing's other edge, lies beside
it, in the same layer under the dress (held apart, the two pushed each
other through the dress: 46 crossings, none in one layer). Seams weld as they do today, three layers or more into
one particle.

Trial (2026-12-21; sleeveless dress, square neckline, 6 cm facing and
lining in the neckline seam, 4 s, GPU; the CPU agrees):

| How layers are held | Crossings facing/dress | lining/dress | lining/facing | ms per frame |
|---|---|---|---|---|
| Not at all | 31 (the facing stands out as a collar) | 0 | 13 | 15 |
| Stacked point for point, as buttoned bands | 68 | 556 (seams open 3 mm) | 94 | 18 |
| Numbered as garments | 0 | 0 | 3 | 28 |

The last one held over 8 starts nudged by 10 µm, four necklines, cotton,
silk and jersey: at most 5 crossings per pair. The dress alone: 8.6 ms,
its neckline ripples; faced, it lies flat.

Several seams on one stretch share one count of points
(`sample_tracks`), so that all meet point for point. An edge resized takes
the pieces on all its seams with it, and one cut is cut on all of them.

## Limits of this version

- A buttoned front with facings: the right order is facing, front,
  facing, front, which layers of a whole garment cannot say (a shirt with
  both its facings: 130 to 160 crossings). The buttonholes' facing, the
  one between the fronts, is refused; the buttons' drapes. Refused with
  a clear message; to be studied apart (M102).
- Walking, some of the lining comes through the dress (14 to 33 edges in
  the trial): contacts between garments do not undo it once dressed.
- A facing at a hem, sewn along it only, hangs below it: nothing holds
  its free edge up.
- A piece folded on itself (a cut-on facing); stretches that overlap only
  in part.

## Acceptance

Step 1
- A square neckline with its facing drapes on the CPU and the GPU with no
  crossing, whether the facing is drawn in place, mirrored or elsewhere,
  without being placed.
- The same with a lining sewn to the facing's other edge.
- Projects without under or over pieces drape bit for bit as before.
- Each command: apply, undo, redo; a golden file for v44.

Step 2
- Facing and lining in the neckline seam: at most 5 crossings per pair
  over 8 nudged starts; every pair of points matched, all welded.
  Measured: none on the CPU (one start), up to 6 on the GPU, so just over
  the aim: small pinches at the facing's free lower corner, a shoulder or
  a side seam, depending on the start. Nothing on the wrong side.
- Skirt, lining and waistband in one seam, the lining gathered.
