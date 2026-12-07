# 48 — Self-collision 2: pieces that start apart

Provenance: the maintainer's brief (ROADMAP M61, 2026-12-04: M45 taken
up again where it stopped; the pieces start clear of the body, about
8 mm, and of each other, about 6 mm, with no crossing; the seams pull
them together with a stiffness raised in a few stages; contacts
between points joined by the same seam are ignored near that seam; a
spec first, with spec 39's go/no-go gate; the cost decides); A. H.
Chen, J. Hsu, Z. Liu, M. Macklin, Y. Yang, C. Yuksel, "Offset Geometric
Contact", ACM TOG 44(4), SIGGRAPH 2025 (§3.7: the guarantee assumes a
start without crossings; §5.1.3: stitched primitives); L. Wu, B. Wu,
Y. Yang, H. Wang, "A Safe and Fast Repulsion Method for GPU-based
Cloth Self Collisions", ACM TOG 40(1), 2020; spec 39 (M45: its
decisions and lessons); our own measurements (below).

## Status

**Closed (2026-12-07), by the maintainer's call**, before its GPU
gate: kept on main, step 1 (starts without crossings) and step 2's two
bug fixes (elastics gathered in 0.3 s, a hem's width). What is left,
should M61 come back in this form or another: the hood, the collar and
the shirt's bands start open (step 1), then spec 39's scenes, the
shirt's fronts and the corpus on the CPU, then a GPU spike on the
T-shirt first (detection and bounds only, against physics.md §7's
targets), since the GPU cost is what can stop it. Soft seams stay off
main (local branch `m61-step2-candidate`); step 3's probe is on the
local branch `m61-step3` (switches `R3D_GUARD_FROM_START`,
`R3D_SEAM_REACH`), M45's prototype in a git stash. Why closed: some
five sessions for a finish defect (thinner layers, no cloth through
itself guaranteed) no user reported, against M62.

History: step 1 (Plan). Measured (2026-12-04), below
("Measurements"): the start pose's crossings and their causes, and a
first try at step 2 ahead of step 1, not kept. Done (2026-12-05): the
tops start without crossings (sleeves, elbow, hood and collar); soft
seams tried again on the new start, not kept; then the trousers' legs
(gathered elastics, pieces on others, the side seams' tops) with an
elastic waist cut shorter, kept by the maintainer at a corpus cost
(below, "Step 1, trousers"). The skirts still start with crossings
(A-line 15), which their drape undoes. Step 2 measured (2026-12-06,
below): soft seams win the corpus (51 clean patterns, 41) but not the
templates' renders; its two bug fixes on main (2026-12-07), soft seams
not. Step 3 tried (2026-12-07, below): on the templates whose pieces
start open, no crossing at the end, seams closed, at 1.1 × the CPU
cost; the hoodie and the shirt, whose hood, collar and bands start
lying flat on other cloth, stay open (local branch `m61-step3`).

## Measurements (2026-12-04)

Women M, CPU unless said, crossings counted as M59 does.

- **The start pose** (frame 0, crossings per pair of pieces): T-shirt
  66 (each sleeve's cap through itself), hoodie 718 (the hood's halves
  through the back, about 620; the sleeves about 100), shirt 84
  (sleeves; collar and yoke 10), A-line skirt 15 and joggers 67 (fronts
  through backs), dress 0. Particles inside the body: T-shirt 48,
  hoodie 93, shirt 72.
  - Sleeves: `wrap_arm` wraps every row of a sleeve as a whole turn of
    its own width, so the cap closes into a cone whose two halves meet
    under the arm. A row should close only where its two ends are sewn
    to each other (the underarm seam); the cap's rows, sewn to the
    armhole, should stay open on the tube's radius.
  - Hood: placed over the head and hanging down the back, it goes
    through the back's shoulders, which rise to the neck. Placed
    farther out (42 mm instead of 30) it still does (687): the start
    surface must go outside the garment's other pieces, not only the
    body.
- **The first frame makes most crossings**: after it, T-shirt 852,
  hoodie 1 327, shirt 383, A-line skirt 55, dress 17, joggers 16. At
  the end of the sewing (36 frames) and at 5 s: hoodie 56 and 46,
  joggers 69 and 73, shirt 1 and 1, the others 0.
- **Step 2 tried first** (seam compliance from 10⁻¹ instead of 10⁻³
  m/N, to 10⁻⁹, `10^(−1 − 8·ramp)`): no snap any more (after the first
  frame T-shirt 196, hoodie 178, shirt 44); at 5 s joggers 0, shirt 0,
  hoodie 47, A-line skirt 4. The default shirt's fronts lie in order
  down to the hem (CPU). The corpus (100 patterns, against main the
  same day): 48 clean (47), 12 sliding (15), 29 with a seam open (28),
  40 not settled (34, flipping both ways at the same gaps); garments
  with crossings 66 (82), median 9 (36), total 6 974 (9 825). Not kept:
  the joggers slide 3 cm, their waist slanting and the hems on the feet
  (`joggers_hang_from_their_elastic_waist`), and a child's pyjama cuff
  sinks 1.6 mm into the wrist (the limit is 1). From 10⁻² the snap
  stays (T-shirt 750 after one frame) and the shirt's lower front
  flaps out at the hem. Holding gravity until the seams are stiff
  (from 0.15 s) keeps the joggers up (waist 1.064 m, main 1.059; hem
  1.7 cm above the floor, main 4.3) and the shirt in order on the CPU,
  DX12 and Vulkan, with the hoodie at 19 crossings at 5 s, but the
  corpus loses (45 clean, 32 with a seam open); gravity growing as the
  ramp squared does not keep the joggers up. Soft seams need the start
  of step 1 first: they cannot undo a hood started through the back.

## Step 1 (2026-12-05)

Women M, CPU; the corpus against main the same day.

- **Kept: the tops.** A sleeve's cap stays open above its underarm
  seam, the arm's axis is rounded at the elbow, a piece hanging over
  others of its garment (hood, collar) starts outside them (physics.md
  §5, "A start without crossings"). Start crossings: T-shirt, hoodie,
  shirt, sweatshirt, bodysuit, pyjama top 0 (66, 718, 84, …), dress 0.
  At 5 s: T-shirt 0 (0), shirt 0 (1), sweatshirt 0 (0), hoodie 76 (46),
  pyjama 13 (3, its trousers still start crossed); renders front and
  back the same or better (the T-shirt's back smoother). Corpus: 44
  clean (47), crossings 9 238 (9 825), mean widest seam 9.8 mm (9.8);
  of the 6 patterns no longer clean, 4 flip at a threshold (seam
  10.4 mm, not settled) and the 2 that slid look the same on renders.
  A test of a sleeve's gathered hem measured it on the hand at 64 cm,
  where it closed or caught by float noise (main: 0.95 to 1.11 of the
  elastic from 62 to 68 cm); it now hangs past the fingertips (72 cm).
- **Not kept: skirts and trousers.** Fixes that start them with 0
  crossings (jeans 52 from 937, trousers 5): rows read just inside a
  piece's ends (an A-line hem section was 14 cm short, the sides
  lapped), a leg piece's waist share measured at the lowest side-seam
  top, leg pieces at other offsets (pockets) lifted over the others,
  leg elastics starting gathered. With them the corpus fell to 40
  clean (20 slid, from 15): loose trousers that a crossed start held up
  slid down (a clean waist with nothing to hold it), and the joggers'
  hems reached the floor (`joggers_hang_from_their_elastic_waist`);
  the A-line skirt's back got a notch at the hem. Balancing front and
  back round the leg fixed the trousers' 5 but ended with 21 crossings
  (0). Trousers need their waist held (step 2 or the elastic) before a
  clean start helps them.
- **Soft seams again** (`10^(−1 − 8·ramp)`) on the new start: the hood
  falls smaller (hoodie seams 0.9 mm, 1.6), but the joggers still slide
  (hems 1.3 cm above the floor) and a 64 cm sleeve's elastic hem stays
  open (268 mm, 196 wanted). Not kept.

## Step 1, trousers (2026-12-05)

Women M, CPU; the corpus against main the same day.

- **Holding the waist by the cloth's tension: dropped.** As the
  elastics do (physics.md §3, "Holding up a garment"), the stretched
  membrane's pull on each particle (`(C/α)·∇C` for warp and weft, only
  stretched) counted in the friction's normal force, so a waist fitted
  to the body would press as hard as it pulls. The templates hold
  higher (trousers' hem 1.1 → 3.8 cm above the floor), but seams stay
  open: the seams' own pull stretches the cloth near them, and friction
  then holds both sides apart. The corpus fell to 4 clean patterns
  (seams 51.6 mm on average, 94 not settled). Sharing each seam's
  sliding where the cloth pulls closed the jeans' seams but slid the
  joggers 11 cm; counting the tension only after the sewing left the
  templates' seams 5–7 mm open.
- **An elastic waist cut shorter.** The joggers' and pyjama bottoms'
  elastic was relaxed to the body's waist: stretched only by the
  cloth's thickness, it hardly pulled, and the joggers held only
  through their fronts and backs started through each other. Relaxed
  to 90 % of the waist, as usual for elastic waists: the joggers stay
  up (top 1.063 m, main 1.059; hems 2.7 cm above the floor, 4.3) with
  a clean start (85 %: hems 0.9 cm).
- **Kept: the legs' start** (step 1's fixes for trousers, less the
  rows read inside a piece's ends): leg elastics start gathered, a
  piece on another (a pocket) starts on the leg's largest piece, its
  offset farther out, and a piece's share of the half turn is measured
  below its side seam's top. Start crossings: joggers 0 (67), jeans 38
  (52), trousers 5. At 5 s: joggers 0 (73), every other template the
  same; the tops bit-identical. Reading rows just inside a piece's ends
  gave the A-line skirt a notch at the back hem: dropped.
- **Corpus**: 41 clean (44): a pair of trousers with a waist as wide
  as the hips falls to the floor (main held it by its front waist
  folded through itself), an overall slides 10 cm (4), two no longer
  settle within 5 s, one long dress closes its seams (22.8 → 8.7 mm);
  crossings 9 058 (9 238). The corpus's own starts stay tangled
  (bodice halves through each other, 450 to 4 100 crossings at the
  start), which step 1 has not addressed. Kept by the maintainer.

## Step 2 (2026-12-06)

Women M, CPU; the corpus against main the same day.

- **The template drapes are chaotic.** A seam compliance moved by 1 %
  (10^−3.01 instead of 10^−3 at the start) changes a drape's end: on
  main, the joggers' hem ends 0.1 to 3.3 cm above the floor, the
  hoodie at 46 to 76 crossings, the trousers at 0 to 15. Each template
  was therefore draped four times, at the setting and at three such
  nudges, and compared on the mean.
- **The joggers slid while their elastic was still long.** Their waist
  elastic starts at the pattern's length (99 cm, the hips') and reaches
  the body's waist (73 cm) only at 0.47 s of the 0.6 s ramp, when
  gravity is at 80 %; until then nothing holds them, and they slide 1 to
  4 cm, or 10 to 14 cm on one side with soft seams. Elastics gathered
  in half the ramp (`GATHERING_TIME` 0.3 s) hold their waist with soft
  seams (hems 1.3 to 3.2 cm on four nudges; 0.1 to 3.3 on main; with
  the hem fix below one nudge in four ends at 0.1, waist up). Gravity held back instead
  (from 0.1 to 0.45 s) did not; neither did an elastic starting at its
  length in the start pose (the ankles start stretched around the feet,
  464 mm for 196 on the pattern).
- **A hem's width was read as nothing.** At a panel's lowest row the
  height, back from metres in `f32`, lands a hair under the outline: the
  garment's own radius there was 1 mm, so a skirt's hem started on the
  body and its pieces lapped at the sides (the A-line skirt's 15 start
  crossings). Read just above the row: every template but the jeans (38)
  and the trousers (5) starts with 0 crossings.
- **Soft seams** (`10^(−1 − 8·ramp)`) with the two above, against main,
  crossings at 5 s, mean of four nudges: hoodie 49 (58), jeans 16 (35),
  trousers 7 (8), A-line skirt 0 (0; 12 without the hem fix), pyjama 10
  (5), sweatshirt 5 (2), shorts 29 (0: two nudges of four fold the left
  back through itself between the legs, 59 crossings), the others 0
  (0). The shirt's fronts lie in order down to the hem (CPU). Renders:
  the hood hangs instead of a heap on the nape and the shirt's back is
  smoother, but the hoodie's and the pyjama top's back hems catch up,
  the joggers' waist slants and the shorts crumple between the legs.
  The joggers' test fails (hem 1.6 cm above the floor, 2 wanted; waist
  1.046 m).
- **Corpus** (no elastics): soft seams alone 45 clean (41), slid 12
  (18), crossings 7 621 (9 058); with the hem fix 51 clean, 12 slid,
  crossings 7 897, median 7 (28). The hem fix alone 39 clean. Softer
  starts (10⁰, 10¹) let a dress's pieces spring apart before they are
  sewn (seams 8 mm open); staged steps (10^−1, −3, −5, −9) gave 43
  clean.
- **On main** (2026-12-07): the two bug fixes, `GATHERING_TIME` and
  the hem width, the suite green (the corpus has no elastics: 39 clean
  with the hem fix, 41 without, within the drapes' noise). **Not on
  main**: soft seams. The corpus says yes, the templates' renders no;
  judged on single renders of chaotic drapes, the gate cannot be met by
  any change, so soft seams are judged instead by what they are for:
  step 3's contacts while sewing. The candidate stays on the local
  branch `m61-step2-candidate`.

## Step 3 (2026-12-07)

Women M, CPU, 5 s; M45's prototype (spec 39) on main's start, with soft
seams (`10^(−1 − 8·ramp)`), particle repulsion replaced by its
contacts, untangling kept. Main for comparison: T-shirt 0 crossings,
30.5 ms a frame; hoodie 46, 54.5 ms.

- **Bounds after the sewing** (the prototype as it was): T-shirt 5
  crossings, seams closed, 31.9 ms; the hoodie flies apart while sewing
  (21 m/s, 3.7 million crossings at frame 30, over 3 s a frame). The
  contacts alone, unbounded, do not hold a hoodie.
- **Bounds from the start**: T-shirt 0 crossings but seams 16 mm open,
  263 ms; hoodie 16, seams 228 mm open, 448 ms. The prototype left out
  of each other's contacts only the points of a seam themselves, not
  the cloth around them (decision 4).
- **Bounds from the start, the cloth within 4 cm of a seam along the
  cloth left out** (decision 4): T-shirt 0 crossings, seams 0.68 mm,
  33.9 ms (1.11 ×), settled. A-line skirt, dress, joggers, trousers,
  sweatshirt: 0 crossings, seams under 0.9 mm, 32 to 65 ms. Hoodie 29
  crossings, its hood–front seams 208 mm open, 500 ms; shirt 13, seams
  32 mm open, 401 ms. At 8 cm the hoodie is no better; at 15 cm its
  seams close (65 ms) but 270 crossings: so wide, nothing is guarded.
- **Why the hoodie and the shirt.** Their hood, collar and bands start
  lying flat on other cloth, a few millimetres away (renders: the hood
  folded in two on the nape). A vertex's bound is a share of its
  distance to the nearest cloth whichever way it moves (OGC §4), so
  cloth that starts close moves millimetres per detection: the hood
  cannot open round the neck in the 0.6 s of the sewing, detections
  come every substep (the cost), its seams stay open. A start
  question (step 1, decision 2's 6 mm between pieces not sewn there),
  not the contacts'.
- **Not measured yet**: spec 39's scenes on this variant (they passed
  with bounds after the sewing), the shirt's fronts, the corpus, the
  GPU (decision 6; the cost that stopped M45).

## User story

As a designer, I press Simulate and my garment drapes without cloth
going through itself: a hoodie's hood and cuffs hang free, a shirt's
fronts stay lapped the right way round down to the hem, a skirt's
pleat lies folded with its layers on each other, and the seams are
closed, on a mid-range PC.

## What goes wrong today

- **The start is tangled and the first frame tears it.** Pieces start
  where they will be sewn, often through each other (spec 39: an
  A-line skirt starts with 418 crossings). Seams close in the first
  frame (physics.md §4): measured after one frame, with the count of
  M59 (Women M, CPU), the T-shirt has 852 crossings, the hoodie 1 327,
  the shirt 383, the A-line skirt 55, the dress 17, the joggers 16.
- **Some stay.** At the end of the sewing (0.6 s) and at 5 s: the
  hoodie 56 and 46, the joggers 69 and 73, the shirt 1 and 1; the
  T-shirt, the skirt and the dress 0. Untangling (M50) undoes what it
  can.
- **What the count does not see.** A shirt's fronts tear apart between
  the buttons in that first frame, close again through each other
  inside the patches around the buttons where they do not repel, and
  below the last button the lower front ends over the upper one
  (physics.md, "Closures": fixes tried and dropped). Those patches are
  left out of the count on purpose.
- **Self-collision cannot be exact on such a start.** M45's contacts
  with per-vertex bounds guarantee no crossing only from a start
  without any (spec 39, Status): held from the start, seams stayed 3 to
  15 cm open; held after the sewing, the crossings made while sewing
  stayed.

## Decisions

1. **Three changes, in order, each measured before the next.** A start
   without crossings (step 1), sewing in stages (step 2), then exact
   contacts (step 3, spec 39 taken up again). Steps 1 and 2 are worth
   keeping alone if they help today's particle model: fewer crossings
   after sewing, the shirt's fronts in order. Each step that gives no
   net gain is dropped and written down, as for M45.
2. **A start without crossings.** At the drape's start (frame 0, the
   start pose of physics.md §5 "Starting positions"), no edge of the
   cloth crosses a triangle of its garment, apart from where two
   pieces meet along a seam (within the reach the count leaves out
   already), every particle is at least 8 mm outside the body, and the
   pieces that are not sewn to each other there are at least 6 mm
   apart. First measured per template and per pair of pieces (which
   pieces cross, where, by how much), then fixed where the start pose
   is built, cause by cause, as M56 and M57 did; no generic push
   applied after the fact unless the causes cannot be fixed.
3. **Sewing in stages.** The seams' pull is raised in a few stages
   instead of the ramp that snaps them shut in a substep (§4). Closing
   slower was tried twice and dropped (a speed cap, 2026-12-03: pieces
   with the body or cloth between their seam's two sides closed into
   it and stayed caught, the corpus fell from 35 clean patterns to 19).
   A start without crossings and with the pieces clear of the body is
   what that attempt lacked; step 2 is judged on the same corpus.
4. **Near a seam, the two sides do not collide.** Points joined by
   the same seam, and the cloth within a short distance of them along
   the cloth on both sides, are left out of each other's contacts
   while the seam closes. Today's repulsion already leaves out pairs
   within 4 radii through the seams; exact contacts (step 3) need it
   too (spec 39, decision 7).
5. **Exact contacts are spec 39's.** Step 3 takes the stashed M45
   prototype (point–triangle and edge–edge contacts at the fabric's
   thickness plus 2 mm, per-vertex displacement bounds) onto the start
   of steps 1–2, with spec 39's decisions and lessons.
6. **The cost decides.** As agreed for M45: the CPU frame after sewing
   at most 1.3 × today's on the T-shirt, and on the GPU within the
   targets of physics.md §7 (T-shirt and dress ≤ 8 ms a frame on the
   RTX 2080, the app at 60 fps while the T-shirt drapes). Over it, M61
   stops at that step.

## Plan

1. **A start without crossings.** A measure of the start pose
   (crossings per pair of pieces, clearance from the body and between
   pieces) on every template, then the fixes. Gate: 0 crossings at
   frame 0 on the templates; the corpus (spec 43) not worse in clean
   patterns, seams and crossings at the end; no template drape worse on
   its renders (front and back).
2. **Sewing in stages.** Gate: on the templates, crossings after the
   sewing at most today's, the hoodie and the joggers fewer; the
   default shirt's fronts in order down to the hem (seen on renders on
   the CPU, DX12 and Vulkan, and a check in a test: below the last
   button, the upper front lies outside the lower one); the corpus not
   worse.
3. **Exact contacts on the CPU.** Spec 39's go/no-go gate: its scenes
   A and B, no crossing during the T-shirt's and the hoodie's drapes,
   seams closed, the cost (decision 6).
4. **The GPU**, then the documentation and the user guide.

## Acceptance criteria

- A folded skirt's layers lie about 3 mm apart (spec 39, A), not 8.
- The hoodie drapes with no cloth through itself (0 crossings at the
  end, M59's count), its seams closed within the usual tolerance.
- The default shirt's fronts stay lapped in order down to the hem.
- The whole suite green; the corpus not worse; the cost within
  decision 6.

## Not in M61

- Changing solver (VBD): spec 39, decision 1.
- Contacts between garments: M19's stay.
- Global untangling (Baraff et al. 2003 stays the way M50 uses it).
