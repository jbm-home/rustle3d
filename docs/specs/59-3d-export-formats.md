# 59 — The garment in the usual 3D programs: glTF, USD, OBJ, STL, FBX

Provenance: maintainer's functional brief (2026-12-12: export to FBX,
OBJ, STL, USD and glTF for the most popular 3D programs and engines; a
test in Blender brought the garment in without the body); open
specifications: Khronos glTF 2.0, OpenUSD (UsdGeom, UsdShade's
UsdPreviewSurface, UsdSkel, the USDZ package), Wavefront OBJ, STL;
public documentation of Blender (GPL) for its USD import and its command
line; general 3D production practice. No garment program's documentation
was read.

## Status

2026-12-12: steps 1, 2, 3 and 5 done. One dialog for glTF, USD, OBJ, STL
and FBX with the body on by default; `export.usd`, `export.stl`,
`export.fbx`; the same formats in the CLI. A striped T-shirt on its body opens in Blender 5.3 from each
format, upright and at its size, the print in place in glTF, OBJ and FBX;
FBX converted by Blender 5.0 and 5.3 in 3 to 4 s.

USD: no error from OpenUSD 26.11's validators on a striped T-shirt over a
body with a skin tone and hair, and the same picture as the glTF once
rendered in Blender 5.3, from `.usdz` and `.usda`.

Moving: a striped T-shirt on its body raising its arms for 4 s at 24
pictures a second (97 pictures, 20,592 vertices) takes about 20 s on the
CPU and 48 MB; no error from the validators, and Blender 5.3 plays it
over the right range, the cloth following the body.

Next: the skeleton and motions (step 4), if Maya and 3ds Max read them.
Open: USD not opened yet in
Maya, 3ds Max and Unreal; choosing Blender's program in the app
(today `RUSTLE3D_BLENDER`, for one installed elsewhere; Steam, Flatpak and
Snap are not looked for); FBX files not opened in Maya or 3ds Max yet.

## User story

As a designer or a 3D artist, I export what I see in the 3D view, the
garment on its body, with its colours and its movement, and open it in
Blender, Maya, 3ds Max, Unreal, Unity or Godot without repairing it.

## Before

- The Export menu has glTF without the body, glTF with the body, OBJ
  without the body (no choice), and the game export. The first line is
  the one users click, hence a garment alone in Blender.
- Every export is a still drape, or (game export) a garment that follows
  the skeleton. The simulated movement of the cloth cannot be exported.

## Behavior

### One dialog
The three lines become one, **Export › Garment in 3D › For 3D
software…**; the game export keeps its own. The dialog asks:
- **Format**: glTF (default), USD, OBJ, STL, FBX;
- **Include the body**: on by default. An object project (spec 36) does
  not show it;
- **Movement** (USD, with a body): standing still (default), a built-in
  motion or one of the project's captured ones; then its length (0.5 to
  30 s, 4 by default) and 24 (default), 25 or 30 pictures a second.

One line under the format says what it carries and which programs it
suits. `avatar` stays off by default in the existing commands, so
agents' scripts give the same files.

### What each format carries

| | glTF | USD | OBJ | STL | FBX |
|---|---|---|---|---|---|
| Pieces by name, UVs | yes | yes | yes | no | yes |
| Colour, print | yes | yes | yes | no | yes |
| Relief (spec 40) | yes | yes | no | no | no |
| Body, hair | yes | yes | yes | body only | yes |
| Skeleton, motions | game export | step 4 | no | no | to check |
| Simulated cloth | no | yes | no | no | no |
| Suits | Blender, Godot, Unity, Unreal | Maya, 3ds Max, Blender, Unreal | anything | 3D printing | older pipelines |

- **USD** (`export.usd`): `.usdz` (one file, images inside) or `.usda`
  (text, images beside). Metres (`metersPerUnit = 1`), Y up; one `Xform`
  per garment holding one `Mesh` per piece (no subdivision), the
  body beside it; `primvars:st` with `v` turned up; materials as
  UsdPreviewSurface. The preview surface has no sheen: satin and velvet
  lose theirs.
- **USD, moving** (`motion` or `motion_file`, `seconds`, `fps`): the
  simulation goes on from the latest drape when the body stands still in
  it, else from where a drape starts; in both cases the motion waits for
  1.5 s of draping, and the first picture is where it starts. The solver
  keeps its 1/60 s frames; the cloth between two of them is interpolated,
  the body is posed at the picture's own time. Points, normals and extent
  are time samples, one time code a picture. The pictures stay in memory
  until the file is written: neither the project nor the cached drape
  changes. `.usdz` (a binary layer inside) or `.usdc` with the images
  beside it; `.usda` works too, three times larger.
- **STL** (`export.stl`): binary, millimetres, Z up (the usage of 3D
  printing). Cloth is an open surface without thickness: it opens
  anywhere, but is not printable as it is. Hair and eyelashes, cut out
  by their images, are left out. A thickness, as the game
  export's shell, is a later option.
- **OBJ**: as today, with the body offered in the app.

### FBX
The format is closed. Its SDK's licence does not suit a GPL program, and
the free readers and writers come from reverse engineering, which
CLAUDE.md §1 rules out ("Interop goes through open formats only"). Of
three ways, the maintainer chose A (2026-12-12):

- **A. Through the user's own Blender.** Rustle3D writes its glTF, then
  starts the Blender installed on the machine without a window
  (`blender --background --python …`) to open it and save an FBX.
  Rustle3D holds no FBX code and ships no Blender; its own interop stays
  an open format. Without Blender, the dialog says so and links to it.
  Cost: Blender must be installed, a few seconds an export, and its
  versions to follow.
- **B. Our own writer.** Works alone, but needs CLAUDE.md §1 changed
  first, by the maintainer, with a legal opinion: reverse-engineered
  knowledge would enter the code.
- **C. The guide only**: how to convert the glTF in Blender by hand.

Blender runs with its factory settings, so the user's own add-ons stay
out of it, for five minutes at most, in a temporary folder deleted
afterwards. The fabric's relief is left out: FBX lost its own texture
coordinates, and the weave came out at the print's size. Blender is looked for in `RUSTLE3D_BLENDER`, then where it is
usually installed (the newest version), then on the `PATH`.

### What is left to the maintainer's description
How much a garment program's export usually carries (welded or separate
pieces, thickness, a choice of scale) is not researched here (CLAUDE.md
§1). What users expect beyond this spec comes from the maintainer's
functional description, in their own words.

## Steps

1. The dialog with the body ticked; OBJ with the body; STL.
2. USD, still drape: our own `.usda` writer rather than the `openusd`
   crate (MIT, pre-1.0), too much for a still scene.
3. Simulated cloth: the drape recorded at 24, 25 or 30 frames a second
   over a motion, written as USD time samples (24 bytes a vertex and
   picture, normals included: some programs may show facets without
   them).
4. The skeleton and motions in USD (UsdSkel), if the trials show that
   Maya and 3ds Max read them.
5. FBX, through the user's Blender (done after step 1).

## Acceptance criteria

- In the app, an export with the default settings of a project with a
  body holds the garment and the body, in every format.
- Positions read back from USD, OBJ and STL match the drape within
  1e-5 m, at the right scale and upright; triangles face outwards.
- A `.usda` and a `.usdz` pass OpenUSD's validators.
- The T-shirt with a print, on its body, opens in Blender from each
  format: same size, upright, print in place where the format has one.
- Two exports of the same drape are byte-identical (FBX excepted).
- The app and the CLI offer the same formats.
- A motion exported in USD plays in Blender over its whole length, the
  cloth on the body; stopping it leaves no file and changes nothing.

## Not in this spec

Alembic (open, to take up if USD's animation is badly read by Maya or
3ds Max); importing USD; FBX import.
