# 79 — Prints matched across seams

Provenance: maintainer's functional brief (ROADMAP M97, 2026-12-28:
fronts, pocket and side seams) and choice (2026-12-28: the match is worked
out again when a piece changes, with one match point per seam); general
garment-making knowledge (stripes and checks are matched at a chosen point
of a seam, most often the chest or the hip, by shifting the piece on the
cloth, never by turning it off the grain; two edges of different slope
match at that point and part away from it; matching takes more cloth); our
own specs 23, 25 and 65.

## Status

Approved and coded 2026-12-28 (schema v50), steps 1 to 4. To be tried in the
app.

As coded, where it differs from what follows or makes it precise:

- **What is stored** is the seam and the point (`PrintPlacement::follows`),
  not the piece followed: that is the one on the other side of the seam.
  When a seam is cut in two, the match stays on the part that holds its
  point.
- A match goes when its seam or its button does, when its two pieces are no
  longer cut in one cloth, or when it would close a circle. It waits while
  the cloth has no print.
- The point is a distance along the seam's side a; on side b it is at the
  same share of the length, as the sides are sewn. So a gathered seam is
  matched at the point only.
- `panel.match_print` takes one `button`. Without a seam or a button, the
  seam between the two pieces that shows most is used.
- `print.check` is an action that reads only, not a query: an image's
  proportions are in its file. It measures at the match point, else at the
  middle, and lists buttoned fronts too. Stripes are never off along
  themselves. The report of `garment.match_prints` has no differences for
  an image with no height given.
- `garment.match_prints` orders the places by how much they show: buttons,
  pieces sewn on a piece, upright seams, sleeves on the front, seams across
  behind the body, the other armholes, the other seams across, then the
  facings.
- On the board the mark shows with its seam picked only.
- The extra cloth is given beside the yardage, never added to it.
- Two fronts closed by a zipper are not matched: only seams and buttons
  join two pieces here.

## User story

As a designer, I make a checked shirt. I click **Match the print**: the
checks run on across the button band, the chest pocket disappears into the
front, and the bars meet at the side seams. I lengthen the front, and they
still meet.

## Today

- Each piece can shift and turn its print (`panel.set_print_placement`,
  spec 25). Matching means finding the shift by eye, seam by seam, and
  again after every change.
- A print is laid on each piece along its grainline from the board's
  origin (`Project::print_frame`).

## Behavior

### A match

- A match says: **this piece follows that one, at this point of their
  seam**. The piece is shifted on the cloth so that both show the same
  place of the print there.
- It only shifts, never turns: a piece stays on its grain. Of all the
  shifts that match (one per repeat), the smallest is used.
- **The match point** is a distance along the seam, its middle by default.
  Away from it, the print parts as the two edges and their grains do: a
  side seam with the same slope on both sides matches in chevrons all
  along, others only near the point.
- **A piece laid on another** (a patch pocket) matches everywhere when
  their grains agree.
- **Two fronts that button** are not sewn: they match where they overlap,
  at a button.

### Worked out, not stored

The shift is not written in the project: what is stored is the match (the
piece followed, the seam, the point). The shift is found each time the
print is drawn or exported, so it follows every change, every size, and an
image whose proportions are known only once it is read. A piece's own
shift is ignored while it follows another, and is found again when the
match is removed.

### Several pieces

- A piece follows one other at most: it has only one shift. So the matches
  form a tree, and following in a circle is refused.
- **Around the body, one seam is left over.** Front, back and front again:
  the last seam falls where it falls. The left-over seam is said, with its
  difference in mm.
- `garment.match_prints` makes the usual tree: from the front that shows
  (the one with the buttonholes), to the other front, the pockets, the
  sides and the back, then the sleeves at the armhole, the collar and the
  yoke at the centre back. Matches already made by hand are kept.

### Refused or said

- Pieces in different cloths, or in a cloth without a print: refused.
- A seam gathered onto another: matched at the point only; said.
- Mirror copies keep the print the right way round (spec 25), and match
  like any piece.
- A print whose repeat is under 5 mm: allowed; the automatic command does
  nothing, no one would see it.

## Commands

- `panel.match_print { panel, to, seam? | buttons?, at_mm? }`,
  `panel.unmatch_print { panel }`.
- `garment.match_prints { garment }`: the matches made, and the seams left
  over with their differences.
- `print.check { garment }`, a query: for each seam between two pieces of
  one printed cloth, how far the print is off at its middle, across and
  along the grain (mm). An agent checks without looking at a picture.
- Schema: the match on the piece.

## App

- In a garment's **Look** tab, under its print: **Match the print**, then
  one line saying what was done and what was left over.
- With a seam picked between two printed pieces: **Match the print** in
  the action bar; the match point is a mark on the seam, dragged along it.
- The board already shows each piece's print: it moves as one drags.

## Production

- Matched pieces can no longer be laid anywhere on the cloth: from each
  other, they must be whole repeats apart. The marker does not know prints
  (spec 23), so its length would be too short.
- In this version, the marker and the yardage **say so**: "Prints are
  matched: allow more cloth", with an estimate of one repeat along the
  grain per matched piece. A marker that respects the match is its own
  piece of work.
- The exported patterns carry a mark at each match point, on both pieces.

## Not in this spec

- The marker on a repeat, and a print with one direction (spec 23, not
  yet).
- An image placed on a piece (spec 66) running over a seam.

## Steps

1. The match, `print_frame` and `print.check`: 3D, photos, board, exports.
2. `garment.match_prints`.
3. The app.
4. The marks on the patterns, the notes in the marker and the tech pack.

## Acceptance criteria

- At a match point, both pieces' texture coordinates are equal but for
  whole repeats, within 0.1 mm of cloth.
- The template shirt in 20 mm checks: after `garment.match_prints`, the
  button band, the pocket added on a front and one side seam read under
  0.5 mm in `print.check`; the seam left over is named.
- Move a point of the front, change the size, change the repeat: still
  matched, without a command.
- The 3D view, a photo and the GLB show the same print at the same place.
- A garment without a match exports the same texture coordinates as
  before, to the bit.
- Every command round-trips; migration and golden file.
