//! The 3D view: backdrop, ground and surfaces (avatar, cloth).

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec2, Vec3};

use crate::camera::OrbitCamera;
use crate::gpu::Gpu;
use crate::mesh::Mesh;
use crate::print::{Kind, Overlay, PrintCache, Printed, ReliefMap};
use crate::targets::{Attachments, DEPTH_FORMAT};
use r3d_core::{Fabric, Skin};

use crate::theme::{Rgba, Theme, hex, parse_hex};
use crate::{MSAA_SAMPLES, Target};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sky_top: [f32; 4],
    sky_bottom: [f32; 4],
    ground: [f32; 4],
    /// World to the key light's shadow map (clip space).
    light_proj: [[f32; 4]; 4],
    /// Direction to the key light.
    key: [f32; 4],
    /// Radius of the shadows' soft edge on the map (texture coordinates),
    /// then the ground's height (m).
    shadow: [f32; 4],
}

/// How a surface answers light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shading {
    /// Cloth, trims, the dress form.
    #[default]
    Cloth,
    /// Cloth with a pile (velvet): fibres standing on it catch the light at
    /// a slant and hide it face on.
    Pile,
    /// A finished leather or film: it reflects the room.
    Coat,
    /// Strands drawn on cards: the print's transparent texels are cut
    /// out, the back is lit as the front, the gloss runs across the
    /// strands.
    Hair,
    /// Light scatters under the surface, red the farthest.
    Skin,
    /// A wet eyeball.
    Eye,
}

impl Shading {
    /// Its number in the shader.
    fn code(self) -> f32 {
        match self {
            Shading::Cloth => 0.0,
            Shading::Hair => 1.0,
            Shading::Skin => 2.0,
            Shading::Eye => 3.0,
            Shading::Pile => 4.0,
            Shading::Coat => 5.0,
        }
    }
}

/// How a surface looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub base: Rgba,
    /// Colour of the grazing-angle sheen of fibres.
    pub sheen: Rgba,
    /// Strength of the sheen (0 = matte); cloth only.
    pub sheen_amount: f32,
    /// How spread a pile's sheen is (0–1); other cloth has the same for
    /// all.
    pub sheen_roughness: f32,
    /// How far the sheen's tint goes from the cloth's colour to white.
    pub sheen_lift: f32,
    /// Roughness of the specular reflection (0–1); hair has its own.
    pub roughness: f32,
    /// Strength of the specular reflection (0 = none).
    pub specular: f32,
    pub shading: Shading,
    /// How much a sheer cloth hides what is behind it, seen face on
    /// (1: opaque; less: drawn over the opaque surfaces, blended).
    pub opacity: f32,
    /// What the images over it are multiplied by: white, or a
    /// highlight's tint.
    pub tint: Rgba,
}

impl Material {
    /// A fabric's usual look, or `color` (`#RRGGBB`) when given. The sheen
    /// is the fibres' colour at grazing angles: strong for silk, a soft halo
    /// for wool, faint for denim.
    pub fn fabric(fabric: Fabric, color: Option<&str>) -> Self {
        let look = fabric.look();
        let sheen_amount = look.sheen;
        let base = color.and_then(parse_hex).unwrap_or_else(|| hex(look.rgb));
        let lighter = |c: f32| c + (1.0 - c) * look.sheen_lift;
        Self {
            base,
            sheen: [lighter(base[0]), lighter(base[1]), lighter(base[2]), 1.0],
            sheen_amount,
            sheen_roughness: look.sheen_roughness,
            sheen_lift: look.sheen_lift,
            roughness: look.roughness,
            specular: look.specular,
            shading: if look.pile {
                Shading::Pile
            } else if look.coat {
                Shading::Coat
            } else {
                Shading::Cloth
            },
            opacity: 1.0 - look.openness,
            tint: [1.0; 4],
        }
    }

    /// A matte surface of `base` with a sheen of `sheen_amount` and no
    /// specular reflection (trims, ink, the avatar).
    pub fn matte(base: Rgba, sheen: Rgba, sheen_amount: f32) -> Self {
        Self {
            base,
            sheen,
            sheen_amount,
            sheen_roughness: 0.5,
            sheen_lift: 0.6,
            roughness: 1.0,
            specular: 0.0,
            shading: Shading::Cloth,
            opacity: 1.0,
            tint: [1.0; 4],
        }
    }

    /// The same material with a print drawn over it: the print's colours
    /// replace the base (left white, so a tint still shows), the sheen
    /// takes the print's average colour `mean` (sRGB `0xRRGGBB`).
    pub fn printed(self, mean: u32) -> Self {
        let mean = hex(mean);
        let lighter = |c: f32| c + (1.0 - c) * self.sheen_lift;
        Self {
            base: [1.0; 4],
            sheen: [lighter(mean[0]), lighter(mean[1]), lighter(mean[2]), 1.0],
            ..self
        }
    }

    /// The same material, tinted toward `tint` (selection highlight).
    pub fn tinted(self, tint: Rgba, amount: f32) -> Self {
        let mix = |a: Rgba| -> Rgba { std::array::from_fn(|i| a[i] + (tint[i] - a[i]) * amount) };
        Self {
            base: mix(self.base),
            sheen: mix(self.sheen),
            tint: mix(self.tint),
            ..self
        }
    }

    /// The avatar: a matte dress form in the theme's tone, or skin of its
    /// tone.
    pub fn avatar(theme: &Theme, skin: Skin) -> Self {
        match skin.rgb() {
            None => Self::matte(theme.avatar, theme.avatar, 0.2),
            Some(rgb) => Self {
                roughness: 0.65,
                specular: 0.7,
                shading: Shading::Skin,
                ..Self::matte(hex(rgb), hex(rgb), 0.0)
            },
        }
    }
}

/// One mesh to draw with its material, its print and relief if it has
/// them, and the images laid over it, from the bottom one to the top one
/// (the mesh then carries their texture coordinates).
#[derive(Debug, Clone, Copy)]
pub struct Draw<'a> {
    pub mesh: &'a Mesh,
    pub material: Material,
    pub print: Option<Printed<'a>>,
    pub relief: Option<ReliefMap<'a>>,
    pub overlays: &'a [Overlay],
}

/// Part of a draw: its indices, its mesh's first vertex in the packed
/// buffer, and its place among the draws.
type Run = (std::ops::Range<u32>, i32, usize);

/// A triangle of sheer cloth, to sort by distance.
struct SheerTriangle {
    /// From the eye to its middle, squared.
    distance: f32,
    corners: [u32; 3],
    /// Its mesh's first vertex in the packed buffer, and its draw.
    base_vertex: i32,
    draw: usize,
}

fn sheer_triangles(
    mesh: &Mesh,
    eye: Vec3,
    base_vertex: i32,
    draw: usize,
) -> impl Iterator<Item = SheerTriangle> + '_ {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(move |corners| {
            let mut middle = Vec3::ZERO;
            for c in corners {
                middle += *mesh.positions.get(*c as usize)? / 3.0;
            }
            Some(SheerTriangle {
                distance: middle.distance_squared(eye),
                corners: *corners,
                base_vertex,
                draw,
            })
        })
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    /// Colour, opacity.
    base: [f32; 4],
    /// Colour, roughness (a pile's).
    sheen: [f32; 4],
    params: [f32; 4],
    /// Roughness (times the relief's), specular strength, relief
    /// strength, 1 with a relief.
    surface: [f32; 4],
    /// An overlay's map ([`Overlay::map`]), a row each; the first one's
    /// last number is 1 with an overlay.
    overlay: [[f32; 4]; 2],
}

/// Materials live in one buffer, one 256-byte slot per draw, then one
/// per overlay (dynamic offsets must be aligned to this).
const MATERIAL_STRIDE: u64 = 256;

/// The material of `overlay` on a surface of `material` (`under` in the
/// shader): the same but for its colours, the image's. Opaque: it hides
/// what is behind a sheer cloth.
fn over(under: MaterialUniform, material: Material, overlay: &Overlay) -> MaterialUniform {
    let [u, v] = overlay.map;
    let [sheen, painted, _, shading] = under.params;
    let [r, g, b, _] = material.tint;
    MaterialUniform {
        base: [r, g, b, 1.0],
        params: [sheen, painted, 1.0, shading],
        overlay: [[u[0], u[1], u[2], 1.0], [v[0], v[1], v[2], 0.0]],
        ..under
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    /// The mesh's own colour (sRGB), used when the material says so.
    color: [f32; 4],
    /// Texture coordinates on the print.
    uv: [f32; 2],
    /// Texture coordinates on the relief.
    relief_uv: [f32; 2],
}

/// A GPU buffer that grows when needed.
struct Growable {
    buffer: wgpu::Buffer,
    capacity: u64,
}

impl Growable {
    fn write(slot: &mut Option<Growable>, gpu: &Gpu, usage: wgpu::BufferUsages, bytes: &[u8]) {
        let needed = bytes.len() as u64;
        if slot.as_ref().is_none_or(|g| g.capacity < needed) {
            let capacity = needed.next_power_of_two().max(256);
            *slot = Some(Growable {
                buffer: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("mesh"),
                    size: capacity,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                capacity,
            });
        }
        if let Some(g) = slot {
            gpu.queue.write_buffer(&g.buffer, 0, bytes);
        }
    }
}

/// Side of the key light's shadow map (texels): about a millimetre each
/// on a standing adult.
const SHADOW_SIDE: u32 = 2048;
/// Radius of the shadows' soft edge (m).
const SHADOW_SOFTNESS: f32 = 0.009;

/// The direction to the key light: high on the left.
fn key_light() -> Vec3 {
    Vec3::new(-0.6, 0.7, 0.4).normalize()
}

/// The box the key light's shadow map covers.
struct LightFrame {
    /// World to the map's clip space (z in 0..1, 0 nearest the light).
    proj: Mat4,
    /// [`SHADOW_SOFTNESS`] on the map (texture coordinates).
    softness: Vec2,
}

impl LightFrame {
    /// The smallest one around `points`, along the light.
    fn around(points: impl Iterator<Item = Vec3>) -> Self {
        let key = key_light();
        let right = Vec3::Y.cross(key).normalize();
        let axes = Mat3::from_cols(right, key.cross(right), key).transpose();
        let (lo, hi) = points
            .map(|p| axes * p)
            .filter(|p| p.is_finite())
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let (lo, hi) = if lo.cmple(hi).all() {
            (lo, hi)
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };
        // Room for the soft edges around the outline.
        let half = (hi - lo) * 0.5 + Vec3::splat(2.0 * SHADOW_SOFTNESS);
        let scale = Vec3::new(1.0, 1.0, -0.5) / half;
        let shift = -(lo + hi) * 0.5 * scale + Vec3::new(0.0, 0.0, 0.5);
        Self {
            proj: Mat4::from_translation(shift) * Mat4::from_scale(scale) * Mat4::from_mat3(axes),
            softness: SHADOW_SOFTNESS * 0.5 / half.truncate(),
        }
    }
}

/// Renders the 3D view into a texture of the format given at creation.
pub struct ViewRenderer3d {
    /// The height of the ground (m): lower than 0 under shoes
    /// ([`crate::avatar::floor`]).
    pub floor: f32,
    format: wgpu::TextureFormat,
    backdrop: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    surface: wgpu::RenderPipeline,
    /// The same for hair: its image's alpha becomes the samples covered.
    hair: wgpu::RenderPipeline,
    /// The same for sheer cloth: blended, its depth not kept.
    sheer: wgpu::RenderPipeline,
    /// The same for an image over a surface just drawn: blended, at the
    /// surface's own depth.
    overlay: wgpu::RenderPipeline,
    /// Depths seen from the key light.
    shadow: wgpu::RenderPipeline,
    shadow_map: wgpu::TextureView,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// The globals with the shadow map, for surfaces.
    lit_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    prints: PrintCache,
    reliefs: PrintCache,
    overlays: PrintCache,
    /// Material buffer and its bind group, grown to the number of draws.
    materials: Option<(Growable, wgpu::BindGroup)>,
    vertices: Option<Growable>,
    indices: Option<Growable>,
    attachments: Option<Attachments>,
}

impl std::fmt::Debug for ViewRenderer3d {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewRenderer3d")
            .field("format", &self.format)
            .finish()
    }
}

fn depth(write: bool, compare: wgpu::CompareFunction) -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    })
}

impl ViewRenderer3d {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/view3d.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d globals"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let shadow_map = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("3d shadow map"),
                size: wgpu::Extent3d {
                    width: SHADOW_SIDE,
                    height: SHADOW_SIDE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("3d shadow map"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let lit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d globals and shadows"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let lit_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d globals and shadows"),
            layout: &lit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_map),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d material"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<MaterialUniform>() as u64
                    ),
                },
                count: None,
            }],
        });
        // The backdrop and the ground only need the globals; surfaces also
        // take a material.
        let scene_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d scene"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let prints = PrintCache::new(gpu, wgpu::ShaderStages::FRAGMENT, Kind::Print);
        let reliefs = PrintCache::new(gpu, wgpu::ShaderStages::FRAGMENT, Kind::Relief);
        let overlays = PrintCache::new(gpu, wgpu::ShaderStages::FRAGMENT, Kind::Overlay);
        let surface_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d surface"),
            bind_group_layouts: &[
                Some(&lit_layout),
                Some(&material_layout),
                Some(prints.layout()),
                Some(reliefs.layout()),
            ],
            immediate_size: 0,
        });
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d shadows"),
            bind_group_layouts: &[Some(&layout), Some(&material_layout), Some(prints.layout())],
            immediate_size: 0,
        });
        let pipeline = |label,
                        layout: &wgpu::PipelineLayout,
                        vs,
                        fs,
                        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                        depth_state,
                        blend: Option<wgpu::BlendState>,
                        coverage: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth_state,
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLES,
                    alpha_to_coverage_enabled: coverage,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        // Coverage is not opacity: the image stays opaque.
                        write_mask: if coverage {
                            wgpu::ColorWrites::COLOR
                        } else {
                            wgpu::ColorWrites::ALL
                        },
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2,
                4 => Float32x2
            ],
        };
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadows"),
            layout: Some(&shadow_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout.clone())],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(true, wgpu::CompareFunction::Less),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            floor: 0.0,
            format,
            backdrop: pipeline(
                "backdrop",
                &scene_layout,
                "vs_backdrop",
                "fs_backdrop",
                &[],
                depth(false, wgpu::CompareFunction::Always),
                None,
                false,
            ),
            ground: pipeline(
                "ground",
                &scene_layout,
                "vs_ground",
                "fs_ground",
                &[],
                depth(false, wgpu::CompareFunction::Less),
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
            ),
            surface: pipeline(
                "surface",
                &surface_layout,
                "vs_surface",
                "fs_surface",
                &[Some(vertex_layout.clone())],
                depth(true, wgpu::CompareFunction::Less),
                None,
                false,
            ),
            hair: pipeline(
                "hair",
                &surface_layout,
                "vs_surface",
                "fs_surface",
                &[Some(vertex_layout.clone())],
                depth(true, wgpu::CompareFunction::Less),
                None,
                true,
            ),
            sheer: pipeline(
                "sheer surface",
                &surface_layout,
                "vs_surface",
                "fs_surface",
                &[Some(vertex_layout.clone())],
                depth(false, wgpu::CompareFunction::Less),
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
            ),
            overlay: pipeline(
                "surface overlay",
                &surface_layout,
                "vs_surface",
                "fs_surface",
                &[Some(vertex_layout)],
                depth(false, wgpu::CompareFunction::LessEqual),
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
            ),
            shadow,
            shadow_map,
            globals,
            bind_group,
            lit_group,
            material_layout,
            prints,
            reliefs,
            overlays,
            materials: None,
            vertices: None,
            indices: None,
            attachments: None,
        }
    }

    /// Draw the scene (backdrop, ground, then `draws`) seen by `camera`.
    /// Sheer cloth goes last, its triangles sorted from the farthest to
    /// the nearest across all the draws, so each layer tints those behind
    /// it (a fit map is drawn opaque: its colours are read on a scale).
    /// A surface's overlays are drawn right after it, seen from outside
    /// only.
    pub fn render(
        &mut self,
        gpu: &Gpu,
        target: Target<'_>,
        camera: &OrbitCamera,
        draws: &[Draw<'_>],
        theme: &Theme,
    ) -> wgpu::SubmissionIndex {
        let Target {
            view: target,
            width,
            height,
        } = target;
        let eye = camera.eye();
        // Pack every mesh into one vertex and one index buffer.
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        // What to draw, in order: hair from `hair_from` on, sheer cloth
        // from `sheer_from` on.
        let mut runs: Vec<Run> = Vec::with_capacity(draws.len());
        let mut hair: Vec<Run> = Vec::new();
        let mut sheer: Vec<SheerTriangle> = Vec::new();
        // Whether a surface shows the key light's shadows.
        let mut shadowed = false;
        let mut uniforms = Vec::with_capacity(draws.len());
        // Each overlay's material and image; the range of each draw's.
        let mut laid: Vec<(MaterialUniform, u64)> = Vec::new();
        let mut laid_on = Vec::with_capacity(draws.len());
        let mut prints = Vec::with_capacity(draws.len());
        let mut reliefs = Vec::with_capacity(draws.len());
        for (i, d) in draws.iter().enumerate() {
            let base_vertex = vertices.len() as i32;
            let painted = d.mesh.colors.len() == d.mesh.positions.len();
            let print = d
                .print
                .filter(|_| !painted && d.mesh.uvs.len() == d.mesh.positions.len());
            if let Some(p) = print {
                self.prints.prepare(gpu, p.key, p.texture);
            }
            prints.push(print.map(|p| p.key));
            let relief = d
                .relief
                .filter(|_| !painted && d.mesh.relief_uvs.len() == d.mesh.positions.len());
            if let Some(r) = relief {
                self.reliefs.prepare(gpu, r.key, r.texture);
            }
            reliefs.push(relief.map(|r| r.key));
            vertices.extend(
                d.mesh
                    .positions
                    .iter()
                    .zip(&d.mesh.normals)
                    .enumerate()
                    .map(|(k, (p, n))| Vertex {
                        pos: p.to_array(),
                        normal: n.to_array(),
                        color: d
                            .mesh
                            .colors
                            .get(k)
                            .copied()
                            .filter(|_| painted)
                            .unwrap_or_default(),
                        uv: d.mesh.uvs.get(k).copied().unwrap_or_default(),
                        relief_uv: d.mesh.relief_uvs.get(k).copied().unwrap_or_default(),
                    }),
            );
            let opacity = if painted { 1.0 } else { d.material.opacity };
            if opacity < 1.0 {
                sheer.extend(sheer_triangles(d.mesh, eye, base_vertex, i));
            } else {
                let first_index = indices.len() as u32;
                indices.extend_from_slice(&d.mesh.indices);
                let run = (first_index..indices.len() as u32, base_vertex, i);
                if d.material.shading == Shading::Hair {
                    hair.push(run);
                } else {
                    runs.push(run);
                }
            }
            let [r, g, b, _] = d.material.base;
            // A fit map is read on a scale: lit as cloth, like hair
            // without its image, which has nothing to cut out.
            let shading = match d.material.shading {
                _ if painted => Shading::Cloth,
                Shading::Hair if print.is_none() => Shading::Cloth,
                s => s,
            };
            shadowed |= !matches!(shading, Shading::Cloth | Shading::Pile);
            let [sr, sg, sb, _] = d.material.sheen;
            let uniform = MaterialUniform {
                base: [r, g, b, opacity],
                sheen: [sr, sg, sb, d.material.sheen_roughness],
                params: [
                    d.material.sheen_amount,
                    if painted { 1.0 } else { 0.0 },
                    match print {
                        Some(p) if p.openwork => 2.0,
                        Some(_) => 1.0,
                        None => 0.0,
                    },
                    shading.code(),
                ],
                surface: [
                    relief.map_or(d.material.roughness, |r| r.roughness),
                    d.material.specular,
                    relief.map_or(0.0, |r| r.strength),
                    if relief.is_some() { 1.0 } else { 0.0 },
                ],
                overlay: [[0.0; 4]; 2],
            };
            uniforms.push(uniform);
            let first = laid.len();
            if !painted && d.mesh.uvs.len() == d.mesh.positions.len() {
                for o in d.overlays {
                    self.overlays.prepare(gpu, o.key, &o.texture);
                    laid.push((over(uniform, d.material, o), o.key));
                }
            }
            laid_on.push(first..laid.len());
        }
        uniforms.extend(laid.iter().map(|(u, _)| *u));
        let mut material_bytes = vec![0u8; uniforms.len() * MATERIAL_STRIDE as usize];
        for (slot, u) in material_bytes
            .as_chunks_mut::<{ MATERIAL_STRIDE as usize }>()
            .0
            .iter_mut()
            .zip(&uniforms)
        {
            let bytes = bytemuck::bytes_of(u);
            if let Some(start) = slot.get_mut(..bytes.len()) {
                start.copy_from_slice(bytes);
            }
        }
        let hair_from = runs.len();
        runs.append(&mut hair);
        let sheer_from = runs.len();
        sheer.sort_by(|a, b| b.distance.total_cmp(&a.distance));
        for t in &sheer {
            let first_index = indices.len() as u32;
            indices.extend_from_slice(&t.corners);
            let end = indices.len() as u32;
            match runs.get_mut(sheer_from..).and_then(|r| r.last_mut()) {
                Some((range, _, draw)) if *draw == t.draw => range.end = end,
                _ => runs.push((first_index..end, t.base_vertex, t.draw)),
            }
        }
        if !indices.is_empty() {
            Growable::write(
                &mut self.vertices,
                gpu,
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&vertices),
            );
            Growable::write(
                &mut self.indices,
                gpu,
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice(&indices),
            );
            self.write_materials(gpu, &material_bytes);
        }

        let light = LightFrame::around(vertices.iter().map(|v| Vec3::from(v.pos)));
        let globals = Globals {
            view_proj: camera
                .view_proj(width as f32 / height.max(1) as f32)
                .to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            sky_top: theme.sky_top,
            sky_bottom: theme.sky_bottom,
            ground: theme.ground,
            light_proj: light.proj.to_cols_array_2d(),
            key: key_light().extend(0.0).to_array(),
            shadow: [light.softness.x, light.softness.y, self.floor, 0.0],
        };
        gpu.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let att = Attachments::get(
            &mut self.attachments,
            &gpu.device,
            self.format,
            width,
            height,
        );
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("3d") });
        if let (true, Some(v), Some(i), Some((_, materials))) =
            (shadowed, &self.vertices, &self.indices, &self.materials)
        {
            // What the key light sees of the opaque surfaces.
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d shadows"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_map,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, v.buffer.slice(..));
            pass.set_index_buffer(i.buffer.slice(..), wgpu::IndexFormat::Uint32);
            for (range, base_vertex, n) in runs.iter().take(sheer_from) {
                pass.set_bind_group(1, materials, &[(*n as u64 * MATERIAL_STRIDE) as u32]);
                let print = prints.get(*n).copied().flatten();
                pass.set_bind_group(2, self.prints.get(print), &[]);
                pass.draw_indexed(range.clone(), *base_vertex, 0..1);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &att.msaa,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &att.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.backdrop);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.ground);
            pass.draw(0..6, 0..1);
            if let (false, Some(v), Some(i), Some((_, materials))) = (
                indices.is_empty(),
                &self.vertices,
                &self.indices,
                &self.materials,
            ) {
                pass.set_bind_group(0, &self.lit_group, &[]);
                pass.set_pipeline(&self.surface);
                pass.set_vertex_buffer(0, v.buffer.slice(..));
                pass.set_index_buffer(i.buffer.slice(..), wgpu::IndexFormat::Uint32);
                for (k, (range, base_vertex, n)) in runs.into_iter().enumerate() {
                    if k == hair_from {
                        pass.set_pipeline(&self.hair);
                    }
                    if k == sheer_from {
                        pass.set_pipeline(&self.sheer);
                    }
                    pass.set_bind_group(1, materials, &[(n as u64 * MATERIAL_STRIDE) as u32]);
                    let print = prints.get(n).copied().flatten();
                    pass.set_bind_group(2, self.prints.get(print), &[]);
                    let relief = reliefs.get(n).copied().flatten();
                    pass.set_bind_group(3, self.reliefs.get(relief), &[]);
                    pass.draw_indexed(range.clone(), base_vertex, 0..1);
                    let over = laid_on.get(n).cloned().unwrap_or_default();
                    if over.is_empty() {
                        continue;
                    }
                    pass.set_pipeline(&self.overlay);
                    for o in over {
                        let slot = (draws.len() + o) as u64 * MATERIAL_STRIDE;
                        pass.set_bind_group(1, materials, &[slot as u32]);
                        let key = laid.get(o).map(|(_, key)| *key);
                        pass.set_bind_group(2, self.overlays.get(key), &[]);
                        pass.draw_indexed(range.clone(), base_vertex, 0..1);
                    }
                    pass.set_pipeline(match k {
                        k if k >= sheer_from => &self.sheer,
                        k if k >= hair_from => &self.hair,
                        _ => &self.surface,
                    });
                }
            }
        }
        let work = gpu.queue.submit([encoder.finish()]);
        let used: Vec<u64> = prints.into_iter().flatten().collect();
        self.prints.retain(&used);
        let used: Vec<u64> = reliefs.into_iter().flatten().collect();
        self.reliefs.retain(&used);
        let used: Vec<u64> = laid.into_iter().map(|(_, key)| key).collect();
        self.overlays.retain(&used);
        work
    }

    fn write_materials(&mut self, gpu: &Gpu, bytes: &[u8]) {
        let grows = self
            .materials
            .as_ref()
            .is_none_or(|(g, _)| g.capacity < bytes.len() as u64);
        if grows {
            let mut slot = None;
            Growable::write(&mut slot, gpu, wgpu::BufferUsages::UNIFORM, bytes);
            if let Some(buffer) = slot {
                let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("3d materials"),
                    layout: &self.material_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &buffer.buffer,
                            offset: 0,
                            size: wgpu::BufferSize::new(
                                std::mem::size_of::<MaterialUniform>() as u64
                            ),
                        }),
                    }],
                });
                self.materials = Some((buffer, bind_group));
            }
        } else if let Some((g, _)) = &self.materials {
            gpu.queue.write_buffer(&g.buffer, 0, bytes);
        }
    }
}
