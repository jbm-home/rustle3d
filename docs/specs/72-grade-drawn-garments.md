# 72 — Grading garments drawn by hand

Provenance: maintainer's report (2026-12-23: an asymmetric dress drawn
piece by piece in size 40 stays the same in a 48 and does not close) and
request (a command and a button that grade it in every size); general
garment-making knowledge (a grade adds the body's growth to the pattern,
shared between the pieces around the body; ease stays the same; straps
and laces keep their width); our own specs 03, 18 and 29.

## Status

Approved and implemented 2026-12-23 (M92), to be tried by the
maintainer. It builds on spec 18: stretches of an edge follow it in every
size, and a garment not graded is named in **Sizes** and in
`grading.check`.

## User story

As a designer, I drew a dress in 40, not from a template. I add the sizes
38 to 48, click **Grade for every size**, and look at the 48 on its body:
it closes, with the ease of the 40. I then correct a point if I want to.

## Behavior

`garment.grade` sets the grade of the garment's points in every size.
They are ordinary grade rules (spec 18): seen, changed and undone like
any others. No change to the project file. Per piece:

- **Width.** The piece's placement (spec 03) says what it goes around
  (body, arm, leg) and at what height each of its points lies. The growth
  of the body's girth there, from the base size to the size, comes from
  its measurements (bust, underbust, waist, hips, neck, upper arm, wrist,
  thigh, knee, ankle; spec 29), interpolated between their heights. The
  pieces around the same part share it by their width at that height, and
  each grows to both sides of its centre line (`centre_x_mm`). So the
  ease in cm stays that of the base size.
- **Gathers.** A piece gathered onto another grows in the same ratio as
  the side it is gathered onto: the ratio of gathers stays.
- **Height.** Points follow the heights of the same measurements. When
  the sizes have the same height (the adult charts) lengths stay.
- **Pieces that keep their size.** A strap, a lace, a pendant keep their
  width: by default a piece less than 4 cm wide, sewn or not. The user
  may name others. Their length follows the distance between the places
  they are sewn to, when both ends are sewn.
- **Collars.** A piece around the neck follows the neck, not the bust.
- **Seams.** The points are then adjusted, as little as possible (least
  squares), so that the two sides of each flat seam grow by the same
  length. Points near each other along the outline move alike (since
  2027-01-01), so a very short edge neither stretches nor turns round.
  What cannot be matched is reported, never hidden.
- **Left alone.** Linked mirror copies follow their source; points graded
  by formulas stay so; a garment from a template or a parametric pattern
  is refused, it has a better grade already. A piece not placed on the
  body is not graded, and is named in the result.
- **Already graded.** Refused, unless `replace` is true: grades made by
  hand are not lost by accident.
- **After an edit.** The grade is not computed again by itself. Points
  added take the grade around them (spec 18); the user can grade the
  garment again.

## Commands

- `garment.grade {garment, panels?: [panel], keep?: [panel],
  replace?: bool}`: one undo step. `panels` grades only these pieces (the
  switch on one piece).
- What came of it is read in `grading.check`: the seams that differ by
  more than 1 mm in a size, the pieces that keep their width (`kept`),
  those not placed (`left_out`). `panel.get` gives `keeps_width`.

## UX

In **Sizes**, under the warning that names a garment not graded, a button
**Grade for every size**. Then a line says what was done ("9 pieces
graded, 4 kept their width"), with the seams to look at if any. On a
piece's settings, **Keeps its width in every size** (a switch) is stored
as no grade in x on its points: nothing new in the file.

## Trial (2026-12-23)

On a copy of the maintainer's dress (13 pieces, base 40), the bodice and
skirt were widened by the ratio of the waists, with no seam adjustment,
and draped on the CPU for 5 s:

| | Largest opening (zippers, button) | Largest seam gap | Worst mismatch |
|---|---|---|---|
| 44, not graded | 110 mm | 59 mm | – |
| 48, not graded | 102 mm | 0 mm | – |
| 44, widened | 0.03 mm | 0 mm | 1.5 mm |
| 48, widened | 0.04 mm | 11.6 mm | 3.4 mm |

The idea holds; the 11.6 mm left in the 48 is for the seam adjustment to
remove, and its cause is to be confirmed.

## Acceptance criteria

- `garment.grade` has an apply → undo → redo test.
- A shirt, a T-shirt and an A-line skirt drafted from their template,
  with their grades and their link to the template removed, then graded
  by the command: in every size from 36 to 52, each piece's width is
  within 1.5 cm of the template's own grade, sleeves and cuffs apart (see
  "Against the templates").
- The maintainer's dress, 38 to 48: `grading.check` ok; draped in each
  size, seams and closures closed within 2 mm, and the ease at the waist
  within 2 cm of the base size's.
- Straps and laces keep their width in every size.

## Not in this spec

Moving darts, grading by drape (reading each point's place on the draped
body), grade rules imported from files (M80), another ease per size.

## Settled with the maintainer (2026-12-23)

1. The ease is constant in cm.
2. Pieces under 4 cm wide held by their ends keep their width by default.
3. Adult lengths are the same in every size.
4. Adding a range only offers the button.

## Against the templates

Sizes 36 to 52, base 40. The A-line skirt and the T-shirt's body: the
same to the millimetre. The shirt's fronts, back, yoke and collar: within
1.4 cm. The shirt's **sleeves and cuffs** differ by up to 4.4 cm at 52:
the template widens them with the bust (+9.9 cm), this grade with the arm
and the wrist, which grow by 5.4 cm and hardly at all. That follows from
the ease being constant in cm.

## The maintainer's dress

A copy graded by the command (13 pieces, base 40), draped on the CPU for
5 s in each size. `grading.check` is ok; no cloth crosses.

| | Largest opening (zippers, button) | Largest seam gap | Ease at the waist |
|---|---|---|---|
| 38 | 0.01 mm | 0 mm | 16.1 cm |
| 40 | 0.03 mm | 0 mm | 13.8 cm |
| 42 | 0.03 mm | 0 mm | 12.4 cm |
| 44 | 0.04 mm | 0 mm | 11.5 cm |
| 46 | 0.04 mm | 0 mm | 11.0 cm |
| 48 | 0.05 mm | 0 mm | 12.1 cm |

The ease measured on the drape is up to 2.8 cm from the base size's (38
and 46 miss the 2 cm asked for): a loose skirt's folds do not fall alike.

What still opened in the trial was not the seams' lengths: a zipper held
back by friction (physics.md, "Closures") and a button that did not
follow the curved edge beside it (spec 18).
