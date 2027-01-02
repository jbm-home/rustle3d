# 40 — Fabric relief: normal and roughness maps

Provenance: maintainer's functional brief (ROADMAP M43, 2026-11-26:
normal and roughness maps for fabrics, alongside the colour texture of
spec 25, in the 3D view, the photo render and the glTF export, with a
default set; a denim's weave and a satin's sheen show in the 3D view and
the photo); general textile knowledge (plain, twill and satin weaves,
weft-knit jersey; their usual thread counts); open standards: glTF 2.0
(`normalTexture`, `metallicRoughnessTexture`, `TEXCOORD_1`, tangent-space
normals with +Y toward the image's top), PNG, JPEG; normal mapping without
precomputed tangents (Schüler, "Normal Mapping without Precomputed
Tangents", ShaderX5, 2006); mip-mapped normal maps with Toksvig's
correction (Toksvig, "Mipmapping Normal Maps", Journal of Graphics Tools
10(3), 2005); tangents from texture coordinates (Lengyel, *Mathematics
for 3D Game Programming and Computer Graphics*, 2nd ed., §6.8).

## Status (2026-11-30, M43)

Implemented: everything below, and `r3d relief` (spec 10).

Not yet: the relief in the game-ready export and the OBJ export;
anisotropic highlights (a satin's sheen stretched along its floats: the
lobes stay round); the relief seen by the board.

## The default set: drawn by our code

The roadmap suggested a downloaded CC0 set (ambientCG, Poly Haven). The
built-in reliefs are drawn by our own code instead, like the built-in
prints (spec 25): a weave is a few threads crossing over and under, so a
height field of round threads describes it exactly, at the fabric's real
thread count, in any size, with nothing to download or ship and no
licence to track. A photographed set would be at a scale of its own
(cropped from one sample), would need a texture per fabric of several
megabytes, and its threads would not follow the grainline unless the
photo was squared to it. The user's own maps (for example a CC0 set the
user downloads) are read as below.

## User story
As a designer, I drape a jean jacket in denim and zoom in: the diagonal
ribs of the twill run across the fabric along every piece's grain, in
the 3D view and in a close-up photo. I change a dress to silk: its satin
catches long, smooth highlights that the cotton version does not. I
bought a linen whose scan came with a normal map and a roughness map: I
add both to the garment with their repeat and see its slubs.

## Behavior

### A garment's relief
- Every garment has a **relief**: the fabric's own by default, or one
  the garment sets:
  - a **built-in weave**: `plain`, `twill`, `satin` or `knit`;
  - **images**: a normal map and/or a roughness map, PNG or JPEG in the
    project folder (same rules as print images: relative, no `..`,
    copied into `textures/` by the app and `r3d texture`).
- Its **repeat** (width × height of one tile on the fabric, mm, 0.1–5000;
  height defaults to the image's proportions, the weave's own for a
  built-in) and its **strength** (0–2, default 1; 0 is smooth).
- The relief lies along the grainline, like a print at angle 0 without
  per-piece placement (the threads follow the grain, whatever the
  print's angle or a piece's turn of its print). A normal map that comes
  with a colour image lines up with it when both have the same repeat,
  the print has no angle and the pieces keep the print's default
  placement.
- **The fabrics' own reliefs** (thread pitch from general textile
  knowledge, slightly coarse so they read on screen):

  | Fabric | Weave | Repeat (mm) | Threads |
  |---|---|---|---|
  | Cotton | plain | 0.7 × 0.7 | 2 × 2 at 0.35 mm |
  | Denim | twill (3/1) | 1.8 × 1.8 | 4 × 4 at 0.45 mm |
  | Jersey | knit | 0.7 × 0.55 | one stitch |
  | Silk | satin (5-end) | 0.75 × 0.75 | 5 × 5 at 0.15 mm |
  | Wool | twill (3/1) | 2.4 × 2.4 | 4 × 4 at 0.6 mm |
  | Tulle | plain (stands for its net) | 1.6 × 1.6 | 2 × 2 at 0.8 mm |
  | Stiff net | plain (stands for its net) | 2.5 × 2.5 | 2 × 2 at 1.25 mm |
  | Organza | plain | 0.4 × 0.4 | 2 × 2 at 0.2 mm |
  | Satin | satin (5-end) | 0.6 × 0.6 | 5 × 5 at 0.12 mm |
  | Taffeta | plain | 0.35 × 0.35 | 2 × 2 at 0.175 mm |
  | Brocade | satin (5-end; no figure of its own) | 1.2 × 1.2 | 5 × 5 at 0.24 mm |
  | Linen | plain (even: no slubs) | 1.1 × 1.1 | 2 × 2 at 0.55 mm |
  | Viscose | plain | 0.5 × 0.5 | 2 × 2 at 0.25 mm |
  | Gabardine | twill (3/1) | 1.0 × 1.0 | 4 × 4 at 0.25 mm |
  | Sweatshirting | knit | 1.0 × 0.79 | one stitch |
  | Stretch knit | knit | 0.5 × 0.39 | one stitch |
  | Chiffon | plain | 0.35 × 0.35 | 2 × 2 at 0.175 mm |
  | Crepe | plain | 0.6 × 0.6 | 2 × 2 at 0.3 mm |
  | Corduroy | corduroy | 2.5 × 2.5 | one rib (10 an inch) |
  | Velvet | plain at 0.15 of its strength, under the pile | 0.5 × 0.5 | 2 × 2 at 0.25 mm |
  | Lace | plain (its stitches) | 0.8 × 0.8 | 2 × 2 at 0.4 mm |
  | Lambskin | fine_grain | 12 × 12 | 14 × 14 cells |
  | Cowhide | pebbled | 24 × 24 | 12 × 12 cells |
  | Suede | fine_grain at 0.6 of its strength, for its nap | 4 × 4 | 14 × 14 cells |
  | Imitation leather | fine_grain | 16 × 16 | 14 × 14 cells |
  | Patent | none (smooth) | | |

  A garment without a relief of its own follows its fabric (changing
  the fabric changes the weave).
- **Built-in weaves**, as height fields of round threads (warp along
  the grain, weft across it), each thread rising over and diving under
  the others with a smooth turn:
  - `plain`: each thread over one, under one;
  - `twill`: the warp over three wefts and under one, one step further
    each row: diagonal ribs (a warp-faced 3/1 twill, as denim);
  - `satin`: the warp over four and under one, the binding points
    spread (step 2 of 5): long smooth floats along the grain;
  - `knit`: the face of a jersey, columns of V-shaped loops along the
    grain.
  - `fine_grain` and `pebbled` (spec 87): a leather's cells around random
    points (Worley 1996), 14 × 14 in 12 mm and 12 × 12 in 24 mm.
  Their roughness is lower on the threads' crowns (smoothed by wear and
  finishing) than in the gaps between them.
- **Images**: the normal map is in glTF's convention (tangent space, red
  toward the image's right, green toward its top, as "OpenGL" normal
  maps); the roughness map's green channel is the roughness (a grey
  image works, as does a glTF metallic-roughness image). A missing or
  unreadable image is ignored without an error: no relief, or no
  roughness variation. Images above 2048 pixels a side are halved for
  display; when both are given, the roughness is resampled to the
  normal map's size.

### Roughness
- A built-in weave, or a normal map alone, multiplies the fabric's
  roughness (spec 05's look) by the map: the fabric keeps its overall
  look. A roughness image is the roughness itself (factor 1).

### Where it shows
- **3D view and headless 3D renders**: the normal map bends the
  shading normal (diffuse, sheen and a GGX specular lobe from the key
  light, added in this milestone with the fabric's roughness and
  specular strength, so a satin's sheen shows). The tangent frame comes
  from the screen-space derivatives of the position and the relief's
  texture coordinates (Schüler 2006). The map is mip-mapped (vectors
  averaged), and where a pixel covers many threads the shortening of the
  averaged normal widens the specular lobe (Toksvig 2005), so a fabric
  seen from afar loses its relief smoothly and gets the slightly more
  matte look of its threads instead of flickering. A fit map replaces
  the relief while shown.
- **Photo renderer**: at each hit the normal map bends the shading
  normal in the triangle's tangent frame (from its texture coordinates,
  Lengyel), both sides of the cloth; the map's roughness scales the
  surface's. No mip-maps: the samples of a pixel average the threads.
  The denoiser is guided by the bent normal, so it keeps the threads
  sharp up close instead of blurring them away (from afar the samples'
  normals average out and it filters as before).
- **glTF export**: a second set of texture coordinates (`TEXCOORD_1`,
  in repeats of the relief along the grain) on each piece, the normal
  map (`normalTexture`, `scale` = strength) and a metallic-roughness
  image (`metallicRoughnessTexture`, roughness in green) on it, with
  `roughnessFactor` as above; the built-ins as PNG, the user's images as
  given. No tangents are written (glTF readers compute them, MikkTSpace).
  A relief of strength 0 is left out.
- Not in: the board, the OBJ export (MTL has no standard normal map),
  the game-ready export (its normal maps already hold the wrinkles at
  the atlas's resolution, coarser than a thread).

### Commands
- `garment.set_relief` (`garment`, `relief`: `{"weave": "twill"}` or
  `{"images": {"normal": "textures/linen_n.png", "roughness":
  "textures/linen_r.png"}}` (at least one), optional `width_mm`,
  `height_mm`, `strength`): sets the garment's own relief. The repeat
  defaults to the weave's own; images need `width_mm`. One undo step;
  merges while the same garment's repeat or strength is dragged.
- `garment.remove_relief`: back to the fabric's own.
- `project.summary` lists each garment's relief (its own or the
  fabric's, said which).
- Errors: `invalid.range` (repeat, strength), `invalid.format` (a
  path outside the project or not PNG/JPEG), `invalid.empty` (no image,
  or images without `width_mm`).

## UX
- In the garment's card of the inspector, under **Print**, a
  **Relief** row: Fabric's (the weave named), the four weaves, None
  (strength 0) and **Images…** (a file dialog for the normal map, then
  an optional one for the roughness map).
- With a relief other than None: its strength (a slider, 0–200 %); with
  images, the repeat's width (the print's at first, else 10 cm).

## Acceptance criteria
- Schema v31 adds the relief (migration from v30, golden file v31).
- `garment.set_relief` and `garment.remove_relief` round-trip apply →
  undo → redo; invalid repeats, strengths and paths are refused with
  their codes.
- The built-in weaves tile without a seam (opposite edges' normals
  continue), their normals are unit and the twill's ribs run at the
  weave's diagonal.
- Texture coordinates of the relief follow every piece's grainline and
  one repeat measures the relief's height on the pattern.
- A close-up headless 3D render of a denim garment differs with and
  without relief (the ribs show); the same for a photo; a silk garment
  has a brighter specular highlight than cotton in the 3D view.
- The glTF export carries `TEXCOORD_1`, a normal and a
  metallic-roughness texture per garment with a relief, and validates
  (Khronos validator, when available).
