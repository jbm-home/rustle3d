# 42 — Untangling the drape

Provenance: the maintainer's report (2026-12-02: when the drape starts
the cloth crumples and sticks to itself, the hoodie above all, and has to
be pulled loose, sometimes with great difficulty, "no fabric does that";
untangle when the drape starts, and a button to untangle again on
demand); D. Baraff, A. Witkin, M. Kass, "Untangling Cloth", ACM TOG
22(3), SIGGRAPH 2003 (global intersection analysis: the cloth cut off by
an intersection path went through; repulsion turned off between the two
sides while it goes back); P. Volino, N. Magnenat-Thalmann, "Resolving
Surface Collisions through Intersection Contour Minimization", SIGGRAPH
2006 (background); our own XPBD solver and particle repulsion
(docs/physics.md §5).

## Status

Done (2026-12-02, M50).

## User story

As a designer, when I start a drape, or after I pulled the cloth around
in the 3D view, the garment hangs as fabric does: no part of it caught
through another, no crumpled patch that stays stuck until I tear it
loose. If something still looks caught, one button frees it.

## What was wrong

Measured on the 26 garments of a test collection (two hoodies, shirts,
trousers, dresses, quilted jackets), counting the mesh edges that cross
a triangle of their own garment, away from seams and from cloth lying on
other cloth on purpose (a buttoned band):

- 20 of 26 garments had crossings after 3 s of drape, up to 270 (a
  hoodie), and their number no longer changed after the sewing (0.6 s);
- crossings come from the start (pieces placed overlapping where they
  are sewn, a sleeve's tube wrapped over itself) and from the drape
  itself (a bias-cut dress with none at the start had 47 at rest).

Particle repulsion (physics.md §5) keeps particles apart but knows no
side: once a layer has passed through another, it holds the two layers
crossed. That is the crumpled, stuck cloth: pulling it loose means
dragging the particles through each other's spheres.

## Behavior

- **When.** The cloth is untangled from the start of a drape for up to
  3 s of simulated time (`UNTANGLE_TIME`). Once the garment is sewn
  (0.6 s) it stops earlier: when no crossing was found for 10 frames in
  a row, or when 30 frames went by without fewer crossings than ever
  before (what is left does not come undone, and pushing on it held
  seams open). A drape rebuilt after an edit (continued at its time) is
  untangled again the same way. **Untangle** starts it again on demand.
- **Finding the crossings.** At the start of each frame while
  untangling, every mesh edge is tested against the triangles of its own
  garment near it (a spatial grid). Not counted: an edge and a triangle
  that share a particle or a seam (cloth meets there), or are near each
  other on the cloth or lie on each other on purpose (the pairs particle
  repulsion leaves out: a buttoned band, a zipper's tapes).
- **Only crossings that last**: a crossing is undone once found 3
  frames in a row: while the seams close, pieces pass through each
  other and mostly come out by themselves.
- **Which side went through.** The edges that cross are cut out of the
  cloth's graph (mesh edges and seams). Where layers cross along a closed
  line, or along a line from a free edge to a free edge of the same
  cloth, this cuts a part of the cloth off: the smaller side went
  through (Baraff et al. 2003). Where the line ends at the other cloth's
  free edge, nothing is cut off; the side with less cloth within four
  rings of mesh edges around the edge's end went through, when it has
  less than 70 % of the other's.
- **Going back.** The particle at the end that went through is pushed
  back through the triangle it crosses, to 2 mm on the side the edge's
  other end lies on (not a cloth's thickness: a quilting's loft counts
  in it), at most 0.5 m/s (as cloth caught in another garment comes
  back, spec 17), at most two pushes per particle (their mean). It
  moves alone, with what is sewn to it; the cloth follows by its own
  constraints. At the next frame the cut line has moved one ring
  further in, until the part is back.
- **Repulsion off across a crossing.** A crossing edge's two ends and
  the corners of the triangle it crosses do not repel each other while
  it is undone (Baraff et al. 2003): the repulsion would hold them.
- **Undecided crossings** (both sides alike) are not pushed; the
  cloth's own forces may undo them.
- Contacts between garments (spec 17) are not changed: they already
  know each garment's side.

## UX

- In the 3D view's simulation controls, after Restart: **Untangle** (a
  wand icon), with the tip "Untangle: free cloth caught through itself".
  It runs the drape (as the play button) and untangles for up to 3 s;
  greyed out while untangling and with no garment draped.
- Nothing else: untangling at the start is automatic.

## Implementation notes

- `r3d_sim::untangle`: `Untangler` (fixed per scene: edges, cloth
  triangles, seam groups, the pairs repulsion leaves out, garments),
  `analyse(x) → Tangles` (crossings, pushes, pairs not repelled),
  `Untangling` (the time window, shared by both backends) and `solve`
  (the CPU's pushes).
- CPU: analysed at the start of each frame; the pairs are left out of
  the self-collision candidates; the pushes are solved each substep
  after self-collision.
- GPU: analysed on the CPU from the positions read back at the end of
  the last frame; per-particle rows of pairs not repelled (12 at most)
  and of pushes (2 at most) are uploaded with the frame; the kernel
  `untangle` gathers a particle's pushes (mean), applied by `self_apply`
  with its welded seam partners; `overlaps` skips the pairs.
- Cost: only while untangling; the analysis runs on the CPU (physics.md
  §5, Untangling, for the times).
- Tried and dropped (physics.md §5): undoing crossings as soon as found
  (a pair of joggers went 3 cm lower), untangling only after the sewing,
  or only the crossings that cut a part off while sewing (the knots made
  while sewing set); pushing a particle and its triangle together; a
  rule keeping a particle from being pushed and crossed at once.

## Acceptance criteria

- A small sheet standing through a large one comes apart: no crossing
  left, untangling over, none of it under the large sheet (reference
  scene `a_sheet_caught_through_another_comes_apart`, CPU and GPU).
- The zipped hoodie of the test collection: from 754 crossings at the
  start (205–262 after 3 s without untangling) to 2–29 after 3 s on the
  CPU.
- Over the 25 draped garments, each three times with its start moved
  by 10 µm: 3 741 crossings after 3 s without untangling, 653 with.
- Every existing drape test passes (the template drapes, CPU and GPU).
- Untangle in the app: a garment pulled through itself in the 3D view
  comes apart after a click.

## Follow-up (2026-12-03)

The maintainer's hoodie, draped in the app, still had a crumpled hood and
a hem folded flat on itself. The crossings came from the sewing itself:
every seam shut in the first frame (up to 35 cm in 16 ms), dragging the
cloth into crumples. Seams then closed at most at 1 m/s while sewing;
dropped the same day (the corpus of spec 43 fell from 35 clean patterns
to 19, pieces caught on the body while closing; docs/physics.md §4):
seams shut in the first frame again.

## Not in M50

- Keeping cloth from crossing in the first place (spec 39, M45): needs
  contacts with sides, too costly today.
- Untangling between garments (spec 17 keeps their sides).
- Crossings at free edges both ways (a line from one cloth's free edge
  to the other's) are decided by the local rule only; Ye et al. 2017
  ("A Unified Cloth Untangling Framework Through Discrete Collision
  Detection") treats them in full.
