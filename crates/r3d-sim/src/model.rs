//! A scene compiled into what every solver backend works on: per-particle
//! data and flat constraint arrays, with their compliances (docs/physics.md
//! §3). Plain data, built once per scene; the backends only differ in how
//! they run it.

use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

use glam::{Vec2, Vec3};

use crate::bone::{LEAST_HOOP, Rod};
use crate::collide::StaticMesh;
use crate::layers::{LayerContact, Order};
use crate::motion::BodyMotion;
use crate::reach::Reach;
use crate::scene::{Follower, SimScene, Stack};
use crate::selfcollide::SelfContact;
use crate::solver::{SEWING_STIFFENING, WEIGHTLESS_DAMPING, WEIGHTLESS_INERTIA};

/// Strain-based membrane on one triangle (Müller et al. 2014): stretch
/// `|F·u| − 1`, `|F·v| − 1` and shear `F·u · F·v` in the material frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Membrane {
    pub v: [u32; 3],
    /// Coefficients giving `F·u` and `F·v` from the two edge vectors.
    pub cu: Vec2,
    pub cv: Vec2,
    /// Compliances (m/N) of warp and weft stretch and of shear.
    pub alpha_u: f32,
    pub alpha_v: f32,
    pub alpha_s: f32,
    /// The most a thread's compression weighs here (N·m: the load per
    /// width times the area): past it the cloth buckles in folds finer
    /// than the mesh ([`BUCKLING`]). None along an elastic, where it
    /// gathers.
    pub buckling: f32,
}

/// Around a point of a buttoned band and its point on the other band,
/// the cloth within this distance of each (along the cloth, m) lies on
/// the other on purpose and does not repel it: more than the mesh
/// spacing, so the patches cover the whole overlap.
const STACKED_REACH: f32 = 0.03;

/// The most a thread's compression weighs in a triangle (N·m), per unit of
/// the cloth's bending rigidity `B`. A flat triangle cannot fold: cloth
/// its size `l` holds Euler's load `π²·B/l²` (N/m), then folds within it
/// and weighs no more (post-buckling response: Choi and Ko 2002;
/// docs/physics.md, "Buckling"). Times the area `√3/4·l²`, the size goes
/// away. The finer the mesh, the more of the folds it shows itself.
const BUCKLING: f32 = PI * PI * 0.433_012_7;

/// How far from an elastic the cloth gathers in folds finer than the
/// mesh, on the pattern (m; docs/physics.md, "Elastic"). Narrower, the
/// cloth just beyond had to take the whole gathering in a few coarse
/// folds and held a sleeve's hem 25 % open.
pub const BUCKLING_BAND: f32 = 0.04;

/// One segment of an elastic: a distance that only pulls, between two
/// consecutive particles of its line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticLink {
    pub v: [u32; 2],
    /// Their distance on the pattern (m): the rest length when the
    /// elastic starts gathering.
    pub full: f32,
    /// The elastic's relaxed length there (m), reached at its end.
    pub rest: f32,
    /// Newtons per unit strain (> 0).
    pub stiffness: f32,
}

/// How stiffly cloth is held folded over ([`SimScene::folds`]), N·m: from
/// 2·10⁻⁴ to 10⁻³ a wool lapel stays folded over a walk; softer it falls
/// open, stiffer it pulls the front out of shape (docs/physics.md, "A
/// folded lapel").
pub const FOLD_BENDING: f32 = 5e-4;

/// Dihedral bending on an interior edge (rest: flat, or folded over).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hinge {
    /// Opposite vertex of triangle A, opposite vertex of triangle B, then
    /// the shared edge (in triangle A's order).
    pub v: [u32; 4],
    /// Compliance (1/(N·m)).
    pub alpha: f32,
    /// Compliance while the garment is sewn: cloth bends
    /// [`SEWING_STIFFENING`] times stiffer then, except where an elastic
    /// gathers it (docs/physics.md, "Stiffer while sewn").
    pub alpha_sewing: f32,
    /// A bound on Σ |∇θ|² over the four corners, flat at rest (1/m²):
    /// 3 (|e|/2A₁ + |e|/2A₂)². Tells which hinges are far softer than
    /// their particles' inertia (the GPU solves those all at once).
    pub gradient: f32,
    /// At rest folded over, one triangle on the other.
    pub folded: bool,
}

/// No seam partner (in [`Model::partner`]).
pub const UNSEWN: u32 = u32::MAX;

/// Per particle of `n`, the other end of its first seam in `seams`.
fn partners(n: usize, seams: &[[u32; 2]]) -> Vec<u32> {
    let mut partner = vec![UNSEWN; n];
    for [a, b] in seams {
        for (i, j) in [(*a, *b), (*b, *a)] {
            if let Some(p) = partner.get_mut(i as usize)
                && *p == UNSEWN
                && i != j
            {
                *p = j;
            }
        }
    }
    partner
}

/// A scene ready to simulate. Indices in every constraint are valid.
#[derive(Debug, Clone)]
pub struct Model {
    /// Initial positions (m).
    pub positions: Vec<Vec3>,
    /// Inverse masses (1/kg); 0 for pinned particles.
    pub inv_mass: Vec<f32>,
    /// Collision thickness per particle (m).
    pub thickness: Vec<f32>,
    /// Coulomb friction against the body per particle.
    pub friction: Vec<f32>,
    /// Velocity damping per second, per particle.
    pub damping: Vec<f32>,
    pub membranes: Vec<Membrane>,
    pub hinges: Vec<Hinge>,
    /// Vertex pairs sewn together.
    pub seams: Vec<[u32; 2]>,
    /// Per particle, the one it is sewn to (by its first seam), or
    /// [`UNSEWN`]: friction holds a sewn pair by its common motion
    /// (docs/physics.md §5, "Friction on a seam").
    pub partner: Vec<u32>,
    /// Per seam, whether its pair may be welded once closed
    /// ([`crate::weld::weldable`]).
    pub weldable: Vec<bool>,
    /// Vertex pairs held by closures (buttons, closed zippers).
    pub closures: Vec<[u32; 2]>,
    /// How far apart each closure's pair starts (m).
    pub closure_gaps: Vec<f32>,
    /// Each closure's length ([`crate::scene::Closure`]).
    pub closure_lengths: Vec<f32>,
    /// Buttoned bands kept in order ([`SimScene::stacks`]).
    pub stacks: Vec<Stack>,
    pub elastics: Vec<ElasticLink>,
    pub bones: Vec<Rod>,
    /// Mesh edges, each once, sorted.
    pub edges: Vec<[u32; 2]>,
    pub self_contact: SelfContact,
    /// Contacts between garments.
    pub layers: LayerContact,
    pub collider: Option<StaticMesh>,
    /// How the body moves, if it does (only with a collider).
    pub motion: Option<BodyMotion>,
    /// Pinned particles it carries ([`SimScene::followers`]; none when it
    /// stands still).
    pub followers: Vec<Follower>,
    /// The ground's height (m), if there is one.
    pub ground: Option<f32>,
    /// No gravity ([`SimScene::weightless`]).
    pub weightless: bool,
    /// The stuffing's pressure (Pa, [`SimScene::pressure`]).
    pub pressure: f32,
    /// Per cloth triangle (in `layers.triangles` order): whether the
    /// pressure pushes it, i.e. it lies on cloth closed all around.
    pub inflated: Vec<bool>,
    /// Where the cloth can be: past it, it has blown up.
    pub reach: Reach,
}

impl Model {
    pub fn new(scene: SimScene) -> Self {
        let n = scene.particles.len();
        let mut mass = vec![0.0f32; n];
        let mut thickness = vec![0.001f32; n];
        let mut friction = vec![0.3f32; n];
        let mut damping = vec![0.1f32; n];
        // Triangles and seams on particles that do not exist are dropped,
        // so particles can be indexed freely afterwards.
        let valid = |v: &[u32]| v.iter().all(|i| (*i as usize) < n);
        let triangles: Vec<_> = scene
            .triangles
            .iter()
            .filter(|t| valid(&t.vertices))
            .copied()
            .collect();
        let seams: Vec<[u32; 2]> = scene.seams.iter().filter(|s| valid(*s)).copied().collect();
        let closures: Vec<crate::scene::Closure> = scene
            .closures
            .iter()
            .filter(|c| valid(&c.pair) && c.pair[0] != c.pair[1])
            .copied()
            .collect();
        // Elastic segments, and the particles they gather.
        let mut elastics = Vec::new();
        for line in &scene.elastics {
            if !(line.stiffness > 0.0 && line.ratio > 0.0 && line.ratio <= 1.0) {
                continue;
            }
            for w in line.particles.windows(2) {
                let &[a, b] = w else { continue };
                let (Some(pa), Some(pb)) = (
                    scene.particles.get(a as usize),
                    scene.particles.get(b as usize),
                ) else {
                    continue;
                };
                let full = pa.rest.distance(pb.rest);
                if a == b || full <= 1e-9 {
                    continue;
                }
                elastics.push(ElasticLink {
                    v: [a, b],
                    full,
                    rest: full * line.ratio,
                    stiffness: line.stiffness,
                });
            }
        }
        let bones: Vec<Rod> = scene
            .bones
            .iter()
            .filter(|bone| {
                let (n, stretches) = (bone.particles.len(), bone.lengths.len());
                let ends = if bone.closed {
                    n >= LEAST_HOOP && stretches == n
                } else {
                    stretches > 0 && stretches + 1 == n
                };
                ends && valid(&bone.particles) && bone.lengths.iter().all(|l| *l > 1e-9)
            })
            .map(|bone| {
                let (particles, lengths) = if bone.closed {
                    crate::bone::hoop_nodes(&bone.particles, &bone.lengths)
                } else {
                    (bone.particles.clone(), bone.lengths.clone())
                };
                Rod {
                    particles,
                    lengths,
                    bending: bone.bending,
                    closed: bone.closed,
                }
            })
            .collect();
        // The cloth near an elastic on the pattern gathers in folds finer
        // than the mesh.
        let segments: Vec<(Vec2, Vec2)> = elastics
            .iter()
            .filter_map(|l| {
                let [a, b] = l.v.map(|i| scene.particles.get(i as usize).map(|p| p.rest));
                Some((a?, b?))
            })
            .collect();
        let gathers = |t: &crate::scene::Triangle| {
            let c = t
                .vertices
                .iter()
                .filter_map(|i| scene.particles.get(*i as usize))
                .map(|p| p.rest)
                .sum::<Vec2>()
                / 3.0;
            segments.iter().any(|(a, b)| {
                let ab = *b - *a;
                let s = ((c - *a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                c.distance(*a + ab * s) < BUCKLING_BAND
            })
        };
        let mut membranes = Vec::with_capacity(triangles.len());
        let mut rest_area = Vec::with_capacity(triangles.len());
        let rest = |i: u32| {
            scene
                .particles
                .get(i as usize)
                .map_or(Vec2::ZERO, |p| p.rest)
        };

        for t in &triangles {
            let Some(fabric) = scene.fabrics.get(t.fabric as usize) else {
                rest_area.push(0.0);
                continue;
            };
            let [i0, i1, i2] = t.vertices;
            let warp = t.warp.try_normalize().unwrap_or(Vec2::X);
            let weft = warp.perp();
            let (d1, d2) = (rest(i1) - rest(i0), rest(i2) - rest(i0));
            // Dm = [[d1·u, d2·u], [d1·v, d2·v]]
            let (a, b, c, d) = (d1.dot(warp), d2.dot(warp), d1.dot(weft), d2.dot(weft));
            let det = a * d - b * c;
            let area = det.abs() / 2.0;
            rest_area.push(area);
            if area < 1e-10 {
                continue;
            }
            // Dm⁻¹ = [[d, −b], [−c, a]] / det; F·u uses its first column.
            let cu = Vec2::new(d, -c) / det;
            let cv = Vec2::new(-b, a) / det;
            membranes.push(Membrane {
                v: t.vertices,
                cu,
                cv,
                alpha_u: 1.0 / (fabric.stretch_warp * area),
                alpha_v: 1.0 / (fabric.stretch_weft * area),
                alpha_s: 1.0 / (fabric.shear * area),
                buckling: if gathers(t) {
                    0.0
                } else {
                    BUCKLING * fabric.bending
                },
            });
            for i in t.vertices {
                let i = i as usize;
                mass[i] += fabric.density * area / 3.0;
                thickness[i] = thickness[i].max(fabric.thickness);
                friction[i] = fabric.friction;
                damping[i] = fabric.damping;
            }
        }

        // Interior edges → hinges; creases bend as they say.
        let creases: HashMap<(u32, u32), f32> = scene
            .creases
            .iter()
            .map(|([a, b], bending)| ((*a.min(b), *a.max(b)), *bending))
            .collect();
        let folds: HashSet<(u32, u32)> = scene
            .folds
            .iter()
            .map(|[a, b]| (*a.min(b), *a.max(b)))
            .collect();
        let mut open: HashMap<(u32, u32), (usize, u32, u32, u32)> = HashMap::new();
        let mut hinges = Vec::new();
        for (ti, t) in triangles.iter().enumerate() {
            let v = t.vertices;
            for k in 0..3 {
                let (a, b, opp) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
                let key = if a < b { (a, b) } else { (b, a) };
                if let Some((tj, a0, b0, opp0)) = open.remove(&key) {
                    let (Some(fabric_a), Some(fabric_b)) = (
                        scene.fabrics.get(triangles[tj].fabric as usize),
                        scene.fabrics.get(t.fabric as usize),
                    ) else {
                        continue;
                    };
                    let folded = folds.contains(&key);
                    let bending = if folded {
                        FOLD_BENDING
                    } else {
                        creases
                            .get(&key)
                            .copied()
                            .unwrap_or(0.5 * (fabric_a.bending + fabric_b.bending))
                    };
                    let e2 = (rest(a0) - rest(b0)).length_squared();
                    let areas = rest_area[tj] + rest_area[ti];
                    if areas > 1e-10 && bending > 0.0 {
                        // A plate's energy B/2·κ² over the two triangles
                        // (Seung & Nelson 1988): θ²/2 · B·|e|²/(A₁ + A₂).
                        // The discrete-shells weight 6·B·|e|²/A stored six
                        // times a plate's energy on a cylinder (test
                        // `hinge_energy_on_a_cylinder`).
                        let k = bending * e2 / areas;
                        let stiffens = !gathers(&triangles[tj]) && !gathers(t);
                        let sewing = if stiffens { SEWING_STIFFENING } else { 1.0 };
                        let e = e2.sqrt();
                        let (a1, a2) = (rest_area[tj], rest_area[ti]);
                        let reach = if a1 > 0.0 && a2 > 0.0 {
                            e / (2.0 * a1) + e / (2.0 * a2)
                        } else {
                            f32::INFINITY
                        };
                        hinges.push(Hinge {
                            v: [opp0, opp, a0, b0],
                            alpha: 1.0 / k,
                            alpha_sewing: 1.0 / (k * sewing),
                            gradient: 3.0 * reach * reach,
                            folded,
                        });
                    }
                } else {
                    open.insert(key, (ti, a, b, opp));
                }
            }
        }

        if scene.weightless {
            for m in &mut mass {
                *m *= WEIGHTLESS_INERTIA;
            }
            for d in &mut damping {
                *d = d.max(WEIGHTLESS_DAMPING);
            }
        }
        // Each of a hoop's stretches weighs on the nodes at its ends: a
        // steel's weight on the points between them, which only the cloth
        // holds, tipped the hoop over as the avatar walked.
        for bone in scene.bones.iter().filter(|b| b.kg_per_m > 0.0) {
            let (nodes, gaps) = crate::bone::hoop_nodes(&bone.particles, &bone.lengths);
            let ends = nodes.iter().cycle().skip(1);
            for ((a, b), l) in nodes.iter().zip(ends).zip(&gaps) {
                for i in [a, b] {
                    if let Some(m) = mass.get_mut(*i as usize) {
                        *m += bone.kg_per_m * l / 2.0;
                    }
                }
            }
        }
        let inv_mass: Vec<f32> = scene
            .particles
            .iter()
            .zip(&mass)
            .map(|(p, m)| if p.pinned || *m <= 0.0 { 0.0 } else { 1.0 / m })
            .collect();
        let mut edges: Vec<[u32; 2]> = triangles
            .iter()
            .flat_map(|t| {
                let v = t.vertices;
                [[v[0], v[1]], [v[1], v[2]], [v[2], v[0]]]
            })
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        // Closed closures join the cloth as seams do; buttoned bands lie
        // on each other.
        let ties: Vec<[u32; 2]> = seams
            .iter()
            .copied()
            .chain(closures.iter().map(|c| c.pair))
            .collect();
        let stacks: Vec<Stack> = scene
            .stacks
            .iter()
            .filter(|s| valid(&[s.particle]) && valid(&s.triangle))
            .copied()
            .collect();
        // Gathered cloth lies in folds on itself: within twice the band
        // around each point of an elastic (along the cloth), it does not
        // repel itself (a narrower patch held a sleeve's hem 5 % open).
        // Stacked bands lie on each other around each stacked point.
        let overlaps: Vec<([u32; 2], f32)> = closures
            .iter()
            .filter(|c| c.overlap > 0.0)
            .map(|c| (c.pair, c.overlap))
            .chain(
                elastics
                    .iter()
                    .map(|l| ([l.v[0], l.v[0]], 2.0 * BUCKLING_BAND)),
            )
            .chain(
                stacks
                    .iter()
                    .map(|s| ([s.particle, s.triangle[0]], STACKED_REACH)),
            )
            .collect();
        let rest_positions: Vec<Vec2> = scene.particles.iter().map(|p| p.rest).collect();
        let corners: Vec<[u32; 3]> = triangles.iter().map(|t| t.vertices).collect();
        let garments: Vec<u16> = triangles.iter().map(|t| t.garment).collect();
        let mut sewn = vec![false; n];
        for [a, b] in &ties {
            sewn[*a as usize] = true;
            sewn[*b as usize] = true;
        }
        let mut layers = LayerContact::new(
            n,
            &corners,
            &garments,
            &seams,
            &sewn,
            &rest_positions,
            thickness.iter().copied().fold(0.0, f32::max),
        );
        let weldable = {
            let mut cells: Vec<&[u32]> = Vec::new();
            cells.extend(membranes.iter().map(|m| &m.v[..]));
            cells.extend(hinges.iter().map(|h| &h.v[..]));
            cells.extend(elastics.iter().map(|l| &l.v[..]));
            cells.extend(bones.iter().map(|b| &b.particles[..]));
            cells.extend(closures.iter().map(|c| &c.pair[..]));
            let stacked: Vec<[u32; 4]> = stacks
                .iter()
                .map(|s| [s.particle, s.triangle[0], s.triangle[1], s.triangle[2]])
                .collect();
            cells.extend(stacked.iter().map(|s| &s[..]));
            crate::weld::weldable(
                n,
                &seams,
                |i| inv_mass.get(i).is_none_or(|w: &f32| *w == 0.0),
                &cells,
            )
        };
        let inflated = if scene.pressure > 0.0 {
            closed(n, &corners, &ties, &layers.free)
        } else {
            vec![false; corners.len()]
        };
        layers.order = Order::new(&scene.pairs);
        // Cloth held at a distance does not move as one.
        let ties: Vec<[u32; 2]> = seams
            .iter()
            .copied()
            .chain(closures.iter().filter(|c| c.length <= 0.0).map(|c| c.pair))
            .collect();
        let self_contact = SelfContact::new(
            &rest_positions,
            &corners,
            &ties,
            &overlaps,
            &layers.garment,
            &layers.order,
        );
        layers.sewn = self_contact.sewn.clone();
        layers.folded = scene.folds.iter().flatten().copied().collect();
        layers.folded.sort_unstable();
        let reach = Reach::new(&scene, &corners);
        let moving = scene.motion.is_some() && scene.collider.is_some();
        let pinned = |i: u32| scene.particles.get(i as usize).is_some_and(|p| p.pinned);
        Self {
            reach,
            positions: scene.particles.iter().map(|p| p.position).collect(),
            inv_mass,
            thickness,
            friction,
            damping,
            membranes,
            hinges,
            partner: partners(n, &seams),
            weldable,
            seams,
            closures: closures.iter().map(|c| c.pair).collect(),
            closure_gaps: closures
                .iter()
                .map(|c| {
                    let [a, b] = c.pair.map(|v| scene.particles[v as usize].position);
                    a.distance(b)
                })
                .collect(),
            closure_lengths: closures.iter().map(|c| c.length).collect(),
            stacks,
            elastics,
            bones,
            edges,
            self_contact,
            layers,
            followers: scene
                .followers
                .iter()
                .filter(|f| moving && pinned(f.particle))
                .copied()
                .collect(),
            motion: scene.motion.filter(|_| moving),
            collider: scene.collider,
            ground: scene.ground,
            weightless: scene.weightless,
            pressure: scene.pressure.max(0.0),
            inflated,
        }
    }
}

/// The root of `i`'s group in the union-find forest `parent`.
pub(crate) fn root(parent: &mut [u32], mut i: u32) -> u32 {
    while let Some(&p) = parent.get(i as usize) {
        if p == i {
            break;
        }
        // Path halving.
        let up = parent.get(p as usize).copied().unwrap_or(p);
        if let Some(slot) = parent.get_mut(i as usize) {
            *slot = up;
        }
        i = up;
    }
    i
}

/// Make one of the groups of `a` and `b` in `parent`.
pub(crate) fn join(parent: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (root(parent, a), root(parent, b));
    if let Some(slot) = parent.get_mut(ra as usize) {
        *slot = rb;
    }
}

/// Per triangle of `corners` (over `n` particles, joined by `ties`, with
/// [`LayerContact::free`] edges `free`): whether it lies on a piece of
/// cloth closed all around, its pieces joined by seams and closures with
/// no free edge left. Only those are stuffed: an open part pushed on all
/// its faces but its mouth would drift away (docs/physics.md, "Objects").
fn closed(n: usize, corners: &[[u32; 3]], ties: &[[u32; 2]], free: &[u8]) -> Vec<bool> {
    let mut parent: Vec<u32> = (0..n as u32).collect();
    for t in corners {
        join(&mut parent, t[0], t[1]);
        join(&mut parent, t[1], t[2]);
    }
    for [a, b] in ties {
        join(&mut parent, *a, *b);
    }
    let edges = (1u8 << 3) - 1;
    let mut open = vec![false; n];
    for (t, bits) in corners.iter().zip(free) {
        if bits & edges != 0 {
            let r = root(&mut parent, t[0]);
            if let Some(o) = open.get_mut(r as usize) {
                *o = true;
            }
        }
    }
    corners
        .iter()
        .map(|t| {
            let r = root(&mut parent, t[0]);
            !open.get(r as usize).copied().unwrap_or(true)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::FabricPreset;
    use crate::scene::{Particle, Triangle};

    /// A 0.2 m square of `n` × `n` vertices, either a grid cut along one
    /// diagonal or a lattice of near-equilateral triangles (odd rows
    /// shifted half a step).
    fn square(n: usize, equilateral: bool) -> SimScene {
        let d = 0.2 / (n - 1) as f32;
        let mut particles = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let shift = if equilateral && j % 2 == 1 {
                    d / 2.0
                } else {
                    0.0
                };
                let rest = Vec2::new(i as f32 * d + shift, j as f32 * d);
                particles.push(Particle {
                    position: rest.extend(0.0),
                    rest,
                    pinned: false,
                });
            }
        }
        let mut triangles = Vec::new();
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let a = (j * n + i) as u32;
                let (b, c, e) = (a + 1, a + n as u32, a + n as u32 + 1);
                let pair = if !equilateral || j % 2 == 0 {
                    [[a, b, c], [b, e, c]]
                } else {
                    [[a, b, e], [a, e, c]]
                };
                for vertices in pair {
                    triangles.push(Triangle {
                        vertices,
                        fabric: 0,
                        garment: 0,
                        warp: Vec2::Y,
                    });
                }
            }
        }
        SimScene {
            particles,
            triangles,
            fabrics: vec![FabricPreset::Cotton.params()],
            ..SimScene::default()
        }
    }

    /// The hinges' energy, Σ θ² / 2α, on the square rolled onto a
    /// cylinder of radius `r` (axis along y, or along x with `across`),
    /// over plate theory's B·area / 2r².
    fn rolled_energy(n: usize, equilateral: bool, across: bool, r: f32) -> f32 {
        let scene = square(n, equilateral);
        let model = Model::new(scene.clone());
        let roll = |p: Vec2| {
            let (s, t) = if across { (p.y, p.x) } else { (p.x, p.y) };
            let a = s / r;
            let q = Vec3::new(r * a.sin(), 0.0, r * (1.0 - a.cos()));
            if across {
                Vec3::new(t, q.x, q.z)
            } else {
                Vec3::new(q.x, t, q.z)
            }
        };
        let x: Vec<Vec3> = scene.particles.iter().map(|p| roll(p.rest)).collect();
        let energy: f32 = model
            .hinges
            .iter()
            .filter_map(|h| {
                let p = h.v.map(|i| x[i as usize]);
                crate::solver::dihedral(p).map(|(theta, _)| theta * theta / (2.0 * h.alpha))
            })
            .sum();
        let area: f32 = model
            .membranes
            .iter()
            .map(|m| m.cu.perp_dot(m.cv).abs().recip() / 2.0)
            .sum();
        let b = FabricPreset::Cotton.params().bending;
        energy / (b * area / (2.0 * r * r))
    }

    /// Rolled onto a cylinder, the hinges store a plate's bending energy
    /// (within the mesh's anisotropy: 0.83 across a lattice's rows).
    #[test]
    fn hinge_energy_on_a_cylinder() {
        for (equilateral, across) in [(false, false), (false, true), (true, false), (true, true)] {
            let ratio = rolled_energy(33, equilateral, across, 0.1);
            assert!(
                (0.8..1.05).contains(&ratio),
                "equilateral {equilateral}, across {across}: {ratio}"
            );
        }
    }
}
