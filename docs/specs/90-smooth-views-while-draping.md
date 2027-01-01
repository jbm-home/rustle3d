# 90 — Smooth views while the cloth drapes

Provenance: maintainer's functional brief (2026-12-31: make the simulation
feel smoother, and by the same work prepare a web version), reviewed against
the code the same day; the code and measurements of this repository
(`docs/physics.md` §6–7, ROADMAP M69); the public documentation of wgpu. No
new physics.

## Status

Steps 1, 2, 5 and 4 done 2026-12-31 (M105); the target is met, so step 3 is
not done. Tried in the app on 2027-01-01. Accepted the same day, first in the
ROADMAP's order. Worth doing without the web
(specs 91 to 93). Takes up M69's open points "the drawing" and, in part, "a
weak GPU".

## User story

As a designer, I turn around a ball gown while it drapes, and the view
follows my hand, even when the cloth itself moves at 12 frames a second.

## Today

- The app has one GPU device and one queue, for the views and the solver.
- A solver frame is one command buffer: 60 substeps (30 while the seams
  close) of about thirty dispatches. A view submitted behind it waits for
  its end: about 9 ms on a T-shirt; on the M69 gown about 80 ms, and up to
  164 while it is sewn (RTX 2080, `docs/physics.md`).
- `render_view` ends by waiting for the **latest** submission on the device,
  which may be a solver frame sent after the view's own work. The solver
  may wait for a view in the same way.
- Each drawn 3D frame builds the pieces, lines, trims and body parts again
  on the CPU and uploads them, even when only the camera moved. With the
  cloth at 12 frames a second and the view at 60, that is four times in
  five for nothing.
- Step 1 measured each (`docs/physics.md` §7). On the gown the view waits
  45 ms for the solver, building the meshes takes 2 ms, and the sheer
  cloth's 34 000 to 38 000 draw calls take 16 ms, even paused.

## Behavior

Nothing new to learn and no setting. While a drape runs, the camera, the
selection and the board stay smooth; the cloth moves at the rate the solver
can give. Clearing the drape or editing the pattern does not wait for the
end of a long frame.

The drape is the same **to the bit** as before on the same GPU: the same
dispatches in the same order.

## Steps

Each is a commit of its own, measured on its own, in this order: 1, 2, 5,
4, 3. Steps 4 and 3 are done only if the measures before them still miss the
target. Step 5 was added on 2026-12-31, from what step 1 measured.

### 1. Measure

| Measure | Split into |
|---|---|
| View frame | building the meshes, upload, waiting for the GPU |
| Solver frame | CPU before, GPU and readback, CPU after |
| View frames while a drape runs | median and 95th percentile |

A benchmark runs the solver and an orbiting 1080p view on one device, over
the T-shirt, the shirt and trousers, and the M69 gown, separately while sewn
and after. Results go in `docs/physics.md` §7 as the baseline. It measures
`render_view`, not what Flutter then shows: the app is also looked at by eye.

### 2. Wait for one's own work

`render_view` and the solver keep the index `queue.submit` returns and wait
for that one. The other waits (`Gpu::wait`, `offscreen`, the photo) are
reviewed the same way.

### 3. Keep the meshes

What is drawn is built again only when what it comes from changed: the
published positions (`Published::serial`), the document's revision, the
looks, the selection, the hidden pieces. When only the camera moved, the
buffers already on the GPU are drawn again. Sheer cloth is still sorted for
each view.

### 4. The solver's frame in parts

Inside `Solver::step`, which stays blocking and keeps its signature for the
CPU, the command line and agents:

- A part is a run of whole substeps in a command buffer of its own; the
  frame's own passes go in the first, the readback's copy in the last.
- As many substeps a part as fit in about **4 ms**, at least one, from the
  time the last frame took on the GPU.
- **One part in flight**. Two only if the solver's slowdown (criterion 3)
  asks for it: each part in flight is one more a view may wait for.
- All the frame's uniforms are written before the first part. The
  simulation thread reads its messages between frames, as today, so a grab
  cannot change a frame half done.
- `Load`, `Clear`, `Unload` and `Stop` also raise a flag the solver reads
  between two parts: it abandons the frame, and nothing of it is published.

### 5. Sheer cloth in few draws

Its triangles stay sorted from the farthest to the nearest across all the
pieces, but a draw no longer ends each time the next triangle is of another
piece: it goes on as long as the images bound (print, relief) are the same.
The picture is the same as before.

## Risks

- **The solver gets slower**, from more submissions and waits. Criterion 3.
- **While the gown is sewn** one substep alone takes 3 to 5 ms: the views
  are better then, not perfect.
- **Timings differ between drivers**: the size of a part follows what is
  measured. The result does not depend on it.

## Not in this spec

- A solver that never blocks: only a browser needs it (spec 93).
- The cloth drawn straight from the solver's buffer. Sheer cloth, quilting,
  trims and fit maps need the positions on the CPU anyway. To reconsider
  only if building the meshes for a **new** cloth frame is what misses the
  target.
- Making the solver itself faster (ROADMAP, Speed).
- A second GPU device or queue.

## Acceptance criteria

On the reference machine (RTX 2080):

1. The baseline is in `docs/physics.md` before step 2 starts, and each
   step's gain after it.
2. After the sewing, while the M69 gown drapes, 95 % of the frames of an
   orbiting 1080p view take at most 16.7 ms; while it is sewn, at most
   33 ms.
3. The solver alone: median frame at most 5 % longer than the baseline on
   the three outfits. With a view orbiting, its frame time is reported.
4. If step 4 is done: the T-shirt, the shirt and trousers, and a dress on a
   walking body, 300 frames, give the same positions to the bit in one part,
   in parts of one substep, and in parts sized by time; `Load`, `Clear` and
   `Stop` in the middle of a gown's frame are obeyed within one part.
5. If step 3 is done: a view that only turned builds no mesh, and each thing
   that changes the picture (a fabric, a selection, a hidden garment, the
   fit map, the tape) still shows at once.
6. Step 5: sheer outfits, printed and plain, give the same picture as
   before, and the gown's paused view takes at most 16.7 ms.
7. A device lost in the middle of a frame: the app carries on on the CPU
   from the last good positions, as today.
