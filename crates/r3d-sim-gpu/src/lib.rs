//! The GPU backend of the cloth solver: XPBD with small steps on wgpu
//! compute (docs/physics.md §6), behind `r3d_sim::Solver`.
//!
//! The model is the CPU backend's ([`r3d_sim::Model`]); only the order of
//! the Gauss–Seidel sweep differs. Each kind of constraint is split into
//! colours, sets of constraints that share no particle (greedy graph
//! colouring), and a colour is one parallel dispatch. Contacts with the
//! body, the edges held out of it and self-collision are computed per
//! particle by gathering (Jacobi, averaged), so no two invocations ever
//! write the same particle. Self-collision candidates come from a spatial
//! hash rebuilt on the GPU once per frame (Teschner et al. 2003) and are
//! kept sorted, so a run is deterministic on a given GPU. Contacts between
//! garments (`r3d_sim::layers`) gather their candidates from a hash of the
//! triangles, rebuilt within the frame whenever the cloth has moved enough (a
//! flag the hash kernels read), and push a triangle's corners through
//! integer atomics, whose sums do not depend on their order.
//!
//! Sewn pairs welded once closed (`r3d_sim::weld`) rewrite the
//! constraints' particles between frames; their colours are made on the
//! groups every allowed weld would make, so they stay valid.
//!
//! A frame is one command buffer (about thirty dispatches per substep);
//! positions and velocities are read back at its end. A moving body's
//! parts (`r3d_sim::motion`) are uploaded with each frame, three rigid
//! motions per bone and substep. (Kernels may bind at most 8 storage
//! buffers: the field's nodes' vertices and the skin weights follow its
//! values in one buffer, and the bones' boxes lead the body's motions in
//! another.)

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use r3d_geom::Rigid;
use r3d_sim::collide::{BAND, BRICK};
use r3d_sim::layers::{BORDER, LAYER_SKIN, OPEN_SEAM, OVERHANG, RECOVER, RECOVERY_SPEED, TURNED};
use r3d_sim::model::{Hinge, Model};
use r3d_sim::motion::{BodyMotion, ITERATIONS, ON_SKIN};
use r3d_sim::reach::Reach;
use r3d_sim::scene::Follower;
use r3d_sim::selfcollide::MARGIN;
use r3d_sim::solver::{
    AIR_DRAG, BAND_COMPLIANCE, CLOSING_SPEED, CLOSURE_COMPLIANCE, Drift, GRAB_COMPLIANCE, NEAR,
    SETTLING_DAMPING, SETTLING_SPEED, SEWING_TIME, SKIN, SUBSTEPS, StepError, StepStats, gathering,
    grabbed, inflation, quiet, sewing, stiffening, substeps,
};
use r3d_sim::untangle::{Tangles, UNTANGLE_GAP, Untangling};
use r3d_sim::weld::{Welds, all_welded};
use r3d_sim::{SimScene, Solver, Superseded};

/// Self-collision candidates kept per particle; past this the highest
/// indices are dropped (a particle has about five on another layer).
const MAX_NEIGHBOURS: u32 = 32;
/// Candidate triangles of other garments kept per particle (sorted; past
/// this the highest indices are dropped).
const MAX_TOUCHES: u32 = 24;
/// Unit of the integer sums of the pushes between garments (m): 0.1 µm,
/// up to ±214 m.
const FIXED: f32 = 1e-7;
/// The average push of contacts between garments on a particle is scaled
/// by this (successive over-relaxation of averaged constraints, Macklin et
/// al. 2014 §4.2: from 1 to 2).
const LAYER_RELAXATION: f32 = 1.5;
/// The same when they are pushed in several batches (three garments or
/// more): each average is over fewer contacts, and at 1.5 the layers
/// shook at rest (docs/physics.md §6, "Contacts between garments").
const LAYER_BATCH_RELAXATION: f32 = 1.2;
/// Words per particle of the sums of its contacts between garments (see
/// `layer_delta` in `xpbd.wgsl`).
const LAYER_WORDS: u32 = 12;
/// Marks a triangle of the cloth's own in `GpuLayerTri::bridged`.
const NONE: u32 = u32::MAX;
/// Self-collision and the contacts between garments gather their
/// candidates again, if the cloth has moved enough, every this many
/// substeps once the garment is sewn (every substep before, when the seams
/// close at up to 20 m/s): a check is a dozen dispatches, and the layers'
/// alone checked every substep made the frame of a shirt and trousers 6 ms
/// longer (RTX 2080). Let go after a quiet sewing, cloth falling at 1 m/s
/// moves 3 mm in that many substeps: within the margin.
const REGATHER_EVERY: u32 = 5;
/// The pairs of self-collision are pushed in this many batches, one after
/// the other, each batch at once (docs/physics.md §6, "Self-collision").
const SELF_BATCHES: u32 = 2;
/// The same during the quiet sewing ([`quiet`]), where most knots are
/// made and which lasts 0.6 s.
const QUIET_SELF_BATCHES: u32 = 8;
/// Room per particle, while untangling, for the particles it must not
/// repel and the triangles it goes back through (past it, the highest
/// indices are dropped).
const LOOSE_PER_PARTICLE: usize = 12;
const FIXES_PER_PARTICLE: usize = 2;
const WORKGROUP: u32 = 64;
/// Uniform slots are this far apart (the largest dynamic offset alignment
/// wgpu allows a device to require).
const SLOT: u64 = 256;

/// Why the GPU backend cannot run.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GpuSimError {
    #[error("the GPU refused the cloth solver: {0}")]
    Setup(String),
}

/// A closure: its two particles, how far apart they start and its length
/// (m).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuClosure {
    v: [u32; 2],
    gap: f32,
    length: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct StepUniform {
    gravity_h: [f32; 4],
    params: [f32; 4],
    /// xyz: where the grab pulls, w: how much of their first gap the
    /// closures have had time to close (m).
    grab_target: [f32; 4],
    /// x: how far the elastics have gathered (0–1), y: the stuffing's
    /// pressure (Pa), z: how stiff the cloth still is for sewing (0–1,
    /// `r3d_sim::solver::stiffening`).
    sewing: [f32; 4],
    /// The rigid motion `predict` takes off the first substep's
    /// velocities (r3d-sim `Drift`): velocity, spin, centre.
    drift: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct RangeUniform {
    start: u32,
    count: u32,
    _pad: [u32; 2],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct SceneUniform {
    sdf_origin: [f32; 4],
    sdf_dims: [u32; 4],
    /// x: 1 to collide with the ground, y: its height (m).
    ground: [f32; 4],
    /// Particles, hash table size, grabbed particles, probes.
    counts: [u32; 4],
    /// Where the field's nodes' vertices start in its values, bones of a
    /// moving body (0: it stands still), where the skin weights start.
    body: [u32; 4],
    /// x: how far the nearest probe of a triangle of another garment a
    /// particle may touch can be (m); 0: a single garment; y: the
    /// cloth's triangles, z: with the seams' bridges.
    layers: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuLayerTri {
    /// Corners; garment | free edges << 16.
    v: [u32; 4],
    /// The cloth triangle a seam's bridge continues ([`NONE`]: cloth).
    bridged: u32,
    /// 1 if the stuffing pushes it.
    inflated: u32,
    _pad: [u32; 2],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuMembrane {
    v: [u32; 4],
    coef: [f32; 4],
    alpha: [f32; 4],
}

/// A point a triangle is found by (r3d-sim `Probe`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuProbe {
    weights: [f32; 3],
    triangle: u32,
}

/// A buttoned band's point held on the other band (r3d-sim `Stack`):
/// the particle and the triangle's corners, the point's weights in it
/// and the side (+1 outside, -1 inside).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuStack {
    v: [u32; 4],
    w: [f32; 4],
}

/// An elastic segment (r3d-sim `ElasticLink`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuElastic {
    v: [u32; 2],
    /// Length on the pattern, relaxed length (m), 1 / stiffness (1/N).
    full: f32,
    rest: f32,
    inv_stiffness: f32,
    _pad: [f32; 3],
}

/// A bone, or one of its particles, the bones coming first (r3d-sim
/// `bone::Rod`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuBone {
    /// A bone: where its particles start here, how many it has, and 1 if it
    /// is a hoop. A particle's: itself.
    v: [u32; 4],
    /// A bone: its bending stiffness. A particle's: the length to the next
    /// (m), then what the kernel solves with.
    k: [f32; 4],
    y: [f32; 4],
    last: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuHinge {
    v: [u32; 4],
    /// Compliance, compliance while sewn, the most hinge corners on one of
    /// its corners' welded groups and the hinge's `gradient`, negative at
    /// rest folded over
    /// (`hinge_jacobi` in xpbd.wgsl).
    alpha: [f32; 4],
}

/// The frame the app and the commands step (s): which hinges are soft is
/// decided at its substep.
const NOMINAL_FRAME: f32 = 1.0 / 60.0;

/// Storage bindings of group 1 (see `xpbd.wgsl`).
mod bind {
    pub const X: u32 = 0;
    pub const PREV: u32 = 1;
    pub const VEL: u32 = 2;
    pub const PDATA: u32 = 3;
    pub const MEMBRANES: u32 = 4;
    pub const HINGES: u32 = 5;
    pub const SEAMS: u32 = 6;
    pub const NEARBY: u32 = 7;
    pub const DELTA: u32 = 8;
    pub const EDGE_ROWS: u32 = 9;
    pub const SEWN: u32 = 10;
    pub const EXCLUDED: u32 = 11;
    pub const SDF_SLOTS: u32 = 12;
    pub const SDF_VALUES: u32 = 13;
    pub const GRAB: u32 = 14;
    pub const CELL_COUNT: u32 = 15;
    pub const CELL_START: u32 = 16;
    pub const SORTED: u32 = 17;
    pub const NEIGHBOURS: u32 = 18;
    pub const NEIGHBOUR_COUNT: u32 = 19;
    pub const CONTACTS: u32 = 20;
    pub const BODY: u32 = 21;
    pub const CLOSURES: u32 = 22;
    pub const GARMENT: u32 = 23;
    pub const INCIDENT: u32 = 24;
    pub const TRIANGLES: u32 = 25;
    pub const TOUCHES: u32 = 26;
    pub const LAYER_DELTA: u32 = 27;
    pub const GATHERED: u32 = 28;
    pub const ELASTICS: u32 = 29;
    pub const PRESS: u32 = 30;
    pub const PARTNER: u32 = 31;
    pub const LOOSE: u32 = 32;
    pub const FIXES: u32 = 33;
    pub const STACKS: u32 = 34;
    /// The welded groups (see `weld_words`).
    pub const WELDS: u32 = 35;
    pub const PROBES: u32 = 36;
    /// The triangles' hash: no bindings of their own, they take the
    /// places of the particles' in the kernels of
    /// [`super::kernel::OF_TRIANGLES`].
    pub const TRI_CELL_COUNT: u32 = 37;
    pub const TRI_CELL_START: u32 = 38;
    pub const TRI_SORTED: u32 = 39;
    /// Where the particles were when their self-collision neighbours were
    /// gathered.
    pub const PAIRED: u32 = 40;
    /// The hinges' corrections, before they are summed into the particles.
    pub const HINGE_DX: u32 = 41;
    /// Per welded group, the hinge corners on it.
    pub const HINGE_ROWS: u32 = 42;
    /// Per particle, its sums of contacts between garments in metres, two
    /// `vec4f` (see `layer_sums` in `xpbd.wgsl`).
    pub const LAYER_SUMS: u32 = 43;
    /// Per substep, where the body carries each pinned particle it holds
    /// (see `carried_rows`).
    pub const CARRIED: u32 = 44;
    /// Bones, then their particles.
    pub const BONES: u32 = 45;
    /// The cloth's edges: their two particles.
    pub const EDGE_ENDS: u32 = 46;
    /// Per edge, what its middle touches of the body (see `edge_touch`).
    pub const EDGE_TOUCHES: u32 = 47;
    /// Per particle, the edges it ends.
    pub const EDGES_OF: u32 = 48;
    /// Bindings the kernels only read.
    pub const READ_ONLY: [u32; 26] = [
        PDATA, MEMBRANES, HINGES, SEAMS, EDGE_ROWS, SEWN, EXCLUDED, SDF_SLOTS, SDF_VALUES, GRAB,
        BODY, CLOSURES, GARMENT, INCIDENT, TRIANGLES, ELASTICS, PARTNER, LOOSE, FIXES, STACKS,
        WELDS, PROBES, HINGE_ROWS, CARRIED, EDGE_ENDS, EDGES_OF,
    ];
}

/// The kernels (entry points of `xpbd.wgsl`) and the group-1 bindings
/// each uses; a kernel's index here is its id.
mod kernel {
    use super::bind::*;

    pub const PREDICT: usize = 0;
    pub const MEMBRANE: usize = 1;
    pub const HINGE: usize = 2;
    pub const SEAM: usize = 3;
    pub const PULL: usize = 4;
    pub const COLLIDE: usize = 5;
    pub const EDGES: usize = 6;
    pub const APPLY: usize = 7;
    pub const VELOCITY: usize = 8;
    pub const HASH_CLEAR: usize = 9;
    pub const HASH_COUNT: usize = 10;
    pub const HASH_SCAN: usize = 11;
    pub const HASH_SCATTER: usize = 12;
    pub const FIND_NEIGHBOURS: usize = 13;
    pub const SELF_COUNT: usize = 14;
    pub const SELF_GATHER: usize = 15;
    pub const SELF_APPLY: usize = 16;
    pub const CLOSURE: usize = 17;
    pub const TRI_CLEAR: usize = 18;
    pub const LAYER_RESET: usize = 19;
    pub const LAYER_MOVED: usize = 20;
    pub const LAYER_FIND: usize = 21;
    pub const LAYER_SOLVE: usize = 22;
    pub const LAYER_LIE: usize = 23;
    pub const LAYER_COLLECT: usize = 24;
    pub const ELASTIC: usize = 25;
    pub const SHARE: usize = 26;
    pub const AIR: usize = 27;
    pub const UNTANGLE: usize = 28;
    pub const STACK: usize = 29;
    pub const WELD_FOLD: usize = 30;
    pub const WELD_SPREAD: usize = 31;

    pub const TRI_COUNT: usize = 32;
    pub const TRI_SCAN: usize = 33;
    pub const TRI_SCATTER: usize = 34;
    pub const LAYER_THROUGH: usize = 35;
    pub const SELF_MOVED: usize = 36;
    pub const SELF_PAIRED: usize = 37;
    pub const SELF_RESET: usize = 38;
    pub const HINGE_GATHER: usize = 39;
    pub const HINGE_JACOBI: usize = 40;
    pub const LAYER_APPLY: usize = 41;
    pub const CARRY: usize = 42;
    pub const BONE: usize = 43;
    pub const EDGE_TOUCH: usize = 44;

    /// The kernels whose hash is the triangles'.
    pub const OF_TRIANGLES: [usize; 6] = [
        TRI_CLEAR,
        TRI_COUNT,
        TRI_SCAN,
        TRI_SCATTER,
        LAYER_FIND,
        LAYER_THROUGH,
    ];

    pub const ALL: [(&str, &[u32]); 45] = [
        ("predict", &[X, PREV, VEL, PDATA]),
        ("membrane", &[X, MEMBRANES, WELDS]),
        ("hinge", &[X, HINGES, WELDS]),
        ("seam", &[X, SEAMS, WELDS]),
        ("pull", &[X, PDATA, GRAB]),
        (
            "collide",
            &[X, PREV, PDATA, NEARBY, SDF_SLOTS, SDF_VALUES, BODY, PRESS],
        ),
        ("edges", &[PDATA, DELTA, EDGE_TOUCHES, EDGES_OF]),
        ("apply", &[X, PREV, PDATA, DELTA]),
        ("velocity", &[X, PREV, VEL, PDATA]),
        ("hash_clear", &[CELL_COUNT, NEIGHBOUR_COUNT]),
        ("hash_count", &[X, PDATA, CELL_COUNT, NEIGHBOUR_COUNT]),
        ("hash_scan", &[CELL_COUNT, CELL_START, NEIGHBOUR_COUNT]),
        (
            "hash_scatter",
            &[X, PDATA, CELL_COUNT, SORTED, NEIGHBOUR_COUNT],
        ),
        (
            "find_neighbours",
            &[
                X,
                PDATA,
                EXCLUDED,
                CELL_START,
                SORTED,
                NEIGHBOURS,
                NEIGHBOUR_COUNT,
                GARMENT,
            ],
        ),
        (
            "self_count",
            &[X, PDATA, NEIGHBOURS, NEIGHBOUR_COUNT, CONTACTS, LOOSE],
        ),
        (
            "self_gather",
            &[
                X,
                PDATA,
                DELTA,
                SEWN,
                NEIGHBOURS,
                NEIGHBOUR_COUNT,
                CONTACTS,
                LOOSE,
            ],
        ),
        ("self_apply", &[X, DELTA, SEWN]),
        ("closure", &[X, PREV, CLOSURES, WELDS]),
        ("tri_clear", &[CELL_COUNT, TOUCHES]),
        ("layer_reset", &[TOUCHES]),
        ("layer_moved", &[X, TOUCHES, GATHERED]),
        (
            "layer_find",
            &[
                X, PDATA, CELL_START, SORTED, GARMENT, TRIANGLES, TOUCHES, GATHERED,
            ],
        ),
        (
            "layer_solve",
            &[
                X,
                PREV,
                PDATA,
                NEARBY,
                SEWN,
                TRIANGLES,
                TOUCHES,
                LAYER_DELTA,
            ],
        ),
        (
            "layer_lie",
            &[X, TRIANGLES, TOUCHES, SDF_SLOTS, SDF_VALUES, BODY],
        ),
        ("layer_collect", &[X, LAYER_DELTA, DELTA, SEWN, LAYER_SUMS]),
        ("elastic", &[X, ELASTICS, PRESS, WELDS]),
        ("share", &[X, PREV, PRESS, PARTNER]),
        ("air", &[X, VEL, PDATA, INCIDENT, TRIANGLES]),
        ("untangle", &[X, PREV, PDATA, DELTA, SEWN, FIXES]),
        ("stack", &[X, PREV, PDATA, STACKS, WELDS]),
        ("weld_fold", &[X, PDATA, WELDS]),
        ("weld_spread", &[X, WELDS]),
        ("tri_count", &[X, CELL_COUNT, TRIANGLES, TOUCHES, PROBES]),
        ("tri_scan", &[CELL_COUNT, CELL_START, TOUCHES]),
        (
            "tri_scatter",
            &[X, CELL_COUNT, SORTED, TRIANGLES, TOUCHES, PROBES],
        ),
        (
            "layer_through",
            &[
                X, EDGE_ROWS, GARMENT, CELL_START, SORTED, TRIANGLES, TOUCHES,
            ],
        ),
        ("self_moved", &[X, NEIGHBOUR_COUNT, PAIRED]),
        ("self_paired", &[X, NEIGHBOUR_COUNT, PAIRED]),
        ("self_reset", &[NEIGHBOUR_COUNT]),
        ("hinge_gather", &[X, HINGE_DX, HINGE_ROWS]),
        ("hinge_jacobi", &[X, HINGES, WELDS, HINGE_DX]),
        ("layer_apply", &[X, PREV, DELTA, SEWN, LAYER_SUMS]),
        ("carry", &[X, CARRIED]),
        ("bone", &[X, BONES, WELDS]),
        (
            "edge_touch",
            &[
                X,
                PDATA,
                NEARBY,
                EDGE_ENDS,
                EDGE_TOUCHES,
                SDF_SLOTS,
                SDF_VALUES,
                BODY,
            ],
        ),
    ];
}

/// The solver's kernels compiled for a device: made once and shared by
/// every solver on it (compiling them is most of the cost of a solver,
/// ~25 ms, and the app rebuilds its solver on pattern edits).
#[derive(Debug, Clone)]
pub struct GpuContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    uniform_layout: wgpu::BindGroupLayout,
    /// Per kernel id: the layout of its group 1, and its pipeline.
    kernels: Vec<(wgpu::BindGroupLayout, wgpu::ComputePipeline)>,
    /// The last body uploaded, reused while it is the same: the app
    /// rebuilds its solver on pattern edits, and a body's distance field
    /// is ~7 MB.
    body: Arc<Mutex<Option<BodyBuffers>>>,
}

/// A body's distance field on the GPU, and what it was made from.
#[derive(Debug)]
struct BodyBuffers {
    slots: Vec<u32>,
    field: Vec<u32>,
    slots_buffer: wgpu::Buffer,
    field_buffer: wgpu::Buffer,
}

/// A storage buffer holding `bytes` (at least 16: a binding cannot be
/// empty).
fn storage(
    device: &wgpu::Device,
    label: &str,
    bytes: &[u8],
    extra: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let mut contents = bytes.to_vec();
    contents.resize(contents.len().max(16), 0);
    wgpu::util::DeviceExt::create_buffer_init(
        device,
        &wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: &contents,
            usage: wgpu::BufferUsages::STORAGE | extra,
        },
    )
}

impl GpuContext {
    /// Compile the kernels on `device`. Fails, without side effects on
    /// the device, if the GPU refuses any of it.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, GpuSimError> {
        scoped(device, || Self::compile(device, queue))
    }

    fn compile(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let source = format!(
            "const LAYER_WORDS: u32 = {LAYER_WORDS}u;\nconst SKIN: f32 = {SKIN:?};\nconst NEAR: f32 = {NEAR:?};\nconst BAND: f32 = {BAND:?};\n\
             const BRICK: u32 = {BRICK}u;\nconst MAX_NEIGHBOURS: u32 = {MAX_NEIGHBOURS}u;\n\
             const ITERATIONS: u32 = {ITERATIONS}u;\nconst ON_SKIN: f32 = {ON_SKIN:?};\n\
             const CLOSURE_COMPLIANCE: f32 = {CLOSURE_COMPLIANCE:?};\n\
             const CLOSING_SPEED: f32 = {CLOSING_SPEED:?};\n\
             const BAND_COMPLIANCE: f32 = {BAND_COMPLIANCE:?};\n\
             const MAX_TOUCHES: u32 = {MAX_TOUCHES}u;\nconst LAYER_SKIN: f32 = {LAYER_SKIN:?};\n\
             const OVERHANG: f32 = {OVERHANG:?};\nconst RECOVER: f32 = {RECOVER:?};\n\
             const RECOVERY_SPEED: f32 = {RECOVERY_SPEED:?};\n\
             const SETTLING_DAMPING: f32 = {SETTLING_DAMPING:?};\n\
             const SETTLING_SPEED: f32 = {SETTLING_SPEED:?};\n\
             const AIR_DRAG: f32 = {AIR_DRAG:?};\n\
             const OPEN_SEAM: f32 = {OPEN_SEAM:?};\nconst BORDER: u32 = {BORDER}u;\n\
             const MARGIN: f32 = {MARGIN:?};\nconst FIXED: f32 = {FIXED:?};\n\
             const LAYER_RELAXATION: f32 = {LAYER_RELAXATION:?};\n\
             const LAYER_BATCH_RELAXATION: f32 = {LAYER_BATCH_RELAXATION:?};\n\
             const TURNED: f32 = {TURNED:?};\nconst UNTANGLE_GAP: f32 = {UNTANGLE_GAP:?};\n{}",
            include_str!("shaders/xpbd.wgsl")
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloth xpbd"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let uniform_entry = |binding: u32, dynamic: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloth uniforms"),
            entries: &[
                uniform_entry(0, true),
                uniform_entry(1, true),
                uniform_entry(2, false),
            ],
        });
        let kernels = kernel::ALL
            .iter()
            .map(|(entry, bindings)| {
                let entries: Vec<wgpu::BindGroupLayoutEntry> = bindings
                    .iter()
                    .map(|b| wgpu::BindGroupLayoutEntry {
                        binding: *b,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage {
                                read_only: bind::READ_ONLY.contains(b),
                            },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    })
                    .collect();
                let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(entry),
                    entries: &entries,
                });
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(entry),
                        bind_group_layouts: &[Some(&uniform_layout), Some(&layout)],
                        immediate_size: 0,
                    });
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                });
                (layout, pipeline)
            })
            .collect();
        Self {
            device: device.clone(),
            queue: queue.clone(),
            uniform_layout,
            kernels,
            body: Arc::new(Mutex::new(None)),
        }
    }

    /// The buffers of a body's field: its `slots`, and the words of
    /// `field` (see [`field_words`]). The last ones if they hold the same
    /// field, new ones otherwise.
    fn body_buffers(&self, slots: &[u32], field: Vec<u32>) -> (wgpu::Buffer, wgpu::Buffer) {
        let make = |field: Vec<u32>| BodyBuffers {
            slots: slots.to_vec(),
            slots_buffer: storage(
                &self.device,
                "body slots",
                bytemuck::cast_slice(slots),
                wgpu::BufferUsages::empty(),
            ),
            field_buffer: storage(
                &self.device,
                "body field",
                bytemuck::cast_slice(&field),
                wgpu::BufferUsages::empty(),
            ),
            field,
        };
        let Ok(mut cached) = self.body.lock() else {
            let b = make(field);
            return (b.slots_buffer, b.field_buffer);
        };
        let b = match cached.take() {
            Some(b) if b.slots == slots && b.field == field => b,
            _ => make(field),
        };
        let out = (b.slots_buffer.clone(), b.field_buffer.clone());
        *cached = Some(b);
        out
    }
}

/// Run `f` and fail if the device reports a validation or out-of-memory
/// error meanwhile (on this thread).
fn scoped<T>(device: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T, GpuSimError> {
    let scopes = [
        device.push_error_scope(wgpu::ErrorFilter::Validation),
        device.push_error_scope(wgpu::ErrorFilter::OutOfMemory),
    ];
    let out = f();
    // Pop in reverse order of pushing.
    for scope in scopes.into_iter().rev() {
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(GpuSimError::Setup(e.to_string()));
        }
    }
    Ok(out)
}

/// One dispatch of a kernel: its id, the uniform slot of its range and how
/// many workgroups.
#[derive(Debug, Clone, Copy)]
struct Dispatch {
    kernel: usize,
    range: u32,
    groups: u32,
}

/// Where the time of a frame went.
#[derive(Debug, Clone, Copy, Default)]
pub struct StepTimes {
    /// On the CPU: uniforms, untangling.
    pub before: Duration,
    /// On the GPU, part after part, until the positions are read back.
    pub gpu: Duration,
    /// On the CPU: the frame's statistics.
    pub after: Duration,
}

/// How long a part of a frame aims to take on the GPU: a view drawn
/// meanwhile waits for one part, not for the frame (spec 90).
const PART_TIME: Duration = Duration::from_millis(4);

/// The GPU cloth solver.
pub struct GpuSolver {
    times: StepTimes,
    /// The time of a substep on the GPU, over the last frame.
    substep_time: Option<Duration>,
    /// Substeps in each part, instead of as many as fit [`PART_TIME`].
    part_substeps: Option<u32>,
    orders: Superseded,
    context: GpuContext,
    /// Per kernel id: its group 1 on this solver's buffers.
    groups: Vec<wgpu::BindGroup>,
    uniforms: wgpu::BindGroup,
    step_buffer: wgpu::Buffer,
    scene_buffer: wgpu::Buffer,
    grab_buffer: wgpu::Buffer,
    /// Per part, its box (rest pose: low, high); then per substep and
    /// part, the part's motion at the substep's end, its inverse and its
    /// motion at the start (each a quaternion and a translation).
    body_buffer: wgpu::Buffer,
    motion: Option<BodyMotion>,
    /// The pinned particles the body carries, and where in each substep.
    followers: Vec<Follower>,
    carried_buffer: wgpu::Buffer,
    /// Where the cloth can be ([`r3d_sim::reach`]).
    reach: Reach,
    x_buffer: wgpu::Buffer,
    /// Where the particles were when the layers' candidates were gathered,
    /// and whether each is dressed.
    gathered_buffer: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// Once per frame, before the substeps.
    frame_passes: Vec<Dispatch>,
    /// Every substep.
    substep_passes: Vec<Dispatch>,
    /// Self-collision's pushes, batch by batch, in the quiet sewing and
    /// after it (empty without self-collision).
    self_passes: [Vec<Dispatch>; 2],
    /// Before each substep but the first while sewing, then every
    /// [`REGATHER_EVERY`]th.
    regather_passes: Vec<Dispatch>,
    /// The grab's dispatch, inserted after self-collision while held.
    pull: Dispatch,
    /// Where `pull` goes in `substep_passes`.
    pull_at: usize,
    /// Where self-collision's pushes go in `substep_passes`, then
    /// untangling's while the cloth is untangled (`untangle` then
    /// `self_apply`).
    untangle_at: usize,
    untangling: Untangling,
    /// The rows of the pairs not repelled and of the pushes, and whether
    /// the last ones written have rows.
    loose_buffer: wgpu::Buffer,
    fixes_buffer: wgpu::Buffer,
    rows_written: bool,
    scene: SceneUniform,
    joins: Joins,
    inv_mass: Vec<f32>,
    seams: Vec<[u32; 2]>,
    closures: Vec<[u32; 2]>,
    has_seams: bool,
    /// No gravity, and the stuffing's pressure (Pa).
    weightless: bool,
    pressure: f32,
    /// The last frame's length (s; 0 before the first).
    last_dt: f32,
    /// Positions read back after the last step, and before it.
    x: Vec<Vec3>,
    start: Vec<Vec3>,
    grab: Option<Vec3>,
    time: f32,
    /// When the closures began to close.
    closing_since: f32,
    stats: StepStats,
}

impl std::fmt::Debug for GpuSolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuSolver")
            .field("particles", &self.x.len())
            .field("dispatches_per_substep", &self.substep_passes.len())
            .field("time", &self.time)
            .finish()
    }
}

/// What welding rewrites: the constraints as built (in colour order, on
/// the pattern's particles) and their buffers.
struct Joins {
    welds: Welds,
    weldable: Vec<bool>,
    membranes: Vec<GpuMembrane>,
    hinges: Vec<GpuHinge>,
    seams: Vec<[u32; 2]>,
    closures: Vec<GpuClosure>,
    stacks: Vec<GpuStack>,
    elastics: Vec<GpuElastic>,
    /// The bones, and their particles.
    rods: Vec<GpuBone>,
    boned: Vec<GpuBone>,
    partner: Vec<u32>,
    /// By binding.
    buffers: HashMap<u32, wgpu::Buffer>,
}

impl Joins {
    /// Write the constraints on the welded groups' particles.
    fn write(&self, queue: &wgpu::Queue) {
        let rep = |v: u32| self.welds.rep(v);
        let pairs =
            |list: &[[u32; 2]]| -> Vec<[u32; 2]> { list.iter().map(|p| p.map(rep)).collect() };
        let closures: Vec<GpuClosure> = self
            .closures
            .iter()
            .map(|c| GpuClosure {
                v: c.v.map(rep),
                ..*c
            })
            .collect();
        let membranes: Vec<GpuMembrane> = self
            .membranes
            .iter()
            .map(|m| GpuMembrane {
                v: [rep(m.v[0]), rep(m.v[1]), rep(m.v[2]), 0],
                ..*m
            })
            .collect();
        let hinges: Vec<GpuHinge> = self
            .hinges
            .iter()
            .map(|h| GpuHinge {
                v: h.v.map(rep),
                ..*h
            })
            .collect();
        let stacks: Vec<GpuStack> = self
            .stacks
            .iter()
            .map(|s| GpuStack {
                v: s.v.map(rep),
                ..*s
            })
            .collect();
        let elastics: Vec<GpuElastic> = self
            .elastics
            .iter()
            .map(|e| GpuElastic {
                v: e.v.map(rep),
                ..*e
            })
            .collect();
        let boned = self.boned.iter().map(|b| GpuBone {
            v: [rep(b.v[0]), 0, 0, 0],
            ..*b
        });
        let bones: Vec<GpuBone> = self.rods.iter().copied().chain(boned).collect();
        let n = self.partner.len();
        let words: [(u32, Vec<u8>); 9] = [
            (bind::MEMBRANES, bytemuck::cast_slice(&membranes).to_vec()),
            (bind::HINGES, bytemuck::cast_slice(&hinges).to_vec()),
            (
                bind::SEAMS,
                bytemuck::cast_slice(&pairs(&self.seams)).to_vec(),
            ),
            (bind::CLOSURES, bytemuck::cast_slice(&closures).to_vec()),
            (bind::STACKS, bytemuck::cast_slice(&stacks).to_vec()),
            (bind::ELASTICS, bytemuck::cast_slice(&elastics).to_vec()),
            (bind::BONES, bytemuck::cast_slice(&bones).to_vec()),
            (
                bind::PARTNER,
                bytemuck::cast_slice(&self.welds.partners(&self.partner)).to_vec(),
            ),
            (
                bind::WELDS,
                bytemuck::cast_slice(&weld_words(&self.welds, n)).to_vec(),
            ),
        ];
        for (b, bytes) in words {
            if let Some(buffer) = self.buffers.get(&b)
                && !bytes.is_empty()
            {
                queue.write_buffer(buffer, 0, &bytes);
            }
        }
    }
}

/// The welded groups of `n` particles for the kernels: per particle the
/// inverse mass the constraints use (f32 bits), then rows (see [`csr`])
/// of each group's other particles, padded to `3n + 1` words (the most
/// rows can take: each particle is in at most one).
fn weld_words(welds: &Welds, n: usize) -> Vec<u32> {
    let mut words: Vec<u32> = welds.inv_mass().iter().map(|w| w.to_bits()).collect();
    words.extend(csr(welds.others().iter().map(Vec::as_slice)));
    words.resize(3 * n + 1, 0);
    words
}

/// Greedy colouring of constraints over `n` particles: no two constraints
/// of a colour share a particle. Returns the constraints' order (by colour,
/// then index) and each colour's `(start, count)` in that order.
fn colour(items: &[impl AsRef<[u32]>], n: usize) -> (Vec<usize>, Vec<(u32, u32)>) {
    let mut used: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut colours: Vec<Vec<usize>> = Vec::new();
    for (k, item) in items.iter().map(AsRef::as_ref).enumerate() {
        let mut c = 0u32;
        while item
            .iter()
            .any(|v| used.get(*v as usize).is_some_and(|u| u.contains(&c)))
        {
            c += 1;
        }
        for v in item {
            if let Some(u) = used.get_mut(*v as usize) {
                u.push(c);
            }
        }
        let c = c as usize;
        if colours.len() <= c {
            colours.resize_with(c + 1, Vec::new);
        }
        colours[c].push(k);
    }
    let mut order = Vec::with_capacity(items.len());
    let mut ranges = Vec::with_capacity(colours.len());
    for list in colours {
        ranges.push((order.len() as u32, list.len() as u32));
        order.extend(list);
    }
    (order, ranges)
}

/// Rows as one array: entries `0..=n` are where each row starts (absolute
/// indices), the rows follow.
fn csr<'a>(rows: impl ExactSizeIterator<Item = &'a [u32]>) -> Vec<u32> {
    let n = rows.len();
    let mut out = vec![0u32; n + 1];
    let mut items = Vec::new();
    for (i, row) in rows.enumerate() {
        out[i] = (n + 1 + items.len()) as u32;
        items.extend_from_slice(row);
    }
    out[n] = (n + 1 + items.len()) as u32;
    out.extend(items);
    out
}

/// The first `size` bytes of `buffer` (a slot of a dynamic uniform).
fn sized(buffer: &wgpu::Buffer, size: u64) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: 0,
        size: wgpu::BufferSize::new(size),
    })
}

fn groups(count: u32) -> u32 {
    count.div_ceil(WORKGROUP)
}

/// Bytes per bone and substep in the body buffer: three rigid motions of
/// two `vec4f` each.
const BODY_BYTES: u64 = 3 * 2 * 16;

/// A body's field as the kernels read it, in 32-bit words: its values,
/// then per value its node's vertex, then per vertex its skin weights
/// (four bone indices in one word, then four weights).
fn field_words(grid: &r3d_sim::collide::Grid<'_>) -> Vec<u32> {
    let mut words: Vec<u32> = grid.values.iter().map(|v| v.to_bits()).collect();
    words.extend_from_slice(grid.nodes);
    for s in grid.skin {
        words.push(u32::from_le_bytes(s.bones));
        words.extend(s.weights.map(f32::to_bits));
    }
    words
}

/// The body buffer's rows for a frame from `time` in substeps of `h`:
/// per substep and part, its motion at the substep's end (quaternion,
/// translation), the inverse of that, and its motion at the start.
fn body_rows(motion: &BodyMotion, time: f32, h: f32, substeps: u32, parts: usize) -> Vec<[f32; 4]> {
    let rigid = |r: &Rigid| {
        let t = r.translation;
        [r.rotation.to_array(), [t.x, t.y, t.z, 0.0]]
    };
    let mut rows = Vec::with_capacity(substeps as usize * parts * 6);
    let mut before = motion.at(time);
    for s in 1..=substeps {
        let now = motion.at(time + s as f32 * h);
        for k in 0..parts {
            let (Some(n), Some(b)) = (now.get(k), before.get(k)) else {
                rows.extend([[0.0, 0.0, 0.0, 1.0], [0.0; 4]].repeat(3));
                continue;
            };
            rows.extend(rigid(n));
            rows.extend(rigid(&n.inverse()));
            rows.extend(rigid(b));
        }
        before = now;
    }
    rows
}

/// The carried particles' rows for a frame from `time` in substeps of `h`:
/// per substep, where the body has each at its end, and which it is.
fn carried_rows(
    motion: &BodyMotion,
    followers: &[Follower],
    time: f32,
    h: f32,
    substeps: u32,
) -> Vec<[f32; 4]> {
    (1..=substeps)
        .flat_map(|s| {
            let bones = motion.at(time + s as f32 * h);
            followers.iter().map(move |f| {
                let p = f.at(&bones);
                // Indices are exact in an f32 below 2²⁴.
                [p.x, p.y, p.z, f.particle as f32]
            })
        })
        .collect()
}

fn vec4s(v: &[Vec3]) -> Vec<[f32; 4]> {
    v.iter().map(|p| [p.x, p.y, p.z, 0.0]).collect()
}

/// The layers' gathering buffer: where each particle was, and whether it
/// is dressed (r3d-sim `LayerContact::candidates`).
fn gathered(x: &[Vec3], dressed: bool) -> Vec<[f32; 4]> {
    let w = if dressed { 1.0 } else { 0.0 };
    x.iter().map(|p| [p.x, p.y, p.z, w]).collect()
}

impl GpuSolver {
    pub fn new(context: &GpuContext, scene: SimScene) -> Result<Self, GpuSimError> {
        Self::from_model(context, Model::new(scene))
    }

    /// Upload `model`. Fails, without side effects on the device, if the
    /// GPU refuses it.
    pub fn from_model(context: &GpuContext, model: Model) -> Result<Self, GpuSimError> {
        scoped(&context.device, || Self::build(context, model))?
    }

    fn build(context: &GpuContext, model: Model) -> Result<Self, GpuSimError> {
        let (device, queue) = (&context.device, &context.queue);
        let n = model.positions.len();
        let n32 = u32::try_from(n).map_err(|_| GpuSimError::Setup("too many particles".into()))?;

        // Constraints, reordered by colour, the colours made on the
        // groups every allowed weld would make.
        let fixed = all_welded(n, &model.seams, &model.weldable);
        let f = |v: u32| fixed.get(v as usize).copied().unwrap_or(v);
        let (membrane_order, membrane_ranges) = colour(
            &model
                .membranes
                .iter()
                .map(|m| m.v.map(f))
                .collect::<Vec<_>>(),
            n,
        );
        let membranes: Vec<GpuMembrane> = membrane_order
            .iter()
            .filter_map(|k| model.membranes.get(*k))
            .map(|m| GpuMembrane {
                v: [m.v[0], m.v[1], m.v[2], 0],
                coef: [m.cu.x, m.cu.y, m.cv.x, m.cv.y],
                alpha: [m.alpha_u, m.alpha_v, m.alpha_s, m.buckling],
            })
            .collect();
        // Hinges (xpbd.wgsl `hinge_jacobi`): the soft ones all at once,
        // first, then the stiff ones in colour order. Per group every
        // allowed weld would make, the hinge corners on it.
        let mut on_group = vec![0u32; n];
        for h in &model.hinges {
            for v in h.v {
                if let Some(c) = on_group.get_mut(f(v) as usize) {
                    *c += 1;
                }
            }
        }
        let most = |h: &Hinge| {
            h.v.iter()
                .map(|v| on_group.get(f(*v) as usize).copied().unwrap_or(1))
                .max()
                .unwrap_or(1)
                .max(1) as f32
        };
        // Soft at the drape's step with its own bending; while sewn,
        // stiffer and at the quiet sewing's longer step, the split keeps
        // the soft ones from overshooting (the sewing only relaxes).
        let h2 = (NOMINAL_FRAME / SUBSTEPS as f32).powi(2);
        let soft = |h: &Hinge| {
            let w =
                h.v.iter()
                    .map(|v| model.inv_mass.get(*v as usize).copied().unwrap_or(0.0))
                    .fold(0.0, f32::max);
            h.alpha / h2 >= (most(h) - 1.0) * w * h.gradient
        };
        let gpu_hinge = |h: &Hinge| GpuHinge {
            v: h.v,
            alpha: [
                h.alpha,
                h.alpha_sewing,
                most(h),
                if h.folded { -h.gradient } else { h.gradient },
            ],
        };
        let (soft_hinges, stiff_hinges): (Vec<&Hinge>, Vec<&Hinge>) =
            model.hinges.iter().partition(|h| soft(h));
        let (stiff_order, stiff_ranges) = colour(
            &stiff_hinges.iter().map(|h| h.v.map(f)).collect::<Vec<_>>(),
            n,
        );
        let hinges: Vec<GpuHinge> = soft_hinges
            .iter()
            .map(|h| gpu_hinge(h))
            .chain(
                stiff_order
                    .iter()
                    .filter_map(|k| stiff_hinges.get(*k))
                    .map(|h| gpu_hinge(h)),
            )
            .collect();
        let soft_count = u32::try_from(soft_hinges.len())
            .map_err(|_| GpuSimError::Setup("too many hinges".into()))?;
        let mut corners: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (k, h) in (0u32..).zip(&soft_hinges) {
            for (j, v) in (0u32..).zip(h.v) {
                if let Some(row) = corners.get_mut(f(v) as usize) {
                    row.push(4 * k + j);
                }
            }
        }
        let hinge_rows = csr(corners.iter().map(Vec::as_slice));
        let stiff_ranges: Vec<(u32, u32)> = stiff_ranges
            .iter()
            .map(|(start, count)| (start + soft_count, *count))
            .collect();
        let (seam_order, seam_ranges) =
            colour(&model.seams.iter().map(|s| s.map(f)).collect::<Vec<_>>(), n);
        let seams: Vec<[u32; 2]> = seam_order
            .iter()
            .filter_map(|k| model.seams.get(*k))
            .copied()
            .collect();
        let (closure_order, closure_ranges) = colour(
            &model.closures.iter().map(|c| c.map(f)).collect::<Vec<_>>(),
            n,
        );
        let closures: Vec<GpuClosure> = closure_order
            .iter()
            .filter_map(|k| {
                Some(GpuClosure {
                    v: *model.closures.get(*k)?,
                    gap: *model.closure_gaps.get(*k)?,
                    length: *model.closure_lengths.get(*k)?,
                })
            })
            .collect();
        let (stack_order, stack_ranges) = colour(
            &model
                .stacks
                .iter()
                .map(|s| [s.particle, s.triangle[0], s.triangle[1], s.triangle[2]].map(f))
                .collect::<Vec<_>>(),
            n,
        );
        let stacks: Vec<GpuStack> = stack_order
            .iter()
            .filter_map(|k| model.stacks.get(*k))
            .map(|s| GpuStack {
                v: [s.particle, s.triangle[0], s.triangle[1], s.triangle[2]],
                w: [
                    s.bary[0],
                    s.bary[1],
                    s.bary[2],
                    if s.outside { 1.0 } else { -1.0 },
                ],
            })
            .collect();
        let (elastic_order, elastic_ranges) = colour(
            &model
                .elastics
                .iter()
                .map(|e| e.v.map(f))
                .collect::<Vec<_>>(),
            n,
        );
        let elastics: Vec<GpuElastic> = elastic_order
            .iter()
            .filter_map(|k| model.elastics.get(*k))
            .map(|e| GpuElastic {
                v: e.v,
                full: e.full,
                rest: e.rest,
                inv_stiffness: 1.0 / e.stiffness,
                _pad: [0.0; 3],
            })
            .collect();

        let (bone_order, bone_ranges) = colour(
            &model
                .bones
                .iter()
                .map(|b| b.particles.iter().map(|v| f(*v)).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            n,
        );
        let (mut rods, mut boned) = (Vec::new(), Vec::new());
        for b in bone_order.iter().filter_map(|k| model.bones.get(*k)) {
            rods.push(GpuBone {
                v: [
                    (model.bones.len() + boned.len()) as u32,
                    b.particles.len() as u32,
                    u32::from(b.closed),
                    0,
                ],
                k: [b.bending, 0.0, 0.0, 0.0],
                y: [0.0; 4],
                last: [0.0; 4],
            });
            // An open bone's last particle has no stretch after it.
            let lengths = b.lengths.iter().copied().chain([0.0]);
            boned.extend(b.particles.iter().zip(lengths).map(|(v, length)| GpuBone {
                v: [*v, 0, 0, 0],
                k: [length, 0.0, 0.0, 0.0],
                y: [0.0; 4],
                last: [0.0; 4],
            }));
        }
        let bones: Vec<GpuBone> = rods.iter().chain(&boned).copied().collect();

        // Per-particle rows.
        let mut adjacent: Vec<Vec<u32>> = vec![Vec::new(); n];
        let mut edges_of: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (k, [a, b]) in (0u32..).zip(&model.edges) {
            adjacent[*a as usize].push(*b);
            adjacent[*b as usize].push(*a);
            edges_of[*a as usize].push(k);
            edges_of[*b as usize].push(k);
        }
        let edge_csr = csr(adjacent.iter().map(Vec::as_slice));
        let edges_of = csr(edges_of.iter().map(Vec::as_slice));
        let contact = &model.self_contact;
        let sewn_csr = csr(contact.sewn.iter().map(Vec::as_slice));
        let excluded_csr = csr(contact.excluded.iter().map(Vec::as_slice));
        let pdata: Vec<[f32; 4]> = (0..n)
            .map(|i| {
                [
                    model.inv_mass[i],
                    model.thickness[i],
                    model.friction[i],
                    model.damping[i],
                ]
            })
            .chain(contact.radius.iter().map(|r| [*r, 0.0, 0.0, 0.0]))
            .collect();

        // The body's field, with its skin if it moves.
        let (sdf_origin, sdf_dims, sdf_slots, field, values) = match &model.collider {
            Some(mesh) => {
                let g = mesh.grid();
                let d = g.dims.map(|d| d as u32);
                (
                    [g.origin.x, g.origin.y, g.origin.z, g.voxel],
                    [d[0], d[1], d[2], 1],
                    g.slots,
                    field_words(&g),
                    g.values.len() as u32,
                )
            }
            None => ([0.0, 0.0, 0.0, 1.0], [0; 4], &[][..], Vec::new(), 0),
        };
        let part_boxes: Vec<[f32; 4]> = match (&model.collider, &model.motion) {
            (Some(mesh), Some(_)) => mesh
                .part_boxes()
                .iter()
                .flat_map(|(lo, hi)| [[lo.x, lo.y, lo.z, 0.0], [hi.x, hi.y, hi.z, 0.0]])
                .collect(),
            _ => Vec::new(),
        };
        let parts = match &model.motion {
            Some(m) => (part_boxes.len() / 2).min(m.parts()) as u32,
            None => 0,
        };
        let self_collision = n > 1 && contact.radius.iter().any(|r| *r > 0.0);
        // Contacts between garments: their triangles (the cloth's, then
        // the seams' bridges) and each particle's.
        let layers = &model.layers;
        let layered = layers.reach > 0.0 && n > 1;
        let probes: Vec<GpuProbe> = layers
            .probes
            .iter()
            .map(|p| GpuProbe {
                weights: p.weights,
                triangle: p.triangle,
            })
            .collect();
        let probe_count = u32::try_from(probes.len())
            .map_err(|_| GpuSimError::Setup("too many triangles".into()))?;
        let table = (2 * n)
            .max(probes.len())
            .next_power_of_two()
            .clamp(256, 1 << 20) as u32;
        let layer_tris: Vec<GpuLayerTri> = layers
            .triangles
            .iter()
            .enumerate()
            .map(|(k, t)| GpuLayerTri {
                v: [
                    t[0],
                    t[1],
                    t[2],
                    u32::from(layers.triangle_garment.get(k).copied().unwrap_or(0))
                        | u32::from(layers.free.get(k).copied().unwrap_or(0)) << 16,
                ],
                bridged: k
                    .checked_sub(layers.cloth)
                    .and_then(|b| layers.bridged.get(b).copied())
                    .unwrap_or(NONE),
                inflated: u32::from(model.inflated.get(k).copied().unwrap_or(false)),
                _pad: [0; 2],
            })
            .collect();
        let incident_csr = csr(layers.incident.iter().map(Vec::as_slice));
        // How each two layers lie (0: one cloth, 1: the first over the
        // second, 2: under it); left out when their numbers say it.
        let ranks = match layers.garment.iter().max() {
            Some(most) if !layers.order.by_number() => most + 1,
            _ => 0,
        };
        let garment_of: Vec<u32> = layers
            .garment
            .iter()
            .zip(&layers.incident)
            .map(|(g, of)| if of.is_empty() { NONE } else { u32::from(*g) })
            .chain((0..n32).map(|i| {
                let group = layers.sewn.get(i as usize).into_iter().flatten();
                group.copied().fold(i, u32::min)
            }))
            .chain((0..ranks).flat_map(|a| {
                (0..ranks).map(move |b| match layers.order.side(a, b) {
                    0 => 0,
                    1 => 1,
                    _ => 2,
                })
            }))
            .collect();
        let rows = u64::from(MAX_TOUCHES + 1) * n as u64;
        let scene = SceneUniform {
            sdf_origin,
            sdf_dims,
            ground: match model.ground {
                Some(y) => [1.0, y, 0.0, 0.0],
                None => [0.0; 4],
            },
            counts: [n32, table, 0, probe_count],
            body: [values, parts, 2 * values, 0],
            layers: [
                if layered { layers.reach } else { 0.0 },
                layers.cloth as f32,
                layers.triangles.len() as f32,
                f32::from(ranks),
            ],
        };

        // Buffers.
        use wgpu::BufferUsages as U;
        let storage = |label: &str, bytes: &[u8], extra: U| storage(device, label, bytes, extra);
        let (sdf_slots_buffer, sdf_values_buffer) = context.body_buffers(sdf_slots, field);
        let body_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("body motion"),
            size: (16 * part_boxes.len() as u64
                + BODY_BYTES * u64::from(SUBSTEPS) * u64::from(parts))
            .max(16),
            usage: U::STORAGE | U::COPY_DST,
            mapped_at_creation: false,
        });
        if parts > 0 {
            queue.write_buffer(&body_buffer, 0, bytemuck::cast_slice(&part_boxes));
        }
        let zeroed = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(16),
                usage: U::STORAGE,
                mapped_at_creation: false,
            })
        };
        let tangle_rows = |label: &str, words: usize| {
            storage(label, bytemuck::cast_slice(&no_rows(n, words)), U::COPY_DST)
        };
        let start = vec4s(&model.positions);
        let x_buffer = storage(
            "cloth x",
            bytemuck::cast_slice(&start),
            U::COPY_SRC | U::COPY_DST,
        );
        let prev_buffer = storage("cloth prev", bytemuck::cast_slice(&start), U::empty());
        let vel_buffer = storage(
            "cloth v",
            bytemuck::cast_slice(&vec![[0f32; 4]; n]),
            U::empty(),
        );
        let welds = Welds::new(&model.inv_mass);
        // Rewritten as seams are welded.
        let joined: HashMap<u32, wgpu::Buffer> = [
            (
                bind::MEMBRANES,
                storage(
                    "cloth membranes",
                    bytemuck::cast_slice(&membranes),
                    U::COPY_DST,
                ),
            ),
            (
                bind::HINGES,
                storage("cloth hinges", bytemuck::cast_slice(&hinges), U::COPY_DST),
            ),
            (
                bind::SEAMS,
                storage("cloth seams", bytemuck::cast_slice(&seams), U::COPY_DST),
            ),
            (
                bind::CLOSURES,
                storage(
                    "cloth closures",
                    bytemuck::cast_slice(&closures),
                    U::COPY_DST,
                ),
            ),
            (
                bind::STACKS,
                storage("cloth stacks", bytemuck::cast_slice(&stacks), U::COPY_DST),
            ),
            (
                bind::ELASTICS,
                storage(
                    "cloth elastics",
                    bytemuck::cast_slice(&elastics),
                    U::COPY_DST,
                ),
            ),
            (
                bind::BONES,
                storage("cloth bones", bytemuck::cast_slice(&bones), U::COPY_DST),
            ),
            (
                bind::PARTNER,
                storage(
                    "cloth partner",
                    bytemuck::cast_slice(&model.partner),
                    U::COPY_DST,
                ),
            ),
            (
                bind::WELDS,
                storage(
                    "cloth welds",
                    bytemuck::cast_slice(&weld_words(&welds, n)),
                    U::COPY_DST,
                ),
            ),
        ]
        .into_iter()
        .collect();
        let buffers: HashMap<u32, wgpu::Buffer> = [
            (
                bind::PDATA,
                storage("cloth pdata", bytemuck::cast_slice(&pdata), U::empty()),
            ),
            (bind::NEARBY, zeroed("cloth near", 4 * n as u64)),
            (bind::DELTA, zeroed("cloth delta", 2 * 16 * n as u64)),
            // Per particle: the elastics' pull and the seam's sliding share.
            (bind::PRESS, zeroed("cloth press", 32 * n as u64)),
            (
                bind::EDGE_ROWS,
                storage("cloth edges", bytemuck::cast_slice(&edge_csr), U::empty()),
            ),
            (
                bind::EDGE_ENDS,
                storage(
                    "cloth edge ends",
                    bytemuck::cast_slice(&model.edges),
                    U::empty(),
                ),
            ),
            (
                bind::EDGE_TOUCHES,
                zeroed("cloth edge touches", 32 * model.edges.len() as u64),
            ),
            (
                bind::EDGES_OF,
                storage(
                    "cloth edges of",
                    bytemuck::cast_slice(&edges_of),
                    U::empty(),
                ),
            ),
            (
                bind::SEWN,
                storage("cloth sewn", bytemuck::cast_slice(&sewn_csr), U::empty()),
            ),
            (
                bind::EXCLUDED,
                storage(
                    "cloth excluded",
                    bytemuck::cast_slice(&excluded_csr),
                    U::empty(),
                ),
            ),
            (bind::SDF_SLOTS, sdf_slots_buffer),
            (bind::SDF_VALUES, sdf_values_buffer),
            (
                bind::CELL_COUNT,
                zeroed("hash counts", 4 * u64::from(table)),
            ),
            (
                bind::CELL_START,
                zeroed("hash starts", 4 * (u64::from(table) + 1)),
            ),
            (bind::SORTED, zeroed("hash sorted", 4 * n as u64)),
            (
                bind::PROBES,
                storage("layer probes", bytemuck::cast_slice(&probes), U::empty()),
            ),
            (
                bind::TRI_CELL_COUNT,
                zeroed("layer hash counts", 4 * u64::from(table)),
            ),
            (
                bind::TRI_CELL_START,
                zeroed("layer hash starts", 4 * (u64::from(table) + 1)),
            ),
            (
                bind::TRI_SORTED,
                zeroed("layer hash sorted", 4 * u64::from(probe_count)),
            ),
            (
                bind::NEIGHBOURS,
                zeroed("cloth neighbours", 4 * u64::from(MAX_NEIGHBOURS) * n as u64),
            ),
            // The counts, then the flag raised (the first frame gathers).
            (bind::NEIGHBOUR_COUNT, {
                let mut words = vec![0u32; n];
                words.push(1);
                storage(
                    "cloth neighbour counts",
                    bytemuck::cast_slice(&words),
                    U::empty(),
                )
            }),
            (
                bind::PAIRED,
                storage("cloth paired", bytemuck::cast_slice(&start), U::empty()),
            ),
            (
                bind::HINGE_DX,
                zeroed("cloth hinge corrections", 64 * u64::from(soft_count)),
            ),
            (
                bind::HINGE_ROWS,
                storage(
                    "cloth hinge rows",
                    bytemuck::cast_slice(&hinge_rows),
                    U::empty(),
                ),
            ),
            (bind::CONTACTS, zeroed("cloth contacts", 4 * n as u64)),
            (
                bind::GARMENT,
                storage(
                    "cloth garments",
                    bytemuck::cast_slice(&garment_of),
                    U::empty(),
                ),
            ),
            (
                bind::INCIDENT,
                storage(
                    "layer incident",
                    bytemuck::cast_slice(&incident_csr),
                    U::empty(),
                ),
            ),
            (
                bind::TRIANGLES,
                storage(
                    "layer triangles",
                    bytemuck::cast_slice(&layer_tris),
                    U::empty(),
                ),
            ),
            // The rows, then the flag raised (the first frame gathers),
            // then how each triangle lies.
            (bind::TOUCHES, {
                let mut words = vec![0u32; rows as usize];
                words.push(1);
                words.extend(std::iter::repeat_n(0, layers.triangles.len()));
                storage("layer touches", bytemuck::cast_slice(&words), U::empty())
            }),
            (
                bind::LAYER_DELTA,
                zeroed("layer pushes", 4 * u64::from(LAYER_WORDS) * n as u64),
            ),
            (bind::LAYER_SUMS, zeroed("layer sums", 32 * n as u64)),
            // Rows written at each frame while untangling (no rows: n + 1
            // offsets all pointing past themselves).
            (
                bind::LOOSE,
                tangle_rows("untangle loose", (n + 1) * (1 + LOOSE_PER_PARTICLE)),
            ),
            (
                bind::FIXES,
                tangle_rows("untangle fixes", (n + 1) * (1 + 4 * FIXES_PER_PARTICLE)),
            ),
            (
                bind::GATHERED,
                storage(
                    "layer gathered",
                    bytemuck::cast_slice(&gathered(&model.positions, model.seams.is_empty())),
                    U::COPY_DST,
                ),
            ),
        ]
        .into_iter()
        .chain(joined.clone())
        .collect();
        let followers: Vec<Follower> = model
            .followers
            .iter()
            .filter(|f| parts > 0 && f.particle < 1 << 24)
            .copied()
            .collect();
        let carried_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth carried"),
            size: (16 * followers.len() as u64 * u64::from(SUBSTEPS)).max(16),
            usage: U::STORAGE | U::COPY_DST,
            mapped_at_creation: false,
        });
        let grab_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth grab"),
            size: (16 * n as u64).max(16),
            usage: U::STORAGE | U::COPY_DST,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth readback"),
            size: (16 * n as u64).max(16),
            usage: U::MAP_READ | U::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: U::UNIFORM | U::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let step_buffer = uniform("cloth steps", SLOT * u64::from(SUBSTEPS));
        let scene_buffer = uniform("cloth scene", std::mem::size_of::<SceneUniform>() as u64);
        queue.write_buffer(&scene_buffer, 0, bytemuck::bytes_of(&scene));

        // Ranges: slot 0 is unused (kernels over all particles), then the
        // colours of each kind.
        let mut ranges = vec![(0u32, n32)];
        // (uniform slot, constraint count) of each colour.
        let mut slots = |list: &[(u32, u32)]| -> Vec<(u32, u32)> {
            let first = ranges.len() as u32;
            ranges.extend_from_slice(list);
            (first..).zip(list.iter().map(|r| r.1)).collect()
        };
        let membrane_slots = slots(&membrane_ranges);
        let jacobi_slots = slots(&[(0, soft_count)]);
        let batch_slots = [QUIET_SELF_BATCHES, SELF_BATCHES]
            .map(|n| slots(&(0..n).map(|b| (b, n)).collect::<Vec<_>>()));
        // The contacts between garments are pushed in one batch fewer than
        // there are garments, one after the other (docs/physics.md §6,
        // "Contacts between garments"): pushed all at once, a push crosses
        // one layer a substep, and layers worn over each other went
        // through one another.
        let mut worn = layers.garment.clone();
        worn.sort_unstable();
        worn.dedup();
        let batches = (worn.len() as u32).saturating_sub(1);
        let layer_slots = slots(&(0..batches).map(|b| (b, batches)).collect::<Vec<_>>());
        let hinge_slots = slots(&stiff_ranges);
        let carry_slots = slots(&[(0, followers.len() as u32)]);
        let seam_slots = slots(&seam_ranges);
        let closure_slots = slots(&closure_ranges);
        let stack_slots = slots(&stack_ranges);
        let elastic_slots = slots(&elastic_ranges);
        let bone_slots = slots(&bone_ranges);
        let mut range_bytes = vec![0u8; ranges.len() * SLOT as usize];
        for (k, (start, count)) in ranges.iter().enumerate() {
            let r = RangeUniform {
                start: *start,
                count: *count,
                _pad: [0; 2],
            };
            let at = k * SLOT as usize;
            range_bytes[at..at + 16].copy_from_slice(bytemuck::bytes_of(&r));
        }
        let range_buffer = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("cloth ranges"),
                contents: &range_bytes,
                usage: U::UNIFORM,
            },
        );

        // Bindings.
        let uniforms = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloth uniforms"),
            layout: &context.uniform_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: sized(&step_buffer, std::mem::size_of::<StepUniform>() as u64),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: sized(&range_buffer, std::mem::size_of::<RangeUniform>() as u64),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: scene_buffer.as_entire_binding(),
                },
            ],
        });
        let buffer_of = |b: u32| match b {
            bind::X => Some(&x_buffer),
            bind::PREV => Some(&prev_buffer),
            bind::VEL => Some(&vel_buffer),
            bind::GRAB => Some(&grab_buffer),
            bind::CARRIED => Some(&carried_buffer),
            bind::BODY => Some(&body_buffer),
            other => buffers.get(&other),
        };
        let (Some(loose_buffer), Some(fixes_buffer)) = (
            buffers.get(&bind::LOOSE).cloned(),
            buffers.get(&bind::FIXES).cloned(),
        ) else {
            return Err(GpuSimError::Setup("no untangling buffers".into()));
        };
        let Some(gathered_buffer) = buffers.get(&bind::GATHERED).cloned() else {
            return Err(GpuSimError::Setup("no layer gathering buffer".into()));
        };
        let mut bind_groups = Vec::with_capacity(kernel::ALL.len());
        for (id, ((entry, bindings), (layout, _))) in
            kernel::ALL.iter().zip(&context.kernels).enumerate()
        {
            let of_triangles = kernel::OF_TRIANGLES.contains(&id);
            let mut entries = Vec::with_capacity(bindings.len());
            for b in *bindings {
                let held = match *b {
                    bind::CELL_COUNT if of_triangles => bind::TRI_CELL_COUNT,
                    bind::CELL_START if of_triangles => bind::TRI_CELL_START,
                    bind::SORTED if of_triangles => bind::TRI_SORTED,
                    b => b,
                };
                let buffer = buffer_of(held)
                    .ok_or_else(|| GpuSimError::Setup(format!("no buffer for binding {b}")))?;
                entries.push(wgpu::BindGroupEntry {
                    binding: *b,
                    resource: buffer.as_entire_binding(),
                });
            }
            bind_groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(entry),
                layout,
                entries: &entries,
            }));
        }

        use kernel::*;
        let all = |kernel| Dispatch {
            kernel,
            range: 0,
            groups: groups(n32),
        };
        let one = |kernel| Dispatch {
            kernel,
            range: 0,
            groups: 1,
        };
        // Gather the candidates between garments again if the cloth has
        // moved.
        let over = |kernel, count| Dispatch {
            kernel,
            range: 0,
            groups: groups(count),
        };
        let gather = [
            all(LAYER_MOVED),
            over(TRI_CLEAR, table),
            over(TRI_COUNT, probe_count),
            one(TRI_SCAN),
            over(TRI_SCATTER, probe_count),
            over(
                LAYER_LIE,
                u32::try_from(layers.triangles.len()).unwrap_or(u32::MAX),
            ),
            all(LAYER_FIND),
            all(LAYER_THROUGH),
            one(LAYER_RESET),
        ];
        // Gather the self-collision neighbours again if the cloth has
        // moved.
        let pair = [
            all(SELF_MOVED),
            over(HASH_CLEAR, table),
            all(HASH_COUNT),
            one(HASH_SCAN),
            all(HASH_SCATTER),
            all(FIND_NEIGHBOURS),
            all(SELF_PAIRED),
            one(SELF_RESET),
        ];
        let mut frame_passes = Vec::new();
        let mut substep_passes = Vec::new();
        substep_passes.push(all(AIR));
        substep_passes.push(all(PREDICT));
        if !followers.is_empty() {
            substep_passes.extend(carry_slots.iter().map(|(range, count)| Dispatch {
                kernel: CARRY,
                range: *range,
                groups: groups(*count),
            }));
        }
        // The cloth's constraints act on each welded group's particle,
        // contacts on every particle (as on the CPU).
        let welding = model.weldable.iter().any(|w| *w);
        if welding {
            substep_passes.push(all(WELD_FOLD));
        }
        let mut regather_passes = Vec::new();
        if self_collision {
            regather_passes.extend(pair);
        }
        if layered {
            regather_passes.extend(gather);
        }
        let coloured = |kernel, slots: &[(u32, u32)]| {
            slots
                .iter()
                .map(move |(range, count)| Dispatch {
                    kernel,
                    range: *range,
                    groups: groups(*count),
                })
                .collect::<Vec<_>>()
        };
        substep_passes.extend(coloured(MEMBRANE, &membrane_slots));
        if soft_count > 0 {
            substep_passes.extend(coloured(HINGE_JACOBI, &jacobi_slots));
            substep_passes.push(all(HINGE_GATHER));
        }
        substep_passes.extend(coloured(HINGE, &hinge_slots));
        substep_passes.extend(coloured(BONE, &bone_slots));
        // The elastics before the seams, as on the CPU.
        substep_passes.extend(coloured(ELASTIC, &elastic_slots));
        substep_passes.extend(coloured(SEAM, &seam_slots));
        substep_passes.extend(coloured(CLOSURE, &closure_slots));
        substep_passes.extend(coloured(STACK, &stack_slots));
        if welding {
            substep_passes.push(all(WELD_SPREAD));
        }
        frame_passes.extend(regather_passes.iter().cloned());
        let self_passes = batch_slots.map(|slots| {
            slots
                .iter()
                .filter(|_| self_collision)
                .flat_map(|(range, _)| {
                    [SELF_COUNT, SELF_GATHER, SELF_APPLY].map(|kernel| Dispatch {
                        range: *range,
                        ..all(kernel)
                    })
                })
                .collect()
        });
        // Before the contacts between garments, as on the CPU: they have
        // the last word over cloth pushed back through its own garment.
        let untangle_at = substep_passes.len();
        if layered {
            for (range, _) in &layer_slots {
                substep_passes.extend([LAYER_SOLVE, LAYER_COLLECT, LAYER_APPLY].map(|kernel| {
                    Dispatch {
                        range: *range,
                        ..all(kernel)
                    }
                }));
            }
        }
        let pull_at = substep_passes.len();
        substep_passes.push(all(SHARE));
        substep_passes.push(all(COLLIDE));
        if model.collider.is_some() {
            substep_passes.push(over(
                EDGE_TOUCH,
                u32::try_from(model.edges.len()).unwrap_or(u32::MAX),
            ));
            substep_passes.push(all(EDGES));
            substep_passes.push(all(APPLY));
        }
        if welding {
            substep_passes.push(all(WELD_FOLD));
        }
        substep_passes.push(all(VELOCITY));

        let joins = Joins {
            welds,
            weldable: model.weldable.clone(),
            membranes,
            hinges,
            seams: seams.clone(),
            closures: closures.clone(),
            stacks,
            elastics,
            rods,
            boned,
            partner: model.partner.clone(),
            buffers: joined,
        };
        let untangling = Untangling::new(&model);
        Ok(Self {
            times: StepTimes::default(),
            substep_time: None,
            part_substeps: None,
            orders: Superseded::default(),
            context: context.clone(),
            reach: model.reach,
            groups: bind_groups,
            uniforms,
            step_buffer,
            scene_buffer,
            grab_buffer,
            body_buffer,
            motion: model.motion.filter(|_| parts > 0),
            followers,
            carried_buffer,
            x_buffer,
            gathered_buffer,
            readback,
            frame_passes,
            substep_passes,
            self_passes,
            regather_passes,
            pull: Dispatch {
                kernel: PULL,
                range: 0,
                groups: 0,
            },
            pull_at,
            untangle_at,
            untangling,
            loose_buffer,
            fixes_buffer,
            rows_written: false,
            scene,
            joins,
            inv_mass: model.inv_mass,
            seams: model.seams,
            closures: model.closures,
            has_seams: !seams.is_empty(),
            weightless: model.weightless,
            pressure: model.pressure,
            last_dt: 0.0,
            start: model.positions.clone(),
            x: model.positions,
            grab: None,
            time: 0.0,
            closing_since: 0.0,
            stats: StepStats::default(),
        })
    }

    /// Where the time of the last frame went.
    pub fn times(&self) -> StepTimes {
        self.times
    }

    /// Send each frame in parts of `substeps` substeps, or as many as fit
    /// a few milliseconds (`None`, the default). The drape is the same.
    pub fn set_part_substeps(&mut self, substeps: Option<u32>) {
        self.part_substeps = substeps;
    }

    fn substeps_a_part(&self) -> u32 {
        let fit = self
            .substep_time
            .map_or(1.0, |t| PART_TIME.as_secs_f64() / t.as_secs_f64().max(1e-9));
        // (A cast from a float saturates.)
        self.part_substeps.unwrap_or(fit as u32).max(1)
    }

    /// Encode some of a frame's substeps, its own passes before the first.
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, substeps: Range<u32>) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloth frame"),
            timestamp_writes: None,
        });
        let mut run = |d: &Dispatch, substep: u32| {
            if d.groups == 0 {
                return;
            }
            let (Some((_, pipeline)), Some(group)) = (
                self.context.kernels.get(d.kernel),
                self.groups.get(d.kernel),
            ) else {
                return;
            };
            pass.set_pipeline(pipeline);
            let offsets = [
                (u64::from(substep) * SLOT) as u32,
                (u64::from(d.range) * SLOT) as u32,
            ];
            pass.set_bind_group(0, &self.uniforms, &offsets);
            pass.set_bind_group(1, group, &[]);
            pass.dispatch_workgroups(d.groups, 1, 1);
        };
        if substeps.start == 0 {
            for d in &self.frame_passes {
                run(d, 0);
            }
        }
        let held = self.grab.is_some() && self.pull.groups > 0;
        let untangle = [
            Dispatch {
                kernel: kernel::UNTANGLE,
                range: 0,
                groups: if self.rows_written {
                    groups(self.x.len() as u32)
                } else {
                    0
                },
            },
            Dispatch {
                kernel: kernel::SELF_APPLY,
                range: 0,
                groups: if self.rows_written {
                    groups(self.x.len() as u32)
                } else {
                    0
                },
            },
        ];
        let every = if self.time < SEWING_TIME {
            1
        } else {
            REGATHER_EVERY
        };
        let [sewn, worn] = &self.self_passes;
        let self_passes = if quiet(self.time, self.has_seams) {
            sewn
        } else {
            worn
        };
        for s in substeps {
            if s > 0 && s % every == 0 {
                for d in &self.regather_passes {
                    run(d, s);
                }
            }
            for (k, d) in self.substep_passes.iter().enumerate() {
                if k == self.untangle_at {
                    for d in self_passes.iter().chain(&untangle) {
                        run(d, s);
                    }
                }
                if k == self.pull_at && held {
                    run(&self.pull, s);
                }
                run(d, s);
            }
        }
    }

    /// Wait until `work` is done, and not a view's work sent after it.
    fn wait(&self, work: wgpu::SubmissionIndex) -> Result<(), StepError> {
        self.context
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(work),
                timeout: None,
            })
            .map(|_| ())
            .map_err(|e| StepError::Device(e.to_string()))
    }

    /// Run the frame's substeps in parts, one at a time on the GPU so that
    /// the views' work goes between them, and read the positions back (the
    /// previous ones kept in `start`); the frame ends at `end` (s).
    fn run_frame(&mut self, substeps: u32, end: f32) -> Result<(), StepError> {
        let n = self.x.len() as u64;
        let part = self.substeps_a_part();
        let mut running: Option<wgpu::SubmissionIndex> = None;
        let mut next = 0;
        while next < substeps {
            let to = next.saturating_add(part).min(substeps);
            let mut encoder =
                self.context
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("cloth part"),
                    });
            self.encode(&mut encoder, next..to);
            if to == substeps {
                encoder.copy_buffer_to_buffer(&self.x_buffer, 0, &self.readback, 0, 16 * n);
            }
            let commands = encoder.finish();
            // Encoded while the one before runs.
            if let Some(work) = running.take() {
                self.wait(work)?;
                if self.orders.waits() {
                    return Err(StepError::GivenUp);
                }
            }
            running = Some(self.context.queue.submit([commands]));
            next = to;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let slice = self.readback.slice(..16 * n);
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        if let Some(work) = running {
            self.wait(work)?;
        }
        rx.recv()
            .map_err(|e| StepError::Device(e.to_string()))?
            .map_err(|e| StepError::Device(e.to_string()))?;
        {
            let view = slice
                .get_mapped_range()
                .map_err(|e| StepError::Device(e.to_string()))?;
            let x: &[[f32; 4]] =
                bytemuck::try_cast_slice(&view).map_err(|e| StepError::Device(e.to_string()))?;
            std::mem::swap(&mut self.start, &mut self.x);
            self.x.clear();
            self.x.extend(x.iter().map(|p| Vec3::new(p[0], p[1], p[2])));
        }
        self.readback.unmap();
        if let Some(particle) = self.reach.left(&self.x) {
            // Keep the last good positions.
            std::mem::swap(&mut self.start, &mut self.x);
            return Err(StepError::BlewUp {
                particle,
                time: end,
            });
        }
        Ok(())
    }
}

/// Rows of a buffer of `words` words that has none: `n + 1` offsets, all
/// past themselves.
fn no_rows(n: usize, words: usize) -> Vec<u32> {
    let mut out = vec![(n + 1) as u32; n + 1];
    out.resize(words.max(n + 1), 0);
    out
}

impl GpuSolver {
    /// Upload what untangling found this frame: the pairs not repelled
    /// and the pushes, per particle (none when `tangles` is `None`).
    fn write_rows(&mut self, tangles: Option<&Tangles>) {
        let n = self.x.len();
        let Some(t) = tangles else {
            if self.rows_written {
                let empty = no_rows(n, n + 1);
                let queue = &self.context.queue;
                queue.write_buffer(&self.loose_buffer, 0, bytemuck::cast_slice(&empty));
                queue.write_buffer(&self.fixes_buffer, 0, bytemuck::cast_slice(&empty));
                self.rows_written = false;
            }
            return;
        };
        let mut loose: Vec<Vec<u32>> = vec![Vec::new(); n];
        for [a, b] in &t.loose {
            for (i, j) in [(*a, *b), (*b, *a)] {
                if let Some(row) = loose.get_mut(i as usize)
                    && row.len() < LOOSE_PER_PARTICLE
                {
                    row.push(j);
                }
            }
        }
        for row in &mut loose {
            row.sort_unstable();
        }
        let mut fixes: Vec<Vec<u32>> = vec![Vec::new(); n];
        for f in &t.fixes {
            let (Some(row), Some(tri)) = (
                fixes.get_mut(f.particle as usize),
                self.untangling.triangle(f.triangle),
            ) else {
                continue;
            };
            if row.len() < 4 * FIXES_PER_PARTICLE {
                row.extend(tri);
                row.push(f.side.to_bits());
            }
        }
        let queue = &self.context.queue;
        let loose = csr(loose.iter().map(Vec::as_slice));
        queue.write_buffer(&self.loose_buffer, 0, bytemuck::cast_slice(&loose));
        let fixes = csr(fixes.iter().map(Vec::as_slice));
        queue.write_buffer(&self.fixes_buffer, 0, bytemuck::cast_slice(&fixes));
        self.rows_written = true;
    }
}

impl Solver for GpuSolver {
    fn backend(&self) -> &'static str {
        "gpu"
    }

    fn step(&mut self, frame_dt: f32) -> Result<(), StepError> {
        if self.x.is_empty() {
            self.time += frame_dt;
            return Ok(());
        }
        let start = Instant::now();
        if self
            .joins
            .welds
            .update(&self.seams, &self.joins.weldable, &self.x, self.time)
        {
            self.joins.write(&self.context.queue);
        }
        let substeps = substeps(self.time, self.has_seams);
        let h = frame_dt / substeps as f32;
        let mut bytes = vec![0u8; (SLOT * u64::from(substeps)) as usize];
        let target = self.grab.unwrap_or_default();
        // A free weightless cloth keeps no rigid motion: its velocities
        // estimated from the last frame's motion.
        let drift = self
            .weightless
            .then(|| {
                let v: Vec<Vec3> = self
                    .x
                    .iter()
                    .zip(&self.start)
                    .map(|(a, b)| (*a - *b) / self.last_dt)
                    .collect();
                Drift::of(&self.x, &v, &self.inv_mass)
            })
            .flatten()
            .filter(|_| self.last_dt > 0.0)
            .map_or([[0.0; 4]; 3], |d| {
                [d.velocity, d.spin, d.centre].map(|v| [v.x, v.y, v.z, 0.0])
            });
        for s in 0..substeps as usize {
            let t = self.time + s as f32 * h;
            let (gravity, seam_alpha) = sewing(t, self.has_seams);
            let gravity = if self.weightless { Vec3::ZERO } else { gravity };
            let u = StepUniform {
                gravity_h: [gravity.x, gravity.y, gravity.z, h],
                params: [
                    seam_alpha / (h * h),
                    GRAB_COMPLIANCE / (h * h),
                    1.0 / (h * h),
                    s as f32,
                ],
                grab_target: [
                    target.x,
                    target.y,
                    target.z,
                    CLOSING_SPEED * (t - self.closing_since),
                ],
                sewing: [
                    gathering(t),
                    self.pressure * inflation(t),
                    stiffening(t, self.has_seams),
                    if quiet(t, self.has_seams) { 1.0 } else { 0.0 },
                ],
                drift: if s == 0 { drift } else { [[0.0; 4]; 3] },
            };
            let at = s * SLOT as usize;
            bytes[at..at + std::mem::size_of::<StepUniform>()]
                .copy_from_slice(bytemuck::bytes_of(&u));
        }
        self.context
            .queue
            .write_buffer(&self.step_buffer, 0, &bytes);
        let tangles = self.untangling.frame(&self.x, self.time);
        self.write_rows(tangles.as_ref());
        if let Some(motion) = &self.motion {
            let parts = self.scene.body[1] as usize;
            let body = body_rows(motion, self.time, h, substeps, parts);
            // After the parts' boxes.
            let at = 2 * 16 * parts as u64;
            self.context
                .queue
                .write_buffer(&self.body_buffer, at, bytemuck::cast_slice(&body));
            if !self.followers.is_empty() {
                let rows = carried_rows(motion, &self.followers, self.time, h, substeps);
                self.context.queue.write_buffer(
                    &self.carried_buffer,
                    0,
                    bytemuck::cast_slice(&rows),
                );
            }
        }
        let scope = self
            .context
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let prepared = Instant::now();
        let result = self.run_frame(substeps, self.time + frame_dt);
        let read = Instant::now();
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(StepError::Device(e.to_string()));
        }
        result?;
        self.time += frame_dt;
        self.last_dt = frame_dt;
        self.stats =
            StepStats::measure(&self.x, &self.start, frame_dt, &self.seams, &self.closures);
        self.substep_time = Some((read - prepared) / substeps.max(1));
        self.times = StepTimes {
            before: prepared - start,
            gpu: read - prepared,
            after: read.elapsed(),
        };
        Ok(())
    }

    fn heed(&mut self, orders: Superseded) {
        self.orders = orders;
    }

    fn positions(&self) -> &[Vec3] {
        &self.x
    }

    fn time(&self) -> f32 {
        self.time
    }

    fn stats(&self) -> StepStats {
        self.stats
    }

    fn continue_at(&mut self, t: f32) {
        self.time = t.max(0.0);
        self.closing_since = self.time;
        self.untangling.restart(self.time);
        // The particles the body carries are where it has them now.
        if let Some(bones) = self.motion.as_ref().map(|m| m.at(self.time)) {
            for f in &self.followers {
                let Some(x) = self.x.get_mut(f.particle as usize) else {
                    continue;
                };
                *x = f.at(&bones);
                self.context.queue.write_buffer(
                    &self.x_buffer,
                    16 * u64::from(f.particle),
                    bytemuck::cast_slice(&vec4s(&[*x])),
                );
            }
        }
        // Past the sewing, it continues a dressing already done.
        let dressed = stiffening(self.time, self.has_seams) < 1.0;
        self.context.queue.write_buffer(
            &self.gathered_buffer,
            0,
            bytemuck::cast_slice(&gathered(&self.x, dressed)),
        );
    }

    fn grab(&mut self, index: usize) {
        let Some((target, particles)) = grabbed(&self.x, &self.inv_mass, index) else {
            return;
        };
        let rows: Vec<[f32; 4]> = particles
            .iter()
            // Indices are exact in an f32 below 2²⁴.
            .filter(|(i, _)| *i < 1 << 24)
            .map(|(i, o)| [o.x, o.y, o.z, *i as f32])
            .collect();
        if !rows.is_empty() {
            self.context
                .queue
                .write_buffer(&self.grab_buffer, 0, bytemuck::cast_slice(&rows));
        }
        let count = rows.len() as u32;
        self.scene.counts[2] = count;
        self.context
            .queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(&self.scene));
        self.pull.groups = groups(count);
        self.grab = Some(target);
    }

    fn move_grab(&mut self, target: Vec3) {
        if let Some(g) = &mut self.grab {
            self.reach.include(target);
            *g = target;
        }
    }

    fn release(&mut self) {
        self.grab = None;
    }

    fn untangle(&mut self) {
        self.untangling.restart(self.time);
    }

    fn crossings(&self) -> usize {
        self.untangling.crossings()
    }

    fn untangling(&self) -> bool {
        self.untangling.active(self.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_share_no_particle() {
        // A strip of triangles: each shares vertices with its neighbours.
        let tris: Vec<[u32; 3]> = (0..20).map(|i| [i, i + 1, i + 2]).collect();
        let (order, ranges) = colour(&tris, 22);
        assert_eq!(order.len(), tris.len());
        assert_eq!(ranges.len(), 3);
        for (start, count) in ranges {
            let mut seen = std::collections::HashSet::new();
            for k in &order[start as usize..(start + count) as usize] {
                for v in tris[*k] {
                    assert!(seen.insert(v), "particle {v} twice in a colour");
                }
            }
        }
    }

    #[test]
    fn rows_are_found_by_their_offsets() {
        let rows: Vec<Vec<u32>> = vec![vec![4, 5], vec![], vec![7]];
        let c = csr(rows.iter().map(Vec::as_slice));
        let row = |i: usize| &c[c[i] as usize..c[i + 1] as usize];
        assert_eq!(row(0), &[4, 5]);
        assert!(row(1).is_empty());
        assert_eq!(row(2), &[7]);
    }
}
