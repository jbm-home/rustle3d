# 54 — Refitting a pattern to another body

Provenance: the maintainer's brief (ROADMAP M52, proposed 2026-12-02);
public papers, reimplemented, no code taken: Chen, Larionov, Kavan,
Lin, Roble, Sorkine-Hornung, Stuyck, "Dress Anyone: Automatic
Physically-Based Garment Pattern Refitting", Proc. ACM CGIT 8(4), 2025
(arXiv 2405.19148); Eggler, Falque, Liu, Vidal-Calleja, Sorkine-Hornung,
Pietroni, "Digital Garment Alteration", Computer Graphics Forum 43(7),
Pacific Graphics 2024 (CC BY 4.0); Bartle, Sheffer, Kim, Kaufman,
Vining, Berthouzoz, "Physics-driven Pattern Adjustment for Direct 3D
Garment Editing", ACM TOG 35(4), SIGGRAPH 2016; general garment-making
knowledge (a tailor alters a garment at its seams and darts).

## Status

Gate run on 2027-01-01 with a prototype: the method below (the pattern from
the drape's strain) does not pass. A simpler one, found on the way, brings
the ease back within about 1 cm; see "What the gate said". Whether to build
that one is for the maintainer to decide. Nothing is in the app.

## User story

As a user, I have a garment whose fit I validated on one body (a size
of the chart, or a client's scan). I choose another body and press
**Refit**: I get the same garment altered for that body, as a pattern
I can cut, whose drape on the new body has the ease and the strain the
first one had on the first body. I see what changed, piece by piece, in
centimetres, and I can undo it.

## Today

- Templates, Seamly2D/Valentina patterns and pieces with formulas are
  drafted again for any body (M11, M28, M33): their refit is solved.
- Every other piece (drawn, imported from DXF, SVG, PDF or GarmentCode,
  or edited by hand after drafting) keeps its shape on another body.
  Draped on a larger body it is stretched, on a smaller one it hangs.
  Grading (M22) changes sizes by rules, not by the body.

## Behavior

`pattern.refit` (a command, for the UI, the CLI and agents): a garment
and a target body (the avatar's measurements, a size of the chart or an
imported body). The garment must have a drape on its current body; the
refit is measured against it.

1. **Target drape.** The source drape is carried to the target body
   relative to the body: each particle keeps its place over the body's
   surface (nearest point, offset along the normal). Built-in bodies
   share one mesh, so the nearest point carries over directly; an
   imported body goes through the skeleton placed on it (spec 27). This
   gives the 3D shape the garment should take, with the same gaps to
   the body.
2. **Pattern from the target.** Each piece is flattened to the 2D
   shape whose drape would match it, as in Bartle et al.: simulate the
   current pattern on the target body, compare each triangle's strain
   with the target's, change the rest shape to undo the difference, and
   repeat. Our solver is not differentiable, so no gradient of the
   drape is taken (Dress Anyone's approach); the loop stops when the
   strain differs from the source's by less than 1 % on 95 % of the
   faces, or after 8 drapes.
3. **The design kept.** The pieces change only by a smooth deformation
   of each piece, an affine map plus a coarse displacement field
   (Dress Anyone deforms a cage around each piece with Green
   coordinates for the same reason), so straight edges stay straight
   and curves stay smooth. Sewn edges keep matching lengths, darts and
   pleats keep their depth, notches slide along their edges. Where a
   tailor would let out or take in a seam, the change goes into the
   seam's two edges (Eggler et al.).
4. **Result.** A new size of the garment (one undo step): the altered
   pieces, their drape on the target body, and a report per piece of
   the lengths that changed (each edge, and the widths at chest, waist
   and hips) in mm.

## Go/no-go gate (a prototype, before any UI)

On the GPU of the reference machine (docs/physics.md §7), headless:

- the T-shirt and the A-line skirt fitted on Women M, refitted to Women
  XL and to Women XS, and the shirt to Men L from Men M;
- **fit**: the refitted drape's ease at chest, waist and hips within
  1 cm of the source's, and its strain map (spec 24) within 2 % on 95 %
  of the faces;
- **design**: straight edges stay within 1 mm of straight, seams match
  within 1 mm, and a template refitted this way lies within 1 cm of the
  same template drafted for the target body;
- **cost**: under 60 s on the GPU for the T-shirt, under 3 minutes for
  the shirt.

If the cost or the fit fails, the milestone stops there, as M45 did,
and the result is written up here.

## What the gate said (2027-01-01)

Prototype on the GPU (RTX 2080), 240 frames a drape, garments drafted from
a template then stripped of it. Ten cases: the five above, the dress from
Women M to XL and XS, and three bodies off the charts (a belly, wide hips).
Draping the same pattern twice, the start nudged by 1 mm, moves the ease by
less than 1 mm.

**The method of this spec: no.**

- The target drape is good: carried to the other body, the cloth keeps its
  ease within 1 to 4 cm.
- The pattern made from it is not. The A-line skirt ends 11 cm short of the
  ease at the hips in XL and 7 cm over in XS, and more drapes do not change
  that. The nearest points of a skirt's hem are on the legs, which hardly
  move apart from one size to the next, so the hem is asked to stay while
  the hips widen; and a straight side cannot do both. A tailor widens it all
  the way down, as `garment.grade` (spec 72) does.
- A loose garment hardly strains, so its strain says nothing of its ease.

**Two criteria of the gate were wrong.** The template drafted for the
target body, the best pattern we know, fails them too: its strain is within
2 % on 86 to 94 % of the faces in five cases, 77 % in a sixth (95 % was
asked), and its own ease differs by up to 5 cm from the first body's on a
body with a belly. `garment.grade` lies 1 to 28 mm from it (1 cm was asked).

**What works: grade, drape, correct.** `garment.grade` for the target body,
a drape, the ease at chest, waist and hips read on it against the first
drape's, the difference corrected, and again. Largest ease left at any of
the levels (mm), after three corrections:

| Case | Unchanged | Graded (today) | Corrected |
|---|---|---|---|
| T-shirt, XL | 156 | 49 | 10 |
| T-shirt, XS | 82 | 13 | 12 |
| A-line skirt, XL | 137 | 23 | 5 |
| A-line skirt, XS | slides down | 18 | 1 |
| Shirt, men's L | 80 | 16 | 8 |
| Dress, XL | 151 | 8 | 2 |
| Dress, XS | 113 | 25 | 9 |
| Dress, wide hips | 128 | 25 | 2 |
| Dress, belly | 164 | 70 | 2 (1) |
| Shirt, belly | 199 | 157 | 47 (1) |

The correction is made by grading again for a body changed by what was
missing: no point is added, straight edges stay straight, seams match
within 0.05 mm. (1) On a belly the waist must widen alone, which a side
drawn as one straight edge cannot do: there the correction is
`garment.add_ease` (spec 77), which bends the side seam at the waist and
leaves the seams within 0.8 mm. The shirt was still closing in after three
corrections.

Cost: a drape takes 2 to 3 s alone; three corrections took under 30 s with
four cases running at once.

Not tried: an imported body (a scan) standing otherwise than ours or not
symmetric, a pattern imported from a file, trousers.

## Not in M52

- Changing the design (a new neckline or length): the user edits it.
- Fabrics changing with the body: the fabric stays.
- Grading rules (M22) produced from refits.
- Refitting while draping in motion: the source and target drapes are
  at rest.
