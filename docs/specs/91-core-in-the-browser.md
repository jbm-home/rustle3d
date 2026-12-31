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

Accepted 2026-12-31 (M106), after M105 (spec 90). Nothing has been compiled for the
web yet: the blockers below come from reading the code.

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

### What blocks each crate

| Crate | On the web |
|---|---|
| `r3d-geom`, `r3d-sim` | Nothing found; rayon runs on the calling thread |
| `r3d-core` | `project_dir` (files) |
| `r3d-io` | `video` (`openh264`, C++); `openusd` to be checked. PDF, SVG, DXF, glTF: nothing found |
| `r3d-avatar` | 46 MB of assets, skins and hair built in with `include_bytes!`; presets and motions read from files |
| `r3d-render` | Waits (`pollster`, `poll`) in `gpu` and `offscreen`; the avatars, through `r3d-avatar` |
| `r3d-sim-gpu` | Waits in setup and in each frame: they compile, but cannot run (spec 93) |
| `r3d-commands` | Files in ten modules, `ureq`, a program launched for FBX, `Instant`. `Session` itself is in memory |

### What is done

- The modules a browser cannot have (video, FBX through Blender, project
  folders, downloads) are compiled for native targets only, by whole
  modules, not line by line.
- The avatars' files are **given** to `r3d-avatar` as bytes. The desktop
  still builds them in; a web page fetches the ones it shows.
- CI and `scripts/check.sh` compile `r3d-geom`, `r3d-core`, `r3d-sim`,
  `r3d-io`, `r3d-avatar`, `r3d-render`, `r3d-sim-gpu` and `r3d-commands` for
  `wasm32-unknown-unknown`. In `check.sh`, only where the target is
  installed, and it says so when it skips.

A storage layer that hides whether a project is a folder, the browser's or a
server's is **not** made now: it would have one user. It comes with M109.

### Order

1. Install the target, compile crate by crate, and correct the table above
   with what really fails. If a crate needs more than separating modules,
   stop and say so before going on.
2. The separations, then the avatars' files, then CI.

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
