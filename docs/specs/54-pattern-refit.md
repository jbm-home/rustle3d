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

Decided 2027-01-01, after a gate, a contrary review and four trials: built
smaller than first planned, by grading, draping and adding the ease that is
missing. The first method (the pattern read from the drape's strain) is
dropped. The tops imported from files then missed their bar (below): M52 is
for garments drawn in the app. Nothing is in the app yet.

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

`pattern.refit` (for the UI, the CLI and agents): a garment draped on its
body, and a target body (measurements, a size of the chart or an imported
body).

1. **Read.** The ease of the source drape at chest, waist and hips.
2. **Grade.** The garment graded for the target's measurements
   (`garment.grade`, spec 72); an imported body's are those measured on it
   (spec 27).
3. **Drape** it on the target body and read the ease again.
4. **Correct.** What is missing at each level is summed over the tries and
   added once to the graded pattern (`garment.add_ease`, spec 77), not on top
   of the last correction. Again from 3, until every level is within 5 mm or
   after 4 corrections; the best try is kept.
5. **Result.** The altered garment, as one undo step, and a report: the ease
   before and after at each level, the widths that changed, the seams that
   differ, and the levels that could not be reached. Never silent about them.

## Before the command

- Three tops imported from files (the corpus, spec 43): 2 of 3 within 15 mm,
  or M52 is for garments drawn in the app. **Tried 2027-01-01: 1 of 3**, see
  "Tops imported from files".
- `garment.add_ease` adds at most 300 mm; a shirt on a large belly asks for
  more at the waist.
- The bench reads a tape over the folds, `fit.girth` the cloth's own length:
  one reading for both.

## Go/no-go gate (of the first method)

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

## What the gate said (2027-01-01)

Prototype on the GPU (RTX 2080), 240 frames a drape, on garments drafted from
a template then stripped of it. Draping one pattern twice, the start nudged by
1 mm, moves the ease by less than 1 mm; but a pattern changed by 4 mm at the
hem moved a T-shirt's ease by up to 26 mm. Under about 2 cm on a loose top,
the numbers are not finer than that.

**The first method** carried the drape to the other body, each point as far
from the nearest point of the skin, and changed the pieces until the cloth
strained as it did. As tried, it fails below the hips: the A-line skirt ends
11 cm short of the ease at the hips in XL. The nearest points of a hem are on
the legs, which hardly move apart from one size to the next, so the hem is
asked to stay while the hips widen; a straight side cannot do both. Another
target could do better; that was not shown either way.

**Two criteria were wrong.** The template drafted for the target body fails
them too: its strain is within 2 % on 77 to 94 % of the faces in six cases of
ten (95 % was asked). `garment.grade` lies 1 to 28 mm from it (1 cm was
asked).

**The method kept.** Largest ease left at any level (mm), the same after three
corrections as after six:

| Case | Graded (today) | Corrected |
|---|---|---|
| T-shirt, XL / XS | 49 / 13 | 5 / 3 |
| A-line skirt, XL / XS | 23 / 18 | 3 / 3 |
| Shirt, men's L | 16 | 2 |
| Dress, XL / XS | 8 / 25 | 3 / 1 |
| Dress, wide hips | 25 | 2 |
| Dress, belly | 70 | 3 |
| Shirt, belly | 157 | 53: 477 mm asked at the waist, 300 is the most added |

- **The pattern stays sound**: armholes against sleeve heads within 0.1 mm,
  seams within 0.8 mm. The front hem hangs within 10 mm of where it did
  against the back, but for the dress on a belly: 20 mm higher, 21 mm with the
  template drafted for that body.
- **Imported bodies**: our own bodies written to a file and imported again,
  then made lopsided (a hip 2 cm wider, a shoulder 2 cm lower). Two dresses,
  a shirt and a T-shirt: 14 mm at most after four corrections. A man's chest
  was measured 4.6 cm short on the imported body; the corrections made up
  for it.
- **Close garments**: trousers (XL, wide hips) and a GarmentCode skirt are
  within 9 mm from the grade alone. Adding ease hardly changed the trousers'.
- Grading again for a body changed by what is missing was tried too, and is
  weaker: 39 mm left on the dress with a belly.
- Cost: a drape takes 2 to 3 s alone, so four corrections 10 to 15 s.

Not tried: a real scan, the fit of the sleeves. The prototype is on a branch
of its own, `m52-refit`.

### Tops imported from files

GarmentCode tops (spec 43), 18 draped on the body they are made for, 16 of
them without a fault. The first four with sleeves and the first two without,
in the order of their names, were refitted to three bodies: larger (bust 112,
waist 97, hips 116), smaller (90, 74, 94) and a belly (103, 102, 107).
Largest ease left at the levels that could be read (mm), graded → best try:

| Top | Larger | Smaller | Belly |
|---|---|---|---|
| 07Q8, short and wide | 53 → 23 | 18, refused | 74, refused |
| 09NG, darts | grade broken | 0 (chest alone) | grade broken |
| 0BNN | 5 | 34 → 2 (chest alone) | 11 → 7 |
| 0DWX, hood | 5 → 3 | 2 (chest alone) | 33 → 9 |
| 0FSD, short, 45 cm of ease | 60 → 33 | 19 → 14 | 123 → 29 |
| 0I09, short, strapless | 6 → 1 | 24, refused | 52 → 2 |

Of the first three, one is within 15 mm on every body. None reaches the hips.
What fails:

- **Refused**: `garment.add_ease` finds no chest or waist on a short top whose
  hem is near the waist, though the drape has an ease there.
- **Grade broken**: matching the seams, `garment.grade` moves the two ends of
  a 0.75 mm edge 2.6 mm differently, and the outline crosses itself. A fault
  of M92, whatever becomes of M52.
- **Very wide tops**: draping 0FSD twice, 1 mm apart, already moves its ease
  by 34 mm.

## Not in M52

- Changing the design (a new neckline or length): the user edits it.
- Fabrics changing with the body: the fabric stays.
- Grading rules (M22) produced from refits.
- Refitting while draping in motion: the source and target drapes are
  at rest.
