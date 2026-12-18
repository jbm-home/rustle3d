# 57 — Cloth stiffer while it is sewn

Provenance: the maintainer's brief (ROADMAP M65: trousers that stay on
the hips and cloth that does not fold through itself, as many crossings
as before M58 or fewer) and their leads, on 2026-12-09 ("cloth stiffer
while it is sewn") and on 2026-12-11 (stiffen the cloth for a moment so
that it untangles); XPBD (Macklin et al. 2016) and the isometric bending
already used (docs/physics.md §3); measurements on the GarmentCode
corpus (spec 43).

## Status

Done 2026-12-11 (M65), on the CPU and the GPU.

Corpus (100 patterns, 300 frames, CPU) against main the same day:
median crossings per garment 39 → 15 (8 at ×10), garments with any
80 → 62, total 9 797 → 7 424; clean 39 and seams open 23, as main.
Sliding 17 against 12: a measuring artefact for most (the report starts
stiffened garments at their first frame, a few centimetres higher); the
drapes of the rows newly flagged end at the same height or higher, but
two already tangled ones (−2 and −10 cm).

## User story

As a user, I import or draw a garment in a woven fabric and press
Simulate: it drapes without cloth caught through itself, with no
waistband corner folded down through the band and no puffed sleeve
crumpled into itself.

## What went wrong

Since the welds of M58 (spec 53) the corpus's median crossings per
garment (edges of a garment through one of its own triangles, spec 43)
rose from 26 to 39. Measured on 2026-12-11:

- **The waist hold left open by M58 is mostly physical.** The trousers
  the corpus still reports as sliding have a 92.8 cm waist on the
  pattern for the corpus body's 84.3 cm waist and 103.5 cm hips: they
  drop 11–12 cm to where the body is as wide, as real trousers with that
  ease would. Holding the free edges of woven cloth at their length
  changed nothing.
- **Where the crossings are**: in a few tight folds of cloth in excess
  lying flat on itself (a high waistband's corners folded down at the
  sides, puffed sleeves, a crotch, very full shoulders), near seams on
  some garments and away from them on others. Bending stiffness across
  welded seams changed nothing (39 → 38 on the corpus).
- **When**: while the seams pull the garment shut, mostly in the first
  0.3 s. After the sewing, untangling (M50) no longer undid them: on the
  ten garments whose crossings rose most it removed almost none and
  stopped at about 1 s, where before the welds it still undid half of
  them. Stiffening the cloth only while untangling, after the sewing,
  closed half the gap; stiffening it from 0.3 s on, almost none.

## Behavior

- While the garment is sewn (`SEWING_TIME`, 0.6 s) cloth bends
  twelve times stiffer (`SEWING_STIFFENING`); its stiffness then comes
  back to the fabric's own over 0.4 s (`RELAXING_TIME`). The drape at
  rest is the fabric's: only the way the garment closes changes.
- Twelve, not ten as first measured: chaotic scenes flip with the
  factor. A shirt tucked into trousers showed two points through them on
  the GPU at 8–10 and none at 4–6 or 11–16; 12 is the middle of a range
  where every test passes on both backends.
- Every fabric, knits included (since M73 plan A step 4, 2026-12-17).
  Until then only woven cloth, at least 2 000 N/m in the plane warp and
  weft: stiffened, joggers gathered less at their elastics. That was on
  hinges six times a plate's stiffness; once the hinges were made a
  plate's, an unstiffened jersey bodysuit folded through itself while
  sewing, and every fabric at ×12 gave it no crossing, the joggers 6.2
  cm down (docs/physics.md, "Stiffer while sewn").
- Cloth gathered by an elastic (within the buckling band, docs/physics.md
  "Elastic") keeps its own bending: stiffened, it could not gather.
- A scene without seams (an object, a sheet) is not stiffened.
- Nothing changes in the project file, the commands or the app.

## Acceptance criteria

1. On the corpus (100 patterns, 300 frames, CPU), against main the same
   day: the median crossings per garment at or below 26 (the level before
   M58), without more garments sliding or seams open beyond the run's
   noise (rows checked by hand where they differ).
2. The corpus's high waistband (`rand_MSRHA4HF5O`) drapes without its
   corners folded through the band, and the puffed sleeves of
   `rand_QEJ80DJRM6` without crumpling into themselves (renders).
3. The templates' and reference scenes' tests pass on both backends,
   the joggers' cuffs included.

## Measured, not kept

- Free edges of woven cloth held at their length (the stretch limit of
  §3, on the boundary only): no effect on the sliding trousers.
- Hinges across welded seams: corpus crossings 39 → 38, noise.
- The stiffening only after the sewing, while untangling (untangling
  kept on for 1 s): 4 776 → 3 832 crossings on the ten worst garments
  (3 089 before the welds).
- Stiffening every fabric: joggers' cuffs on the floor; ×3 instead of
  ×10 (with the 3 % below): tests pass but little gain (4 159).
- The rest lengths shortened 1–3 % during the window, to pull the cloth
  taut: at 3 % a skirt loose at the waist slid off again; at 1 % no
  difference in crossings on the corpus (median 7 against 8 without).
- A window ending earlier (0.3 s): no better on the rows that slid.
