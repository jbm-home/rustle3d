# 93 — Try it in the browser

Provenance: maintainer's functional brief (2026-12-31: an online trial before
downloading, as a step towards a web version), and a review of its first
draft the same day; the code of this repository; the WebGPU standard (W3C)
and the public documentation of wgpu; the WebGPU implementation status
(W3C community group wiki, 2026-10).

## Status

Accepted 2026-12-31 (M108), after M106 and M107 (specs 91 and
92). Starts with a trial and a go/no-go gate.

## User story

As a visitor of the site, I click **Try it in your browser**. A T-shirt
falls on a body, I pull on it with the mouse, change its fabric and its
length, and see it follow. I like it and download the app.

## Behavior

- A T-shirt, already sewn, drapes as soon as the page is ready.
- Drag on the cloth: pull it. Drag elsewhere: turn. Wheel or pinch: zoom.
- **Fabric**, **colour**, and **length**: the garment is drafted and draped
  again, as in the app. This is what a 3D picture cannot show, and what the
  app is about.
- **Drape again**, and **Get the full app**, always in sight.
- The page itself does not load the trial: it starts on the click.
- The simulation stops while the page is hidden and goes on after.
- Everything runs on the visitor's machine; nothing is sent or stored.
- **Without WebGPU**, or if the device is lost: spec 92's still garment
  takes its place, with the same download button. The solver needs compute
  shaders, so there is no WebGL2 version of it. The page asks for an
  adapter; it does not go by the browser's name.
- Languages: those of the app (spec 50).

## Design

- `r3d-web` (spec 92) gains `r3d-commands` and `r3d-sim-gpu`. The page holds
  a real project in an in-memory `Session` and changes it **through
  commands**, as the app does. No scene file made for the page.
- The body's distance field takes seconds to compute: made on the desktop by
  `cargo xtask web`, about 7 MB before compression, fetched by the page.
- **A solver that does not block.** The browser forbids waiting. `GpuSolver`
  gets asynchronous constructors, and a frame that is begun, then asked for
  until it is done. The native `step` is built on the same code, and stays
  as it is for its callers. A grab or a release during a frame is kept for
  the next one: written between two parts, it would change a frame half
  done. Moving a grab is harmless, its target being written up front.
- Errors: a native error scope belongs to its thread and is read at once; a
  browser's is asynchronous. A lost device comes from neither. The three are
  handled apart.
- No threads, so no special HTTP headers.

## Steps

1. **Before any code**: `cargo test -p r3d-sim-gpu --test garments
   a_t_shirt_comes_to_rest`, and the T-shirt's frame time, on a laptop with
   an integrated GPU (an open point of the ROADMAP). A native frame above
   20 ms there leaves little for the browser: rethink first.
2. **Trial**: the T-shirt falls in a bare page.

   **Gate**, on that laptop, in Chrome or Edge:

   | | Go |
   |---|---|
   | View | 30 frames a second or more |
   | Solver frame, median | 33 ms or less |
   | From the click to the first moving frame, files in cache | 5 s or less |
   | Download, compressed | 15 MB or less, with a budget per item written here |

   If the solver alone misses, one more try with a coarser mesh (about
   35 mm). If that fails too, the milestone stops and the site keeps
   spec 92's garment.
3. The page, then the site.

## Risks

- **Many dispatches**: about 1 700 a frame on a T-shirt, each checked by the
  browser. This may decide the gate.
- **WebGPU's default limits**: six kernels use 8 storage buffers, exactly
  what the standard guarantees. A kernel that takes a ninth breaks the web:
  a test keeps the limit.
- **A poor picture of the app** on a weak GPU: hence the gate there.
- **Upkeep**: one garment and few controls. If it slows the app down, the
  page is withdrawn, not the app.

## Not in this spec

Drawing, sewing, one's own measurements, saving, exports, photos: the web
app's (M109). Phones: the page may work on some, none is a target.

## Open choices (maintainer)

- The garment: the T-shirt (light, known by everyone) or a skirt (moves
  more). Proposed: the T-shirt.
- The address: app.rustle3d.com or the main site.
- Counting the clicks on **Get the full app**, without any identifier.
  Proposed: only if the site already counts its visits.

## Acceptance criteria

1. The measures, with the browsers' versions, and the gate's outcome are
   written here.
2. At rest, the hem is within 1 cm of where the native solver puts it **on
   the same machine and GPU**, no seam open, no cloth in the body.
3. Changing the fabric or the length while pulling the cloth, ten times in a
   row, neither stops nor blows up the drape.
4. Without WebGPU, and after a lost device, the still garment shows and the
   download button works.
5. Leaving the tab for a minute and coming back: no jump.
6. No request but for the page's own files; nothing stored.
7. The desktop's drapes are the same to the bit, and its benchmarks
   unchanged.
