# 91 — Towards a web version: the core in the browser

Provenance: maintainer's functional brief (2026-12-31: in the end, a web
version of the software: to try it online before downloading; on a
marketplace, to look at a garment before downloading it or export it as PDF;
later a cloud version that does all the desktop does; the desktop app stays
the main one), and a review of the first drafts the same day; the code of
this repository; the public documentation of wgpu, rayon and
flutter_rust_bridge, and the WebGPU implementation status (W3C community
group wiki, 2026-10).

## Status

Done 2027-01-02 (M106). Accepted 2026-12-31, after M105 (spec 90). The
eight crates compile for the web, and a T-shirt is drafted, printed and
draped in WebAssembly by `scripts/web-check.sh`.

## Where this leads

The destination is the full app in a browser, reached in steps. Each is
useful alone, and what it builds serves the next.

| Milestone | Gives | Spec |
|---|---|---|
| M106 | Our Rust crates compile for the web, and stay so | this one |
| M107 | The marketplace's reduced version: the 3D view for the buyer, the PDF when a product's page is created | [92](92-garment-viewer.md) |
| M108 | The cloth tried on a web page, before downloading | [93](93-online-trial.md) |
| M109 | The app itself in the browser | a trial first, below |
| M110 | Accounts, projects kept online: the cloud version | after M109 |

**The rule that keeps it honest**: the web uses the same crates and the same
files as the desktop. No second document format, no second set of commands,
no copy of the solver.

### The full app: which way

| Way | Verdict |
|---|---|
| **The same Flutter app**, the Rust core compiled to WebAssembly | The aim: one interface to maintain. Decided by M109's trial |
| Another web interface over `r3d-commands` | Good for a page with a few controls (M107, M108). For the whole app, two interfaces for ever: no |
| The desktop app run on servers, its picture streamed | A GPU per user, delay, a running cost, and nothing gained for the first way: no |

So "cloud" means the web app plus accounts and storage; the drape still runs
on the user's own GPU.

M109's trial must answer, with a gate written then:

- the 3D view and the board drawn by wgpu inside a Flutter web page (today:
  textures shared with the system);
- the bridge: most of its calls are synchronous, on locks and a simulation
  thread. A browser has no blocking wait on its main thread. With threads,
  the page needs cross-origin isolation headers; without them, everything
  runs on the main thread, long steps included (a template on 9 sizes
  takes 6 s);
- project folders, which every call takes as a path;
- the time to load, fonts and avatars included.

## This milestone

### What blocked each crate

As compiled for `wasm32-unknown-unknown` on 2027-01-02:

| Crate | Compiled as it was | What was done |
|---|---|---|
| `r3d-geom`, `r3d-core`, `r3d-sim`, `r3d-render` | Yes | `Solver` no longer asks for `Send`: the app does, where a solver changes thread |
| `r3d-avatar` | Yes, with its 46 MB of files inside | The files are given by the page (below) |
| `r3d-io` | No: `openh264` is C++ | `video` is native only. `openusd` compiles |
| `r3d-sim-gpu` | No: a browser's GPU objects stay on their thread | `Solver` without `Send` |
| `r3d-commands` | No: `ureq` | The download alone is native (`online/download.rs`) |

Compiling is not running. What stops a page when it is called:

| Call | Where | For |
|---|---|---|
| A wait on the GPU | `r3d_render::gpu` and `offscreen`, `GpuSolver` | M107 for the first, spec 93 for the solver |
| `Instant::now` | `GpuSolver::step`, `drape::simulate` | Spec 93. A page steps a solver itself, it does not call `simulate` |
| `SystemTime` | `versions::now`, which `dxf_with_rules` calls too (the date in a rule table) | M109, if a page exports DXF: it would give the date |
| A temporary folder, a process | `blender`, the writing of a pattern file | Nothing: only actions call them, see below |

### Folders need no separation

Accepted by the maintainer on 2027-01-02. The first draft compiled everything that touches a folder for native
targets only. Reading the code, then running it, showed no need: on the web
the standard library's files answer with an error, so a `Workspace` can be
neither created nor opened there, and every action takes one. Cutting them
out would have moved ten actions between modules and put conditions in
`Step` or taken `Action` out of it, for no difference on a page. The price:
nothing but `web-check.sh` keeps a page's path clear of the calls above, the
compiler does not. M109 will say how the web keeps a project.

The photos' environments (7 MB) stay in `r3d-commands`: only a `Workspace`
reads them, and the linker leaves them out of a page's program.

### The avatars' files

`r3d_avatar::files` has them by their path in `assets/avatars`. The desktop
builds them in; on the web the page gives each one (`files::give`), and
what was asked for before it arrived is asked again, not kept as a failure.

### Kept so

`scripts/web-check.sh`, run by `scripts/check.sh` where the target is
installed (it says so when it skips) and by CI:

- the eight crates compile for the web;
- `r3d-web-check`, a small program, runs in Node: it drafts a T-shirt,
  writes its PDF and drapes it for three frames on the processor. A clock
  or a wait on that path stops it. `r3d-render` and `r3d-sim-gpu` are only
  compiled: they need a browser (specs 92 and 93).

A storage layer that hides whether a project is a folder, the browser's or a
server's is **not** made now: it would have one user. It comes with M109.

## Not in this spec

Any page, any change of behaviour, threads on the web, `r3d-ffi`, `r3d-mcp`,
`r3d-cli` and `app/`.

## Open choices (maintainer)

- **Licence of a cloud service.** GPL-3.0 asks nothing of someone who runs a
  modified Rustle3D as a service without distributing it; AGPL-3.0 would.
  To decide before M110, and before outside contributions make a change
  harder.

## Acceptance criteria

1. The eight crates compile for `wasm32-unknown-unknown` in CI.
2. The desktop app's features, drapes (to the bit) and benchmarks are
   unchanged.
3. A web build of `r3d-render` holds no avatar file.
4. `docs/architecture.md` (§2, change log) and `docs/building.md` say which
   modules are native only, and why.
