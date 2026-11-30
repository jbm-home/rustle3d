# 39 — Self-collision by contacts (Offset Geometric Contact)

Provenance: the maintainer's brief (ROADMAP M45, 2026-11-26: a folded
skirt's layers lie on each other, without the puffy ~8 mm gap; review of
2026-11-30); A. H. Chen, J. Hsu, Z. Liu, M. Macklin, Y. Yang, C. Yuksel,
"Offset Geometric Contact", ACM TOG 44(4), SIGGRAPH 2025 (OGC: contact
sets §3.3, edge–edge §3.5, bounds §3.7, Algorithms 1–3); L. Wu, B. Wu,
Y. Yang, H. Wang, "A Safe and Fast Repulsion Method for GPU-based Cloth
Self Collisions", ACM TOG 40(1), 2020 (per-vertex displacement bounds);
M. Li et al., "Incremental Potential Contact", SIGGRAPH 2020 (edge–edge
mollifier for near-parallel edges); our own XPBD solver
(docs/physics.md §1, §5).

## Status (2026-11-30, M45)

**Stopped at the go/no-go gate** (Plan, step 1). The CPU prototype is
kept aside, not merged (a local git stash, "M45 OGC self-contact
prototype"). What it showed:

- Scenes A and B pass. A strip folded in two rests with its layers 3 mm
  apart; particle spheres give 8 mm. A ribbon falling in a pile has no
  crossing; particle spheres give 118 to 146. Nothing is held at rest.
- Our drapes do not start untangled. Pieces are placed overlapping where
  they will be sewn: an A-line skirt starts with 418 crossings, all
  within 8 cm of a seam along the cloth. Held by their bounds from the
  start, seams stayed 3 to 15 cm open. With the bounds only after the
  sewing ramp (0.6 s), seams close and nothing goes into the body. But
  the crossings made while sewing stay: 76 on the T-shirt, 473 on the
  hoodie.
- The cost is the deal-breaker. On the CPU, a T-shirt takes 1.33 times
  as long per frame (40 against 30 ms after sewing). The hoodie came apart:
  27 m/s while sewing, then 163 vertices held for good and a detection
  every substep. The GPU's cost (per dispatch, physics.md §7) would grow
  the same way, too much for mid-range PCs.
- Lessons kept for a next attempt:
  - contacts must be kept within the query distance, not only within
    `r` (a pair just outside at a detection otherwise ends at zero
    distance, frozen);
  - the self contacts must be solved after the grab;
  - edge pairs need hash cells of both half-lengths plus the query
    (narrower ones missed pairs and cloth crossed);
  - cloth resting on the body must hold for the cloth over it (shock
    propagation), or it is held inside the body.

A next attempt needs a drape that starts without overlaps (pieces placed
apart, sewn without crossing). That is its own piece of work: see
physics.md §5, "Crossings after sewing".

## User story
As a designer, when my skirt folds, a pleat closes or a sleeve lies on the
bodice, I see the layers of cloth lying on each other as real cloth does,
not floating a few millimetres apart, and never passing through each
other.

## What changes, in one paragraph
Today a garment's particles repel each other as spheres of 0.4 × the mesh
spacing (≈ 10 mm at 25 mm), so its own layers stay up to a particle
diameter apart (≈ 8 mm on a regular grid), and a fold can still pass
through itself where a layer slips between particles. M45 replaces this,
within a garment, by vertex–triangle and edge–edge contacts at a small
distance `r` (OGC's offset geometry), with a per-vertex displacement
bound that guarantees no crossing (Wu et al. 2020, as used by OGC §3.7).
Contacts **between** garments (spec 17, M19) are not changed.

## Decisions

1. **XPBD stays; VBD is not part of M45.** OGC is a contact model, not
   a solver: the paper says it works with "Newton's method, gradient
   descent, and block coordinate descent" (§4.3.2) and shows it with VBD
   and Newton. Its guarantee against crossings comes only from the
   bounds, which act on "a displacement" given by any solver (§4.3.3). So
   it fits our substep: one constraint sweep per substep (physics.md §1)
   is one "iteration" in the paper's sense. XPBD is not among the
   solvers the paper tested. **The CPU prototype is therefore a go/no-go
   gate** (Plan, step 1). If the cloth locks or keeps jittering under the
   bounds, M45 stops there and we propose a VBD milestone instead.
   Changing solver would retune every calibrated behaviour (seams,
   elastics, friction, the bit-sensitive drape tests), and M45 does not
   need it.
2. **A contact is a hard inequality, not an energy.** The paper's
   two-stage activation (Eq. 18) is there for energy solvers. In XPBD a
   vertex–triangle contact is a constraint `d(x, a) ≥ r`, with zero
   compliance as our body and garment contacts. It is projected along
   `x − c(x, a)`, which OGC makes orthogonal to the face. Edge–edge
   contacts work the same on the four vertices, with barycentric weights
   from the two closest points. Near-parallel edges are faded out with
   IPC's mollifier (Li et al. 2020; OGC §3.5).
3. **Contact sets as in OGC.** Each vertex queries the triangles within
   the query radius `r_q` (hash, below). For each one it keeps the
   closest face (a vertex, an edge or the triangle itself). The contact
   is kept only if the point lies in that face's block. The block tests
   are Eq. 8 for vertices and Eq. 9 for edges; the triangle interior is
   always in its block. Duplicates found through neighbouring triangles
   are skipped (Algorithm 1). Edges do the same with edges (Algorithm 2,
   Eq. 14–15). Only the vertex's own triangles and the edge's adjacent
   edges are excluded. The "4 radii along the cloth" exclusion of the
   particle model goes away: OGC's orthogonal blocks are what let close
   neighbours on a fold touch without stiffening it.
4. **Contact radius from the fabric:** `r = h + 2 mm`, where `h` is the
   fabric thickness (physics.md §3). This is the same skin as between
   garments (`LAYER_SKIN`). It gives 2.3 mm for cotton and 2.8 mm for
   denim, where the paper uses 2–5 mm. No schema change.
5. **Bounds (Wu et al. 2020, OGC Eq. 21–27).** Each detection records
   `x_prev` for every vertex and computes its bound
   `b_v = γ · min(d_min,v, d_min,E, d_min,T)`, with γ = 0.45 as in the
   paper. The three distances are:
   - `d_min,v`: from the vertex to the triangles that do not contain it;
   - `d_min,E`: the smallest edge–edge distance over the vertex's edges;
   - `d_min,T`: the smallest vertex distance over the vertex's
     triangles.

   Each is capped at `r_q`. After each substep's sweep, a vertex that has
   moved more than `b_v` from `x_prev` is pulled back onto that sphere,
   keeping its direction. Contacts are detected again when vertices
   leave their bounds (a share to tune, at first 0.5 % of the
   garment's vertices), and at least once per frame. The minimum
   distances count **every** candidate, also those beyond a full contact
   list. So the guarantee holds even when a contact is not stored: the
   vertex is then held by its bound without being pushed.
6. **Query radius:** `r_q = r + 2 · v · Δt_detect`, where `v` is the
   vertex's speed and `Δt_detect` the expected time to the next
   detection, capped at the hash cell size. A far vertex then has a bound
   large enough to move freely until the next detection (OGC §4.1, "r_q =
   r plus the inertial displacement magnitude").
7. **Seams.** Sewn vertices (seam groups, physics.md §5) are excluded
   from each other's contacts and minimum distances, as the paper does
   with its "stitched primitives" (§5.1.3). So are the triangles and
   edges touching a sewn vertex on the other side of the seam. Without
   this exclusion a seam closing to zero length would have a zero bound
   and lock. Once a seam is closed (within 5 mm, as today), its welded
   vertices count as one vertex for adjacency: the triangles on both
   sides become neighbours, as on a single cloth. The same goes for
   closures (spec 26) and for the internal lines a piece is sewn on
   (darts, pleats, patch pockets).
8. **Order in the substep.** First the constraints, then the self
   contacts, then the contacts between garments, then the body. The
   **truncation comes last.** As in the paper, cloth–cloth crossing is
   never allowed. A body that moves (motions, spec 22) may then press a
   fold a little into itself: the paper accepts this too (§5.1.3, "body-cloth
   penetration might occur … but cloth-cloth penetration is
   prevented"). We measure it (Acceptance).
9. **Tangled starts.** The guarantee needs a start without crossings
   (§3.7), which we cannot promise in four cases:
   - a drape carried over a pattern edit;
   - an imported or scripted arrangement;
   - a garment put back into the drape (`garment.set_draped`);
   - a body motion that already pushed a fold through.

   At each drape start and rebuild, triangle–triangle intersections
   within each garment are found. The pairs of triangles that cross
   are marked as **tangled**. Contacts and minimum distances between two
   tangled regions are ignored until the regions no longer cross
   (checked at each detection), so they can come apart instead of being
   held crossed. The diagnostic report (spec 34) lists tangled faces.
   A global intersection analysis (Baraff, Witkin, Kass 2003, "Untangling
   Cloth") stays for later.
10. **Friction:** Coulomb friction in positions on each contact, as on the
    body, with the fabric's `μ_c` (Friction (self), physics.md §3). The
    paper's lagged friction is the energy-solver counterpart.
11. **Particle repulsion is removed.** This covers `selfcollide.rs` and
    the GPU kernels that do the same job. No switch keeps the old model
    alive (CLAUDE.md, clean code).

## Behavior
- A garment's layers rest about `r` apart (2–3 mm) where they lie on each
  other: folds, pleats, a sleeve on the bodice, a collar on its stand.
- Within a garment, no triangle ever passes through another during the
  drape, except where the drape started tangled (decision 9).
- Contacts between garments, with the body, and between a seam's two
  sides behave as before.
- The CLI and MCP `simulate` give the same result on a given machine,
  whatever the number of threads (physics.md §6).

## UX
Nothing new to learn: layers look closer. The diagnostic report (spec 34)
gains two fields, which agents and the developer read:
- tangled faces;
- the vertices held by their bound in the last frame.

`docs/user-guide.md` gets a line on folds and layers.

## Implementation notes
- **CPU** (`r3d-sim`): the detection runs per vertex and per edge with
  rayon. Lists are sorted by index and the minimum distances are reduced
  deterministically. The spatial hash [8] is the garment's own, with
  cells sized by `r_q`. Between garments the reach is ≈ 7 cm; a separate
  hash is the lever already noted in physics.md §7.
- **GPU** (`r3d-sim-gpu`): the same stages run as kernels:
  - the hash is rebuilt on the GPU;
  - each vertex queries the triangles and each edge queries the edges;
  - per-triangle minimum distances use `atomicMin` on the `u32` bits of
    the non-negative `f32` distances, which keeps their order;
  - per-vertex lists are capped and sorted;
  - contacts are pushed by gathering (Jacobi), as the current
    self-collision;
  - the truncation runs per vertex, and an atomic counter sets the
    re-detection flag read by the hash kernels (as in M19).
- `docs/physics.md` §5 "Self-collision" is rewritten, with the paper's
  numbers and ours. OGC and Wu et al. 2020 join the references (§9).

## Plan
1. **CPU prototype, go/no-go.** Contacts, bounds and truncation in
   `r3d-sim`, run on scenes A and B (below). It goes on only if A and B
   pass without locking: the cloth settles (the existing "settled"
   criterion), and no more than 1 % of vertices are held by their bound
   at rest. Otherwise we stop and propose a VBD milestone.
2. CPU: seams, closures, tangled starts, friction; the existing suite
   green.
3. GPU kernels, checked against the CPU on the same scenes.
4. Performance, docs, user guide.

## Acceptance criteria
Reference scenes in deterministic mode (CLAUDE.md, Tests):

- **A. Layers lie on each other.** The M29 skirt with a pleat, and a
  60 × 30 cm cotton strip dropped folded in two. At rest, the median gap
  between facing layers (distance from each vertex to the closest
  non-adjacent triangle of its garment within 10 mm) is ≤ `r + 1 mm`.
  Today it is ≈ 8 mm.
- **B. No crossing under stress.** A 40 cm cotton square twisted by two
  full turns from its two ends (as in the paper's Fig. 12). After every
  frame, no two triangles of the garment intersect (an exact
  triangle–triangle test, in tests only). No NaN/inf, bounded energy.
- **C. No crossing in our garments.** The same check after every frame
  of a 4 s drape on:
  - the T-shirt, the dress, the skirt and the shirt tucked into the
    trousers, standing still;
  - the T-shirt on the walking body (4 s).

  On the walking body, a fold pressed into the body is allowed up to
  the existing body-contact tolerance.
- **D. Nothing else broken.** The whole suite stays green:
  - seams closed within tolerance;
  - nothing inside the body beyond tolerance at rest;
  - tucked shirt, elastics, closures.

  A tolerance may be changed only with its measured reason written in
  physics.md. The two adult drape tests that flip on float noise are
  checked on x86 and ARM.
- **E. Speed.** On the RTX 2080 reference (physics.md §7):
  - T-shirt ≤ 8 ms per frame and dress ≤ 8 ms (5.4 / 5.3 ms today);
  - shirt and trousers ≤ 16 ms (13.9 ms today);
  - the app keeps 60 fps while the T-shirt drapes.

  On the CPU, the skirt's self-collision stays ≤ 3 ms per frame
  (≈ 1 ms today).
- **F. Determinism.** The CPU gives the same result for 1, 4 and 16
  threads. The GPU gives the same result from one run to the next on a
  given GPU.

## Not in M45
- Contacts between garments by OGC (M19's contacts stay).
- VBD (decision 1).
- Global untangling (decision 9).
- Cloth–body contact by OGC's volumetric scheme (§3.9): the body keeps
  its distance field.
- A finer mesh (ROADMAP, Later).
