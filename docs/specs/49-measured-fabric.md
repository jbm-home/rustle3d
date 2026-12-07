# 49 — The user's own fabric, measured

Provenance: maintainer's functional brief (ROADMAP M62, 2026-12-04: a
fabric measured at home with a scale, a ruler, weights and a table edge
becomes a fabric that drapes like the sample; the parameters fitted by
running the same tests in our solver, at the app's mesh size); F. T.
Peirce, "The 'handle' of cloth as a measurable quantity", J. Textile
Inst. 21, 1930 (the cantilever: a strip's own weight bends it over an
edge, its bending rigidity is its weight times the cube of a length);
S. Kawabata, *The Standardization and Analysis of Hand Evaluation*, 1980
(KES: tensile, shear and bending as separate properties per unit
width); CSIRO's FAST papers (simple tests of extensibility at a few
loads on warp, weft and bias); general textile knowledge (weighing a cut
square for g/m², a stack of layers for thickness, a tilted board for
friction). Clean room: no commercial garment tool's fabric kit was read.

## Status (2026-12-07, M62)

Implemented: everything below.

Not yet: bending by direction (the solver has one bending rigidity: the
warp's and the weft's are combined), a stretch limit (the membrane is
linear), a fit for each mesh size (it is made at the adult drape's,
25 mm), a project library of measured fabrics (each garment has its own).

## User story

I bought a denim. I cut a few pieces of it, weigh one, hang weights on
strips, push a strip over the edge of a table, type what I read in the
garment's fabric panel, and the garment drapes like my sample. An agent
does the same with one command.

## The tests

All lengths in millimetres, masses in grams. Each test is optional: a
fabric property not measured keeps the garment's fabric's value (its
preset, spec 05).

| Test | What the user does | Reading | Gives |
|---|---|---|---|
| Weight | Cuts a rectangle (20 × 20 cm or more), weighs it | length, width, mass | weight (g/m²) |
| Thickness | Measures a stack of layers with a caliper or a ruler, divides | thickness | collision thickness |
| Stretch, warp / weft / bias | Cuts a strip (5 cm wide, 30 cm long) along the grain, across it or at 45°, marks two lines 20 cm apart, hangs it from the top and adds weights at the bottom, measures between the marks for each load | strip width, length between the marks, then (load, length) pairs | stretch (warp, weft), shear (bias) |
| Bending, warp / weft | Lays a strip (2–5 cm wide) on a table, pushes it over the edge, measures how far its tip hangs below the table top | overhang, drop | bending |
| Friction | Lays the fabric on a board, tilts the board until it slides, reads the angle | angle (°) | friction |

Good practice, said in the user guide: weigh as large a piece as the
scale's precision needs (1 g on a kitchen scale is 25 g/m² on a 20 cm
square); for a stiff woven, use the heaviest load and the longest strip,
or leave the stretch empty if the marks do not move; push the strip
over the edge until its tip drops about half the overhang (3–5 cm for a
soft knit).

## The fit

- **Weight**: mass / area. It becomes the garment's weight (spec 23's
  fabric as bought), the single place the drape reads it.
- **Thickness, friction**: the thickness as typed; friction is the
  tangent of the angle where the sample slides.
- **Stretch, warp and weft**: each load gives a tension per width
  f = m·g / w (N/m) and a strain ε = (length − rest) / rest; the
  stiffness is the line through zero that fits them best (least
  squares, k = Σ f ε / Σ ε²). A fabric that stiffens as it stretches gets
  the slope over the loads given: test at the loads a garment sees
  (a few hundred grams on a 5 cm strip).
- **Shear, from the bias**: the same fit gives the bias strip's
  stiffness k₄₅. In our membrane (strain-based constraints on the warp's
  and the weft's stretch and on their angle, docs/physics.md §3), a strip
  pulled at 45° stretches by ¼ (1/k_u + 1/k_v + 1/k_s) per unit tension,
  so k_s = 1 / (4/k₄₅ − 1/k_u − 1/k_v), with the warp's and weft's as
  measured or as the preset has them. A bias as stiff as that formula
  cannot explain is refused.
- **Bending, by running the test in our solver**: a strip at the app's
  mesh size (25 mm) is clamped on a table and its given overhang hangs
  under gravity in the CPU solver until it rests; the bending rigidity is
  searched (bisection on its logarithm) until the tip drops as measured.
  The same mesh and constraints as the drape, so the coarse mesh's own
  stiffness is part of the fit. The warp's and the weft's are combined as
  their geometric mean (Peirce's overall rigidity). On a long overhang a
  soft fabric hangs as a limp strip on the 25 mm mesh (every rigidity
  under about 4 µN·m on 15 cm): a reading that drops more than a limp
  strip is refused, asking for a shorter overhang (from 2 cm; a jersey
  is told apart on 4 cm).

Readings are checked (overhang 20–1000 mm, drop between 0 and the
overhang, slide angle 1–56°, thickness 0.05–20 mm, lengths under load
not shorter than unloaded, at least one load per strip) and every
result must lie in a physical range (weight 10–2000 g/m², stretch
1–200 000 N/m, shear 0.1–10 000 N/m, bending 0.01–100 000 µN·m): out of
it, the command names the test (`invalid.range`, `invalid.fitted`,
`invalid.not_stretched`, `invalid.bias_too_stiff`, `invalid.too_limp`,
the field `measurements.<test>`).

## Commands

- `garment.measure_fabric {garment?, measurements}`: validates the
  readings, fits, stores the readings and the fitted values on the
  garment, sets the garment's weight when weighed. One undo step. With
  no reading at all, the garment's fabric goes back to its preset (and
  its weight to what it was set as bought).
- `garment.set_fabric` keeps the measurements: the preset gives the look
  and what was not measured.
- Queries return each garment's `measured` (readings and fitted values).

## UX

The garment's panel has a **Measure my fabric…** button under the
fabric picker. It opens a dialog with one section per test, each with
one plain sentence saying how to do it, and the result line (weight,
thickness, stretch, shear, bending, friction) once fitted. **Use these
measurements** fits and closes; a wrong reading shows the command's
error. **Forget the measurements** goes back to the preset. When a
garment is measured, the picker's line says so.

## Acceptance criteria

- The readings of a known fabric (a preset's parameters, its strip and
  cantilever tests run in our solver) give back its parameters: stretch
  and shear within 2 %, bending within 10 %.
- A fabric whose bending is too soft for a long overhang is refused
  there and measured on a short one.
- What is measured replaces the preset's value in the drape; what is
  not stays the preset's.
- The command round-trips (apply, undo, redo), and the readings
  round-trip through the project file (schema v33).
