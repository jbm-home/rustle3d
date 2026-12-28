# 77 — Add ease

Provenance: maintainer's functional brief (ROADMAP M99, 2026-12-28: more
room at the hips or the chest, the waist kept) and choice (2026-12-28:
shared between all the upright seams by default, or those picked);
general garment-making knowledge (ease is added at the seams in equal
parts, a quarter of it at each side of a side seam for four quarters; the
line runs to nothing at the level that is kept; a sleeve's top follows
the armhole); our own specs 13, 18, 29 and 72.

## Status

Approved and coded 2026-12-28; the app not yet tried by hand. What
changed on the way is under "As coded".

## User story

As a designer, my dress pulls at the hips. I ask for 4 cm more at the
hips: the side seams move out there, run to nothing at the waist, and the
skirt keeps falling straight below. The waist still fits and every seam
still matches.

## Today

- **Fit** (`seam.take_in`) lets one seam out, whole or tapered to one
  end. For the hips alone, the user must place points and do it seam by
  seam, sharing the amount by hand.
- A template has one ease for the whole garment.
- Grading (spec 72) already knows, for a garment drawn by hand, what a
  piece goes around, at what height each of its points lies, and how to
  move points so that sewn sides still match.

## Behavior

`garment.add_ease` changes the pattern itself (its base size), in one
undo step. What it does is ordinary point moves: seen, changed and undone
like any others.

### Where, how much

- **Level**: `chest`, `waist`, `hips`, `upper_arm` or `thigh`: the body's
  own heights (spec 29).
- **Amount**: the whole change around the body (each arm or leg for the
  last two), in mm; under zero takes ease away. From −200 to +300.
- **Kept**: the levels that do not change. Left out, the nearest ones
  above and below: for the hips, the waist; for the chest, the waist and
  the shoulders.

### Shape

- The change is whole at its level and runs to nothing at the kept ones.
- **Below the hips**, it goes on whole down to the hem of a skirt, a dress
  or a top, so that the cloth falls straight. `hem: "keep"` tapers it to
  the hem instead. On trousers it runs to nothing at the knee.
- A seam with no point at the level gets one there, on both its sides, so
  that it can bend: a line stays a line above and below, a curve is split
  without changing its shape first.

### Which seams

- By default, every upright seam around the body at that level, in equal
  parts, each side moving half.
- Left alone unless named (maintainer, 2026-12-28): an opening (buttons, a
  zipper), and the crotch and inside leg seams. Moving them changes how a
  garment closes or sits, not only its room; the inside leg's top is the
  crotch's point. A centre front or back without an opening takes its
  share.
- **The thigh** follows the same rule: the side seam alone. Over 30 mm,
  all on one side may throw the leg off its crease: the result says so,
  and the app offers to add the inside leg, never by itself. 30 mm is a
  guess, to be checked in a drape.
- `seams` names the ones to use.
- With none (a tube in one piece), nothing is done and the message says
  to cut the piece or pick an edge.

### What follows

- Both sides of a seam stay the same length, by the least moves that do
  it, as in grading (spec 72). What cannot be matched is reported in mm,
  never hidden.
- At the chest, the armhole goes down and out with the side seam: the
  sleeve's top gets the same room.
- A facing, a lining, a waistband sewn to an edge that grew grow with it.
  A gathered piece keeps its ratio.
- Linked mirror copies follow their source.
- **Sizes**: grade rules stay as they are, so every size gets the same
  ease.
- **A template's garment**: its pieces count as edited. The result says
  that drafting it again for another body starts from the template, and
  loses the change.
- Points held by a constraint or a dimension: the change is refused, and
  names the dimension to change instead.

## Commands

- `garment.add_ease { garment, at, mm, keep?, hem?, seams?, panels? }`.
- Its result: the seams used, what each side moved, the points added, the
  seams left with a difference.
- `garment.ease { garment }`, a query: the pattern's girth less the
  body's, at each level, on the flat pattern. An agent sees what there is
  before asking for more.

## App

- With a garment picked, **Ease…** in its settings: a table of the levels
  with the body, the garment and the ease between them, the ease being a
  field to type in.
- As one types, the new outline is drawn on the board over the old one,
  the seams used lit up; clicking a seam adds or takes it out (spec 71).
- The dialog says what is kept, in words: "The waist does not change."

## As coded

- **Levels on the pattern**: the chest and the upper arm are read just
  under the armhole, the thigh just under the crotch, when these are lower
  than the body's own level: above, a piece's width is not a girth. A
  waist or a hip seam within 4 cm of the body's level is the garment's.
- **Checked on drapes** (women's M): the dress reads 4.2, 22.0 and
  14.1 cm at the chest, waist and hips on the flat, 5.5, 22.5 and 15.3 cm
  draped; 40 mm added at the hips gives 4.1 cm more there and 0.2 cm at
  the waist. The T-shirt with 40 mm more at the chest gains 2.8 cm
  draped: the tape is taken higher than the armhole's bottom.
- **30 mm at the thigh**: at 40 mm on the side seam alone the trousers
  bulge like breeches; shared with the inside leg they hang as before. The
  crotch moves with the inside leg, so the centre seams get a point at the
  hips, which stay.
- **There and back**: at the upper arm, the sleeve's top finds a new shape
  under the same armhole length; taking the ease away again gives it back
  within 1.5 mm, not 0.1.
- **One level at a time** in the app: typing at another level puts the
  first back. A click on a seam takes the seams that go with it, its line
  and its mirror image.
- The result's `seams` are named as before the change, so that they can be
  given back in `seams`.

## Not in this spec

- Ease added by slashing and spreading (M83), which changes the grain and
  the shape inside a piece.
- A full bust adjustment, with its dart.
- Ease told from the drape: "it pulls there, how much is needed".

## Steps

1. `garment.ease`, checked against the drape's own fit figures (spec 24).
2. The hips, on skirts, dresses and trousers.
3. The chest with its sleeves, then the arm and the thigh.
4. The app.

## Acceptance criteria

- 40 mm at the hips of a straight dress: `garment.ease` reads 40 mm more
  at the hips and the same at the waist, within 1 mm; every seam that
  matched still does, within 0.5 mm.
- The hem is 40 mm wider, or the same with `hem: "keep"`.
- 40 mm then −40 mm gives back the outline within 0.1 mm, the points
  added apart.
- 60 mm at a shirt's chest: the armhole and the sleeve's top still match
  as they did, and it drapes closed.
- In sizes 38 to 48, the ease at the hips grows by 40 mm in each.
- The command round-trips; property test on random upright seams: sewn
  sides keep equal lengths.
