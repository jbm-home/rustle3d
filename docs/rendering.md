# Rendering

Status: living document, last updated 2026-12-18 (skin, hair and
eyes in the 3D view).

How `r3d-render` draws, and where each algorithm comes from. Read it
before touching `crates/r3d-render/src/photo` or its shaders. Every
algorithm comes from a published paper or an open specification; the
implementing code cites it too.

## 1. Three tiers, one renderer

| Tier | Code | Use |
|---|---|---|
| Board | `board.rs`, `board.wgsl` | The 2D pattern (app, `render_board`). |
| Interactive 3D | `view3d.rs`, `view3d.wgsl` | The 3D view and `render_3d`: raster, studio-like lights, a sheen term, MSAA. |
| Photo | `photo/`, `photo_*.wgsl` | Path-traced studio images: the app's Photo button, `render_photo`, `r3d render --view photo`, and the turntable video (spec 89), which aims the same tracer again for each picture. |

All three render offscreen too (PNG for the CLI and MCP) with the same
code as the app. A fabric's look comes from `r3d_core::Fabric::look`,
shared by the three tiers and the glTF export.

**Fit maps** (M24, spec 24) are drawn by the interactive tier: a mesh may
carry one colour per vertex (`Mesh::colors`), used instead of the
material's base colour, with the same lighting so folds stay readable
(no sheen over them). The colours come from `fitmap::color`, the viridis
scale (van der Walt & Smith 2015, CC0; its lightness rises steadily, so
it reads in grey and for colour-blind viewers: Nuñez et al. 2018), nine
stops linear in between; 0 is loose (dark violet), 1 tight (yellow).
What a level means (strain 0–20 %, gap 50–0 mm) is
`r3d_commands::fit::FitMap`. Headless renders paint the scale as a bar
at the right edge (`fitmap::paint_legend`); the app draws its own legend
with the same stops.

**Images on a piece** (M81, spec 66): `Draw::overlays` and
`Cloth::overlays` lay images over a surface, each with an affine map from
the mesh's print coordinates to the image. The 3D view draws the surface
again at its own depth (`@invariant` positions, `LessEqual`), blended,
front faces only; photos mix them into the base colour at the hit, on the
outside, and a sheer cloth lets no ray through them. Their transparent
pixels take the colour of the nearest opaque ones, so that filtering
leaves no dark fringe (`Texture::for_placing`).

**Prints** (M21, spec 25): a garment's print is a texture over the
cloth, at texture coordinates computed from the pattern
(`r3d_core::UvFrame`: the piece's position in mm projected on the
print's frame turned to its grainline, in repeats, so every piece shows
the print at its real size along its own grain). The interactive tier
samples it (`Mesh::uvs`, `Draw::print`; `print.rs` uploads each print
once with a mip-map pyramid built on the CPU in linear light, Williams
1983, read through a repeating trilinear sampler with 8× anisotropy)
and multiplies the material's base by it; the base is white for a
printed material and the sheen takes the print's average colour
(`Material::printed`). The board fills each piece with its print the
same way. Built-in prints (stripes, gingham, dots, twill) are drawn by
`r3d_core::print::builtin` in the garment's colour; images are decoded
by `r3d_io::texture` (PNG; JPEG with `zune-jpeg`) and scaled down by
halving to at most 2048 pixels a side.

**Reliefs** (M43, spec 40): every cloth carries a relief map (the
garment's own or its fabric's weave) at a second set of texture
coordinates (`Mesh::relief_uvs`, `Draw::relief`): `r3d_core::UvFrame`
along the grain only, in repeats of the relief. The map holds the
tangent-space normal in RGB (glTF's encoding, green toward the image's
top) and the roughness as a share of the fabric's (or, for the user's
roughness map, the roughness itself) in alpha. Built-in weaves are
drawn by `r3d_core::relief::weave` as height fields of round threads
(cosine profiles across, eased over and under at each crossing, 16
pixels a thread, 4 × 4 samples a pixel), their slopes at the threads'
real proportions, so a repeat scaled evenly keeps its look. The
interactive tier:
- keeps the map in a second `PrintCache` whose mip levels average the
  bytes as they are (`Texture::halved_raw`): averaged normals get
  shorter where the threads spread;
- bends the normal in the frame the screen-space derivatives of the
  position and the relief's coordinates give (Schüler, "Normal Mapping
  without Precomputed Tangents", ShaderX5, 2006), turned inward with
  the normal on a cloth seen from behind;
- adds a GGX specular lobe from the key light (Walter et al. 2007,
  separable Smith, Schlick's Fresnel with F0 = 0.04 times the fabric's
  specular strength, as the photo's), the key's irradiance 1.25π like
  its diffuse, so a satin shines and cotton barely does; trims, lines
  and the dress-form avatar stay matte (`Material::matte`); skin,
  eyes and hair have their own shading (below); underwear (spec 58) is
  painted into the skin image (`r3d_avatar::underwear`) and lit as the
  skin;
- widens that lobe where the averaged normal is short, by Toksvig's
  factor (Toksvig, "Mipmapping Normal Maps", JGT 2005): with the
  Blinn-Phong exponent `s = 2/α² − 2` matching the GGX α, `f = |n̄| /
  (|n̄| + s(1 − |n̄|))` and `α'² = 2 / (f s + 2)`. Far away, the threads
  fade into a slightly more matte fabric instead of flickering.

**The body in a skin tone** (`Material::shading`; the dress form and the
cloth keep the cloth's shading and show no cast shadow):
- **Shadows** of the key light: the opaque surfaces' depths seen from the
  light in a 2048² map fitted to the scene (about 1 mm a texel on an
  adult), hair cut out along its strands, sheer cloth left out; read with
  percentage-closer filtering (Reeves, Salesin and Cook, SIGGRAPH 1987),
  16 taps on a Vogel spiral of 9 mm. The map is drawn only when such a
  body is shown.
- **Skin**: each channel's diffuse wraps past the terminator, red the
  farthest (Green, "Real-Time Approximations to Subsurface Scattering",
  GPU Gems, 2004), and the shadows' edges are tinted the same way; two
  GGX lobes (roughness 0.65 and a sharper one for 15 %, F0 = 0.028:
  d'Eon and Luebke, GPU Gems 3, 2007).
- **Hair**: two highlights across the strands, which run along the
  image's `v`, the second in the hair's colour (Kajiya and Kay 1989;
  Scheuermann, SIGGRAPH 2004 sketches). The alpha, sharpened to an edge
  one pixel wide, sets the samples covered (alpha to coverage) and grows
  with the mip level, so thin strands and eyebrows do not vanish from
  afar (Golus, "Anti-aliased Alpha Test", 2017).
- **Eyes**: a sharp lobe of the key and the fill lights, for the catch
  lights.

**Finish** (`FabricLook::coat`: the leathers but suede, spec 87): no fibres,
so no sheen; its smooth surface mirrors the room. The photo's specular lobe
meets the studio by itself; the 3D view adds the fill and the rim lights'
lobes and the backdrop seen along the mirrored ray, blurred by the roughness,
with Schlick's Fresnel.

**Pile** (`FabricLook::pile`: velvet, corduroy, suede): the fibres' sheen is the
photo's, the "Charlie" distribution (Estevez and Kulla 2017) with the
visibility of Neubelt and Pettineo 2013, for the key, the fill and the
rim lights, and the ground is dimmed where seen face on: dark in front,
light along the folds. It shines nearly in its own colour (`sheen_lift`
0.2 of the way to white, 0.6 for other cloth; photos and glTF too), and
widens where a pixel covers several ribs of the relief. The way the pile lies (its nap) is not drawn: a
piece cut upside down looks the same.

## 2. The photo renderer

`PhotoRenderer` takes a `PhotoScene` (the garment's pieces with their
`Surface`, the avatar), a camera (`OrbitCamera`) and `Settings`
(samples, bounces, lighting, denoising). It adds the studio, builds the
hierarchy and uploads everything; then each `sample` call adds one sample
per pixel per dispatch, and `resolve` denoises and tone-maps into an
`Rgba8Unorm` image. The app's render thread (`r3d-ffi/src/photo.rs`)
alternates batches of samples (about 40 ms of GPU time each, so the
views' frames queued behind them stay smooth) and resolves a few times a
second.

### Geometry
- **Phong tessellation** (Boubekeur and Alexa 2008, "Phong
  Tessellation"): the simulation mesh (25 mm spacing) is cut into 9
  curved triangles per triangle (the avatar into 4), lifted onto the
  surface the vertex normals describe, so silhouettes and folds are
  round. Border edges stay straight, so pieces sewn along them still
  meet. Holes of closed meshes (the avatar's eye sockets) are capped.
- **Bounding volume hierarchy** built on the CPU with the surface area
  heuristic over 16 centroid bins per axis (Wald 2007, "On fast
  Construction of SAH-based Bounding Volume Hierarchies"), at most 4
  triangles per leaf, depth ≤ 48; nodes laid out depth first. The shader
  walks it with a 64-entry stack, nearer child first; triangles are
  intersected with Möller and Trumbore (1997).
- Hardware ray queries are not used: in wgpu 30 they are an experimental
  feature enabled through an `unsafe` call, which the project denies.

### Light transport
- Unidirectional path tracing with **next event estimation** on the
  studio's rectangular soft boxes and **multiple importance sampling**
  with the power heuristic (Veach and Guibas 1995, "Optimally Combining
  Sampling Techniques for Monte Carlo Rendering"). Lights are picked in
  proportion to their power and sampled uniformly over their area.
- Russian roulette after three bounces; indirect contributions are
  clamped (a brightest channel of 10) against fireflies, a small bias.
- The camera does not see the soft boxes (they stand out of frame in a
  real studio); reflections do.
- Random numbers: a PCG hash of the pixel and the sample index
  (Jarzynski and Olano 2020, "Hash Functions for GPU Rendering"), so a
  render is deterministic.
- Shadow rays leave from the surface the vertex normals describe
  (Hanika 2021, "Hacking the Shadow Terminator", Ray Tracing Gems II), so
  coarse triangles cast no faceted terminator.

### Materials
A two-sided layered BSDF, evaluated in the shading frame (normals turned
toward the viewer; orthonormal basis of Duff et al. 2017):
- **Sheen** on top: the "Charlie" distribution (Estevez and Kulla 2017,
  "Production Friendly Microfacet Sheen BRDF") with the visibility term
  of Neubelt and Pettineo 2013, as in Khronos `KHR_materials_sheen`. The
  layers below are dimmed by `1 − max(sheen) · E(μ, α)`, the sheen's
  directional albedo, tabulated at start-up (32 × 32) by numerical
  integration.
- **Specular**: GGX microfacets (Walter et al. 2007, "Microfacet Models
  for Refraction through Rough Surfaces") with the separable Smith
  shadowing and Schlick's Fresnel (F0 = 0.04, scaled by the fabric's
  specular strength), sampled from the distribution of visible normals
  (Heitz 2018, "Sampling the GGX Distribution of Visible Normals").
- **Diffuse reflection** and **diffuse transmission** (Lambertian), split
  by the fabric's translucency: thin cotton and silk glow against the
  light, denim does not.
- **Hair**, in place of the GGX lobe: two highlights leaning opposite ways
  along the strands (the image's `v`), as in the 3D view (Kajiya and Kay
  1989; Scheuermann 2004): the first white (4.6 %, a fibre's surface), the
  second in the hair's colour. Each is an anisotropic GGX lobe (Heitz
  2018), smooth along the strand (α 0.12 and 0.22) and rough across it
  (0.7), without Fresnel's rise at grazing angles: a flat card stands for
  round fibres, and the rise drew a white edge under a rim light. The
  diffuse light loses what they reflect.
- Lobes are picked by their expected contribution; the density used for
  MIS is the mixture's.

| Fabric | Sheen | Sheen roughness | Roughness | Specular | Translucency |
|---|---|---|---|---|---|
| Cotton | 0.6 | 0.6 | 0.85 | 0.25 | 0.2 |
| Denim | 0.3 | 0.7 | 0.9 | 0.2 | 0.03 |
| Jersey | 0.5 | 0.5 | 0.8 | 0.25 | 0.12 |
| Silk | 1.6 | 0.3 | 0.3 | 0.9 | 0.25 |
| Wool | 0.9 | 0.9 | 0.95 | 0.1 | 0.05 |
| Tulle | 0.4 | 0.5 | 0.7 | 0.2 | 0.3 |
| Stiff net | 0.3 | 0.5 | 0.75 | 0.2 | 0.25 |
| Organza | 1.2 | 0.3 | 0.35 | 0.7 | 0.3 |
| Satin | 1.3 | 0.3 | 0.42 | 0.75 | 0.08 |
| Taffeta | 1.1 | 0.35 | 0.42 | 0.7 | 0.08 |
| Brocade | 0.9 | 0.45 | 0.5 | 0.55 | 0.02 |
| Linen | 0.4 | 0.7 | 0.9 | 0.15 | 0.2 |
| Viscose | 0.5 | 0.5 | 0.7 | 0.3 | 0.15 |
| Gabardine | 0.4 | 0.6 | 0.8 | 0.25 | 0.05 |
| Sweatshirting | 0.7 | 0.8 | 0.95 | 0.1 | 0.04 |
| Stretch knit | 0.6 | 0.4 | 0.6 | 0.35 | 0.04 |
| Chiffon | 0.5 | 0.45 | 0.6 | 0.3 | 0.3 |
| Crepe | 0.4 | 0.6 | 0.9 | 0.1 | 0.1 |
| Corduroy | 1.0 | 0.6 | 0.95 | 0.1 | 0.02 |
| Velvet | 1.6 | 0.6 | 0.95 | 0.05 | 0.02 |
| Lace | 0.4 | 0.5 | 0.75 | 0.2 | 0.2 |
| Lambskin | 0 | – | 0.5 | 0.7 | 0 |
| Cowhide | 0 | – | 0.45 | 0.8 | 0 |
| Suede | 0.9 | 0.75 | 1.0 | 0.05 | 0 |
| Imitation leather | 0 | – | 0.35 | 0.9 | 0 |
| Patent | 0 | – | 0.12 | 1.0 | 0 |

Sheen strength is on the 3D view's scale (1.6 = full); the photo and the
glTF export use `sheen / 1.6` times the fibres' lighter tint as the sheen
colour.

**Sheer cloth** (tulle, stiff net, organza, chiffon). `FabricLook::openness` is the share of
light passing straight between the threads, face on: 0.7, 0.6,
0.45 and 0.4, 0 for the others. At a slant the light crosses more threads: `openness^(1/|cos θ|)`
(Beer–Lambert's law).
- Photo: a ray crossing the cloth passes through with that probability
  (stochastic transparency, Enderton et al. 2010), camera and shadow rays
  alike, so sheer cloth casts a pale shadow. Camera rays draw from an
  additive sequence per pixel and triangle instead of white noise: less
  grain at few samples.
- 3D view: opaque cloth and the body first, then the sheer triangles of
  every garment sorted from far to near, blended, without writing depth.
  Triangles that cross are sorted by their centres only.
- Exports: an opacity of `1 − openness` (glTF and GLB `BLEND`, USD
  `inputs:opacity`, OBJ `d`), the same at every angle.

**Lace** (M89, spec 84) goes the same way, its openness read point by point:
its motif is a print (`Printed::openwork`) in the cloth's colour, whose alpha
is the share of light stopped. The photo reads the texel where a ray crosses
the cloth; the 3D view reads the mip-mapped print, whose averages from afar
are the whole cloth's openness. The motif `floral` (`r3d_core::lace`) is drawn
as shapes over a hexagonal net of 2 mm meshes, 52 % open; the exports carry it
as an image with alpha (glTF `BLEND`, USD `inputs:opacity`, OBJ `map_d`).

The avatar: a dress form in satin (albedo #CFCBC5, roughness 0.45,
specular 0.5), or skin (spec 51) with a soft gloss (roughness 0.55,
specular 0.35): the built-in body's skin image as its print (the
renderer's print path, `avatar::parts`), an imported body its tone
plain; the eyes wet (roughness 0.1, specular 1). No subsurface
scattering. Holes are closed only on plain bodies: the textured body is
closed already, and its image's seams are not holes. Hair, eyebrows and
eyelashes (spec 52) are cards with a soft gloss (roughness 0.4,
specular 0.4), not curved between their corners; their image's
transparent texels are cut out: a ray hitting one passes through
(`cut_out` in the trace shader, the nearest texel's alpha under 0.5),
camera and shadow rays alike. No hair-specific shading (Marschner
lobes): later if the cards look flat. Shoes (spec 81) are opaque, with a
polished gloss (roughness 0.4, specular 1) and, for some, a relief of their
own, bent as a fabric's; the backdrop's floor is at their soles.

### Studio
- A seamless backdrop: a floor curving up into a round wall (a
  cyclorama), sized to hold the camera; a dim sky above it.
- Soft boxes placed from where the camera looks (they turn with it, as a
  photographer moves them around the model), aimed at the garment's
  centre. Studio: a large key high on the left, a tall fill low on the
  right, a rim behind. Soft: three large boxes, white backdrop. Dramatic:
  one small hard key from the side and a rim, dark backdrop.

### Environments (M42, spec 35)
A latitude-longitude picture (Radiance `.hdr`, read by `r3d_io::hdr`
after Ward 1991, "Real Pixels", Graphics Gems II) can light the photo
instead of the studio (`PhotoScene::with_environment`); there are no
soft boxes and no cyclorama then.
- **Storage**: the texels as Ward's RGBE, one `u32` each, after the
  prints in the buffer shared with the sheen table (no storage binding
  is free), decoded in the shader and read bilinearly; pictures wider
  than 4096 are halved first. Seen by the camera directly (`backdrop`),
  the texels are blended by a cubic B-spline (Sigg and Hadwiger 2005,
  "Fast Third-Order Texture Filtering", GPU Gems 2) on their tonemapped
  values `c / (1 + luminance)` (Karis 2013, "Tone Mapping"): blended
  linearly, a neon tube's edge showed the picture's grid as steps. The
  light on the scene is read as before. The picture's centre looks along −z of
  its own frame, which turns about the vertical with the camera (at
  turn 0 the centre is behind the subject) plus the user's turn.
- **Exposure**: scaled so the mean luminance over the sphere is 0.8
  (computed once per picture), times the user's brightness. The turn
  and brightness are photo settings (`Settings::turn_deg`,
  `Settings::brightness`) and apply to the studio's soft boxes and sky
  as well.
- **Importance sampling** (Pharr, Jakob and Humphreys, *Physically Based
  Rendering*, 3rd ed., §13.6.7 and §14.2.4): a piecewise-constant 2D
  distribution over at most 1024 × 512 cells, each the mean luminance
  of its texels times sin θ; a marginal CDF over the rows and a
  conditional CDF per row, searched by bisection; the density of a
  direction is `p(u, v) / (2π² sin θ)`. Next event estimation samples
  it at every hit, and a BSDF ray that escapes is weighted against it
  with the power heuristic (MIS as above).
- **Ground-projected place** (M42b): camera rays look the picture up
  from a point 1.6 m above the subject, where they leave a dome centred
  there that meets the floor at the place's size (1–100 m from the
  subject, the user's), or where they reach the floor inside it. The subject stands on the picture's ground
  and its walls stand up at the place's size; an infinite floor
  flattened the whole lower half of the picture onto the ground. The
  radius grows to keep the camera 0.5 m inside. Light reaching the
  scene still comes from the picture as from infinitely far.
- **Shadow catcher**: an invisible floor at the feet that camera rays
  alone see, within the dome. It shows the picture's ground as above, times the
  share of the floor's light the scene leaves: one environment sample
  per pixel, `L(ω) cos θ V(ω) / p(ω)`, divided by the floor's
  unoccluded irradiance computed on the CPU. The denoiser takes the
  ground's colour as the albedo, so only the shadow is filtered and the
  picture stays sharp; the same holds for the background.

### Aiming again (M42b, the photo scene)
A `PhotoRenderer` keeps its geometry, hierarchy, pipelines and scene
buffers while the camera, the turn, the brightness (`aim`) or the size
(`resize`, new per-pixel buffers only) change; both restart the
accumulation (the first sample overwrites the sums). The parameters
that follow the camera (inverse view-projection, eye, soft boxes, sky,
the environment's turn and scale) are recomputed on the CPU; the result
is bit-identical to a renderer made there from the start (test). The
studio's backdrop is built around the camera, so `aim` refuses a camera
within 0.5 m of its wall or above it, and the scene is built again.
The app's live preview (`r3d-ffi`, `photo.rs`) refines at half the size
a side while changes come and at full size 0.25 s after the last one,
up to 64 samples per pixel.

### Denoising and display
- Per pixel the path tracer sums the colour, the luminance squared, and
  at the first hit the albedo, depth and normal.
- The **edge-avoiding à-trous wavelet filter** (Dammertz et al. 2010) runs
  five passes (taps 1, 2, 4, 8, 16 pixels apart, a 5 × 5 B3-spline
  kernel) on the light reaching the surface (colour divided by albedo, so
  the fabric's colour and edges stay sharp), stopping at edges of normal,
  depth and luminance; the luminance tolerance follows the variance of
  the mean, blurred over 3 × 3 pixels, as in the spatial part of SVGF
  (Schied et al. 2017). More samples, less blur.
- **Khronos PBR Neutral** tone mapping (2024), made for product images
  (colours under neutral light come out as specified), then the sRGB
  transfer function.

### Limits
- Accumulation buffers are one `vec4<f32>` per pixel each, within the
  128 MiB binding every GPU guarantees: at most 8.4 megapixels (3840 ×
  2160) and 4096 pixels a side.
- The cloth is a single surface, printed alike on both sides; its
  highlights are round (no anisotropic lobe along a satin's floats).
- Environments: the floor shows no light bounced off the garment; the
  picture's own objects on the ground are flattened onto the floor.

### Prints
A printed surface (`Cloth::print`) carries texture coordinates on its
triangles (interpolated flat through the Phong tessellation) and the
index of its print. At a hit the albedo is the print's colour there:
bilinear, repeating, decoded from sRGB, read from one storage buffer
that holds the sheen table, every print's texels and the environment
(one `u32` per texel; WebGPU guarantees eight storage buffers per stage
and the passes use most of them).
No mip-maps: the samples a pixel takes average the print as they
accumulate. The denoiser is guided by this albedo, so the print stays
sharp after filtering. The sheen keeps the tint of the print's average
colour.

### Reliefs
A surface with a relief (spec 40) reads its map from the same buffer as
the prints (the images' table holds both; reliefs decoded as data, not
sRGB), at the relief's coordinates carried by each triangle corner
(`GpuTriangle::uv`: print in xy, relief in zw). At a hit the map's
vector bends the shading normal in the triangle's tangent frame, the
derivatives of its position along the relief's `u` and `v` (Lengyel,
*Mathematics for 3D Game Programming and Computer Graphics*, §6.8),
made orthogonal to the normal; on a cloth seen from behind the bumps
turn inward. A bent normal facing away from the viewer is dropped for
the unbent one. The map's alpha times the surface's factor is the GGX
roughness there. The denoiser is guided by the bent normal: guided by
the smooth one, its edge-stopping let it blur the threads away at close
range; from afar the bent normals of a pixel's samples average out and
it filters as before.

## 3. Baked maps for game exports (M15)
The game-ready export (spec 15, `r3d_commands::game`) draws nothing on
the GPU: its images are baked on the CPU by `r3d_geom::bake`.
- **Atlas.** Each garment's pieces are laid flat as on the pattern (one
  scale, upright, along the grain) in rows in the unit square, with a
  gap; these are the meshes' only texture coordinates.
- **Levels of detail** (`r3d_geom::decimate`): quadric error metrics
  (Garland & Heckbert, SIGGRAPH 1997) with half-edge collapses onto
  existing vertices ("subset placement"), so every level keeps the full
  mesh's atlas coordinates; border vertices never move and no collapse
  may turn a triangle over in 3D or in the atlas (or break the link
  condition, Dey et al. 1999).
- **Tangents** (`bake::tangents`): per triangle the derivatives of the
  position along `u` and `v` (Lengyel's method), summed per vertex,
  orthogonalised against the normal; `w` makes `(normal × tangent) · w`
  point towards −`v`, the image's up, which is glTF's convention for the
  normal map's green channel (Mikkelsen 2008 for the frame renderers
  rebuild).
- **Normal maps** (`bake::bake_normals`): appearance-preserving
  simplification (Cohen, Olano & Manocha, SIGGRAPH 1998). The full mesh
  and the level share the atlas, so no rays are cast: both are
  rasterised in the atlas, and at each texel the full mesh's
  interpolated normal is written in the level's interpolated tangent
  frame. Texels outside the pieces are grown from their neighbours
  (8 texels), then flat (128, 128, 255). The same input gives the same
  bytes.
- **Base colour** (`bake::bake_colour`): a print is sampled (bilinear,
  repeating) at each texel's print coordinates, so engines need one
  texture and one set of coordinates.

## 4. Tests
`crates/r3d-render/tests/photo.rs` (skipped on machines without any GPU
adapter; a software Vulkan driver such as lavapipe is enough): a photo in each lighting, the same photo twice is
identical, more samples and the denoiser smooth the image at the same
mean brightness, progressive sample counting, oversized photos refused,
a photo in each built-in environment, a whole turn of the environment
changing nothing, white hair giving back no more light than it gets, and the floor's shadow under a plate in an even sky.
`photo::environment`'s unit tests check the densities (1 / 4π for an
even sky, integrating to 1 with a sun) and the RGBE encoding.
Unit tests cover the hierarchy (every triangle in one leaf; walking it
finds the brute-force closest hit), tessellation, hole capping, the
studio and the sheen table. `render.rs` and `photo.rs` also render a denim
skirt close up with and without its twill (the relief must shade the
cloth pixel to pixel at the same brightness) and a silk and a cotton
skirt with and without their specular lobe (silk must gain much more);
`r3d_core::relief`'s unit tests check that the weaves tile without a
seam, their normals face out, the twill's ribs run on the diagonal and
crowns are smoother than gaps. Set `R3D_RENDER_OUT` to keep the images.
