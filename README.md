<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-dark.svg">
    <img src="assets/brand/logo.svg" alt="Rustle3D" height="72">
  </picture>
</p>

<h1 align="center">Rustle3D: free, open-source 3D clothing design software</h1>

<p align="center">
  Draft sewing patterns in 2D, sew them, and drape them on an avatar with real-time cloth simulation.<br>
  For Windows, macOS and Linux. Written in Rust.
</p>

<p align="center">
  <a href="https://github.com/jbm-home/rustle3d/releases/latest/download/Rustle3D-windows-x64-setup.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows-0078D4?style=for-the-badge"></a>
  <a href="https://github.com/jbm-home/rustle3d/releases/latest/download/Rustle3D-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS-555555?style=for-the-badge"></a>
  <a href="https://github.com/jbm-home/rustle3d/releases/latest/download/Rustle3D-linux-x64.tar.gz"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux-E95420?style=for-the-badge"></a>
  <a href="https://youtu.be/Lezg00HkFMI"><img alt="Watch the video" src="https://img.shields.io/badge/Watch-the%20video-FF0000?style=for-the-badge&logo=youtube&logoColor=white"></a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <img alt="Platforms: Windows, macOS, Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey">
  <img alt="Rust stable" src="https://img.shields.io/badge/rust-stable-orange">
</p>

---

<p align="center">
  <a href="https://youtu.be/Lezg00HkFMI"><img src="https://img.youtube.com/vi/Lezg00HkFMI/maxresdefault.jpg" alt="Rustle3D video: design your own clothes in 3D, free and open source" width="900"></a>
  <br><em>Watch the video: design your own clothes in 3D with Rustle3D</em>
</p>

Rustle3D is a free 3D fashion design app. You draw the sewing pattern
in 2D, sew the pieces together, and watch the garment drape on a body
in 3D, with a cloth simulation that runs in real time. Change a seam,
a measurement or the fabric, and the garment on the avatar follows.

It covers the core workflow of professional 3D fashion tools (pattern
making, virtual sewing, draping, fitting, grading, tech packs and
studio photos) with a simpler, more approachable interface. No account,
no subscription: download it and start from a template.

- [Who is it for](#who-is-it-for)
- [Screenshots](#screenshots)
- [Download](#download)
- [Features](#features)
- [Scripts and AI agents](#scripts-and-ai-agents)
- [FAQ](#faq)
- [Building from source and contributing](#building-from-source-and-contributing)
- [License](#license)

## Who is it for

- **Fashion students and teachers**: learn pattern making and see right
  away how a change in 2D shows on the body.
- **Independent designers and small brands**: prototype a garment, check
  the fit over a size range, and send a tech pack and markers to
  production, with fewer physical samples.
- **Home sewists and cosplayers**: try a pattern on your own measurements
  before cutting the fabric, then print it at 1:1 or on tiled pages.
- **3D artists and game developers**: make real garments for your
  characters and export them to glTF, USD, OBJ, STL or (through your own
  Blender) FBX, with LODs, normal maps and skinning for game engines.
- **Developers and AI agents**: drive everything from scripts, the `r3d`
  command line or an MCP server.

<p align="center">
  <img src="assets/screenshots/demo.gif" alt="Rustle3D in use: an AI agent connected over MCP drafts jeans and a shirt that drape on the avatar, the shirt gets a blue gingham print; the avatar walks; then the photo scene lights the outfit with a neon-lit place and refines the photo in the 3D view" width="900">
</p>

## Screenshots

<p align="center">
  <img src="assets/screenshots/screen2.png" alt="An asymmetric dress: its two pattern pieces with smocking in 2D, and a path-traced studio photo of the dress draped on the avatar" width="900">
  <br><em>Pattern and studio photo of an asymmetric dress with smocking</em>
</p>

<p align="center">
  <img src="assets/screenshots/screen3.png" alt="A jogging suit: the pattern pieces of the sweatshirt and the joggers in 2D, and the outfit draped on the avatar in the live 3D view, in jersey" width="900">
  <br><em>A jogging suit in jersey, draped live in 3D</em>
</p>

<p align="center">
  <img src="assets/screenshots/screen1.png" alt="The 2D pattern board with the pieces of a fitted bodice, sleeves and cuffs, with darts, seam directions and the piece inspector showing area, perimeter, seam allowance, grainline and fabric" width="900">
  <br><em>The pattern board: darts, seams, seam allowance, grainline and fabric for each piece</em>
</p>

## Download

Get the latest version from [app.rustle3d.com](https://app.rustle3d.com) or the
[releases page](https://github.com/jbm-home/rustle3d/releases/latest):

| System | Download |
|---|---|
| **macOS** 12 or later, Intel and Apple silicon | `Rustle3D-<version>-macos-universal.dmg`: open it and drag Rustle3D onto Applications |
| **Windows** 10 or 11, x64 (Windows on Arm runs it too) | `Rustle3D-<version>-windows-x64-setup.exe`: the installer, no administrator rights needed |
| **Linux** x64, with GTK 3 and Vulkan | `Rustle3D-<version>-linux-x86_64.AppImage`: make it executable and run it; or `Rustle3D-<version>-linux-x64.tar.gz`: unpack it and run `./rustle3d` |

The packages are not signed yet, so the first launch needs one extra
confirmation: the [user guide](docs/user-guide.md#installing) shows how,
system by system. The user guide is also the place to learn the app, from
the first template to the photo of the finished garment.

The 3D view needs a graphics card with Metal (macOS), Direct3D 12
(Windows) or Vulkan (Linux); any card from the last ten years should do.

## Features

| Area | What you can do |
|---|---|
| **Patterns (2D)** | Start from templates drafted to the body's measurements (T-shirt, shirt, dress, skirts, trousers, tote bag) or draw pieces with polygon, curve and cut tools. Constraints, dimensions, formulas (`waist / 4 + 10 mm`), darts, pleats, holes, symmetric half pieces, notches and internal lines. |
| **Sewing** | Sew edges together, see direction and length mismatches, gather, add ease, match both sides in one click. Buttons and zippers close the garment. Construction details: elastic and shirring, topstitching, interfacing, quilting over a padding. |
| **Drape (3D)** | Real-time XPBD cloth simulation on the GPU, with collisions, self-collision, pins and pulling the cloth with the mouse. Several garments in layers. Fabric presets (cotton, denim, jersey, silk, wool) and prints that follow the grainline. |
| **Avatars** | A parametric body set by its measurements, imported scans and characters (OBJ, glTF, PLY, STL), walking motions and captured motions (BVH). |
| **Sizes and fit** | Grading over a size range, each size draped on a matching body; fit maps and a virtual tape measure. |
| **Production** | Markers with yardage and cost, a tech pack PDF, a projector mode for cutting on the table. |
| **Images** | Path-traced studio photos of the draped garment. |
| **Exchange** | Open formats only: patterns in SVG, PDF (1:1, tiled), DXF-AAMA; DXF, SVG and PDF import, Seamly2D and Valentina patterns and measurement files; the draped garment in glTF/GLB, OpenUSD, OBJ and STL (FBX converted by the Blender you have installed), and game-ready exports (LODs, normal maps, skinning). |
| **Automation** | A headless CLI (`r3d`) and an MCP server, headless or attached live to the open app. |

The app is in English, French, Spanish, Italian and Chinese.

## Scripts and AI agents

Everything the app does is also a command, which scripts and AI agents
can run. Each package comes with `r3d`, the command-line tool:

```sh
r3d new Skirt.r3d                                  # a new project
echo '[{"type": "template.apply", "template": "a_line_skirt"}]' | r3d run Skirt.r3d -
r3d simulate Skirt.r3d                             # drape it, without the app
r3d render Skirt.r3d --view photo --out skirt.png  # a studio photo of it
r3d mcp --project Skirt.r3d                        # serve it to an AI agent over MCP
```

The app can also let an agent work on the project open on screen: its
**Agents** button walks you through it (off by default) and gives the
settings to copy into your agent. Every command and its parameters:
[`docs/commands.md`](docs/commands.md).

## FAQ

**Is Rustle3D really free, also for commercial work?**
Yes. It is free to use for any purpose, and the patterns, garments and
images you make are yours. See [License](#license).

**Can I print my patterns?**
Yes: export them to PDF at 1:1 or on tiled pages, to SVG, or to
DXF-AAMA for cutting software and plotters. A projector mode also
shows the pattern on the cutting table.

**Can I use my existing patterns and measurements?**
Rustle3D imports DXF, SVG and PDF patterns, and Seamly2D and Valentina
patterns and measurement files.

**Do I need a powerful computer?**
No: any graphics card from the last ten years should do (Metal on
macOS, Direct3D 12 on Windows, Vulkan on Linux).

**Can I dress my own character or a 3D body scan?**
Yes: import it as an avatar (OBJ, glTF, PLY or STL) and drape the
garment on it.

**Where do I learn to use it?**
The [user guide](docs/user-guide.md) walks from the first template to
the photo of the finished garment.

## Building from source and contributing

Rustle3D is written in Rust (the core: geometry, cloth simulation,
rendering) with a Flutter desktop interface.
[`docs/building.md`](docs/building.md) walks through installing the
tools on each system, building and running the app, and the project's
layout. Contributions are welcome: read
[`CONTRIBUTING.md`](CONTRIBUTING.md) first, including the clean-room
policy, and see [`ROADMAP.md`](ROADMAP.md) for what is coming.

## License

GNU General Public License v3.0 or later (GPL-3.0-or-later), see
[`LICENSE`](LICENSE) and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
Rustle3D is free to use for any purpose, including commercial work; the
garments, patterns and images you make with it are yours, under any terms
you choose. If you distribute a modified version of Rustle3D, it must stay
under the GPL with its source code available. Contributions are welcome
under the [Contributor License Agreement](CLA.md), see
[`CONTRIBUTING.md`](CONTRIBUTING.md).
