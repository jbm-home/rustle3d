//! Photorealistic rendering: a progressive path tracer in wgpu compute
//! shaders, its denoiser and its tone mapping. See `docs/rendering.md`.
//!
//! - Light transport: unidirectional path tracing with next event
//!   estimation on the studio's soft boxes, combined with BSDF sampling by
//!   multiple importance sampling (Veach and Guibas 1995, "Optimally
//!   Combining Sampling Techniques for Monte Carlo Rendering"), and Russian
//!   roulette after a few bounces.
//! - Geometry: Phong-tessellated triangles ([`tessellate`]) in a bounding
//!   volume hierarchy built on the CPU ([`bvh`]) and walked in the shader.
//!   Hardware ray queries are still an unsafe, experimental wgpu feature,
//!   so they wait.
//! - Fabric: a two-sided layered BSDF — Lambertian reflection and diffuse
//!   transmission (translucency of a thin layer), a GGX specular lobe
//!   (Walter et al. 2007, "Microfacet Models for Refraction through Rough
//!   Surfaces", sampled with Heitz 2018, "Sampling the GGX Distribution of
//!   Visible Normals"), and a sheen on top ([`sheen`]).
//! - Hair: two highlights along the strands (Kajiya and Kay 1989;
//!   Scheuermann, SIGGRAPH 2004 sketches), each an anisotropic GGX lobe,
//!   over a Lambertian reflection.
//! - Shading normals: shadow rays leave from the surface the vertex
//!   normals describe (Hanika 2021, "Hacking the Shadow Terminator", Ray
//!   Tracing Gems II), so coarse cloth has no jagged terminator.
//! - Prints (spec 25): the cloth's albedo is read from its print at the
//!   hit's texture coordinates (bilinear, repeating, sRGB decoded), from
//!   one storage buffer holding every print's texels.
//! - Environment lighting (spec 35): a latitude-longitude picture lights
//!   the photo instead of the studio, sampled by importance and combined
//!   with the BSDF's samples by MIS ([`environment`]); an invisible floor
//!   catches the shadows: camera rays that reach it see the environment
//!   behind, dimmed by the fraction of the floor's light that the scene
//!   hides (one sample of the environment per pixel, divided by the
//!   floor's unoccluded irradiance).
//! - Denoising: an edge-avoiding à-trous wavelet filter (Dammertz et al.
//!   2010) guided by normals, depth and the luminance variance, as in the
//!   spatial part of SVGF (Schied et al. 2017), on the light reaching the
//!   surface (colour divided by albedo), so the fabric's colour stays sharp.
//! - Tone mapping: Khronos PBR Neutral (2024), made for product images:
//!   colours under neutral light come out as specified.

mod bvh;
mod environment;
mod sheen;
mod studio;
mod tessellate;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::camera::OrbitCamera;
use crate::gpu::{Gpu, RenderError};
use crate::mesh::Mesh;
use crate::offscreen;
use crate::print::{Overlay, Printed, ReliefMap};
use r3d_core::Fabric;

pub use environment::Environment;

/// The brightness factor's range (as `r3d_core::photo::BRIGHTNESS`).
pub const BRIGHTNESS: std::ops::RangeInclusive<f32> = 0.05..=20.0;

/// How long to refine: samples per pixel and light bounces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// A first look in seconds.
    Quick,
    /// Clean enough to show.
    #[default]
    Good,
    /// For print and close-ups.
    Best,
}

/// The studio setup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lighting {
    /// A key, a fill and a rim light on a light grey backdrop.
    #[default]
    Studio,
    /// Large soft boxes on a white backdrop, few shadows.
    Soft,
    /// One hard key and a rim on a dark backdrop.
    Dramatic,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Quick, Quality::Good, Quality::Best];

    pub const fn name(self) -> &'static str {
        match self {
            Quality::Quick => "quick",
            Quality::Good => "good",
            Quality::Best => "best",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.name() == name)
    }

    /// Samples per pixel.
    pub const fn samples(self) -> u32 {
        match self {
            Quality::Quick => 16,
            Quality::Good => 128,
            Quality::Best => 512,
        }
    }

    /// Light bounces after the first hit.
    pub const fn bounces(self) -> u32 {
        match self {
            Quality::Quick => 4,
            Quality::Good => 6,
            Quality::Best => 10,
        }
    }
}

impl Lighting {
    pub const ALL: [Lighting; 3] = [Lighting::Studio, Lighting::Soft, Lighting::Dramatic];

    pub const fn name(self) -> &'static str {
        match self {
            Lighting::Studio => "studio",
            Lighting::Soft => "soft",
            Lighting::Dramatic => "dramatic",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }
}

/// Most samples and bounces a render may ask for.
pub const MAX_SAMPLES: u32 = 16384;
pub const MAX_BOUNCES: u32 = 32;
/// Most pixels in a photo (3840 × 2160 fits): each per-pixel buffer
/// stays within the GPU's guaranteed 128 MiB binding.
pub const MAX_PIXELS: u64 = 1 << 23;
/// Longest side of a photo.
pub const MAX_SIDE: u32 = 4096;

/// What to render and how long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub samples: u32,
    pub bounces: u32,
    pub lighting: Lighting,
    pub denoise: bool,
    /// Turn of the light around the subject (degrees, counter-clockwise
    /// seen from above): the studio's soft boxes or the environment.
    pub turn_deg: f32,
    /// Factor on the light (see [`BRIGHTNESS`]).
    pub brightness: f32,
    /// How far an environment's walls stand from the subject at floor
    /// level (m, see [`PLACE_SIZE`]): its floor ends there and the rest
    /// of the picture stands on a dome.
    pub place_size_m: f32,
}

/// The place's size range (as `r3d_core::photo::PLACE_SIZE_M`) and its
/// usual value (a room).
pub const PLACE_SIZE: std::ops::RangeInclusive<f32> = 1.0..=100.0;
pub const PLACE_SIZE_DEFAULT: f32 = 3.0;

impl Settings {
    pub fn new(quality: Quality, lighting: Lighting) -> Self {
        Self {
            samples: quality.samples(),
            bounces: quality.bounces(),
            lighting,
            denoise: true,
            turn_deg: 0.0,
            brightness: 1.0,
            place_size_m: PLACE_SIZE_DEFAULT,
        }
    }
}

/// How a surface reflects light (linear RGB, values in 0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub albedo: [f32; 3],
    /// Colour of the sheen (black: none).
    pub sheen: [f32; 3],
    pub sheen_roughness: f32,
    pub roughness: f32,
    pub specular: f32,
    pub translucency: f32,
    /// Strands drawn on cards (hair): rays pass through the print's
    /// transparent texels, and the gloss runs along the strands, which
    /// follow the print's `v`; `roughness` does not count.
    pub cutout: bool,
    /// Share of the rays that pass straight between a sheer cloth's
    /// threads, face on (0: opaque); a lace's print says it point by
    /// point instead.
    pub openness: f32,
}

/// sRGB channel (0..1) to linear.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_rgb(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| linear(((rgb >> s) & 0xFF) as f32 / 255.0))
}

impl Surface {
    /// A fabric's look in `color` (`#RRGGBB`), or its usual colour. The
    /// sheen takes the fibres' lighter tint, its strength scaled so silk's
    /// is full (as in the glTF export).
    pub fn fabric(fabric: Fabric, color: Option<&str>) -> Self {
        let look = fabric.look();
        let rgb = color
            .and_then(|c| c.strip_prefix('#'))
            .filter(|d| d.len() == 6)
            .and_then(|d| u32::from_str_radix(d, 16).ok())
            .unwrap_or(look.rgb);
        let albedo = linear_rgb(rgb);
        let strength = (look.sheen / 1.6).min(1.0);
        Self {
            albedo,
            sheen: albedo.map(|c| (c + (1.0 - c) * look.sheen_lift) * strength),
            sheen_roughness: look.sheen_roughness,
            roughness: look.roughness,
            specular: look.specular,
            translucency: look.translucency,
            cutout: false,
            openness: look.openness,
        }
    }

    /// A trim or a thread: a plain matte surface of `base` (sRGB, as the
    /// 3D view's materials).
    pub fn plain(base: crate::theme::Rgba) -> Self {
        Self {
            albedo: [base[0], base[1], base[2]].map(linear),
            sheen: [0.0; 3],
            sheen_roughness: 0.5,
            roughness: 0.6,
            specular: 0.3,
            translucency: 0.0,
            cutout: false,
            openness: 0.0,
        }
    }

    /// The avatar: a dress form with a satin finish, or skin, its tone
    /// with a soft gloss.
    pub fn avatar(skin: r3d_core::Skin) -> Self {
        match skin.rgb() {
            None => Self {
                albedo: linear_rgb(0xCFCBC5),
                sheen: [0.0; 3],
                sheen_roughness: 0.5,
                roughness: 0.45,
                specular: 0.5,
                translucency: 0.0,
                cutout: false,
                openness: 0.0,
            },
            Some(rgb) => Self {
                albedo: linear_rgb(rgb),
                sheen: [0.0; 3],
                sheen_roughness: 0.5,
                roughness: 0.55,
                specular: 0.35,
                translucency: 0.0,
                cutout: false,
                openness: 0.0,
            },
        }
    }

    fn backdrop(albedo: Vec3) -> Self {
        Self {
            albedo: albedo.to_array(),
            sheen: [0.0; 3],
            sheen_roughness: 0.5,
            roughness: 1.0,
            specular: 0.0,
            translucency: 0.0,
            cutout: false,
            openness: 0.0,
        }
    }
}

/// Cuts per triangle edge for the cloth and the avatar (see
/// [`tessellate`]): the cloth's mesh is coarse, the avatar's finer.
const CLOTH_LEVEL: u32 = 3;
const BODY_LEVEL: u32 = 2;

/// One piece of cloth in a photo: its mesh (with texture coordinates
/// when it has a print, a relief or overlays), its surface, its print and
/// relief, and the images laid over it, from the bottom one to the top
/// one.
#[derive(Clone, Copy, Debug)]
pub struct Cloth<'a> {
    pub mesh: &'a Mesh,
    pub surface: Surface,
    pub print: Option<Printed<'a>>,
    pub relief: Option<ReliefMap<'a>>,
    pub overlays: &'a [Overlay],
}

/// A surface's relief in the scene: its map (index into the images) and
/// how it applies.
#[derive(Clone, Copy, Debug)]
struct SurfaceRelief {
    surface: u32,
    image: usize,
    strength: f32,
    roughness: f32,
}

/// An image over a surface: which one (index into the images) and where
/// it lies ([`Overlay::map`]).
#[derive(Clone, Copy, Debug)]
struct SurfaceOverlay {
    surface: u32,
    image: usize,
    map: [[f32; 3]; 2],
}

/// What a photo shows: surfaces as triangles, before the studio is added.
#[derive(Clone, Debug)]
pub struct PhotoScene {
    triangles: Vec<tessellate::Corners>,
    /// Surface index of each triangle (into `surfaces`).
    surface_of: Vec<u32>,
    surfaces: Vec<Surface>,
    /// The print of each surface that has one (by surface index), and
    /// the pixels of the prints and reliefs.
    print_of: Vec<(u32, usize)>,
    /// The surfaces whose print is a lace's motif.
    openwork: Vec<u32>,
    relief_of: Vec<SurfaceRelief>,
    /// Surface by surface.
    overlays: Vec<SurfaceOverlay>,
    images: Vec<(u64, r3d_core::Texture)>,
    /// The light around, instead of the studio.
    environment: Option<Environment>,
    /// The height of the floor (m), lower than 0 under shoes.
    floor: f32,
}

impl Default for PhotoScene {
    /// An empty studio.
    fn default() -> Self {
        Self::new(&[], &[], &[])
    }
}

impl PhotoScene {
    /// The garment's pieces with their surfaces, its trims and stitches
    /// (`extras`, drawn as they are), on the avatar (its parts). The coarse
    /// simulation meshes are cut into curved triangles; meshes without
    /// normals get them computed.
    pub fn new(
        cloth: &[Cloth<'_>],
        extras: &[(&Mesh, Surface)],
        avatar: &[crate::avatar::Part],
    ) -> Self {
        let mut scene = Self {
            triangles: Vec::new(),
            surface_of: Vec::new(),
            // Slot 0 is the backdrop, set per lighting.
            surfaces: vec![Surface::backdrop(Vec3::ONE)],
            print_of: Vec::new(),
            openwork: Vec::new(),
            relief_of: Vec::new(),
            overlays: Vec::new(),
            images: Vec::new(),
            environment: None,
            floor: crate::avatar::floor(avatar),
        };
        for part in avatar {
            match &part.image {
                // A body's holes are closed; a textured one has none, only
                // the image's seams.
                None => scene.add(&tessellate::closed(&part.mesh), part.surface(), BODY_LEVEL),
                Some((key, texture)) => {
                    if part.mesh.uvs.len() == part.mesh.positions.len() {
                        let at = scene.image(*key, texture);
                        scene.print_of.push((scene.surfaces.len() as u32, at));
                    }
                    if let Some(r) = part.relief_map() {
                        scene.bump(&r);
                    }
                    // Hair cards are flat: not curved between their
                    // corners.
                    let level = match part.kind {
                        crate::avatar::Kind::Hair => 0,
                        _ => BODY_LEVEL,
                    };
                    scene.add(&part.mesh, part.surface(), level);
                }
            }
        }
        for c in cloth {
            let printed = c
                .print
                .filter(|_| c.mesh.uvs.len() == c.mesh.positions.len());
            if let Some(p) = printed {
                let at = scene.image(p.key, p.texture);
                scene.print_of.push((scene.surfaces.len() as u32, at));
                if p.openwork {
                    scene.openwork.push(scene.surfaces.len() as u32);
                }
            }
            let relief = c
                .relief
                .filter(|_| c.mesh.relief_uvs.len() == c.mesh.positions.len());
            if let Some(r) = relief {
                scene.bump(&r);
            }
            if c.mesh.uvs.len() == c.mesh.positions.len() {
                for o in c.overlays {
                    let image = scene.image(o.key, &o.texture);
                    scene.overlays.push(SurfaceOverlay {
                        surface: scene.surfaces.len() as u32,
                        image,
                        map: o.map,
                    });
                }
            }
            scene.add(c.mesh, c.surface, CLOTH_LEVEL);
        }
        for (mesh, surface) in extras {
            scene.add(mesh, *surface, 0);
        }
        scene
    }

    /// Gives the next surface the relief `r`.
    fn bump(&mut self, r: &ReliefMap<'_>) {
        let image = self.image(r.key, r.texture);
        self.relief_of.push(SurfaceRelief {
            surface: self.surfaces.len() as u32,
            image,
            strength: r.strength,
            roughness: r.roughness,
        });
    }

    /// The index of the image `key` among the scene's, added if new.
    fn image(&mut self, key: u64, texture: &r3d_core::Texture) -> usize {
        match self.images.iter().position(|(k, _)| *k == key) {
            Some(at) => at,
            None => {
                self.images.push((key, texture.clone()));
                self.images.len() - 1
            }
        }
    }

    fn add(&mut self, mesh: &Mesh, surface: Surface, level: u32) {
        let with_normals;
        let mesh = if mesh.normals.len() == mesh.positions.len() {
            mesh
        } else {
            let mut m = mesh.clone();
            m.recompute_normals();
            with_normals = m;
            &with_normals
        };
        let index = self.surfaces.len() as u32;
        self.surfaces.push(surface);
        let tris = tessellate::tessellate(mesh, level);
        self.surface_of
            .extend(std::iter::repeat_n(index, tris.len()));
        self.triangles.extend(tris);
    }

    /// Light the scene by `environment` instead of the studio (spec 35):
    /// it shows behind, and a floor at the feet catches the shadows.
    pub fn with_environment(mut self, environment: Environment) -> Self {
        self.environment = Some(environment);
        self
    }

    /// Number of triangles (without the backdrop).
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Corners of the box around everything in the scene.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut points = self.triangles.iter().flat_map(|(p, _, _)| p.iter());
        let first = *points.next()?;
        Some(points.fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuTriangle {
    /// Corner positions; `p[0].w` holds the surface index.
    p: [[f32; 4]; 3],
    n: [[f32; 4]; 3],
    /// Texture coordinates of each corner: on the print (xy), on the
    /// relief (zw).
    uv: [[f32; 4]; 3],
}

/// Every image's texels in one buffer of `u32` (RGBA8; sRGB for prints,
/// data for reliefs): first the number of images, then each one's
/// offset, width and height, then the texels.
fn image_texels(images: &[(u64, r3d_core::Texture)]) -> Vec<u32> {
    let mut out = vec![images.len() as u32];
    let header = 1 + 3 * images.len();
    let mut offset = header;
    for (_, t) in images {
        out.extend([offset as u32, t.width, t.height]);
        offset += (t.width * t.height) as usize;
    }
    for (_, t) in images {
        out.extend(
            t.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u32::from_le_bytes(*p)),
        );
    }
    out
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSurface {
    /// Albedo and translucency.
    base: [f32; 4],
    /// Sheen colour and sheen roughness.
    sheen: [f32; 4],
    /// Specular roughness, specular strength, print (index + 1; 0: none),
    /// 1 to cut out the print's transparent texels, 2 when it says how
    /// open a lace is.
    spec: [f32; 4],
    /// Relief (image index + 1; 0: none), its strength, what multiplies
    /// its map's roughness; openness.
    relief: [f32; 4],
    /// Its first overlay and how many it has.
    overlays: [u32; 4],
}

impl From<&Surface> for GpuSurface {
    fn from(s: &Surface) -> Self {
        let [r, g, b] = s.albedo;
        let [sr, sg, sb] = s.sheen;
        Self {
            base: [r, g, b, s.translucency.clamp(0.0, 1.0)],
            sheen: [sr, sg, sb, s.sheen_roughness.clamp(0.0, 1.0)],
            spec: [
                s.roughness.clamp(0.0, 1.0),
                s.specular.clamp(0.0, 1.0),
                0.0,
                if s.cutout { 1.0 } else { 0.0 },
            ],
            relief: [0.0, 0.0, 0.0, s.openness.clamp(0.0, 1.0)],
            overlays: [0; 4],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct GpuLight {
    /// Corner, and area in `w`.
    corner: [f32; 4],
    edge_u: [f32; 4],
    edge_v: [f32; 4],
    /// Radiance, and the probability of picking this light in `w`.
    radiance: [f32; 4],
}

const MAX_LIGHTS: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TraceParams {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sky_top: [f32; 4],
    sky_horizon: [f32; 4],
    size: [u32; 2],
    sample_index: u32,
    bounces: u32,
    light_count: u32,
    clamp: f32,
    /// Where the overlays are in the shared buffer: 8 words each, the two
    /// rows of the map, the image (index + 1), one spare.
    overlays_at: u32,
    _pad: u32,
    lights: [GpuLight; MAX_LIGHTS],
    /// The environment: texels' offset in the shared buffer, width,
    /// height, tables' offset.
    env_at: [u32; 4],
    /// Sampling grid's columns and rows; 1 when there is an environment.
    env_grid: [u32; 4],
    /// Cosine and sine of its turn, its scale, the floor's height.
    env_turn: [f32; 4],
    /// 1 / the floor's unoccluded luminance (scaled), then where the
    /// picture was taken: x, height above the floor, z.
    env_floor: [f32; 4],
    /// The dome's radius around where the picture was taken.
    env_dome: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FilterParams {
    size: [u32; 2],
    samples: u32,
    step: u32,
    exposure: f32,
    _pad: [u32; 3],
}

/// Filter passes (steps of 1, 2, 4, 8, 16 pixels).
const FILTER_PASSES: u32 = 5;
/// Uniform slots are 256 bytes apart (dynamic offset alignment).
const SLOT: u64 = 256;
/// Brightest contribution of an indirect path, against fireflies.
const CLAMP: f32 = 10.0;
/// Workgroup side in the compute shaders.
const GROUP: u32 = 8;

/// The format of the finished image.
pub const PHOTO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// How the light stands around the subject: what aiming the camera again
/// needs.
#[derive(Clone, Copy, Debug)]
struct Stage {
    centre: Vec3,
    /// The floor's height under an environment.
    floor_y: f32,
    /// The studio backdrop's radius and height, which the camera must
    /// stay inside; `None` under an environment.
    backdrop: Option<(f32, f32)>,
    /// The environment's exposure and its floor's unoccluded luminance
    /// (unscaled).
    environment: Option<(f32, f32)>,
}

/// Closest the camera may come to the backdrop (m).
const BACKDROP_MARGIN: f32 = 0.5;

/// Pipelines, layouts and the scene's buffers: what stays when the
/// image's size changes.
struct Bindings {
    params_buffer: wgpu::Buffer,
    filter_buffer: wgpu::Buffer,
    nodes: wgpu::Buffer,
    tris: wgpu::Buffer,
    surfaces: wgpu::Buffer,
    lut: wgpu::Buffer,
    trace: wgpu::ComputePipeline,
    trace_layout: wgpu::BindGroupLayout,
    prepare: wgpu::ComputePipeline,
    atrous: wgpu::ComputePipeline,
    filter_layout: wgpu::BindGroupLayout,
    present: wgpu::RenderPipeline,
    present_layout: wgpu::BindGroupLayout,
}

/// The per-pixel buffers' bind groups and the finished image.
struct Pixels {
    trace_group: wgpu::BindGroup,
    /// Bind groups reading the ping buffer then the pong buffer.
    filter_groups: [wgpu::BindGroup; 2],
    present_groups: [wgpu::BindGroup; 2],
    image: wgpu::Texture,
}

impl Pixels {
    fn new(gpu: &Gpu, b: &Bindings, width: u32, height: u32) -> Self {
        let device = &gpu.device;
        let pixels = u64::from(width) * u64::from(height);
        let make = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                // One vec4<f32> per pixel.
                size: pixels * 16,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        // Sums over the samples: colour and luminance²; albedo and depth
        // at the first hit; its normal and whether something was hit.
        let color = make("photo colour");
        let albedo = make("photo albedo");
        let normal = make("photo normal");
        let ping = make("filter ping");
        let pong = make("filter pong");
        let trace_group = group(
            gpu,
            &b.trace_layout,
            &[
                b.params_buffer.as_entire_binding(),
                b.nodes.as_entire_binding(),
                b.tris.as_entire_binding(),
                b.surfaces.as_entire_binding(),
                b.lut.as_entire_binding(),
                color.as_entire_binding(),
                albedo.as_entire_binding(),
                normal.as_entire_binding(),
            ],
        );
        let filter_size = std::mem::size_of::<FilterParams>();
        // (src, dst): the prepare pass writes ping; passes alternate.
        let filter_groups = [(&ping, &pong), (&pong, &ping)].map(|(src, dst)| {
            group(
                gpu,
                &b.filter_layout,
                &[
                    slot(&b.filter_buffer, filter_size),
                    color.as_entire_binding(),
                    albedo.as_entire_binding(),
                    normal.as_entire_binding(),
                    src.as_entire_binding(),
                    dst.as_entire_binding(),
                ],
            )
        });
        // After an odd number of filter passes the result is in pong.
        let filtered = if FILTER_PASSES % 2 == 1 { &pong } else { &ping };
        let present_groups = [filtered, &ping].map(|src| {
            group(
                gpu,
                &b.present_layout,
                &[
                    slot(&b.filter_buffer, filter_size),
                    albedo.as_entire_binding(),
                    src.as_entire_binding(),
                ],
            )
        });
        let image = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("photo"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PHOTO_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            trace_group,
            filter_groups,
            present_groups,
            image,
        }
    }
}

/// A photo being refined: add samples, then resolve into [`Self::image`].
/// The camera, the light's turn and brightness, and the size may change
/// on the way ([`Self::aim`], [`Self::resize`]): refining starts over.
pub struct PhotoRenderer {
    width: u32,
    height: u32,
    settings: Settings,
    camera: OrbitCamera,
    stage: Stage,
    done: u32,
    params: TraceParams,
    bindings: Bindings,
    pixels: Pixels,
}

impl std::fmt::Debug for PhotoRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhotoRenderer")
            .field("size", &(self.width, self.height))
            .field("settings", &self.settings)
            .field("done", &self.done)
            .finish()
    }
}

fn storage(gpu: &Gpu, label: &str, bytes: &[u8], extra: wgpu::BufferUsages) -> wgpu::Buffer {
    // Bindings must hold at least one element of the shader's array.
    let size = (bytes.len() as u64).max(256).next_multiple_of(4);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | extra,
        mapped_at_creation: false,
    });
    if !bytes.is_empty() {
        gpu.queue.write_buffer(&buffer, 0, bytes);
    }
    buffer
}

fn layout_entry(
    binding: u32,
    ty: wgpu::BufferBindingType,
    dynamic: bool,
) -> wgpu::BindGroupLayoutEntry {
    // Writable storage is for compute shaders only.
    let visibility = if ty == WRITE {
        wgpu::ShaderStages::COMPUTE
    } else {
        wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT
    };
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    }
}

const READ: wgpu::BufferBindingType = wgpu::BufferBindingType::Storage { read_only: true };
const WRITE: wgpu::BufferBindingType = wgpu::BufferBindingType::Storage { read_only: false };
const UNIFORM: wgpu::BufferBindingType = wgpu::BufferBindingType::Uniform;

fn group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry<'_>> = resources
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("photo"),
        layout,
        entries: &entries,
    })
}

fn slot(buffer: &wgpu::Buffer, size: usize) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: 0,
        size: wgpu::BufferSize::new(size as u64),
    })
}

/// A photo size within [`MAX_SIDE`] and [`MAX_PIXELS`].
fn check_size(width: u32, height: u32) -> Result<(), RenderError> {
    if width == 0
        || height == 0
        || width > MAX_SIDE
        || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(RenderError::TooLarge { width, height });
    }
    Ok(())
}

impl PhotoRenderer {
    /// Start a photo of `scene` seen by `camera`, `width × height` pixels
    /// (at most [`MAX_SIDE`] a side and [`MAX_PIXELS`] in all). Adds the
    /// studio and builds the hierarchy, then waits for [`Self::sample`]
    /// calls.
    pub fn new(
        gpu: &Gpu,
        scene: &PhotoScene,
        camera: &OrbitCamera,
        settings: Settings,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        check_size(width, height)?;
        let settings = Settings {
            samples: settings.samples.clamp(1, MAX_SAMPLES),
            bounces: settings.bounces.min(MAX_BOUNCES),
            ..settings
        };
        let eye = camera.eye();
        let (lo, hi) = scene
            .bounds()
            .unwrap_or((Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 1.8, 0.3)));
        let centre = (lo + hi) * 0.5;
        let environment = scene.environment.as_ref();
        let backdrop_albedo =
            studio::Studio::new(settings.lighting, centre, eye, 0.0, 1.0).backdrop;

        // The backdrop wraps the camera and the subject.
        let reach = Vec3::new(eye.x, 0.0, eye.z)
            .length()
            .max(Vec3::new(lo.x, 0.0, lo.z).length())
            .max(Vec3::new(hi.x, 0.0, hi.z).length());
        let radius = (reach + 2.5).max(6.0);
        let height_m = (eye.y.max(hi.y) + 3.0).max(5.0);
        let mut triangles = scene.triangles.clone();
        let mut surface_of = scene.surface_of.clone();
        let backdrop = if environment.is_some() {
            Vec::new()
        } else {
            studio::backdrop(radius, height_m, scene.floor)
        };
        surface_of.extend(std::iter::repeat_n(0, backdrop.len()));
        triangles.extend(backdrop.into_iter().map(|(p, n)| (p, n, [[0.0; 4]; 3])));
        let mut surfaces = scene.surfaces.clone();
        if let Some(b) = surfaces.first_mut() {
            *b = Surface::backdrop(backdrop_albedo);
        }

        let positions: Vec<[Vec3; 3]> = triangles.iter().map(|(p, _, _)| *p).collect();
        let tree = bvh::Bvh::build(&positions);
        let gpu_triangles: Vec<GpuTriangle> = tree
            .order
            .iter()
            .filter_map(|&t| {
                let (p, n, uv) = triangles.get(t as usize)?;
                let surface = *surface_of.get(t as usize)?;
                let mut p = p.map(|v| v.extend(0.0).to_array());
                p[0][3] = surface as f32;
                Some(GpuTriangle {
                    p,
                    n: n.map(|v| v.extend(0.0).to_array()),
                    uv: *uv,
                })
            })
            .collect();
        let mut gpu_surfaces: Vec<GpuSurface> = surfaces.iter().map(GpuSurface::from).collect();
        // A printed surface reads its print (index + 1; 0: none).
        for (surface, print) in &scene.print_of {
            if let Some(s) = gpu_surfaces.get_mut(*surface as usize) {
                s.spec[2] = (*print + 1) as f32;
            }
        }
        for surface in &scene.openwork {
            if let Some(s) = gpu_surfaces.get_mut(*surface as usize) {
                s.spec[3] = 2.0;
            }
        }
        for r in &scene.relief_of {
            if let Some(s) = gpu_surfaces.get_mut(r.surface as usize) {
                s.relief = [(r.image + 1) as f32, r.strength, r.roughness, s.relief[3]];
            }
        }
        for (i, o) in scene.overlays.iter().enumerate() {
            if let Some(s) = gpu_surfaces.get_mut(o.surface as usize) {
                let [first, count, ..] = s.overlays;
                let first = if count == 0 { i as u32 } else { first };
                s.overlays = [first, count + 1, 0, 0];
            }
        }

        let mut params = TraceParams {
            inv_view_proj: [[0.0; 4]; 4],
            eye: [0.0; 4],
            sky_top: [0.0; 4],
            sky_horizon: [0.0; 4],
            size: [width, height],
            sample_index: 0,
            bounces: settings.bounces,
            light_count: 0,
            clamp: CLAMP,
            overlays_at: 0,
            _pad: 0,
            lights: [GpuLight::default(); MAX_LIGHTS],
            env_at: [0; 4],
            env_grid: [0; 4],
            env_turn: [0.0; 4],
            env_floor: [0.0; 4],
            env_dome: [0.0; 4],
        };

        let device = &gpu.device;
        let none = wgpu::BufferUsages::empty();
        let params_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("photo params"),
            size: std::mem::size_of::<TraceParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let nodes = storage(gpu, "bvh", bytemuck::cast_slice(&tree.nodes), none);
        let tris = storage(gpu, "triangles", bytemuck::cast_slice(&gpu_triangles), none);
        let surfaces = storage(gpu, "surfaces", bytemuck::cast_slice(&gpu_surfaces), none);
        // The sheen's table and the images share a buffer (8 storage
        // buffers per stage at most): the table first.
        let table = sheen::albedo_table();
        let mut lut: Vec<u32> = table.iter().map(|v| v.to_bits()).collect();
        lut.extend(image_texels(&scene.images));
        if let Some(env) = environment {
            let (nu, nv, tables) = env.sampling();
            params.env_at = [
                lut.len() as u32,
                env.width(),
                env.height(),
                (lut.len() + (env.width() * env.height()) as usize) as u32,
            ];
            lut.extend(env.rgbe());
            lut.extend(tables.iter().map(|v| v.to_bits()));
            params.env_grid = [nu, nv, 1, 0];
        }
        params.overlays_at = lut.len() as u32;
        for o in &scene.overlays {
            lut.extend(o.map.iter().flatten().map(|v| v.to_bits()));
            lut.extend([o.image as u32 + 1, 0]);
        }
        let lut = storage(gpu, "sheen and images", bytemuck::cast_slice(&lut), none);
        let filter_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("filter params"),
            size: SLOT * u64::from(FILTER_PASSES + 2),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let trace_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("photo trace"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "const SHEEN_SIZE: u32 = {}u;\nconst MIN_SHEEN_ALPHA: f32 = {};\n{}",
                    sheen::SIZE,
                    sheen::MIN_ALPHA,
                    include_str!("../shaders/photo_trace.wgsl")
                )
                .into(),
            ),
        });
        let trace_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("photo trace"),
            entries: &[
                layout_entry(0, UNIFORM, false),
                layout_entry(1, READ, false),
                layout_entry(2, READ, false),
                layout_entry(3, READ, false),
                layout_entry(4, READ, false),
                layout_entry(5, WRITE, false),
                layout_entry(6, WRITE, false),
                layout_entry(7, WRITE, false),
            ],
        });
        let compute =
            |label, module: &wgpu::ShaderModule, entry, layout: &wgpu::BindGroupLayout| {
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &[Some(layout)],
                    immediate_size: 0,
                });
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pl),
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
        let trace = compute("photo trace", &trace_shader, "trace", &trace_layout);

        let filter_shader =
            device.create_shader_module(wgpu::include_wgsl!("../shaders/photo_filter.wgsl"));
        let filter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("photo filter"),
            entries: &[
                layout_entry(0, UNIFORM, true),
                layout_entry(1, READ, false),
                layout_entry(2, READ, false),
                layout_entry(3, READ, false),
                layout_entry(4, WRITE, false),
                layout_entry(5, WRITE, false),
            ],
        });
        let prepare = compute("photo prepare", &filter_shader, "prepare", &filter_layout);
        let atrous = compute("photo atrous", &filter_shader, "atrous", &filter_layout);

        let present_shader =
            device.create_shader_module(wgpu::include_wgsl!("../shaders/photo_present.wgsl"));
        let present_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("photo present"),
            entries: &[
                layout_entry(0, UNIFORM, true),
                layout_entry(1, READ, false),
                layout_entry(2, READ, false),
            ],
        });
        let present_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("photo present"),
            bind_group_layouts: &[Some(&present_layout)],
            immediate_size: 0,
        });
        let present = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("photo present"),
            layout: Some(&present_pl),
            vertex: wgpu::VertexState {
                module: &present_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &present_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: PHOTO_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bindings = Bindings {
            params_buffer,
            filter_buffer,
            nodes,
            tris,
            surfaces,
            lut,
            trace,
            trace_layout,
            prepare,
            atrous,
            filter_layout,
            present,
            present_layout,
        };
        let pixels = Pixels::new(gpu, &bindings, width, height);
        let stage = Stage {
            centre,
            floor_y: lo.y.min(scene.floor),
            backdrop: environment.is_none().then_some((radius, height_m)),
            environment: environment.map(|e| (e.exposure(), e.floor_irradiance())),
        };
        let mut photo = Self {
            width,
            height,
            settings,
            camera: *camera,
            stage,
            done: 0,
            params,
            bindings,
            pixels,
        };
        photo.place_lights();
        Ok(photo)
    }

    /// Fill the parameters that follow the camera, the size and the
    /// light's turn and brightness.
    fn place_lights(&mut self) {
        let s = self.settings;
        let stage = self.stage;
        let eye = self.camera.eye();
        let turn = if s.turn_deg.is_finite() {
            s.turn_deg.to_radians()
        } else {
            0.0
        };
        let brightness = if s.brightness.is_finite() {
            s.brightness.clamp(*BRIGHTNESS.start(), *BRIGHTNESS.end())
        } else {
            1.0
        };
        let aspect = self.width as f32 / self.height as f32;
        let p = &mut self.params;
        p.inv_view_proj = self.camera.view_proj(aspect).inverse().to_cols_array_2d();
        p.eye = eye.extend(1.0).to_array();
        p.size = [self.width, self.height];
        p.lights = [GpuLight::default(); MAX_LIGHTS];
        match stage.environment {
            None => {
                let studio = studio::Studio::new(s.lighting, stage.centre, eye, turn, brightness);
                let total_power: f32 = studio.lights.iter().map(studio::AreaLight::power).sum();
                for (slot, l) in p.lights.iter_mut().zip(&studio.lights) {
                    *slot = GpuLight {
                        corner: l.corner.extend(l.area()).to_array(),
                        edge_u: l.edge_u.extend(0.0).to_array(),
                        edge_v: l.edge_v.extend(0.0).to_array(),
                        radiance: l
                            .radiance
                            .extend(l.power() / total_power.max(1e-9))
                            .to_array(),
                    };
                }
                p.light_count = studio.lights.len().min(MAX_LIGHTS) as u32;
                p.sky_top = studio.sky_top.extend(0.0).to_array();
                p.sky_horizon = studio.sky_horizon.extend(0.0).to_array();
            }
            Some((exposure, floor)) => {
                p.light_count = 0;
                // At turn 0 the picture's centre (its −z) is behind the
                // subject seen from the camera.
                let toward = Vec3::new(eye.x - stage.centre.x, 0.0, eye.z - stage.centre.z)
                    .try_normalize()
                    .unwrap_or(Vec3::Z);
                let angle = toward.x.atan2(toward.z) + turn;
                let scale = exposure * brightness;
                p.env_turn = [angle.cos(), angle.sin(), scale, stage.floor_y];
                let floor = floor * scale;
                p.env_floor = [
                    if floor > 1e-12 { 1.0 / floor } else { 0.0 },
                    stage.centre.x,
                    environment::CAMERA_HEIGHT,
                    stage.centre.z,
                ];
                // The camera stays inside the dome.
                let taken = Vec3::new(
                    stage.centre.x,
                    stage.floor_y + environment::CAMERA_HEIGHT,
                    stage.centre.z,
                );
                let size = if s.place_size_m.is_finite() {
                    s.place_size_m.clamp(*PLACE_SIZE.start(), *PLACE_SIZE.end())
                } else {
                    PLACE_SIZE_DEFAULT
                };
                // The dome around where the picture was taken meets the
                // floor `size` from the subject.
                let radius = size.hypot(environment::CAMERA_HEIGHT);
                p.env_dome = [radius.max(eye.distance(taken) + 0.5), 0.0, 0.0, 0.0];
            }
        }
    }

    /// See through `camera`, the light turned by `turn_deg` and scaled by
    /// `brightness`, and start refining over. `false` (nothing changed)
    /// when the camera would leave the studio's backdrop: the scene must
    /// be built again around it.
    pub fn aim(
        &mut self,
        camera: &OrbitCamera,
        turn_deg: f32,
        brightness: f32,
        place_size_m: f32,
    ) -> bool {
        if let Some((radius, height)) = self.stage.backdrop {
            let eye = camera.eye();
            if Vec3::new(eye.x, 0.0, eye.z).length() > radius - BACKDROP_MARGIN
                || eye.y > height - BACKDROP_MARGIN
            {
                return false;
            }
        }
        self.camera = *camera;
        self.settings.turn_deg = turn_deg;
        self.settings.brightness = brightness;
        self.settings.place_size_m = place_size_m;
        self.place_lights();
        self.done = 0;
        true
    }

    /// Change the image's size and start refining over.
    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) -> Result<(), RenderError> {
        check_size(width, height)?;
        if (width, height) != (self.width, self.height) {
            self.width = width;
            self.height = height;
            self.pixels = Pixels::new(gpu, &self.bindings, width, height);
            self.place_lights();
        }
        self.done = 0;
        Ok(())
    }

    /// The image's size.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Samples per pixel taken so far.
    pub fn samples_done(&self) -> u32 {
        self.done
    }

    pub fn is_done(&self) -> bool {
        self.done >= self.settings.samples
    }

    /// Queue up to `count` more samples per pixel (fewer near the end).
    /// Does not wait for the GPU: returns the work to wait for, if any.
    pub fn sample(&mut self, gpu: &Gpu, count: u32) -> Option<wgpu::SubmissionIndex> {
        let count = count.min(self.settings.samples.saturating_sub(self.done));
        let mut work = None;
        for _ in 0..count {
            self.params.sample_index = self.done;
            gpu.queue.write_buffer(
                &self.bindings.params_buffer,
                0,
                bytemuck::bytes_of(&self.params),
            );
            let mut encoder = gpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("photo trace"),
                });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("photo trace"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.bindings.trace);
                pass.set_bind_group(0, &self.pixels.trace_group, &[]);
                pass.dispatch_workgroups(
                    self.width.div_ceil(GROUP),
                    self.height.div_ceil(GROUP),
                    1,
                );
            }
            work = Some(gpu.queue.submit([encoder.finish()]));
            self.done += 1;
        }
        work
    }

    /// Filter and tone-map the samples so far into [`Self::image`].
    /// Does not wait for the GPU: returns the work to wait for.
    pub fn resolve(&self, gpu: &Gpu) -> wgpu::SubmissionIndex {
        let base = FilterParams {
            size: [self.width, self.height],
            samples: self.done.max(1),
            step: 1,
            exposure: 1.0,
            _pad: [0; 3],
        };
        let mut bytes = vec![0u8; (SLOT * u64::from(FILTER_PASSES + 2)) as usize];
        for i in 0..=FILTER_PASSES as usize {
            let p = FilterParams {
                step: if i == 0 { 0 } else { 1 << (i - 1) },
                ..base
            };
            let at = i * SLOT as usize;
            bytes[at..at + std::mem::size_of::<FilterParams>()]
                .copy_from_slice(bytemuck::bytes_of(&p));
        }
        let b = &self.bindings;
        gpu.queue.write_buffer(&b.filter_buffer, 0, &bytes);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("photo resolve"),
            });
        let groups = (self.width.div_ceil(GROUP), self.height.div_ceil(GROUP));
        let filtering = self.settings.denoise && self.done > 0;
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("photo filter"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&b.prepare);
            // The prepare pass writes the ping buffer (its `dst` in the
            // second group).
            pass.set_bind_group(0, &self.pixels.filter_groups[1], &[0]);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
            if filtering {
                pass.set_pipeline(&b.atrous);
                for i in 0..FILTER_PASSES as usize {
                    let offset = ((i + 1) as u64 * SLOT) as u32;
                    pass.set_bind_group(0, &self.pixels.filter_groups[i % 2], &[offset]);
                    pass.dispatch_workgroups(groups.0, groups.1, 1);
                }
            }
        }
        {
            let view = self
                .pixels
                .image
                .create_view(&wgpu::TextureViewDescriptor::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("photo present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&b.present);
            let src = usize::from(!filtering);
            pass.set_bind_group(0, &self.pixels.present_groups[src], &[0]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()])
    }

    /// The finished image ([`PHOTO_FORMAT`], as big as the photo).
    pub fn image(&self) -> &wgpu::Texture {
        &self.pixels.image
    }

    /// The image as PNG bytes (waits for the GPU).
    pub fn png(&self, gpu: &Gpu) -> Result<Vec<u8>, RenderError> {
        let pixels = offscreen::read_pixels(gpu, &self.pixels.image)?;
        offscreen::encode_png(self.width, self.height, &pixels)
    }
}

/// Render a whole photo and return it as PNG bytes.
pub fn render_png(
    gpu: &Gpu,
    scene: &PhotoScene,
    camera: &OrbitCamera,
    settings: Settings,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let mut photo = PhotoRenderer::new(gpu, scene, camera, settings, width, height)?;
    while !photo.is_done() {
        if let Some(work) = photo.sample(gpu, 8) {
            gpu.wait(work)?;
        }
    }
    photo.resolve(gpu);
    photo.png(gpu)
}
