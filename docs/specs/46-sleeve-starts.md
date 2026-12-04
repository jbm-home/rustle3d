# 46 — Sleeves of several pieces start as one tube

Provenance: the maintainer's brief (2026-12-03, ROADMAP M57: the
corpus's most frequent problem, seams open over 10 mm under the arm, at
the armhole and the cuffs, flared and puffed sleeves starting as a wing
beside the arm); general garment-making knowledge (a sleeve cut in two
halves, or with an upper and an under sleeve, goes round the arm as
one tube; a cuff is sewn to the sleeve's hem).

## Status

Done (2026-12-04, M57): around an arm, the pieces of a tier share its
turn, and the tiers start stacked along the arm. On the corpus's 100
patterns (spec 43), against main the same day: 47 clean (39), 13 with
their widest seam open over 10 mm on a sleeve or a cuff (21), 28 with a
seam open (37), 15 sliding (14), 34 not settled (37); the mean widest
gap 9.8 mm (11.6). 48 patterns drape bit for bit as before.

## User story

As a user, I import a GarmentCode top whose sleeves are cut in a front
and a back with a cuff, or draw such a sleeve myself, and press
Simulate: the sleeve starts around the arm as one tube, its cuff right
under its hem, and drapes on the arm with its seams closed.

## What went wrong

- Around an arm each piece started as a closed tube of its own width.
  Our templates cut a sleeve in one piece; GarmentCode cuts it in two,
  and each half became a whole turn of half the radius, partly inside
  the arm, its seams with the other half on the far side of the arm.
  Snapped shut in the first frame, they threw the sleeve out into a
  flap beside the arm (the "wing").
- GarmentCode lays a cuff out apart from its sleeve, a few centimetres
  to 15 cm farther down the arm: its seam with the hem closed across
  that gap in the first frame and pulled the cuff up the arm.

## Behavior

Around an arm (`left_arm`, `right_arm`):

- **Tiers.** The arm's pieces of a garment, from the shoulder down, form
  tiers: a piece belongs to the tier above when it overlaps it along the
  arm by more than half the shorter of the two (a sleeve's front and
  back are one tier; a cuff that only meets the hem starts the next).
- **Stacked.** A tier whose top would start more than 1 cm below the
  lowest end of the tier above moves up to it, and the tiers below it
  with it. A tier that overlaps the one above a little, or meets it,
  stays where it is placed. Along the arm, a piece's length is its
  pattern height, as before.
- **One turn per tier.** At each height, the pieces of the tier that
  reach it lie side by side around the arm, in the order of their
  placement angles; the radius is their widths together over 2π (plus
  the gap per sleeve worn under), and the whole is turned so that, on
  average, each piece's middle is at its placement angle. Where a
  single piece reaches a height (a one-piece sleeve, a cap above its
  partner's top), it is a tube of its own width, as before.
- A row at a piece's top or bottom meets the other pieces of its tier
  within 0.5 mm of their own ends (the rounding of the heights), so a
  cuff's corners start on its tube.

Nothing changes around the body or the legs. No template has a sleeve
of several pieces or a cuff laid apart from its sleeve: their drapes do
not change.

## Acceptance criteria

1. A sleeve of two halves 45 cm long and a cuff of two halves laid out
   about 15 cm down the arm start with every seam within 12 mm, nothing
   deeper than 2 cm in the arm; after one second the seams are closed
   within 5 mm (`tests/sleeves.rs`,
   `a_sleeve_of_two_pieces_starts_as_one_tube_its_cuff_under_it`; on
   the code before M57 the cuff's seams started 13 cm open).
2. On the corpus, fewer patterns keep a seam open at a sleeve or a cuff
   than before (21), and no more patterns fail.
3. Every template drapes as before (the template, drape and fit tests
   unchanged).

## Not in M57

- Tops with one bare shoulder: the sleeve on that side is sewn to a
  bodice edge that runs across the chest or the back, which starts
  wrapped round the body far from the arm; it is pulled there into a
  rope (4 of the 13 patterns left).
- The shoulder tip, where a sleeve's two halves and the bodice's front
  and back meet: it stays 10–23 mm open on 3 patterns, the rest of
  those seams under 1 mm. Measuring a sleeve's top on the arm's axis
  (its front and back 8 mm apart in height, 11 mm along the arm) did not
  close it, and starting sleeves 6 cm farther from the armhole made
  the corpus worse (34 clean).
- Cuffs of a dress that slides down the body (M58).
- Flared cuffs (a ruffle at the wrist) start on their own cone, as
  wide as their width needs, not fluted as a circle skirt (spec 45).
