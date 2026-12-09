# 53 — A waist that holds

Provenance: the maintainer's brief (ROADMAP M58, from the corpus's first
run: skirts and trousers without a fitted waist slid down the body, the
weak hold also seen on our templates); general garment-making knowledge
(a sewn seam joins two pieces into one cloth); XPBD (Macklin et al.
2016) and its Gauss–Seidel order of constraints, docs/physics.md §3.

## Status

Done 2026-12-09 (M58): closed seams are welded. A first attempt on the
branch `m58` (the tension along free edges added to the friction's
normal force) treated a symptom and was not merged; its tests were
kept. One cause is left open and moves to M65: a waist ring under load
stays stretched with one membrane pass a substep, and every fix tried
made the cloth fold through itself.

## User story

As a user, I import a skirt or trousers cut with some ease at the
waist, or draw one, and press Simulate: it drops to where the body is
as wide as its waist and stays there, on the hips, instead of sliding
to the knees or the floor.

## What went wrong

GarmentCode's skirts and trousers are fitted at the hips and leave
8.5 cm of ease at the waist on its mean body; 16 of the corpus's 100
slid 10 cm or more. Probes of the waist's ring of edges, stage by stage
in the CPU solver, on a skirt that slid:

- after the membranes the ring was 3 % longer than on the pattern; after
  the seams, 12 % (46 % next to them), enough to pass the hips;
- each substep the membrane shortens each panel's edge, which opens the
  side seams a little at the corners; the seams, solved next and nearly
  rigid, close them by moving their two points alone, which stretches
  the neighbouring triangles again;
- solving the membranes and the seams twice in turn held that skirt and
  another (top at 0.97 m instead of 0.63 m), at 31 % more time.

The hold was lost to the order of the constraints, not to friction.

## Behavior

- Once a sewn pair has closed (within 1 mm), it is welded at the start
  of the next frame: the cloth's constraints (membranes, bending,
  elastics, seams, closures, buttoned bands) see one particle with both
  sides' mass; contacts still see each particle. The seam is then mesh
  connectivity, as on a sewn garment, and no longer fights the membrane.
- Seams that start closed are welded after the first frame, not in the
  stretched start pose.
- A pair whose welding would collapse a triangle, a hinge, an elastic
  segment, a closure or a buttoned band, or that holds a pinned
  particle, stays a distance constraint.
- Nothing changes in the project file, the commands or the app: every
  garment drapes this way, on the CPU and the GPU. The method and its
  measurements are in docs/physics.md, "Welded seams".

## Acceptance criteria

1. A straight skirt 19 cm too wide at the waist (92 cm on the Women M
   body) stays on the hips, on the CPU and the GPU
   (`a_skirt_loose_at_the_waist_stays_on_the_hips`, top at 0.91 m,
   hips at 0.81 m; 0.58 m before).
2. On the corpus (100 patterns, 300 frames), against main the same day:
   fewer garments slide (12, 16 before) and fewer seams stay open (23,
   29 before), at the same cost.
3. The templates' and reference scenes' tests pass.

## Measured, not kept

On top of the welds, to bring the waist ring of the trousers still
sliding back to its length: a second membrane pass, a second pass in
tension only, a rigid stretch limit at 3 %, gravity ramped over 1.2 s,
stiffer bending while sewing, a 2 mm collision thickness. Each held
more trousers; each made the cloth fold through itself more, or broke
reference scenes (table in docs/physics.md, "Welded seams"). Holding
the ring and the crossings are taken up together in M65.
