# 43 — GarmentCode patterns and the drape robustness corpus

Provenance: the maintainer's brief (2026-12-02, ROADMAP M51: a local
test bench that drapes a few hundred varied sewing patterns of
GarmentCodeData on our bodies, headless, and runs the diagnostic report
on each; only the patterns are used, never the dataset's bodies; reading
GarmentCode's JSON pattern format first, an import in the app if it
proves useful; ROADMAP M59, 2026-12-03: each row says how much cloth
went through itself); M. Korosteleva, O. Sorkine-Hornung, "GarmentCode:
Programming Parametric Sewing Patterns", ACM TOG 42(6), SIGGRAPH Asia
2023 (the pattern format, written by its MIT-licensed code, which we
read to learn the format; no code copied); M. Korosteleva et al.,
"GarmentCodeData: A Dataset of 3D Made-to-Measure Garments With Sewing
Patterns", ECCV 2024 (data under CC BY 4.0); the Bézier approximation
of a circular arc (control distance 4/3·tan(θ/4)·r, general geometry).

## Status

Done (2026-12-02, M51): the reader, `import.pattern` of a `.json`
pattern, seams and placements in `pattern.import`, `cargo xtask
corpus`. The corpus's first findings (100 patterns: 35 clean, seams
open around sleeves, skirts sliding down, two dresses of stacked
ruffles thrown up by the solver) are in ROADMAP, open points of M51.

## User story

As a developer, I drape hundreds of patterns I did not draw, on our
bodies, in one command, and read which ones go wrong and how, so the
solver is tested on more than our own templates. As a user, I import a
GarmentCode pattern and get its pieces placed around the body and sewn,
ready to drape.

## Behavior

### The pattern file

A GarmentCode pattern specification (`*_specification.json`) holds
`pattern.panels` (by name), `pattern.stitches`, `pattern.panel_order`
and `properties` (`units_in_meter`: 100 for centimetres;
`curvature_coords`: `relative`, or `absolute`). A panel has 2D
`vertices`, `edges` (a closed loop, each from one vertex to the next,
straight or curved), a `rotation` (intrinsic x, y, z Euler angles in
degrees, R = Rz·Ry·Rx), a `translation` and a `label` (`body`, `leg`,
`arm`). A curve is `quadratic` (one control point), `cubic` (two) or
`circle` (radius, large-arc flag, bulging to the right of the edge).
Relative control points `[a, b]` are `start + a·(end − start) + b·perp`,
`perp` the edge turned a quarter left. A stitch is two `{panel, edge}`.

### Reading it (`r3d_io::import::garmentcode`)

- Each panel becomes a piece, in millimetres, seen from outside: the
  panel's normal is turned away from the axis it goes around, the
  pattern's +y is up (up the arm, towards the shoulder, for an `arm`
  panel), +x the body's left at the front, as our pieces. GarmentCode
  draws back panels facing the front: they come in mirrored.
- Quadratic curves become the same cubic; an arc, one cubic per
  quarter turn at most (so an edge may become a few edges).
- **Placement** from where the panel sits in 3D, on the author's body
  (standing on y = 0, y up, facing +z, its left at +x, its arms 45°
  down): `arm` panels go around the left or right arm, by their side;
  `leg` panels whose name starts with `pant` around a leg; the others
  around the body. The angle is that of the panel's centre around the
  mean centre of its group (the body, one leg, one arm); the top is
  the panel's highest corner (along the arm for a sleeve), at least
  1 cm above the floor (a long ruffle may be laid out below it).
  Offset 30 mm.
- **Seams**: each stitch sews the two edges, matched end to end as the
  panels lie in 3D (start to start unless the crossed ends are closer).
  A stitch naming a missing panel or edge, or an edge already sewn, is
  left out and counted in `ignored`.
- No grainline in the format: vertical. No seam allowance: the app's.
- A panel that does not read (an open loop, a missing vertex) is left
  out and counted; a file with no piece is refused (`import_no_pieces`).

### Importing

- `import.pattern` takes a `.json` file as a GarmentCode pattern; the
  app's Import and `r3d import` too. One undo step; the result also
  gives the number of seams made.
- `pattern.import` (the command under every import) takes, per piece,
  an optional `placement` (as `panel.place`), and `seams`: pairs of
  runs of a piece's segments as given (`piece`, `first`, `count`),
  `reversed` when b is walked from its end. A piece given clockwise is
  stored the other way round; its runs are found by their end points.
  A run outside its piece is refused.
- Pieces are placed for a body of the author's size (1.72 m); on
  another body, **Arrange** or `panel.place` moves them.

### The corpus (`cargo xtask corpus`)

`cargo xtask corpus <folder> [--count N] [--frames F] [--out DIR]`
(run it with `--release`, e.g. `cargo run --release -p xtask --
corpus …`):

- Finds every `*_specification*.json` under the folder (sorted) and
  takes N of them evenly spread (default 100).
- For each: a new project in `DIR/projects/<name>.r3d` (default
  `target/corpus`), a body with the dataset's mean measurements (172
  cm; bust 99.8, waist 84.3, hips 103.5; masculinity 0.5), the pattern
  imported, its start simulated, then F frames (default 240, 4 s),
  then `drape.diagnose`. The start is the garment sewn: the first
  frame if its seams are closed then (none over 10 mm), else the end of
  the sewing phase (36 frames) if they are closed then, else the first
  frame. Unsewn pieces lie flat, their top a few centimetres above the
  sewn garment's: measured from them, a garment that only settled on
  the shoulders counted as slid.
- Each pattern's row: pieces, seams, left out, particles, seconds,
  widest seam gap, how far its top slid down, particles inside the
  body, particles that are not numbers, the most strained face, settled
  or not, and its problems: `error` (refused or failed), `not_a_number`,
  `open_seam` (a seam gap over 10 mm), `inside_body` (over 1 % of the
  particles deeper than 2 mm), `slid` (its top 10 cm or more below
  where it started), `blew_up` (its top 30 cm or more above where it
  started: thrown up by the solver), `not_settled`.
- Each row also says how much cloth went through itself (M59):
  `crossings`, the edges of the cloth through a triangle of their own
  garment at the end, counted as untangling counts them
  (docs/physics.md, "Untangling") however long they have lasted. The
  `simulate` step reports it. It is a measure, not a problem: the
  report sums it (`crossings`: the total, the garments with any, the
  median and the most).
- `DIR/report.json`: every row, the tally per problem and the
  crossings' summary. The projects
  stay, to be opened in the app or draped again.

The dataset itself stays outside the repository; the test file in
`crates/r3d-commands/tests/data/garmentcode/` is ours.

## Acceptance criteria

1. A GarmentCode skirt of two pieces imports with both placed (front at
   0°, back at 180°, top at its height) and its two side seams, and
   drapes without NaN, its seams closed within 10 mm.
2. A piece given clockwise to `pattern.import` is sewn start to start
   as given; a seam out of its pieces is refused and nothing is added.
3. Arcs bulge on the side they say, of the radius they say.
4. `cargo xtask corpus` on a folder of the dataset writes a report with
   a row per pattern and the tally.

## Not in M51

- The dataset's bodies (a CAESAR-based model whose terms we have not
  checked): never used.
- GarmentCode's parametric design (its Python program): only the
  patterns it writes are read.
