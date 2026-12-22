# 67 — Necklines in the templates

Provenance: maintainer's functional brief (ROADMAP M88, 2026-12-21: a
T-shirt or a dress is made with a round, V, square or sweetheart
neckline, at the depth given); general garment-making knowledge (a
neckline's depth is measured straight down from the neck point, where the
shoulder seam meets the neck; a square or sweetheart neckline is opened
along the shoulder, on the back as on the front, so that the shoulder
seams still match).

## Status

Approved and done 2026-12-21 (schema v43); tried by the maintainer 2026-12-22 (adjustments later, as change requests).

## User story

As a beginner, I start a T-shirt or a dress with the neckline I want,
without redrawing the front.

## Model

`template.apply` takes `neckline`, for `t_shirt` and `dress`:

- `shape`: `round` (default), `v`, `square` or `sweetheart`;
- `depth_cm`: from the neck point straight down to the lowest point of
  the front (for a sweetheart, its middle point). Omitted: a usual depth
  for the shape, which `template.list` gives.

Without `neckline` the templates are drafted exactly as before.
Refused on any other template, and when the depth is out of range: at
least 5 cm, at most down to 5 cm above the waist, or above the hem of a
shorter garment.

The garment remembers it with its template (`TemplateRef::neckline`,
schema v43, nothing to migrate), so that a new body and the size range
draft it again. A depth given is the same in every size; a usual one
follows each size's neck.

## The shapes

- **Round**: the T-shirt's one curve, deeper or shallower.
- **V**: two straight sides down to a point in the middle.
- **Square**: opened along the shoulder; two sides down, a straight
  bottom.
- **Sweetheart**: opened along the shoulder; two sides down, then two
  arches that meet in a point in the middle, lower than their tops.

The back keeps its shallow round neckline, opened as much as the front.
All the points and edges stay ordinary ones: they are edited as any
other afterwards.

## App

In the window that starts a garment, for a T-shirt or a dress, under
the sizes: **Neckline**, a choice of the four shapes, and its **Depth**,
which takes the shape's usual one when the shape changes. Adding a
T-shirt or a dress from the library to an open project asks for them
too, in a small window, ready for the usual round one.

## Not in this version

- The other templates (a shirt's collar and a hoodie's hood are drafted
  on their neckline).
- Changing the shape of a garment already started, other than by moving
  its points.
- Facings and binding of the neckline (M79, M87); a strapless
  sweetheart (M85).

## Acceptance

- A T-shirt and a dress are made in each shape at the depth given, and
  drape without falling off the shoulders.
- Graded, a depth given is the same in every size and the shoulder seams
  match.
- Without a neckline given, the drafts do not change.
