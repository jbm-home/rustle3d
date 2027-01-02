// XPBD with small steps on the GPU (Macklin et al. 2016, 2019): the same
// constraints as the CPU backend (r3d-sim's `cpu.rs`, docs/physics.md §3),
// one kernel per step of a substep. Constraints of a kind are split into
// colours (no two in a colour share a particle), so each colour is one
// parallel dispatch of a Gauss–Seidel sweep. Contacts with the body, edge
// contacts and self-collision are per particle and gather what they need,
// so no two invocations write the same particle.
//
// Prepended by the Rust side: SKIN, NEAR, BAND, BRICK, MAX_NEIGHBOURS,
// ITERATIONS, ON_SKIN, CLOSURE_COMPLIANCE, CLOSING_SPEED, BAND_COMPLIANCE,
// MAX_TOUCHES,
// LAYER_SKIN, OVERHANG, RECOVER, RECOVERY_SPEED, SETTLING_DAMPING,
// SETTLING_SPEED, OPEN_SEAM, BORDER,
// MARGIN, FIXED, LAYER_RELAXATION, LAYER_BATCH_RELAXATION, TURNED.

struct Step {
    // xyz: gravity (m/s²), w: substep h (s).
    gravity_h: vec4f,
    // x: seam compliance / h², y: grab compliance / h², z: 1 / h², w: the
    // substep's index in the frame.
    params: vec4f,
    // xyz: where the grab pulls its particle, w: how much of their first
    // gap the closures have had time to close (m).
    grab_target: vec4f,
    // x: how far the elastics have gathered (0–1), y: the stuffing's
    // pressure (Pa), z: how stiff the cloth still is for sewing (0–1), w: 1
    // while the cloth keeps no speed (r3d-sim `solver::quiet`).
    sewing: vec4f,
    // The rigid motion taken off the velocities (r3d-sim `Drift`, zero
    // but at a weightless frame's first substep): velocity, spin, centre.
    drift_velocity: vec4f,
    drift_spin: vec4f,
    drift_centre: vec4f,
}

struct Range {
    start: u32,
    count: u32,
    _pad0: u32,
    _pad1: u32,
}

struct Scene {
    // xyz: SDF origin (m), w: node spacing (m).
    sdf_origin: vec4f,
    // xyz: bricks along x, y, z; w: 1 if there is a body.
    sdf_dims: vec4u,
    // x: 1 to collide with the ground, y: its height (m).
    ground: vec4f,
    // x: particles, y: hash table size (power of two), z: grabbed
    // particles, w: probes of the triangles (r3d-sim `Probe`).
    counts: vec4u,
    // x: where the nodes' vertices start in `sdf_values`, y: bones of a
    // moving body (0: the body stands still), z: where the skin starts.
    body: vec4u,
    // x: how far the nearest probe of a triangle of another garment a
    // particle may touch can be (m), also the size of the triangles' hash
    // cells; y: the cloth's triangles (before the seams' bridges), z: all
    // of them (exact as floats); w: the layers `lies` has rows for.
    layers: vec4f,
}

// A triangle for contacts between garments: corners, then its garment
// (low 16 bits) and free edges (bits 16..24: bit k the edge opposite
// corner k, BORDER a corner on a free edge); for a seam's bridge, the
// cloth triangle it continues (NONE for the cloth's own).
struct LayerTri {
    v: vec4u,
    bridged: u32,
    // 1 if the stuffing pushes it (r3d-sim `Model::inflated`).
    inflated: u32,
    _pad1: u32,
    _pad2: u32,
}

struct Membrane {
    v: vec4u,
    // cu.xy, cv.xy
    coef: vec4f,
    // warp, weft, shear compliances (m/N); w: the most a
    // thread's compression weighs (N·m; r3d-sim `Membrane::buckling`)
    alpha: vec4f,
}

struct Hinge {
    v: vec4u,
    // x: compliance, y: compliance while sewn (r3d-sim `Hinge`); z: the
    // most hinge corners one of its corners' welded groups carries
    // (`hinge_jacobi`'s split), w: r3d-sim `Hinge::gradient`, negative at
    // rest folded over.
    alpha: vec4f,
}

@group(0) @binding(0) var<uniform> step: Step;
@group(0) @binding(1) var<uniform> range: Range;
@group(0) @binding(2) var<uniform> scene: Scene;

@group(1) @binding(0) var<storage, read_write> x: array<vec4f>;
@group(1) @binding(1) var<storage, read_write> prev: array<vec4f>;
@group(1) @binding(2) var<storage, read_write> vel: array<vec4f>;
// Per particle: inverse mass, thickness, friction, damping; after them,
// per particle, x: its radius in self-collision (m).
@group(1) @binding(3) var<storage, read> pdata: array<vec4f>;
@group(1) @binding(4) var<storage, read> membranes: array<Membrane>;
@group(1) @binding(5) var<storage, read> hinges: array<Hinge>;
@group(1) @binding(6) var<storage, read> seams: array<vec2u>;
@group(1) @binding(7) var<storage, read_write> near: array<f32>;
// Per particle: xyz a correction; w a count or a mask (see the kernels).
@group(1) @binding(8) var<storage, read_write> delta: array<vec4f>;
// Compressed rows: row i is csr[csr[i]] .. csr[csr[i + 1]].
@group(1) @binding(9) var<storage, read> edge_csr: array<u32>;
// The cloth's edges: their two particles; and per particle (compressed
// rows), the edges it ends.
@group(1) @binding(46) var<storage, read> edge_ends: array<vec2u>;
@group(1) @binding(48) var<storage, read> edges_of: array<u32>;
// What an edge's middle touches of the body: xyz the way out, w how far
// each end goes for its inverse mass; then how far the body moved there, w
// 1 (all 0: it touches nothing).
struct EdgeTouch {
    push: vec4f,
    moved: vec4f,
}
@group(1) @binding(47) var<storage, read_write> edge_touches: array<EdgeTouch>;
@group(1) @binding(10) var<storage, read> sewn_csr: array<u32>;
@group(1) @binding(11) var<storage, read> excluded_csr: array<u32>;
@group(1) @binding(12) var<storage, read> sdf_slots: array<u32>;
// The field's values; then (from scene.body.x) per value the vertex nearest
// to the closest surface point (u32::MAX: none); then (from scene.body.z)
// per vertex its skin: four bone indices in one word, four weights (u32
// words as f32 bit patterns).
@group(1) @binding(13) var<storage, read> sdf_values: array<f32>;
// xyz: offset from the target, w: particle index (exact as a float).
@group(1) @binding(14) var<storage, read> grab: array<vec4f>;
// A spatial hash: the particles' for the hash_ kernels, the triangles' for
// the tri_ ones and `layer_find` (bound to buffers of its own).
@group(1) @binding(15) var<storage, read_write> cell_count: array<atomic<u32>>;
@group(1) @binding(16) var<storage, read_write> cell_start: array<u32>;
@group(1) @binding(17) var<storage, read_write> sorted: array<u32>;
@group(1) @binding(18) var<storage, read_write> neighbours: array<u32>;
// Per particle, how many it has; after them, a flag: gather them again
// (`self_moved`).
@group(1) @binding(19) var<storage, read_write> neighbour_count: array<u32>;
// Per particle: how many candidates it overlaps this substep.
@group(1) @binding(20) var<storage, read_write> contacts: array<u32>;
// Per bone, the box (rest pose) of the nodes whose vertex it leads: low,
// high. Then per substep and bone, three rigid motions (rotation
// quaternion, then translation): the bone's at the substep's end, its
// inverse, and the bone's at the substep's start.
@group(1) @binding(21) var<storage, read> body: array<vec4f>;
@group(1) @binding(22) var<storage, read> closures: array<vec4u>;
// Per particle, its garment (numbered from the body out); NONE if it is
// in no triangle. Then, per particle, the first one of its seam group
// (itself if it is sewn to none).
@group(1) @binding(23) var<storage, read> garment: array<u32>;
// Compressed rows: per particle, the triangles it is a corner of.
@group(1) @binding(24) var<storage, read> incident_csr: array<u32>;
@group(1) @binding(25) var<storage, read> triangles: array<LayerTri>;
// Per particle, a row of 1 + MAX_TOUCHES: how many triangles of other
// garments it may touch, then those triangles; after the rows, a flag
// (gather the candidates again), then per triangle how it lies (see
// `layer_lie`).
@group(1) @binding(26) var<storage, read_write> touches: array<u32>;
// Per particle, LAYER_WORDS words: the sum of its pushes from contacts
// between garments (xyz, in units of FIXED m), of their weights (in units
// of 1 / SHARES; the other sums are weighted by them), the sum of the
// parts of them that pre-stabilise (xyz, then a spare word), the sum of
// their cancels of the sliding (xyz) and of friction's bounds (see
// `scatter`).
@group(1) @binding(27) var<storage, read_write> layer_delta: array<atomic<i32>>;
// Per particle, two words of its sums of contacts between garments out
// of `layer_delta`, in metres, for `layer_apply`: the pre-stabilising part
// and their weight (w); the cancels of the sliding and friction's bound (w).
@group(1) @binding(43) var<storage, read_write> layer_sums: array<vec4f>;
// Where each particle was when the candidates were gathered.
@group(1) @binding(28) var<storage, read_write> gathered: array<vec4f>;
// Where each particle was when its self-collision neighbours were
// gathered.
@group(1) @binding(40) var<storage, read_write> paired: array<vec4f>;
// Each soft hinge's corrections, four per hinge (corner order), written by
// `hinge_jacobi` and summed into the particles by `hinge_gather`: xyz the
// correction, w the particle (u32 bits).
@group(1) @binding(41) var<storage, read_write> hinge_dx: array<vec4f>;
// Compressed rows: per particle (a welded group's), the hinge corners
// (4 × hinge + corner) on its group.
@group(1) @binding(42) var<storage, read> hinge_rows: array<u32>;
// Elastic segments (r3d-sim `ElasticLink`).
struct Elastic {
    v: vec2u,
    // Length on the pattern, relaxed length (m), 1 / stiffness (1/N).
    full: f32,
    rest: f32,
    inv_stiffness: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}
@group(1) @binding(29) var<storage, read> elastics: array<Elastic>;
// Bones (r3d-sim `bone::Rod`), then their particles. A bone: its first
// particle's row here in v.x, how many in v.y, its bending stiffness in k.x.
// A particle: v.x itself, k.x the length to the next (m); then, for the
// constraint that starts there while the bone is solved, k.y its pivot,
// k.zw the factors on the two rows before, y the right-hand side, last.xy a
// hoop's last two rows' factors on it. A bone's v.z: 1 if it is a hoop.
struct Bone {
    v: vec4u,
    k: vec4f,
    y: vec4f,
    last: vec4f,
}
@group(1) @binding(45) var<storage, read_write> bones: array<Bone>;
// Per particle, read and cleared by `collide`: the elastics' pull on it
// this substep (N; r3d-sim `CpuSolver::press`) and what friction adds to
// its own motion to hold it as one with the particle it is sewn to
// (`share`; r3d-sim `CpuSolver::slide`).
struct Press {
    pull: vec4f,
    slide: vec4f,
}
@group(1) @binding(30) var<storage, read_write> press: array<Press>;
// Per particle: the particle it is sewn to, or UNSEWN (r3d-sim
// `Model::partner`).
@group(1) @binding(31) var<storage, read> partner: array<u32>;
// Untangling (r3d-sim's `untangle.rs`), written at each frame while the
// cloth is untangled, without rows otherwise. Compressed rows: per
// particle, the particles across a crossing it does not repel (sorted);
// and the triangles it goes back through, four words each: three corners
// and the side (+1 or -1, f32 bits).
@group(1) @binding(32) var<storage, read> loose: array<u32>;
@group(1) @binding(33) var<storage, read> fixes: array<u32>;
// Buttoned bands (r3d-sim `Stack`): v the particle then the triangle's
// corners, w the point's weights in it then the side (+1 outside).
struct Stack {
    v: vec4u,
    w: vec4f,
}
@group(1) @binding(34) var<storage, read> stacks: array<Stack>;
// A point a triangle is found by (r3d-sim `Probe`).
struct Probe {
    weights: vec3f,
    triangle: u32,
}
@group(1) @binding(36) var<storage, read> probes: array<Probe>;
// Welded groups (r3d-sim `weld`; Rust `weld_words`): per particle the
// inverse mass the cloth's constraints use (f32 bits), then compressed rows
// (offsets from scene.counts.x) of each group's other particles.
@group(1) @binding(35) var<storage, read> welds: array<u32>;

fn joined_w(i: u32) -> f32 {
    return bitcast<f32>(welds[i]);
}
// Per substep, the pinned particles the body carries: xyz where they are at
// its end, w the particle (exact as a float).
@group(1) @binding(44) var<storage, read> carried: array<vec4f>;
const UNSEWN: u32 = 0xffffffffu;
const PI: f32 = 3.14159265;

const WG: u32 = 64u;

fn finite(v: f32) -> bool {
    return v == v && abs(v) < 1e30;
}

// ---------------------------------------------------------------------------
// Prediction and velocities

@compute @workgroup_size(WG)
fn predict(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let p = x[i];
    prev[i] = p;
    if pdata[i].x > 0.0 {
        let h = step.gravity_h.w;
        let rigid = step.drift_velocity.xyz + cross(step.drift_spin.xyz, p.xyz - step.drift_centre.xyz);
        let v = vel[i].xyz - rigid + step.gravity_h.xyz * h;
        vel[i] = vec4f(v, 0.0);
        x[i] = vec4f(p.xyz + v * h, 0.0);
    }
}

// Put the pinned particles the body carries where it has them at the
// substep's end (r3d-sim `CpuSolver::carry`).
@compute @workgroup_size(WG)
fn carry(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let c = carried[u32(step.params.w) * range.count + id.x];
    x[u32(c.w)] = vec4f(c.xyz, 0.0);
}

// The pushes of the stuffing and of the air (r3d-sim `stuffing` and
// `air_drag`) from each triangle the particle is a corner of; they change
// its velocity before `predict`. Reads no other particle's velocity, so
// particles do not race.
@compute @workgroup_size(WG)
fn air(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x || pdata[i].x <= 0.0 {
        return;
    }
    let h = step.gravity_h.w;
    let cloth = u32(scene.layers.y);
    var push = vec3f(0.0);
    for (var k = incident_csr[i]; k < incident_csr[i + 1u]; k++) {
        let t = incident_csr[k];
        if t >= cloth {
            continue;
        }
        let v = triangles[t].v;
        let a = x[v.x].xyz;
        let area = cross(x[v.y].xyz - a, x[v.z].xyz - a);
        if triangles[t].inflated != 0u {
            push += area * (step.sewing.y / 6.0);
        }
        let twice = length(area);
        if twice > 1e-12 {
            let n = area / twice;
            let across = dot(vel[i].xyz, n);
            let drag = AIR_DRAG * twice / 6.0 * abs(across);
            push -= n * (across * drag / (1.0 + drag * pdata[i].x * h));
        }
    }
    let dv = push * pdata[i].x * h;
    vel[i] = vec4f(vel[i].xyz + dv, 0.0);
}

@compute @workgroup_size(WG)
fn velocity(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    if step.sewing.w > 0.0 {
        vel[i] = vec4f(0.0);
        return;
    }
    let h = step.gravity_h.w;
    // r3d-sim's: the predicted velocity plus what the corrections added,
    // the prediction recomputed as `predict` made it (the plain
    // difference of positions loses gravity's g·h² in f32).
    var v = (x[i].xyz - prev[i].xyz) / h;
    if pdata[i].x > 0.0 {
        v = vel[i].xyz + (x[i].xyz - (prev[i].xyz + vel[i].xyz * h)) / h;
    }
    // r3d-sim's `solver::damped`.
    let settling = SETTLING_DAMPING * max(1.0 - length(v) / SETTLING_SPEED, 0.0);
    vel[i] = vec4f(v * max(1.0 - (pdata[i].w + settling) * h, 0.0), 0.0);
}

// ---------------------------------------------------------------------------
// Welded groups (r3d-sim `Welds::fold` and `Welds::spread`): one invocation
// per group's particle writes the whole group, so none race

@compute @workgroup_size(WG)
fn weld_fold(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let n = scene.counts.x;
    if i >= n {
        return;
    }
    let first = welds[n + i] + n;
    let end = welds[n + i + 1u] + n;
    if first >= end {
        return;
    }
    var mass = 1.0 / pdata[i].x;
    var sum = x[i].xyz * mass;
    for (var k = first; k < end; k++) {
        let o = welds[k];
        let m = 1.0 / pdata[o].x;
        sum += x[o].xyz * m;
        mass += m;
    }
    let centre = vec4f(sum / mass, 0.0);
    x[i] = centre;
    for (var k = first; k < end; k++) {
        x[welds[k]] = centre;
    }
}

@compute @workgroup_size(WG)
fn weld_spread(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let n = scene.counts.x;
    if i >= n {
        return;
    }
    let p = x[i];
    for (var k = welds[n + i] + n; k < welds[n + i + 1u] + n; k++) {
        x[welds[k]] = p;
    }
}

// ---------------------------------------------------------------------------
// Membranes (Strain Based Dynamics, Müller et al. 2014)

// One XPBD update on three particles; returns the multiplier step (0 if
// the constraint is degenerate).
fn dlambda3(c: f32, g: array<vec3f, 3>, w: vec3f, alpha_tilde: f32) -> f32 {
    let denom = w.x * dot(g[0], g[0]) + w.y * dot(g[1], g[1]) + w.z * dot(g[2], g[2]) + alpha_tilde;
    if denom <= 1e-12 || !finite(c) {
        return 0.0;
    }
    return -c / denom;
}

@compute @workgroup_size(WG)
fn membrane(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let m = membranes[range.start + id.x];
    let w = vec3f(joined_w(m.v.x), joined_w(m.v.y), joined_w(m.v.z));
    var p0 = x[m.v.x].xyz;
    var p1 = x[m.v.y].xyz;
    var p2 = x[m.v.z].xyz;
    let cu = m.coef.xy;
    let cv = m.coef.zw;
    let inv_h2 = step.params.z;
    // Stretch along the warp, then the weft.
    for (var k = 0u; k < 2u; k++) {
        let coef = select(cu, cv, k == 1u);
        let alpha = select(m.alpha.x, m.alpha.y, k == 1u) * inv_h2;
        let f = (p1 - p0) * coef.x + (p2 - p0) * coef.y;
        let len = length(f);
        if len > 1e-9 {
            let n = f / len;
            let g1 = n * coef.x;
            let g2 = n * coef.y;
            let g = array<vec3f, 3>(-(g1 + g2), g1, g2);
            // Compressed (a positive multiplier), up to the buckling load.
            let dl = min(dlambda3(len - 1.0, g, w, alpha), m.alpha.w / inv_h2);
            p0 += g[0] * (dl * w.x);
            p1 += g[1] * (dl * w.y);
            p2 += g[2] * (dl * w.z);
        }
    }
    // Shear.
    let fu = (p1 - p0) * cu.x + (p2 - p0) * cu.y;
    let fv = (p1 - p0) * cv.x + (p2 - p0) * cv.y;
    let g1 = fv * cu.x + fu * cv.x;
    let g2 = fv * cu.y + fu * cv.y;
    let g = array<vec3f, 3>(-(g1 + g2), g1, g2);
    let dl = dlambda3(dot(fu, fv), g, w, m.alpha.z * inv_h2);
    p0 += g[0] * (dl * w.x);
    p1 += g[1] * (dl * w.y);
    p2 += g[2] * (dl * w.z);
    x[m.v.x] = vec4f(p0, 0.0);
    x[m.v.y] = vec4f(p1, 0.0);
    x[m.v.z] = vec4f(p2, 0.0);
}

// ---------------------------------------------------------------------------
// Bending: dihedral angle, gradients from Bridson et al. 2003

struct Bend {
    // The four corners' corrections, x to w; ok false where the hinge is
    // degenerate.
    d0: vec3f,
    d1: vec3f,
    d2: vec3f,
    d3: vec3f,
    ok: bool,
}

// One hinge's XPBD step, each corner's inverse mass multiplied by `split`.
fn bend(hg: Hinge, split: f32) -> Bend {
    var out = Bend(vec3f(0.0), vec3f(0.0), vec3f(0.0), vec3f(0.0), false);
    let p0 = x[hg.v.x].xyz;
    let p1 = x[hg.v.y].xyz;
    let p2 = x[hg.v.z].xyz;
    let p3 = x[hg.v.w].xyz;
    let n1 = cross(p2 - p0, p3 - p0);
    let n2 = cross(p3 - p1, p2 - p1);
    let e = p3 - p2;
    let l1 = dot(n1, n1);
    let l2 = dot(n2, n2);
    let le = length(e);
    if l1 < 1e-20 || l2 < 1e-20 || le < 1e-10 {
        return out;
    }
    let m1 = n1 / sqrt(l1);
    let m2 = n2 / sqrt(l2);
    let theta = atan2(dot(cross(m2, m1), e / le), dot(m1, m2));
    let q1 = n1 / l1;
    let q2 = n2 / l2;
    let u0 = q1 * le;
    let u1 = q2 * le;
    let u2 = q1 * (dot(p0 - p3, e) / le) + q2 * (dot(p1 - p3, e) / le);
    let u3 = -q1 * (dot(p0 - p2, e) / le) - q2 * (dot(p1 - p2, e) / le);
    let w = vec4f(joined_w(hg.v.x), joined_w(hg.v.y), joined_w(hg.v.z), joined_w(hg.v.w));
    // Stiffness from the sewing one to the hinge's own (r3d-sim
    // `hinge_compliance`).
    let k = 1.0 / hg.alpha.x;
    let alpha = 1.0 / (k + (1.0 / hg.alpha.y - k) * step.sewing.z);
    let denom = split * (w.x * dot(u0, u0) + w.y * dot(u1, u1) + w.z * dot(u2, u2)
        + w.w * dot(u3, u3)) + alpha * step.params.z;
    if denom <= 1e-12 || !finite(theta) {
        return out;
    }
    // Measured from folded over, it is the same whichever side it opens to.
    var off = theta;
    if hg.alpha.w < 0.0 {
        off = theta - select(-PI, PI, theta >= 0.0);
    }
    let dl = -off / denom;
    out.d0 = u0 * (dl * w.x);
    out.d1 = u1 * (dl * w.y);
    out.d2 = u2 * (dl * w.z);
    out.d3 = u3 * (dl * w.w);
    out.ok = true;
    return out;
}

// The stiff hinges, in colour order (a Gauss–Seidel sweep, as r3d-sim's).
@compute @workgroup_size(WG)
fn hinge(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let hg = hinges[range.start + id.x];
    let b = bend(hg, 1.0);
    if !b.ok {
        return;
    }
    x[hg.v.x] = vec4f(x[hg.v.x].xyz + b.d0, 0.0);
    x[hg.v.y] = vec4f(x[hg.v.y].xyz + b.d1, 0.0);
    x[hg.v.z] = vec4f(x[hg.v.z].xyz + b.d2, 0.0);
    x[hg.v.w] = vec4f(x[hg.v.w].xyz + b.d3, 0.0);
}

// The soft hinges, all at once (Jacobi): their corrections are summed by
// `hinge_gather`. A soft hinge is far more compliant than its particles'
// inertia (α/h² ≥ (n − 1) w Σ|∇θ|², n the hinge corners on a particle):
// it closes a small part of its angle per substep, the n on a particle
// cannot overshoot together, and their sum is what a Gauss–Seidel sweep
// gives. Which hinges are soft is decided once, at the drape's step with
// their own bending. While sewn (stiffer, at a longer step) and at any
// other step the split, Tonge, Benevolenski & Voroshilov's mass splitting
// (2012) reduced to the least that keeps n hinges from overshooting, holds
// the bound; the sewing only relaxes the cloth, so bending converging
// slower then changes how far, not where to.
@compute @workgroup_size(WG)
fn hinge_jacobi(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let k = range.start + id.x;
    let hg = hinges[k];
    let w = max(max(joined_w(hg.v.x), joined_w(hg.v.y)), max(joined_w(hg.v.z), joined_w(hg.v.w)));
    let stiffness = 1.0 / hg.alpha.x;
    let alpha = 1.0 / (stiffness + (1.0 / hg.alpha.y - stiffness) * step.sewing.z);
    let inertia = w * abs(hg.alpha.w);
    var split = 1.0;
    if inertia > 0.0 {
        split = max(1.0, hg.alpha.z - alpha * step.params.z / inertia);
    }
    let b = bend(hg, split);
    hinge_dx[4u * k] = vec4f(b.d0, bitcast<f32>(hg.v.x));
    hinge_dx[4u * k + 1u] = vec4f(b.d1, bitcast<f32>(hg.v.y));
    hinge_dx[4u * k + 2u] = vec4f(b.d2, bitcast<f32>(hg.v.z));
    hinge_dx[4u * k + 3u] = vec4f(b.d3, bitcast<f32>(hg.v.w));
}

// The hinges' corrections into the particles: one invocation per welded
// group writes every particle of it the corners name (before the group is
// welded, its members apart), so none race.
@compute @workgroup_size(WG)
fn hinge_gather(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    // Summed per particle and written once (the corners of a group name
    // one particle once it is welded, each their own before).
    var at = UNSEWN;
    var sum = vec3f(0.0);
    for (var r = hinge_rows[i]; r < hinge_rows[i + 1u]; r++) {
        let d = hinge_dx[hinge_rows[r]];
        let v = bitcast<u32>(d.w);
        if v != at {
            if at != UNSEWN {
                x[at] = vec4f(x[at].xyz + sum, 0.0);
            }
            at = v;
            sum = vec3f(0.0);
        }
        sum += d.xyz;
    }
    if at != UNSEWN {
        x[at] = vec4f(x[at].xyz + sum, 0.0);
    }
}

// ---------------------------------------------------------------------------
// Seams: zero-length distances

@compute @workgroup_size(WG)
fn seam(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let s = seams[range.start + id.x];
    let pa = x[s.x].xyz;
    let pb = x[s.y].xyz;
    let d = pb - pa;
    let len = length(d);
    let wa = joined_w(s.x);
    let wb = joined_w(s.y);
    let denom = wa + wb + step.params.x;
    if len <= 1e-9 || denom <= 1e-12 {
        return;
    }
    let n = d / len;
    let dl = -len / denom;
    x[s.x] = vec4f(pa - n * (dl * wa), 0.0);
    x[s.y] = vec4f(pb + n * (dl * wb), 0.0);
}

// ---------------------------------------------------------------------------
// Closures (buttons, zippers): stiff distances whose target shrinks to
// zero at CLOSING_SPEED from the gap at the substep's start, or from what
// is left by now of the first gap (z, a float's bits), if less (r3d-sim
// `solver::closure_target`)

@compute @workgroup_size(WG)
fn closure(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let s = closures[range.start + id.x];
    let pa = x[s.x].xyz;
    let pb = x[s.y].xyz;
    let d = pb - pa;
    let len = length(d);
    let wa = joined_w(s.x);
    let wb = joined_w(s.y);
    let denom = wa + wb + CLOSURE_COMPLIANCE * step.params.z;
    if len <= 1e-9 || denom <= 1e-12 {
        return;
    }
    let due = bitcast<f32>(s.z) - step.grab_target.w;
    let before = min(distance(prev[s.x].xyz, prev[s.y].xyz), due);
    let held = bitcast<f32>(s.w);
    let goal = max(before - CLOSING_SPEED * step.gravity_h.w, held);
    if held > 0.0 && len <= goal {
        return;
    }
    let n = d / len;
    let dl = (len - goal) / denom;
    x[s.x] = vec4f(pa + n * (dl * wa), 0.0);
    x[s.y] = vec4f(pb - n * (dl * wb), 0.0);
}

// ---------------------------------------------------------------------------
// Buttoned bands (r3d-sim `cpu.rs` `stack`): a band's point held over its
// point on the other band (sliding across the cloth, BAND_COMPLIANCE),
// then kept on its side of it, back at RECOVERY_SPEED if it was already
// through at the substep's start

fn stack_foot(c: array<vec3f, 3>, w: vec4f) -> vec3f {
    return c[0] * w.x + c[1] * w.y + c[2] * w.z;
}

@compute @workgroup_size(WG)
fn stack(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let s = stacks[range.start + id.x];
    let wt = s.w;
    let wp = joined_w(s.v.x);
    let wc = vec3f(joined_w(s.v.y), joined_w(s.v.z), joined_w(s.v.w));
    let wq = dot(wt.xyz * wt.xyz, wc);
    var c = array<vec3f, 3>(x[s.v.y].xyz, x[s.v.z].xyz, x[s.v.w].xyz);
    var p = x[s.v.x].xyz;
    let raw = cross(c[1] - c[0], c[2] - c[0]);
    if dot(raw, raw) < 1e-24 || wp + wq <= 1e-12 {
        return;
    }
    var n = normalize(raw);
    // Across the cloth.
    let d = p - stack_foot(c, wt);
    var push = -(d - n * dot(d, n)) / (wp + wq + BAND_COMPLIANCE * step.params.z);
    p += push * wp;
    c[0] -= push * (wt.x * wc.x);
    c[1] -= push * (wt.y * wc.y);
    c[2] -= push * (wt.z * wc.z);
    // On its side.
    let moved = cross(c[1] - c[0], c[2] - c[0]);
    if dot(moved, moved) >= 1e-24 {
        n = normalize(moved);
        let sheet = (pdata[s.v.y].y + pdata[s.v.z].y + pdata[s.v.w].y) / 3.0;
        let gap = (pdata[s.v.x].y + sheet) / 2.0;
        var depth = gap - wt.w * dot(p - stack_foot(c, wt), n);
        if depth > 0.0 {
            let c0 = array<vec3f, 3>(prev[s.v.y].xyz, prev[s.v.z].xyz, prev[s.v.w].xyz);
            let n0 = cross(c0[1] - c0[0], c0[2] - c0[0]);
            if wt.w * dot(prev[s.v.x].xyz - stack_foot(c0, wt), n0) < 0.0 {
                depth = min(depth, RECOVERY_SPEED * step.gravity_h.w);
            }
            push = n * (wt.w * depth / (wp + wq));
            p += push * wp;
            c[0] -= push * (wt.x * wc.x);
            c[1] -= push * (wt.y * wc.y);
            c[2] -= push * (wt.z * wc.z);
        }
    }
    x[s.v.x] = vec4f(p, 0.0);
    x[s.v.y] = vec4f(c[0], 0.0);
    x[s.v.z] = vec4f(c[1], 0.0);
    x[s.v.w] = vec4f(c[2], 0.0);
}

// ---------------------------------------------------------------------------
// Bones: straight strips that keep their length, each solved at once
// (r3d-sim `bone.rs`)

const BONE_STRETCH_N: f32 = 1.5e4;

// Of the bone being solved: its first particle's row, how many there are, and
// whether its ends are joined.
var<private> bone_first: u32;
var<private> bone_count: u32;
var<private> bone_closed: bool;

// The row of its particle i, a hoop's first coming after its last.
fn bone_at(i: u32) -> u32 {
    return bone_first + select(i, i % bone_count, bone_closed);
}

// One equation of a bone (r3d-sim `bone::Equation`): its diagonal, what ties
// it to the ones one and two before, and its right-hand side.
struct Equation {
    diagonal: f32,
    one: f32,
    two: f32,
    b: vec3f,
}

// What the bend starting at particle i multiplies its three particles by.
fn bone_bend(i: u32) -> vec3f {
    let a = 1.0 / bones[bone_at(i)].k.x;
    let c = 1.0 / bones[bone_at(i + 1u)].k.x;
    return vec3f(a, -(a + c), c);
}

fn bone_bend_equation(i: u32, bending: f32) -> Equation {
    let g = bone_bend(i);
    let rows = vec3u(bone_at(i), bone_at(i + 1u), bone_at(i + 2u));
    let v = vec3u(bones[rows.x].v.x, bones[rows.y].v.x, bones[rows.z].v.x);
    let w = vec3f(joined_w(v.x), joined_w(v.y), joined_w(v.z));
    let alpha = (bones[rows.x].k.x + bones[rows.y].k.x) / 2.0 / bending;
    var e = Equation(dot(g * g, w) + alpha * step.params.z, 0.0, 0.0, vec3f(0.0));
    if bone_closed || i >= 1u {
        let before = bone_bend(select(i - 1u, i + bone_count - 1u, i < 1u));
        e.one = before.y * g.x * w.x + before.z * g.y * w.y;
    }
    if bone_closed || i >= 2u {
        e.two = bone_bend(select(i - 2u, i + bone_count - 2u, i < 2u)).z * g.x * w.x;
    }
    e.b = -(x[v.x].xyz * g.x + x[v.y].xyz * g.y + x[v.z].xyz * g.z);
    return e;
}

fn bone_way(i: u32) -> vec4f {
    let d = x[bones[bone_at(i + 1u)].v.x].xyz - x[bones[bone_at(i)].v.x].xyz;
    let len = length(d);
    return vec4f(d / max(len, 1e-9), len);
}

fn bone_stretch_equation(i: u32) -> Equation {
    let way = bone_way(i);
    let l = bones[bone_at(i)].k.x;
    let wa = joined_w(bones[bone_at(i)].v.x);
    let wb = joined_w(bones[bone_at(i + 1u)].v.x);
    var e = Equation(wa + wb + l / BONE_STRETCH_N * step.params.z, 0.0, 0.0, vec3f(0.0));
    if bone_closed || i >= 1u {
        let before = bone_way(select(i - 1u, i + bone_count - 1u, i < 1u));
        e.one = -dot(before.xyz, way.xyz) * wa;
    }
    e.b = vec3f(l - way.w, 0.0, 0.0);
    return e;
}

fn bone_equation(i: u32, bending: f32) -> Equation {
    if bending > 0.0 {
        return bone_bend_equation(i, bending);
    }
    return bone_stretch_equation(i);
}

// Row k, eliminated against the two before it; `last`: what ties it to a
// hoop's last two (r3d-sim `Band::push`).
fn bone_row(k: u32, e: Equation, last: vec2f) {
    var r1 = vec3f(1.0, 0.0, 0.0);
    var r2 = r1;
    var y1 = vec3f(0.0);
    var y2 = y1;
    var last1 = vec2f(0.0);
    var last2 = last1;
    if k >= 1u {
        let row = bones[bone_first + k - 1u];
        r1 = row.k.yzw;
        y1 = row.y.xyz;
        last1 = row.last.xy;
    }
    if k >= 2u {
        let row = bones[bone_first + k - 2u];
        r2 = row.k.yzw;
        y2 = row.y.xyz;
        last2 = row.last.xy;
    }
    let l2 = e.two / r2.x;
    let l1 = (e.one - l2 * r2.x * r1.y) / r1.x;
    let d = e.diagonal - l1 * l1 * r1.x - l2 * l2 * r2.x;
    let at = bone_first + k;
    bones[at].k = vec4f(bones[at].k.x, d, l1, l2);
    bones[at].y = vec4f(e.b - y1 * l1 - y2 * l2, 0.0);
    bones[at].last = vec4f((last - last1 * (r1.x * l1) - last2 * (r2.x * l2)) / d, 0.0, 0.0);
}

// Solve `count` equations, its bends' if `bending` > 0, its stretches'
// otherwise: the unknowns, in the rows' y (r3d-sim `Band::solve`).
fn bone_solve(count: u32, bending: f32) {
    var inner = count;
    var end0 = vec3f(0.0);
    var end1 = vec3f(0.0);
    if bone_closed {
        inner = count - 2u;
    }
    if !bone_closed {
        for (var i = 0u; i < inner; i++) {
            bone_row(i, bone_equation(i, bending), vec2f(0.0));
        }
    } else {
        let low = bone_equation(inner, bending);
        let high = bone_equation(inner + 1u, bending);
        for (var i = 0u; i < inner; i++) {
            var e = bone_equation(i, bending);
            var last = vec2f(0.0);
            if i == 0u {
                last += vec2f(e.two, e.one);
                e.one = 0.0;
                e.two = 0.0;
            }
            if i == 1u {
                last.y += e.two;
                e.two = 0.0;
            }
            if i + 2u == inner {
                last.x += low.two;
            }
            if i + 1u == inner {
                last += vec2f(low.one, high.two);
            }
            bone_row(i, e, last);
        }
        var s = vec3f(low.diagonal, high.one, high.diagonal);
        var y0 = low.b;
        var y1 = high.b;
        for (var i = 0u; i < inner; i++) {
            let row = bones[bone_first + i];
            let l = row.last.xy;
            s -= vec3f(l.x * l.x, l.x * l.y, l.y * l.y) * row.k.y;
            y0 -= row.y.xyz * l.x;
            y1 -= row.y.xyz * l.y;
        }
        let f = s.y / s.x;
        end1 = (y1 - y0 * f) / (s.z - s.y * f);
        end0 = y0 / s.x - end1 * f;
        bones[bone_first + inner].y = vec4f(end0, 0.0);
        bones[bone_first + inner + 1u].y = vec4f(end1, 0.0);
    }
    var one = vec3f(0.0);
    var two = vec3f(0.0);
    var l_one = vec2f(0.0);
    var l_two = vec2f(0.0);
    for (var i = inner; i > 0u; i--) {
        let row = bones[bone_first + i - 1u];
        var y = row.y.xyz / row.k.y - one * l_one.x - two * l_two.y;
        y -= end0 * row.last.x + end1 * row.last.y;
        bones[bone_first + i - 1u].y = vec4f(y, 0.0);
        two = one;
        l_two = l_one;
        one = y;
        l_one = row.k.zw;
    }
}

@compute @workgroup_size(WG)
fn bone(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let rod = bones[range.start + id.x];
    bone_first = rod.v.x;
    bone_count = rod.v.y;
    bone_closed = rod.v.z == 1u;
    let stretches = select(bone_count - 1u, bone_count, bone_closed);
    if rod.k.x > 0.0 && stretches > 1u {
        let bends = select(stretches - 1u, stretches, bone_closed);
        bone_solve(bends, rod.k.x);
        for (var i = 0u; i < bends; i++) {
            let g = bone_bend(i);
            let y = bones[bone_first + i].y.xyz;
            for (var k = 0u; k < 3u; k++) {
                let v = bones[bone_at(i + k)].v.x;
                x[v] = vec4f(x[v].xyz + y * (g[k] * joined_w(v)), 0.0);
            }
        }
    }
    bone_solve(stretches, 0.0);
    // The directions are those of before any correction: a hoop's last
    // stretch ends on its first particle.
    let end = bone_way(stretches - 1u).xyz;
    var n = bone_way(0u).xyz;
    for (var i = 0u; i < stretches; i++) {
        var next = end;
        if i + 2u < stretches {
            next = bone_way(i + 1u).xyz;
        }
        let push = n * bones[bone_first + i].y.x;
        let a = bones[bone_at(i)].v.x;
        let b = bones[bone_at(i + 1u)].v.x;
        x[a] = vec4f(x[a].xyz - push * joined_w(a), 0.0);
        x[b] = vec4f(x[b].xyz + push * joined_w(b), 0.0);
        n = next;
    }
}

// ---------------------------------------------------------------------------
// Elastics: distances that only pull, their target going from the length
// on the pattern to the relaxed length while they gather (r3d-sim
// `solver::elastic_target`), with the compliance goal / stiffness

@compute @workgroup_size(WG)
fn elastic(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range.count {
        return;
    }
    let e = elastics[range.start + id.x];
    let pa = x[e.v.x].xyz;
    let pb = x[e.v.y].xyz;
    let d = pb - pa;
    let len = length(d);
    let goal = e.full + (e.rest - e.full) * step.sewing.x;
    if len <= goal || len <= 1e-9 {
        return;
    }
    let wa = joined_w(e.v.x);
    let wb = joined_w(e.v.y);
    let denom = wa + wb + goal * e.inv_stiffness * step.params.z;
    if denom <= 1e-12 {
        return;
    }
    let n = d / len;
    let dl = (len - goal) / denom;
    x[e.v.x] = vec4f(pa + n * (dl * wa), 0.0);
    x[e.v.y] = vec4f(pb - n * (dl * wb), 0.0);
    // Coloured: no other segment of this dispatch touches either end.
    let tension = n * ((len - goal) / (goal * e.inv_stiffness));
    press[e.v.x].pull = vec4f(press[e.v.x].pull.xyz + tension, 0.0);
    press[e.v.y].pull = vec4f(press[e.v.y].pull.xyz - tension, 0.0);
}

// Where an elastic pulls on a seam's end, friction holds the two ends by
// their common motion: half the difference of their motions is added to
// each one's own (r3d-sim `CpuSolver::share_sliding`).
@compute @workgroup_size(WG)
fn share(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let j = partner[i];
    var slide = vec3f(0.0);
    if j != UNSEWN && j < scene.counts.x
        && (any(press[i].pull.xyz != vec3f(0.0)) || any(press[j].pull.xyz != vec3f(0.0))) {
        slide = ((x[j].xyz - prev[j].xyz) - (x[i].xyz - prev[i].xyz)) * 0.5;
    }
    press[i].slide = vec4f(slide, 0.0);
}

// ---------------------------------------------------------------------------
// Grab: a soft zero-length pull of each held particle to the target

@compute @workgroup_size(WG)
fn pull(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= scene.counts.z {
        return;
    }
    let g = grab[id.x];
    let i = u32(g.w);
    let w = pdata[i].x;
    let p = x[i].xyz;
    x[i] = vec4f(p + (step.grab_target.xyz + g.xyz - p) * (w / (w + step.params.y)), 0.0);
}

// ---------------------------------------------------------------------------
// The body's signed distance field (r3d-sim `collide::StaticMesh`)

fn sdf_node(c: vec3u) -> f32 {
    let b = c / BRICK;
    let dims = scene.sdf_dims.xyz;
    if any(b >= dims) {
        return BAND;
    }
    let slot = sdf_slots[(b.z * dims.y + b.y) * dims.x + b.x];
    if slot == 0xffffffffu {
        return BAND;
    }
    let l = c % BRICK;
    return sdf_values[slot * BRICK * BRICK * BRICK + (l.z * BRICK + l.y) * BRICK + l.x];
}

// xyz: outward normal, w: signed distance; w = BAND when out of the band.
fn sdf_sample(p: vec3f) -> vec4f {
    let none = vec4f(0.0, 0.0, 0.0, BAND);
    if scene.sdf_dims.w == 0u {
        return none;
    }
    let q = (p - scene.sdf_origin.xyz) / scene.sdf_origin.w;
    if min(q.x, min(q.y, q.z)) < 0.0 || max(q.x, max(q.y, q.z)) > 1e7 {
        return none;
    }
    let c = vec3u(q);
    let f = q - vec3f(c);
    let c000 = sdf_node(c);
    let c100 = sdf_node(c + vec3u(1u, 0u, 0u));
    let c010 = sdf_node(c + vec3u(0u, 1u, 0u));
    let c110 = sdf_node(c + vec3u(1u, 1u, 0u));
    let c001 = sdf_node(c + vec3u(0u, 0u, 1u));
    let c101 = sdf_node(c + vec3u(1u, 0u, 1u));
    let c011 = sdf_node(c + vec3u(0u, 1u, 1u));
    let c111 = sdf_node(c + vec3u(1u, 1u, 1u));
    if min(min(min(c000, c100), min(c010, c110)), min(min(c001, c101), min(c011, c111))) >= BAND {
        return none;
    }
    let x00 = mix(c000, c100, f.x);
    let x10 = mix(c010, c110, f.x);
    let x01 = mix(c001, c101, f.x);
    let x11 = mix(c011, c111, f.x);
    let y0 = mix(x00, x10, f.y);
    let y1 = mix(x01, x11, f.y);
    let distance = mix(y0, y1, f.z);
    let dx = mix(mix(c100 - c000, c110 - c010, f.y), mix(c101 - c001, c111 - c011, f.y), f.z);
    let dy = mix(x10 - x00, x11 - x01, f.z);
    let dz = y1 - y0;
    let g = vec3f(dx, dy, dz);
    let l = length(g);
    if !(l > 1e-12) {
        return none;
    }
    return vec4f(g / l, distance);
}

// The skin weights of the vertex recorded at the node nearest `p`
// (r3d-sim `StaticMesh::skin_at`): four bone indices, eight bits each,
// and their weights.
struct SkinAt {
    found: bool,
    bones: u32,
    w: vec4f,
}

fn skin_at(p: vec3f) -> SkinAt {
    let none = SkinAt(false, 0u, vec4f(0.0));
    let q = round((p - scene.sdf_origin.xyz) / scene.sdf_origin.w);
    if min(q.x, min(q.y, q.z)) < 0.0 || max(q.x, max(q.y, q.z)) > 1e7 {
        return none;
    }
    let c = vec3u(q);
    let b = c / BRICK;
    let dims = scene.sdf_dims.xyz;
    if any(b >= dims) {
        return none;
    }
    let slot = sdf_slots[(b.z * dims.y + b.y) * dims.x + b.x];
    if slot == 0xffffffffu {
        return none;
    }
    let l = c % BRICK;
    let k = slot * BRICK * BRICK * BRICK + (l.z * BRICK + l.y) * BRICK + l.x;
    let v = bitcast<u32>(sdf_values[scene.body.x + k]);
    if v == 0xffffffffu {
        return none;
    }
    let s = scene.body.z + 5u * v;
    let w = vec4f(sdf_values[s + 1u], sdf_values[s + 2u], sdf_values[s + 3u], sdf_values[s + 4u]);
    return SkinAt(true, bitcast<u32>(sdf_values[s]), w);
}

// The bones that lead a vertex (r3d-sim `Skin::leading`), one bit each.
fn leading(s: SkinAt) -> u32 {
    let heaviest = max(max(s.w.x, s.w.y), max(s.w.z, s.w.w));
    var mask = 0u;
    for (var i = 0u; i < 4u; i++) {
        let bone = (s.bones >> (8u * i)) & 0xffu;
        if s.w[i] > 0.0 && s.w[i] >= 0.5 * heaviest && bone < 32u {
            mask |= 1u << bone;
        }
    }
    return mask;
}

fn rotate(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Rigid motion `k` of the body buffer applied to `p`.
fn rigid(k: u32, p: vec3f) -> vec3f {
    return rotate(body[k], p) + body[k + 1u].xyz;
}

// A vertex's motion: the dual quaternion blend of its bones' (r3d-geom
// `Rigid::blend`, Kavan et al. 2008), a rotation `r` and a translation
// `t`; `ok` is false when a bone is missing.
struct Blend {
    r: vec4f,
    t: vec3f,
    ok: bool,
}

fn quat_mul(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

// `which`: 0 for the bones' motions at the substep's end, 4 at its start.
fn blend(s: SkinAt, base: u32, which: u32) -> Blend {
    let none = Blend(vec4f(0.0, 0.0, 0.0, 1.0), vec3f(0.0), false);
    // The heaviest bone's rotation sets the hemisphere.
    var pivot = vec4f(0.0);
    var heaviest = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let bone = (s.bones >> (8u * i)) & 0xffu;
        if s.w[i] > heaviest {
            if bone >= scene.body.y {
                return none;
            }
            heaviest = s.w[i];
            pivot = body[base + bone * 6u + which];
        }
    }
    var real = vec4f(0.0);
    var dual = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        var w = s.w[i];
        if w > 0.0 {
            let bone = (s.bones >> (8u * i)) & 0xffu;
            if bone >= scene.body.y {
                return none;
            }
            let k = base + bone * 6u + which;
            let q = body[k];
            if dot(q, pivot) < 0.0 {
                w = -w;
            }
            real += q * w;
            dual += quat_mul(vec4f(body[k + 1u].xyz, 0.0), q) * (0.5 * w);
        }
    }
    let n = length(real);
    if !(n > 1e-6) {
        return none;
    }
    let r = real / n;
    let d = dual / n;
    let t = 2.0 * (r.w * d.xyz - d.w * r.xyz + cross(r.xyz, d.xyz));
    return Blend(r, t, true);
}

fn apply_blend(m: Blend, q: vec3f) -> vec3f {
    return rotate(m.r, q) + m.t;
}

// The rest point the blend moves to `y`.
fn unblend(m: Blend, y: vec3f) -> vec3f {
    return rotate(vec4f(-m.r.xyz, m.r.w), y - m.t);
}

// The body seen from `p` (r3d-sim `motion::touch`).
struct Touch {
    // xyz: outward normal, w: signed distance; w = BAND when out of the band.
    c: vec4f,
    // How far the body's surface there moved this substep.
    moved: vec3f,
}

fn touch(p: vec3f) -> Touch {
    let parts = scene.body.y;
    if parts == 0u {
        return Touch(sdf_sample(p), vec3f(0.0));
    }
    var best = Touch(vec4f(0.0, 0.0, 0.0, BAND), vec3f(0.0));
    let base = 2u * parts + u32(step.params.w) * parts * 6u;
    for (var part = 0u; part < parts; part++) {
        var q = rigid(base + part * 6u + 2u, p);
        if any(q < body[2u * part].xyz) || any(q > body[2u * part + 1u].xyz) {
            continue;
        }
        let start = skin_at(q);
        if !start.found || (leading(start) & (1u << part)) == 0u {
            continue;
        }
        var solved = true;
        for (var i = 0u; i < ITERATIONS; i++) {
            let s = skin_at(q);
            let m = blend(s, base, 0u);
            if !s.found || !m.ok {
                solved = false;
                break;
            }
            q = unblend(m, p);
        }
        let s = skin_at(q);
        if !solved || !s.found {
            continue;
        }
        let m = blend(s, base, 0u);
        let mb = blend(s, base, 4u);
        if !m.ok || !mb.ok || distance(apply_blend(m, q), p) > ON_SKIN {
            continue;
        }
        let c = sdf_sample(q);
        if c.w >= BAND {
            continue;
        }
        if c.w >= best.c.w {
            continue;
        }
        best = Touch(vec4f(rotate(m.r, c.xyz), c.w), p - apply_blend(mb, q));
    }
    return best;
}

// ---------------------------------------------------------------------------
// Contacts with the body and the ground, with Coulomb friction in
// positions (Macklin et al. 2014, §6.1)

@compute @workgroup_size(WG)
fn collide(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    near[i] = 0.0;
    let pressing = press[i].pull.xyz;
    let slide = press[i].slide.xyz;
    press[i] = Press(vec4f(0.0), vec4f(0.0));
    let d = pdata[i];
    if d.x == 0.0 {
        return;
    }
    var p = x[i].xyz;
    var normal = vec3f(0.0);
    var depth = 0.0;
    var touching = false;
    // How far the surface touched moved this substep: friction acts on
    // the sliding relative to it.
    var carried = vec3f(0.0);
    let distance = d.y + SKIN;
    let t = touch(p);
    let c = t.c;
    if c.w < BAND && c.w < distance + NEAR {
        near[i] = min(1.0 - (c.w - distance) / NEAR, 1.0);
        if c.w < distance {
            depth = distance - c.w;
            p += c.xyz * depth;
            normal = c.xyz;
            carried = t.moved;
            touching = true;
            // Pre-stabilisation, as on the CPU: no more speed along the
            // normal than the surface touched has (a moving body only).
            let gained = dot(p - prev[i].xyz, normal);
            let allowed = max(dot(carried, normal), 0.0);
            if scene.body.y > 0u && gained > allowed {
                prev[i] = vec4f(prev[i].xyz + normal * (gained - allowed), 0.0);
            }
        }
    }
    let rest = scene.ground.y + d.y;
    if scene.ground.x > 0.5 && p.y < rest {
        depth = rest - p.y;
        p.y = rest;
        // Pre-stabilisation, as on the CPU: cloth under the floor when the
        // substep began comes up without the speed of the push.
        if p.y > prev[i].y {
            prev[i] = vec4f(prev[i].x, p.y, prev[i].z, 0.0);
        }
        normal = vec3f(0.0, 1.0, 0.0);
        carried = vec3f(0.0);
        touching = true;
    }
    if touching {
        // An elastic's pull into the surface counts as the displacement it
        // would give in a substep (as on the CPU).
        let h = step.gravity_h.w;
        let pressed = max(-dot(pressing, normal), 0.0) * d.x * h * h;
        let moved = p - prev[i].xyz + slide - carried;
        let tangential = moved - normal * dot(moved, normal);
        let sliding = length(tangential);
        if sliding > 0.0 {
            p -= tangential * min(d.z * (depth + pressed) / sliding, 1.0);
        }
    }
    x[i] = vec4f(p, 0.0);
}

// Edges between two particles near the body keep their middle out of it:
// what each edge's middle touches there, asked once per edge, for `edges`.
@compute @workgroup_size(WG)
fn edge_touch(@builtin(global_invocation_id) id: vec3u) {
    let e = id.x;
    if e >= arrayLength(&edge_ends) {
        return;
    }
    edge_touches[e] = EdgeTouch(vec4f(0.0), vec4f(0.0));
    let a = edge_ends[e].x;
    let b = edge_ends[e].y;
    let w = pdata[a].x + pdata[b].x;
    if near[a] <= 0.0 || near[b] <= 0.0 || w <= 0.0 {
        return;
    }
    let distance = (pdata[a].y + pdata[b].y) * 0.5 + SKIN;
    let t = touch((x[a].xyz + x[b].xyz) * 0.5);
    if t.c.w < BAND && t.c.w < distance {
        edge_touches[e] = EdgeTouch(
            vec4f(t.c.xyz, 2.0 * (distance - t.c.w) / w),
            vec4f(t.moved, 1.0),
        );
    }
}

// Each edge pushes both its ends by their inverse masses; a particle's
// pushes from its edges are averaged (constraint averaging, Macklin et al.
// 2014 §4.2).
@compute @workgroup_size(WG)
fn edges(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    var sum = vec3f(0.0);
    var carried = vec3f(0.0);
    var count = 0.0;
    let w = pdata[i].x;
    if w > 0.0 {
        for (var k = edges_of[i]; k < edges_of[i + 1u]; k++) {
            let t = edge_touches[edges_of[k]];
            sum += t.push.xyz * (t.push.w * w);
            carried += t.moved.xyz;
            count += t.moved.w;
        }
    }
    let n = max(count, 1.0);
    delta[i] = vec4f(sum / n, 0.0);
    delta[scene.counts.x + i] = vec4f(carried / n, 0.0);
}

// Those pushes, without the speed away from the body they would give
// (pre-stabilisation), and their friction, as on the CPU.
@compute @workgroup_size(WG)
fn apply(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let push = delta[i].xyz;
    let depth = length(push);
    if depth > 0.0 {
        var p = x[i].xyz + push;
        let n = push / depth;
        prev[i] = vec4f(prev[i].xyz + n * clamp(dot(p - prev[i].xyz, n), 0.0, depth), 0.0);
        // None while the seams close.
        let held = select(pdata[i].z * depth, 0.0, step.sewing.w > 0.0);
        let moved = p - prev[i].xyz - delta[scene.counts.x + i].xyz;
        let tangential = moved - n * dot(moved, n);
        let sliding = length(tangential);
        if sliding > 0.0 {
            p -= tangential * min(held / sliding, 1.0);
        }
        x[i] = vec4f(p, 0.0);
    }
}

// ---------------------------------------------------------------------------
// Self-collision (Müller et al. 2014): particle spheres, candidates from a
// spatial hash (Teschner et al. 2003) gathered again whenever a particle
// has moved MARGIN / 2 since the last gathering (r3d-sim
// `selfcollide::moved`): the kernels below do nothing unless `self_moved`
// raised the flag.

fn pairs_stale() -> bool {
    return neighbour_count[scene.counts.x] != 0u;
}

// Raise the flag if a particle moved MARGIN / 2 since its neighbours were
// gathered (every particle that does writes the same 1). It starts raised,
// so the first frame gathers.
@compute @workgroup_size(WG)
fn self_moved(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let d = x[i].xyz - paired[i].xyz;
    if dot(d, d) > 0.25 * MARGIN * MARGIN {
        neighbour_count[scene.counts.x] = 1u;
    }
}

// After a gathering: where the particles were.
@compute @workgroup_size(WG)
fn self_paired(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.x && pairs_stale() {
        paired[id.x] = x[id.x];
    }
}

@compute @workgroup_size(1)
fn self_reset() {
    neighbour_count[scene.counts.x] = 0u;
}

fn cell_of(p: vec3f, size: f32) -> vec3i {
    return vec3i(floor(p / size));
}

fn hash(c: vec3i) -> u32 {
    let u = bitcast<vec3u>(c);
    return ((u.x * 73856093u) ^ (u.y * 19349663u) ^ (u.z * 83492791u)) & (scene.counts.y - 1u);
}

@compute @workgroup_size(WG)
fn hash_clear(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.y && pairs_stale() {
        atomicStore(&cell_count[id.x], 0u);
    }
}

@compute @workgroup_size(WG)
fn hash_count(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.x && pairs_stale() {
        atomicAdd(&cell_count[hash(cell_of(x[id.x].xyz, self_reach(id.x)))], 1u);
    }
}

const SCAN: u32 = 256u;
var<workgroup> partial: array<u32, SCAN>;
var<workgroup> scan_wanted: u32;

@compute @workgroup_size(SCAN)
fn hash_scan(@builtin(local_invocation_id) lid: vec3u) {
    if lid.x == 0u {
        scan_wanted = select(0u, 1u, pairs_stale());
    }
    if workgroupUniformLoad(&scan_wanted) == 0u {
        return;
    }
    scan(lid.x);
}

// Exclusive prefix sum of the cell counts into `cell_start` (one
// workgroup; each thread `t` scans a chunk); the counts become write
// cursors.
fn scan(t: u32) {
    let size = scene.counts.y;
    let chunk = size / SCAN;
    var sum = 0u;
    for (var k = 0u; k < chunk; k++) {
        sum += atomicLoad(&cell_count[t * chunk + k]);
    }
    partial[t] = sum;
    workgroupBarrier();
    // Hillis–Steele inclusive scan of the chunk sums.
    for (var offset = 1u; offset < SCAN; offset *= 2u) {
        var v = partial[t];
        if t >= offset {
            v += partial[t - offset];
        }
        workgroupBarrier();
        partial[t] = v;
        workgroupBarrier();
    }
    var running = partial[t] - sum;
    for (var k = 0u; k < chunk; k++) {
        let c = t * chunk + k;
        let n = atomicLoad(&cell_count[c]);
        cell_start[c] = running;
        atomicStore(&cell_count[c], running);
        running += n;
    }
    if t == SCAN - 1u {
        cell_start[size] = running;
    }
}

@compute @workgroup_size(WG)
fn hash_scatter(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.x && pairs_stale() {
        let slot = atomicAdd(&cell_count[hash(cell_of(x[id.x].xyz, self_reach(id.x)))], 1u);
        sorted[slot] = id.x;
    }
}

fn is_excluded(i: u32, j: u32) -> bool {
    var lo = excluded_csr[i];
    var hi = excluded_csr[i + 1u];
    while lo < hi {
        let mid = (lo + hi) / 2u;
        let v = excluded_csr[mid];
        if v == j {
            return true;
        }
        if v < j {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return false;
}

// How layers g and h lie (r3d-sim `layers::Order`): 0 one cloth, 1 g worn
// over h, 2 under it. By their numbers, or as the `scene.layers.w` rows
// after the particles' two words say.
fn lies(g: u32, h: u32) -> u32 {
    let ranks = u32(scene.layers.w);
    if g < ranks && h < ranks {
        return garment[2u * scene.counts.x + g * ranks + h];
    }
    return select(select(2u, 1u, g > h), 0u, g == h);
}

// The candidates of each particle, sorted by index (deterministic, and
// a cell seen twice through a hash collision adds nothing); past
// MAX_NEIGHBOURS the highest indices are dropped.
@compute @workgroup_size(WG)
fn find_neighbours(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x || !pairs_stale() {
        return;
    }
    let p = x[i].xyz;
    let wi = pdata[i].x;
    let reach = self_reach(i);
    let reach2 = reach * reach;
    let c = cell_of(p, reach);
    var list: array<u32, MAX_NEIGHBOURS>;
    var n = 0u;
    for (var dz = -1; dz <= 1; dz++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let h = hash(c + vec3i(dx, dy, dz));
                for (var k = cell_start[h]; k < cell_start[h + 1u]; k++) {
                    let j = sorted[k];
                    if j == i || wi + pdata[j].x == 0.0 || lies(garment[j], garment[i]) != 0u {
                        continue;
                    }
                    let d = x[j].xyz - p;
                    if dot(d, d) > reach2 || is_excluded(i, j) {
                        continue;
                    }
                    // Insert j in order.
                    var at = n;
                    for (var s = 0u; s < n; s++) {
                        if list[s] >= j {
                            at = s;
                            break;
                        }
                    }
                    if (at < n && list[at] == j) || at >= MAX_NEIGHBOURS {
                        continue;
                    }
                    var s = min(n, MAX_NEIGHBOURS - 1u);
                    while s > at {
                        list[s] = list[s - 1u];
                        s--;
                    }
                    list[at] = j;
                    n = min(n + 1u, MAX_NEIGHBOURS);
                }
            }
        }
    }
    for (var s = 0u; s < n; s++) {
        neighbours[i * MAX_NEIGHBOURS + s] = list[s];
    }
    neighbour_count[i] = n;
}

// The radius of i's sphere in self-collision, the same over a garment.
fn self_radius(i: u32) -> f32 {
    return pdata[scene.counts.x + i].x;
}

// How far i's candidates are gathered, and how wide its garment's cells
// are in the hash (only particles of one garment are paired).
fn self_reach(i: u32) -> f32 {
    return 2.0 * self_radius(i) + MARGIN;
}

// Whether i and j, sewn together, are within r of each other (the seam has
// closed): they move as one.
fn closed(i: u32, j: u32, r: f32) -> bool {
    let d = x[j].xyz - x[i].xyz;
    return dot(d, d) <= r * r;
}

// Inverse mass of i with the particles sewn to it that are within r; 0 if
// any is pinned.
fn welded_w(i: u32, r: f32) -> f32 {
    let wi = pdata[i].x;
    if wi == 0.0 {
        return 0.0;
    }
    var mass = 1.0 / wi;
    for (var k = sewn_csr[i]; k < sewn_csr[i + 1u]; k++) {
        let j = sewn_csr[k];
        if closed(i, j, r) {
            let wj = pdata[j].x;
            if wj == 0.0 {
                return 0.0;
            }
            mass += 1.0 / wj;
        }
    }
    return 1.0 / mass;
}

// Whether j is in i's row of `loose` (on the other side of a crossing
// being undone).
fn is_loose(i: u32, j: u32) -> bool {
    var lo = loose[i];
    var hi = loose[i + 1u];
    while lo < hi {
        let mid = (lo + hi) / 2u;
        let v = loose[mid];
        if v == j {
            return true;
        }
        if v < j {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return false;
}

// Whether the pair i, j (two particles, or a particle and a triangle of
// another garment) is pushed in this batch (`range.start` of
// `range.count`): a hash of the two, the same from both sides.
fn in_batch(i: u32, j: u32) -> bool {
    let key = (min(i, j) * 2654435761u) ^ (max(i, j) * 1597334677u);
    return (key >> 13u) % range.count == range.start;
}

// Whether i and j overlap and can be pushed apart in this batch.
fn overlaps(i: u32, j: u32) -> bool {
    if !in_batch(i, j) {
        return false;
    }
    let d = x[i].xyz - x[j].xyz;
    let len = length(d);
    return len < 2.0 * self_radius(i) && len >= 1e-9 && pdata[i].x + pdata[j].x > 0.0
        && !is_loose(i, j);
}

@compute @workgroup_size(WG)
fn self_count(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    var count = 0u;
    for (var s = 0u; s < neighbour_count[i]; s++) {
        if overlaps(i, neighbours[i * MAX_NEIGHBOURS + s]) {
            count += 1u;
        }
    }
    contacts[i] = count;
}

// Each particle's share of the pushes out of its overlapping candidates,
// those of one batch of the pairs: the next batch sees the cloth moved by
// this one, as the CPU's sweep does pair by pair. All the pairs at once,
// crumpled cloth was shared so many small pushes that it stayed crossed
// (docs/physics.md §6).
// A pair is scaled by 1 / the larger contact count of its two particles,
// the same on both sides: averaging each particle by its own count moved
// the two sides of a pair by unequal impulses, and tangled cloth (a sheet
// hanging from a held corner) propelled itself.
// w: the mask of its welded seam partners (bit k: row entry k; up to 24,
// exact as a float).
@compute @workgroup_size(WG)
fn self_gather(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let r = self_radius(i);
    let min_d = 2.0 * r;
    let p = x[i].xyz;
    var mask = 0u;
    let first = sewn_csr[i];
    for (var k = first; k < sewn_csr[i + 1u] && k - first < 24u; k++) {
        if closed(i, sewn_csr[k], r) {
            mask |= 1u << (k - first);
        }
    }
    var sum = vec3f(0.0);
    let ci = contacts[i];
    if ci > 0u {
        let wi = welded_w(i, r);
        for (var s = 0u; s < neighbour_count[i]; s++) {
            let j = neighbours[i * MAX_NEIGHBOURS + s];
            if !overlaps(i, j) {
                continue;
            }
            let wj = welded_w(j, r);
            if wi + wj == 0.0 {
                continue;
            }
            let d = p - x[j].xyz;
            let len = length(d);
            sum += d / len * ((min_d - len) * wi / (wi + wj) / f32(max(ci, contacts[j])));
        }
    }
    delta[i] = vec4f(sum, f32(mask));
}

// A particle moves by its own push and those of its welded partners.
@compute @workgroup_size(WG)
fn self_apply(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    var total = delta[i].xyz;
    let mask = u32(delta[i].w);
    let first = sewn_csr[i];
    for (var k = first; k < sewn_csr[i + 1u] && k - first < 24u; k++) {
        if (mask & (1u << (k - first))) != 0u {
            total += delta[sewn_csr[k]].xyz;
        }
    }
    x[i] = vec4f(x[i].xyz + total, 0.0);
}

// Untangling: each particle's push back through the triangles it crossed
// (its row of `fixes`), to UNTANGLE_GAP on its side, at most
// RECOVERY_SPEED × h per substep; the mean of its pushes, applied with its
// welded seam partners by `self_apply`.
@compute @workgroup_size(WG)
fn untangle(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let r = self_radius(i);
    let p = x[i].xyz;
    var mask = 0u;
    let first = sewn_csr[i];
    for (var k = first; k < sewn_csr[i + 1u] && k - first < 24u; k++) {
        if closed(i, sewn_csr[k], r) {
            mask |= 1u << (k - first);
        }
    }
    var sum = vec3f(0.0);
    var count = 0u;
    if pdata[i].x > 0.0 {
        for (var k = fixes[i]; k + 3u < fixes[i + 1u]; k += 4u) {
            let a = x[fixes[k]].xyz;
            let b = x[fixes[k + 1u]].xyz;
            let c = x[fixes[k + 2u]].xyz;
            let side = bitcast<f32>(fixes[k + 3u]);
            let normal = cross(b - a, c - a);
            let area = length(normal);
            count += 1u;
            if area < 1e-12 {
                continue;
            }
            let nrm = normal / area;
            let pa = prev[fixes[k]].xyz;
            let was = cross(prev[fixes[k + 1u]].xyz - pa, prev[fixes[k + 2u]].xyz - pa);
            let before = side * dot(prev[i].xyz - pa, was) / max(length(was), 1e-12);
            let depth = recovery(UNTANGLE_GAP, before, side * dot(p - a, nrm));
            if depth > 0.0 {
                sum += nrm * (side * depth);
            }
        }
    }
    if count > 0u {
        sum /= f32(count);
    }
    delta[i] = vec4f(sum, f32(mask));
}

// ---------------------------------------------------------------------------
// Contacts between garments (r3d-sim's `layers.rs`; Bridson et al. 2002):
// a particle stays on its side of the triangles of other garments (the
// outer garment on the face an inner one's triangles show), a few
// millimetres away. Candidates are gathered from a spatial hash of the
// triangles when the cloth has moved MARGIN / 2 since they last were
// (checked at the start of a frame and every few substeps; the flag after
// the rows of `touches`). The pushes are scattered to the triangles' corners as
// integers (sums independent of their order) and averaged per particle.

// +1 if particle i (of garment g) belongs on the side triangle t faces.
fn layer_side(g: u32, t: LayerTri) -> f32 {
    return select(-1.0, 1.0, lies(g, t.v.w & 0xffffu) == 1u);
}

// The push on cloth too close to other cloth or through it (r3d-sim's
// `layers::recovery`): to `gap` past it, at most RECOVERY_SPEED × h
// farther than `before`, where it was at the substep's start, from `at`.
fn recovery(gap: f32, before: f32, at: f32) -> f32 {
    return min(gap, before + RECOVERY_SPEED * step.gravity_h.w) - at;
}

fn layer_gap(i: u32, t: LayerTri) -> f32 {
    let sheet = (pdata[t.v.x].y + pdata[t.v.y].y + pdata[t.v.z].y) / 3.0;
    return pdata[i].y + sheet + LAYER_SKIN;
}

fn free_bits(t: LayerTri) -> u32 {
    return (t.v.w >> 16u) & 0xffu;
}

const NONE: u32 = 0xffffffffu;

struct Over {
    ok: bool,
    n: vec3f,
    bary: vec3f,
    d: f32,
}

// Where p lies over triangle (a, b, c): its unit normal, the barycentric
// weights of p's foot (clamped to the triangle) and p's signed distance;
// not ok for a degenerate triangle, or p farther past an edge than
// OVERHANG, or past a free one (bit k of `free`: the edge opposite
// corner k).
fn over(p: vec3f, a: vec3f, b: vec3f, c: vec3f, free: u32) -> Over {
    var out: Over;
    out.ok = false;
    let e1 = b - a;
    let e2 = c - a;
    let nn = cross(e1, e2);
    let area2 = dot(nn, nn);
    if area2 < 1e-16 {
        return out;
    }
    let rel = p - a;
    let d00 = dot(e1, e1);
    let d01 = dot(e1, e2);
    let d11 = dot(e2, e2);
    let d20 = dot(rel, e1);
    let d21 = dot(rel, e2);
    let det = d00 * d11 - d01 * d01;
    if abs(det) < 1e-20 {
        return out;
    }
    let v = (d11 * d20 - d01 * d21) / det;
    let w = (d00 * d21 - d01 * d20) / det;
    let u = 1.0 - v - w;
    let lim = vec3f(
        select(-OVERHANG, 0.0, (free & 1u) != 0u),
        select(-OVERHANG, 0.0, (free & 2u) != 0u),
        select(-OVERHANG, 0.0, (free & 4u) != 0u),
    );
    if u < lim.x || v < lim.y || w < lim.z {
        return out;
    }
    let b3 = max(vec3f(u, v, w), vec3f(0.0));
    let n = nn / sqrt(area2);
    out.ok = true;
    out.n = n;
    out.bary = b3 / (b3.x + b3.y + b3.z);
    out.d = dot(rel, n);
    return out;
}

// Whether triangle t holds cloth off now: always for the cloth's own; a
// seam's bridge while the seam is open wider than OPEN_SEAM and it faces
// as the cloth triangle it continues.
fn holds(t: LayerTri) -> bool {
    if t.bridged == NONE {
        return true;
    }
    let a = x[t.v.x].xyz;
    let b = x[t.v.y].xyz;
    let c = x[t.v.z].xyz;
    let r = triangles[t.bridged].v;
    let ra = x[r.x].xyz;
    let facing = cross(x[r.y].xyz - ra, x[r.z].xyz - ra);
    let fl = length(facing);
    if fl < 1e-12 {
        return false;
    }
    let longest = max(max(length(b - a), length(c - b)), length(a - c));
    return dot(cross(b - a, c - a), facing / fl) > OPEN_SEAM * longest;
}

fn flag_at() -> u32 {
    return scene.counts.x * (MAX_TOUCHES + 1u);
}

fn moved() -> bool {
    return touches[flag_at()] != 0u;
}

@compute @workgroup_size(1)
fn layer_reset() {
    touches[flag_at()] = 0u;
}

// The triangles' hash, rebuilt when the cloth has moved. Bridges over
// closed seams are left out: the dozen probes of each, all at one point,
// were most of what `layer_find` looked at.
fn probed(k: u32) -> bool {
    return holds(triangles[probes[k].triangle]);
}

fn probe_cell(k: u32) -> u32 {
    let probe = probes[k];
    let v = triangles[probe.triangle].v;
    let w = probe.weights;
    return hash(cell_of(x[v.x].xyz * w.x + x[v.y].xyz * w.y + x[v.z].xyz * w.z, scene.layers.x));
}

@compute @workgroup_size(WG)
fn tri_clear(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.y && moved() {
        atomicStore(&cell_count[id.x], 0u);
    }
}

@compute @workgroup_size(WG)
fn tri_count(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.w && moved() && probed(id.x) {
        atomicAdd(&cell_count[probe_cell(id.x)], 1u);
    }
}

@compute @workgroup_size(SCAN)
fn tri_scan(@builtin(local_invocation_id) lid: vec3u) {
    if lid.x == 0u {
        scan_wanted = select(0u, 1u, moved());
    }
    if workgroupUniformLoad(&scan_wanted) == 0u {
        return;
    }
    scan(lid.x);
}

@compute @workgroup_size(WG)
fn tri_scatter(@builtin(global_invocation_id) id: vec3u) {
    if id.x < scene.counts.w && moved() && probed(id.x) {
        sorted[atomicAdd(&cell_count[probe_cell(id.x)], 1u)] = probes[id.x].triangle;
    }
}

// How each triangle lies to the body (r3d-sim's `layers::Lie`): on it;
// near it but turned over, its normal pointing into it (cosine below
// TURNED), so which side of it another garment belongs on is not known and
// it takes no part; farther out, the body right under it, where cloth is
// pulled back through it only if seen to be through (`layer_through`); or
// hanging free, where that is done only while it is sewn.
const ON_BODY: u32 = 0u;
const TURNED_OVER: u32 = 1u;
const OVER_BODY: u32 = 2u;
const FREE: u32 = 3u;

// While the seams close (r3d-sim `solver::stiffening` is 1).
fn being_sewn() -> bool {
    return step.sewing.z >= 1.0;
}

// In a row of `touches`: the particle is on the wrong side of a triangle
// not on the body (after `layer_through`: hanging free); the bits of the
// triangle's index.
const DOUBT: u32 = 0x40000000u;
const TRIANGLE: u32 = 0x3fffffffu;
// In the first word of a row of `touches`, beside its length: the
// particle is dressed (as `gathered[i].w`, for `layer_solve`).
const DRESSED: u32 = 0x80000000u;

@compute @workgroup_size(WG)
fn layer_lie(@builtin(global_invocation_id) id: vec3u) {
    let k = id.x;
    if f32(k) >= scene.layers.z || !moved() {
        return;
    }
    let t = triangles[k].v;
    let a = x[t.x].xyz;
    let b = x[t.y].xyz;
    let c = x[t.z].xyz;
    let nn = cross(b - a, c - a);
    let l = length(nn);
    let centre = (a + b + c) / 3.0;
    let g = touch(centre).c;
    var lie = ON_BODY;
    if g.w >= BAND {
        let n = nn / max(l, 1e-12);
        let under = touch(centre - n * BAND).c;
        lie = select(FREE, OVER_BODY, under.w < BAND && dot(n, under.xyz) >= -TURNED);
    } else if f32(k) < scene.layers.y && l > 1e-12 && dot(nn / l, g.xyz) < TURNED {
        lie = TURNED_OVER;
    }
    touches[flag_at() + 1u + k] = lie;
}

// Raise the flag if a particle moved MARGIN / 2 since the candidates were
// gathered (every particle that does writes the same 1). It starts
// raised, so the first frame gathers.
@compute @workgroup_size(WG)
fn layer_moved(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let d = x[i].xyz - gathered[i].xyz;
    if dot(d, d) > 0.25 * MARGIN * MARGIN {
        touches[flag_at()] = 1u;
    }
}

// Whether a corner of t is sewn or fastened to particle i (r3d-sim
// `LayerContact::joined`).
fn joined(i: u32, t: LayerTri) -> bool {
    let n = scene.counts.x;
    let group = garment[n + i];
    return garment[n + t.v.x] == group || garment[n + t.v.y] == group || garment[n + t.v.z] == group;
}

// Each particle's candidate triangles of other garments, sorted: those
// it may touch on its side, and, until it is dressed, those it lies on
// the wrong side of (from up to RECOVER deep, not at a free edge; hanging
// free only while the garments are sewn; marked DOUBT through cloth not
// on the body, for `layer_through`) unless some of that garment's
// triangles have it on their right side (then it is over a fold of that
// garment turned over). It is dressed (`gathered[i].w` 1, for good) at
// its first gathering after the sewing with no garment it lies on the
// wrong side of (r3d-sim `LayerContact::candidates`).
@compute @workgroup_size(WG)
fn layer_find(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x || !moved() {
        return;
    }
    let row = i * (MAX_TOUCHES + 1u);
    let p = x[i].xyz;
    let dressed = gathered[i].w != 0.0;
    let own = garment[i];
    if own == NONE {
        gathered[i] = vec4f(p, 1.0);
        touches[row] = DRESSED;
        return;
    }
    // Garments (bit g, the last bit for all from 31 on) it lies on the
    // right side of, and on the wrong side of: kept apart from the list,
    // which may be full.
    var right = 0u;
    var wrong = 0u;
    let wi = pdata[i].x;
    // Triangle index; bit 31: the particle is on its right side.
    var list: array<u32, MAX_TOUCHES>;
    var n = 0u;
    let c = cell_of(p, scene.layers.x);
    for (var dz = -1; dz <= 1; dz++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let h = hash(c + vec3i(dx, dy, dz));
                for (var k = cell_start[h]; k < cell_start[h + 1u]; k++) {
                    let tk = sorted[k];
                    let t = triangles[tk];
                    if lies(own, t.v.w & 0xffffu) == 0u || joined(i, t) {
                        continue;
                    }
                    let free = free_bits(t);
                    let o = over(p, x[t.v.x].xyz, x[t.v.y].xyz, x[t.v.z].xyz, free);
                    if !o.ok {
                        continue;
                    }
                    let d = o.d * layer_side(own, t);
                    if d >= layer_gap(i, t) + MARGIN || d < -RECOVER {
                        continue;
                    }
                    let lie = touches[flag_at() + 1u + tk];
                    if d < 0.0 && (dressed || (free & BORDER) != 0u) {
                        continue;
                    }
                    if wi + pdata[t.v.x].x + pdata[t.v.y].x + pdata[t.v.z].x == 0.0 || lie == TURNED_OVER || !holds(t) {
                        continue;
                    }
                    let bit = 1u << min(t.v.w & 0xffffu, 31u);
                    if d >= 0.0 {
                        right |= bit;
                    } else {
                        wrong |= bit;
                        if lie == FREE && !being_sewn() {
                            continue;
                        }
                    }
                    var at = n;
                    var seen = false;
                    for (var s = 0u; s < n; s++) {
                        let e = list[s] & 0x7fffffffu;
                        if e == tk {
                            seen = true;
                            break;
                        }
                        if e > tk {
                            at = s;
                            break;
                        }
                    }
                    if seen || at >= MAX_TOUCHES {
                        continue;
                    }
                    var s = min(n, MAX_TOUCHES - 1u);
                    while s > at {
                        list[s] = list[s - 1u];
                        s--;
                    }
                    list[at] = tk | select(0u, 0x80000000u, d >= 0.0);
                    n = min(n + 1u, MAX_TOUCHES);
                }
            }
        }
    }
    var kept = 0u;
    for (var s = 0u; s < n; s++) {
        let e = list[s];
        var keep = (e & 0x80000000u) != 0u;
        if !keep {
            let g = triangles[e & 0x7fffffffu].v.w & 0xffffu;
            keep = true;
            for (var q = 0u; q < n; q++) {
                let f = list[q];
                if (f & 0x80000000u) != 0u && (triangles[f & 0x7fffffffu].v.w & 0xffffu) == g {
                    keep = false;
                    break;
                }
            }
        }
        if keep {
            // Bit 31 now: the particle belongs on the side the triangle
            // faces (`layer_solve` needs no garments then).
            let tk = e & 0x7fffffffu;
            let above = layer_side(own, triangles[tk]) > 0.0;
            let doubt = (e & 0x80000000u) == 0u && touches[flag_at() + 1u + tk] >= OVER_BODY;
            touches[row + 1u + kept] = tk | select(0u, 0x80000000u, above) | select(0u, DOUBT, doubt);
            kept += 1u;
        }
    }
    let now = dressed || (!being_sewn() && (wrong & ~right) == 0u);
    touches[row] = kept | select(0u, DRESSED, now);
    gathered[i] = vec4f(p, select(0.0, 1.0, now));
}

// Where along p–q (0 to 1) it goes through triangle (a, b, c), positive
// if p is on the side it faces, negative behind it; 2: it does not.
fn crossing(p: vec3f, q: vec3f, a: vec3f, b: vec3f, c: vec3f) -> f32 {
    let n = cross(b - a, c - a);
    let dp = dot(p - a, n);
    let dq = dot(q - a, n);
    if dp * dq >= 0.0 {
        return 2.0;
    }
    let t = dp / (dp - dq);
    let y = p + (q - p) * t;
    let s1 = dot(cross(b - a, y - a), n);
    let s2 = dot(cross(c - b, y - b), n);
    let s3 = dot(cross(a - c, y - c), n);
    if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
        return select(-t, t, dp > 0.0);
    }
    return 2.0;
}

// The most edges looked at around a particle.
const MOST_EDGES: u32 = 16u;

// Whether particle i is through the cloth of garment g: the first time one
// of its edges goes through it, it leaves from the side i does not belong
// on (r3d-sim `LayerContact::goes_through`).
fn goes_through(i: u32, g: u32) -> bool {
    let p = x[i].xyz;
    let side = select(-1.0, 1.0, lies(garment[i], g) == 1u);
    var first: array<f32, MOST_EDGES>;
    let start = edge_csr[i];
    let count = min(edge_csr[i + 1u] - start, MOST_EDGES);
    for (var e = 0u; e < count; e++) {
        first[e] = 2.0;
    }
    let c = cell_of(p, scene.layers.x);
    for (var dz = -1; dz <= 1; dz++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let h = hash(c + vec3i(dx, dy, dz));
                for (var k = cell_start[h]; k < cell_start[h + 1u]; k++) {
                    let t = triangles[sorted[k]];
                    if (t.v.w & 0xffffu) != g || !holds(t) {
                        continue;
                    }
                    for (var e = 0u; e < count; e++) {
                        let at = crossing(p, x[edge_csr[start + e]].xyz, x[t.v.x].xyz, x[t.v.y].xyz, x[t.v.z].xyz);
                        if abs(at) < abs(first[e]) {
                            first[e] = at;
                        }
                    }
                }
            }
        }
    }
    for (var e = 0u; e < count; e++) {
        if first[e] < 2.0 && first[e] * side < 0.0 {
            return true;
        }
    }
    return false;
}

// Drop the candidates in DOUBT that particle i is not through; those kept
// over the body are in doubt no more.
@compute @workgroup_size(WG)
fn layer_through(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x || !moved() {
        return;
    }
    let row = i * (MAX_TOUCHES + 1u);
    let n = touches[row] & ~DRESSED;
    var kept = 0u;
    var asked = NONE;
    var through = false;
    for (var s = 0u; s < n; s++) {
        var e = touches[row + 1u + s];
        if (e & DOUBT) != 0u {
            let g = triangles[e & TRIANGLE].v.w & 0xffffu;
            if g != asked {
                asked = g;
                through = goes_through(i, g);
            }
            if !through {
                continue;
            }
            if touches[flag_at() + 1u + (e & TRIANGLE)] == OVER_BODY {
                e &= ~DOUBT;
            }
        }
        touches[row + 1u + kept] = e;
        kept += 1u;
    }
    touches[row] = kept | (touches[row] & DRESSED);
}

// Units of the contacts' weights in the integer sums, per whole contact.
const SHARES: f32 = 65536.0;

// Add a contact's correction to particle i's sums: `v` the part of the
// push that makes speed, `settle` the part that pre-stabilises (moves the
// start too), `full` the cancel of the whole sliding and `cone` μ × the
// length of `v`'s normal part (friction's bound). Weighted by `share`,
// i's part in the contact (1 for the particle, its barycentric weight for
// a corner): counted whole, a contact that hardly touches a corner
// diluted the average of those that press on it. One that does not move
// it (`w` 0: pinned, or the inner side on the body) is not
// counted, or it would dilute the average of those that do. Each part is
// rounded on its own, so the settling cancels exactly in the velocity.
fn scatter(i: u32, v: vec3f, settle: vec3f, full: vec3f, cone: f32, share: f32, w: f32) {
    if w == 0.0 || share <= 0.0 {
        return;
    }
    let q = vec3i(round(v * (share / FIXED)));
    let r = vec3i(round(settle * (share / FIXED)));
    let g = vec3i(round(full * (share / FIXED)));
    let at = LAYER_WORDS * i;
    atomicAdd(&layer_delta[at], q.x + r.x);
    atomicAdd(&layer_delta[at + 1u], q.y + r.y);
    atomicAdd(&layer_delta[at + 2u], q.z + r.z);
    atomicAdd(&layer_delta[at + 3u], i32(round(share * SHARES)));
    atomicAdd(&layer_delta[at + 4u], r.x);
    atomicAdd(&layer_delta[at + 5u], r.y);
    atomicAdd(&layer_delta[at + 6u], r.z);
    atomicAdd(&layer_delta[at + 8u], g.x);
    atomicAdd(&layer_delta[at + 9u], g.y);
    atomicAdd(&layer_delta[at + 10u], g.z);
    atomicAdd(&layer_delta[at + 11u], i32(round(cone * (share / FIXED))));
}

// Inverse mass of i in a contact, the inner side's less the closer it lies
// to the body (as on the CPU). With the particles sewn to it that are
// closed to within OPEN_SEAM, as one particle of their summed mass (they
// move together, see `layer_collect`).
fn held_w(i: u32, inner: bool) -> f32 {
    return welded_w(i, OPEN_SEAM) * select(1.0, 1.0 - near[i], inner);
}

// Each candidate of this batch that came too close: XPBD on side·(p − q)·n ≥ gap (q the
// foot, n held constant), pre-stabilised as r3d-sim's `LayerContact::solve`
// (the part of the push that removes what was already too close at the
// substep's start moves the start too; cloth already through comes back
// at RECOVERY_SPEED); then positional friction against the triangle's
// motion this substep, bounded in `layer_collect`. Pushes on the particle
// and the triangle's corners.
@compute @workgroup_size(WG)
fn layer_solve(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let row = i * (MAX_TOUCHES + 1u);
    let p = x[i].xyz;
    let h = step.gravity_h.w;
    let dressed = (touches[row] & DRESSED) != 0u;
    for (var s = 0u; s < (touches[row] & ~DRESSED); s++) {
        let e = touches[row + 1u + s];
        if !in_batch(i, e & TRIANGLE) {
            continue;
        }
        let t = triangles[e & TRIANGLE];
        if !holds(t) {
            continue;
        }
        let a = x[t.v.x].xyz;
        let b = x[t.v.y].xyz;
        let c = x[t.v.z].xyz;
        let free = free_bits(t);
        let o = over(p, a, b, c, free);
        if !o.ok {
            continue;
        }
        let side = select(-1.0, 1.0, (e & 0x80000000u) != 0u);
        let gap = layer_gap(i, t);
        if gap - side * o.d <= 0.0 {
            continue;
        }
        // On which side of the triangle's plane it was, and how far, at
        // the substep's start.
        let pa = prev[t.v.x].xyz;
        let normal = cross(prev[t.v.y].xyz - pa, prev[t.v.z].xyz - pa);
        let before = side * dot(prev[i].xyz - pa, normal) / max(length(normal), 1e-12);
        let back = side * o.d < 0.0 && before < 0.0;
        // Only until it is dressed (r3d-sim `layers::RECOVER`).
        if back && ((free & BORDER) != 0u || dressed) {
            continue;
        }
        var depth = gap - side * o.d;
        // Pre-stabilisation (r3d-sim `LayerContact::solve`): the part of
        // the push that removes what was already too close at the
        // substep's start, by the same measure, moves the start too, and
        // makes no speed (see `layer_apply`); friction is bounded by the
        // rest.
        var stale = 0.0;
        if back {
            depth = recovery(gap, before, side * o.d);
        } else {
            let then = over(prev[i].xyz, pa, prev[t.v.y].xyz, prev[t.v.z].xyz, free);
            if then.ok {
                stale = clamp(gap - side * then.d, 0.0, depth);
            }
        }
        if depth <= 0.0 {
            continue;
        }
        // Cloth coming back moves alone: shared, its push was diluted by
        // the averages of the triangle's corners and lost to the cloth's
        // own constraints.
        let wp = held_w(i, side < 0.0 && !back);
        let w3 = select(1.0, 0.0, back) * vec3f(held_w(t.v.x, side > 0.0), held_w(t.v.y, side > 0.0), held_w(t.v.z, side > 0.0));
        let denom = wp + dot(o.bary * o.bary, w3);
        if denom <= 1e-12 {
            continue;
        }
        let push = o.n * (side * depth / denom);
        let settle = push * (stale / depth);
        // Friction: the sliding over the triangle this substep (the push,
        // along the normal, does not change it), cancelled up to μ × the
        // push that makes speed.
        let foot = a * o.bary.x + b * o.bary.y + c * o.bary.z;
        let start = prev[t.v.x].xyz * o.bary.x + prev[t.v.y].xyz * o.bary.y + prev[t.v.z].xyz * o.bary.z;
        let moved = (p - prev[i].xyz) - (foot - start);
        let tangential = moved - o.n * dot(moved, o.n);
        let sliding = length(tangential);
        // The whole sliding's cancel, and μ × the push that makes speed:
        // friction is bounded on their averages (`layer_collect`). None
        // in the quiet sewing (r3d-sim `LayerContact::solve`).
        let full = -tangential / denom;
        let quiet = step.sewing.w > 0.0;
        let mu = select((pdata[i].z + (pdata[t.v.x].z + pdata[t.v.y].z + pdata[t.v.z].z) / 3.0) * 0.5, 0.0, quiet);
        let cone = mu * (depth - stale) / denom;
        let k = push - settle;
        scatter(i, k * wp, settle * wp, full * wp, cone * wp, 1.0, wp);
        scatter(t.v.x, -k * (o.bary.x * w3.x), -settle * (o.bary.x * w3.x), -full * (o.bary.x * w3.x), cone * o.bary.x * w3.x, o.bary.x, w3.x);
        scatter(t.v.y, -k * (o.bary.y * w3.y), -settle * (o.bary.y * w3.y), -full * (o.bary.y * w3.y), cone * o.bary.y * w3.y, o.bary.y, w3.y);
        scatter(t.v.z, -k * (o.bary.z * w3.z), -settle * (o.bary.z * w3.z), -full * (o.bary.z * w3.z), cone * o.bary.z * w3.z, o.bary.z, w3.z);
    }
}

// Each particle's sums of its contacts between garments, out of the
// atomics (cleared): its pushes into `delta` with the mask of the seam
// partners closed to within OPEN_SEAM (as `self_gather`), their
// pre-stabilising part and weight, the friction and its bound into
// `layer_sums`. `layer_apply` averages them.
@compute @workgroup_size(WG)
fn layer_collect(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    let at = LAYER_WORDS * i;
    let count = atomicExchange(&layer_delta[at + 3u], 0);
    let q = vec3i(
        atomicExchange(&layer_delta[at], 0),
        atomicExchange(&layer_delta[at + 1u], 0),
        atomicExchange(&layer_delta[at + 2u], 0),
    );
    let r = vec3i(
        atomicExchange(&layer_delta[at + 4u], 0),
        atomicExchange(&layer_delta[at + 5u], 0),
        atomicExchange(&layer_delta[at + 6u], 0),
    );
    let g = vec3i(
        atomicExchange(&layer_delta[at + 8u], 0),
        atomicExchange(&layer_delta[at + 9u], 0),
        atomicExchange(&layer_delta[at + 10u], 0),
    );
    let cone = f32(atomicExchange(&layer_delta[at + 11u], 0)) * FIXED;
    let p = x[i].xyz;
    var mask = 0u;
    let first = sewn_csr[i];
    for (var k = first; k < sewn_csr[i + 1u] && k - first < 24u; k++) {
        let d = x[sewn_csr[k]].xyz - p;
        if dot(d, d) <= OPEN_SEAM * OPEN_SEAM {
            mask |= 1u << (k - first);
        }
    }
    delta[i] = vec4f(vec3f(q) * FIXED, f32(mask));
    layer_sums[2u * i] = vec4f(vec3f(r) * FIXED, f32(count) / SHARES);
    layer_sums[2u * i + 1u] = vec4f(vec3f(g) * FIXED, cone);
}

// A particle and its welded partners move as one, by the weighted average
// of all their pushes between garments (each was computed with the group's
// mass: averaged apart and added, two sewn points over the same cloth took
// it twice), so a push does not open a seam or a fastened zipper. The
// average is over-relaxed by LAYER_RELAXATION, less in several batches
// (LAYER_BATCH_RELAXATION) (constraint averaging with
// successive over-relaxation, Macklin et al. 2014 §4.2: averaged alone, a
// tucked shirt pressed between the trousers and the body slipped out
// through them over a few substeps, where the CPU's sweep held it). The
// start moves by the pre-stabilising part: it makes no speed.
@compute @workgroup_size(WG)
fn layer_apply(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= scene.counts.x {
        return;
    }
    var push = delta[i].xyz;
    var settle = layer_sums[2u * i];
    var friction = layer_sums[2u * i + 1u];
    let mask = u32(delta[i].w);
    let first = sewn_csr[i];
    for (var k = first; k < sewn_csr[i + 1u] && k - first < 24u; k++) {
        if (mask & (1u << (k - first))) != 0u {
            let j = sewn_csr[k];
            push += delta[j].xyz;
            settle += layer_sums[2u * j];
            friction += layer_sums[2u * j + 1u];
        }
    }
    let weight = settle.w;
    if weight == 0.0 {
        return;
    }
    // Over-relaxed, the pushes only. Coulomb's friction on the averages
    // (Macklin et al. 2014, §6.1): the sliding cancelled up to μ × the
    // push applied that makes speed, never reversed.
    let scale = select(LAYER_RELAXATION, LAYER_BATCH_RELAXATION, range.count > 1u) / weight;
    var grip = friction.xyz / weight;
    let held = length(grip);
    let bound = friction.w * scale;
    if held > bound {
        grip *= bound / held;
    }
    x[i] = vec4f(x[i].xyz + push * scale + grip, 0.0);
    // The quiet sewing keeps no speed: the start stays (r3d-sim
    // `LayerContact::solve`).
    if step.sewing.w == 0.0 {
        prev[i] = vec4f(prev[i].xyz + settle.xyz * scale, prev[i].w);
    }
}
