# 76 — A zipper across several pieces

Provenance: maintainer's functional brief (ROADMAP M98, 2026-12-28: a
zipper stops at seams today) and choice (2026-12-28: the seam it crosses
stays sewn, the zipper passes over it); general garment-making knowledge
(a dress's back zipper runs from the bodice down into the skirt, over the
waist seam, whose two ends must meet; it is one zipper, bought by its
whole length); our own specs 26 and 69.

## Status

Approved and coded 2026-12-28; the app not yet tried by hand. What
changed on the way is under "As coded".

## User story

As a designer, I sew a bodice to a skirt and pick the bodice's centre back
and the skirt's under it, on both sides. One zipper closes the whole back,
over the waist seam. I open it to the waist, and the tech pack lists one
zipper of 45 cm.

## Today

- Each side of a zipper is one seam side: edges in a row on **one** piece,
  or a line. A dress's back takes two zippers, each with its own stop and
  slider, and the tech pack asks for two.
- Only a binding runs over several pieces: its contour is a list of
  stretches, each starting where the last one ends, on the same piece or
  across a seam (`side_follows`, spec 69).

## Behavior

### Its sides

- Each side of a zipper is a **run**: one or more stretches in order from
  the bottom stop, each starting where the one before ends, at the same
  point or at one sewn to it. It is the binding's rule, and its code is
  shared, not copied.
- The two sides may have different numbers of stretches: a skirt in one
  piece on the left, with a yoke on the right.
- A zipper on one piece per side is a run of one stretch: nothing changes
  for it.

### The seams it crosses

- They stay sewn, right up to the zipper, and are not split.
- Where a side crosses a seam, the other side should cross one at the same
  height. The difference is measured along the zipper; over 2 mm, it is
  reported, not refused: `trim.list` gives it, the app says "The waist
  seams are 6 mm apart at the zipper".
- The two sides are joined point for point by their lengths from the
  bottom stop, as today. Its length is still the shorter side's.

### Refused

- A stretch sewn or zipped already (`sewn`, as today).
- Stretches that do not follow each other: the message names the two that
  do not meet, and says that the pieces must be sewn together first.
- A run that closes on itself, or passes twice over the same stretch.

### When the pattern changes

- Unpicking a seam the zipper crosses cuts the run in two. The zipper
  keeps the part from its bottom stop, and the result says so. Undo gives
  both back.
- A piece removed: as today for a side that no longer exists, the zipper
  keeps what is below it, or goes when nothing is.
- A piece cut across its zipper: the run goes on over the two halves when
  the cut is sewn, stops at it when it is not.
- Mirror copies, paste and sizes follow each stretch, as a seam's sides
  do.

## Commands

- `zipper.add`: `a` and `b` take one side, as today, or a list of sides.
  The result says how many seams it crosses.
- `zipper.join { zippers }`, new: two zippers end to end, one's top at
  the other's bottom stop, become one. Existing projects are repaired in
  one step.
- `trim.list`: the stretches, the seams crossed and their differences.
- Schema: a zipper's sides become lists; the migration wraps today's.

## App

- The Zipper tool takes several edges per side, picked in any order: they
  are put in order by the seams between them. The dialog follows spec 71
  (what is picked, counted; why an edge is refused).
- Two zippers picked end to end: **Join** in the action bar.
- On the board, the bottom stop is drawn once, on the first stretch; in
  3D, one band, unbroken at the seam.

## Simulation

Nothing new in the solver: a closed zipper is already pairs of points held
together. Two things to check in a trial drape:

- at a crossed seam, four pieces meet in one point; welded there by the
  seams (spec 53), the pair of the zipper must join two welded groups,
  not pull one point out of each;
- a zipper open to the middle of the waist seam leaves that seam closed.

## As coded

- Seams that meet within 10 mm at the zipper are held together there: each
  side is eased between crossings, as a dressmaker matches the waist
  first. Farther apart, the sides are joined by length alone. Seams more
  than 50 mm apart are not taken for the same line (a yoke on one side).
- At a crossed seam each side has two particles, one per piece: both facing
  pairs are held.
- A command's result only lists what it creates: the seams crossed, their
  differences and a zipper cut short are read in `trim.list`.
- `trim.list` also gives `above`, the zipper that goes on from a zipper's
  top. **Join** is on the lower zipper's row in the piece's card, not in
  the action bar: zippers are not selected on the board.
- A list is put in order from the first stretch given that can start it;
  in the app, the lowest on the board or the highest, as chosen in the
  dialog.
- Joined zippers are open down to the lowest slider that was open.
- A side cut short cuts the other at the same length, at its own seam when
  that is within 10 mm.

## Not in this spec

- A zipper that opens from both ends, separating zippers, invisible ones.
- Splitting a seam to put a zipper in it.

## Acceptance criteria

- A dress in four pieces, one zipper over the waist seam: closed after 4 s
  on both solvers, gaps under 2 mm, the waist seam too.
- Opened to 10 cm under the waist, the back opens and the waist seam holds
  on each side.
- The tech pack lists one zipper, its length the run's.
- Unpicking the waist seam shortens the zipper, and undo gives it back.
- Two zippers joined give the same document as one made at once, IDs
  aside.
- Trousers, jeans and shorts drape as before, to the bit, on the CPU.
- Every command round-trips; migration and golden file.
