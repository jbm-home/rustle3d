# 72 — Grading garments drawn by hand

Provenance: maintainer's report (2026-12-23: an asymmetric dress drawn
piece by piece in size 40 stays the same in a 48 and does not close) and
request (a command and a button that grade it in every size); general
garment-making knowledge (a grade adds the body's growth to the pattern,
shared between the pieces around the body; ease stays the same; straps
and laces keep their width); our own specs 03, 18 and 29.

## Status

Proposed 2026-12-23, to be approved by the maintainer. Nothing is
implemented. What it builds on is done (spec 18, 2026-12-23): stretches
of an edge follow it in every size, and a garment not graded is named in
**Sizes** and in `grading.check`.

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
  length. What cannot be matched is reported, never hidden.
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

- `garment.grade {garment, keep?: [panel], replace?: bool}`: one undo
  step. Returns the pieces graded, those kept at their size, those left
  out and why, and the seams that differ by more than 1 mm in a size.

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

## Steps

1. The girth and height growth per piece, and `garment.grade` without the
   seam adjustment; the comparison with the templates below.
2. The seam adjustment.
3. The app: button, result, switch; user guide in both languages.

## Acceptance criteria

- `garment.grade` has an apply → undo → redo test.
- A shirt, a T-shirt and an A-line skirt drafted from their template,
  with their grades and their link to the template removed, then graded
  by the command: in every size from 36 to 52, each piece's width is
  within 1.5 cm of the template's own grade.
- The maintainer's dress, 38 to 48: `grading.check` ok; draped in each
  size, seams and closures closed within 2 mm, and the ease at the waist
  within 2 cm of the base size's.
- Straps and laces keep their width in every size.

## Not in this spec

Moving darts, grading by drape (reading each point's place on the draped
body), grade rules imported from files (M80), another ease per size.

## To settle with the maintainer

1. Ease constant in cm (proposed), or growing with the body?
2. Pieces under 4 cm wide keep their width by default (proposed)?
3. Adult lengths: the same in every size (proposed), or a few mm longer
   per size for the bodice, over a larger bust?
4. When a range is added to a project with a garment drawn by hand: only
   offer the button (proposed), or grade at once?
