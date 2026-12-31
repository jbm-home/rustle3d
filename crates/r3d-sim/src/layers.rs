//! Contacts between garments worn in layers (docs/physics.md §5, "Several
//! garments"): a particle of one garment is kept on its side of the
//! triangles of another, a few millimetres away. Point–triangle proximity
//! as in Bridson, Fedkiw and Anderson, "Robust Treatment of Collisions,
//! Contact and Friction for Cloth Animation" (2002), solved as XPBD
//! inequality constraints (Macklin et al. 2016) with positional Coulomb
//! friction (Macklin et al. 2014, §6.1).
//!
//! Particle–particle repulsion ([`crate::selfcollide`]) needs spheres as
//! wide as the mesh spacing, or one layer slips between the particles of
//! another: two garments then stay about 2 cm apart, and a shirt cannot
//! be tucked into fitted trousers. A triangle has no gaps, so the layers
//! can lie as close as the cloth is thick.
//!
//! The side a particle must stay on comes from the layer order, not from
//! where it was: garments are numbered from the body out and triangles
//! face out of their garment ([`crate::scene::Triangle`]), so a particle
//! of an outer garment belongs on the side a triangle of an inner one
//! faces, and the other way round. Remembering the side a particle was on
//! at the start of a frame locked in every pass-through: the first frames
//! move the cloth at up to 20 m/s while the seams close, and a garment
//! swept through another stayed through it. Known sides pull such cloth
//! back, from up to [`RECOVER`] deep.
//!
//! A seam still closing leaves a gap between its two pieces that no
//! triangle covers: cloth slipped through it, and the seam then closed
//! over it (a shirt caught outside the trousers at their centre back).
//! Seams are bridged by contact-only triangles between consecutive sewn
//! pairs, used while the seam is open and they face as the cloth they
//! continue: over a closed seam they are slivers facing either way, and
//! one facing in pushed the shirt out through the trousers.
//!
//! Candidates (a particle and a triangle of another garment, close
//! enough to touch) are gathered from a spatial hash of the triangles
//! ([`Probe`], Teschner et al. 2003) once per frame, and again whenever the
//! cloth has moved half of [`MARGIN`] since; every substep pushes a particle that came closer
//! than the contact distance back to its side. Sorted, so results are
//! deterministic.

use std::collections::HashMap;

use glam::{IVec3, Vec2, Vec3};
use rayon::prelude::*;

use crate::collide::BAND;
use crate::scene::LayerPair;
use crate::selfcollide::MARGIN;
use crate::untangle::crossing;

/// Distance kept between two layers on top of their thicknesses (m), as
/// [`crate::solver::SKIN`] is for the body: the cloth's triangles are
/// flat, and the layers must not show through each other between their
/// vertices.
pub const LAYER_SKIN: f32 = 0.002;
/// A particle touches a triangle it lies over, or not farther past one of
/// its edges than this fraction of the triangle (barycentric): over a
/// crease, a particle near the cloth can lie over neither of the two
/// triangles meeting there. Not past a free edge of the cloth (a waistline,
/// a hem): a shirt bloused over the top of trousers is not inside them.
pub const OVERHANG: f32 = 0.2;
/// A particle this far on the wrong side of another garment's cloth is
/// pulled back through it (m), unless it also lies on the right side of
/// some of that garment's triangles near it (then it is over a fold of
/// that garment turned over, a hem turned up, not through it), or the
/// triangle touches a free edge of the cloth: a garment passes from
/// outside another to inside it around its free edges (a shirt tucked
/// in, bloused over the waistband), and pulled back there, the shirt and
/// the trousers' waist fought without end.
///
/// Through cloth not on the body, only a particle seen to be through it
/// ([`LayerContact::goes_through`]); hanging free, only while the
/// garments are sewn. And only until the particle is dressed (see
/// [`LayerContact::candidates`]): what gets through before the cloth
/// reaches the body has to come back, or the cloth closes over it (a
/// tucked shirt stayed outside the trousers in 5 drapes of 16), and the
/// cloth reaches it only after the sewing. Dressed cloth found later on
/// the wrong side, pulled back alone, drags a spike of its own garment
/// through itself: in the folds of skirts worn over each other the outfit
/// flew up in a knot (two circle skirts: from no crossing to 100 000 in a
/// second), and a shirt under trousers walking went through itself 2 000
/// times in 5 s (none without; docs/physics.md). What little crosses then
/// stays.
pub const RECOVER: f32 = 0.02;
/// Cloth that was on the wrong side of another garment's at the start of
/// a substep comes back through it at most this fast (m/s); cloth that
/// crossed during the substep is stopped at once, as by any contact.
/// Pulled back from 2 cm deep in one substep, it
/// left at 36 m/s and tore the seams; moved back at once without the
/// speed of the move (pre-stabilisation, as for the body), it dragged
/// its neighbours through instead, and six times more cloth ended on the
/// wrong side. The speed is that of its progress since the substep's
/// start, as for a closure ([`crate::solver::closure_target`]): a push of
/// at most this speed × the substep, on top of what the cloth's
/// constraints had just done, lost to them where the cloth was gathered,
/// and a shirt's point bulging out through the trousers stayed there.
pub const RECOVERY_SPEED: f32 = 0.5;

/// How far to push cloth coming back through other cloth in a substep of
/// `h`: to `gap` past it, at most [`RECOVERY_SPEED`] × `h` farther than
/// where it was at the substep's start (`before`), from where it is now
/// (`at`); all signed distances on the side it goes to. Nothing to push
/// when not positive.
pub fn recovery(gap: f32, before: f32, at: f32, h: f32) -> f32 {
    gap.min(before + RECOVERY_SPEED * h) - at
}

/// Near the body, a triangle whose normal points into it more than this
/// (cosine with the body's outward normal) is turned over (the inner
/// sheet of a fold): which side of it another garment belongs on is not
/// known, and it takes no part in contacts between garments. Taken by
/// the layer order, the turned sheet of a shirt's fold at the centre back
/// was pushed out through the trousers, a few millimetres a substep.
pub const TURNED: f32 = -0.5;

/// How a triangle lies to the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lie {
    /// Near it, facing away from it as it should.
    OnBody,
    /// Near it, turned over ([`TURNED`]).
    Turned,
    /// Farther out, up to [`BAND`] more, with the body right under it.
    OverBody,
    /// Away from it, hanging free.
    Free,
}

/// Cloth may stretch this much before a triangle is missed over its
/// [`Probe`]s.
const STRETCH: f32 = 1.5;
/// A triangle this many times as wide as the median one gets several
/// probes, so that a few long triangles do not widen the search for all.
const WIDE: f32 = 1.5;
/// At most this many probes along a triangle's side.
const MOST_SPLITS: u32 = 8;
/// Probes of a seam's bridge, across its gap: it is as wide as the seam is
/// open (tens of centimetres where it starts so).
const BRIDGE_PROBES: u32 = 6;

/// In [`LayerContact::free`]: the triangle touches a free edge.
pub const BORDER: u8 = 1 << 3;
/// A seam's bridge counts while the seam is open wider than this (m);
/// narrower, the cloth's own triangles cover it ([`OVERHANG`]).
pub const OPEN_SEAM: f32 = 0.005;

/// What the contacts read of each particle.
#[derive(Debug, Clone, Copy)]
pub struct Cloth<'a> {
    /// Inverse masses (1/kg).
    pub w: &'a [f32],
    /// Collision thickness (m).
    pub thickness: &'a [f32],
    pub friction: &'a [f32],
    /// How close to the body it lies (in the last contact pass with it):
    /// 1 touching it, down to 0 at [`crate::solver::NEAR`] off it.
    pub on_body: &'a [f32],
    /// Dressed ([`LayerContact::candidates`]): cloth on the wrong side
    /// comes back only until then.
    pub dressed: &'a [bool],
    /// The quiet sewing ([`crate::solver::quiet`]): the contacts only keep
    /// the garments apart, with no friction and no start moved (see
    /// [`LayerContact::solve`]).
    pub quiet: bool,
}

/// How far the garments are put on, for [`LayerContact::candidates`].
#[derive(Debug)]
pub struct Dressing<'a> {
    /// The garments' seams are closing.
    pub sewing: bool,
    /// Per particle, dressed: on its side of the other garments since the
    /// sewing (updated by the gathering).
    pub dressed: &'a mut [bool],
}

/// How the layers lie to each other: one of a higher number is worn over
/// one of a lower, but for some pairs
/// ([`SimScene::pairs`](crate::SimScene::pairs)).
#[derive(Debug, Clone, Default)]
pub struct Order {
    /// Pairs of layers, the lower number first, sorted, with the side the
    /// first lies on: 1 over the other, −1 under it, 0 beside it.
    pairs: Vec<([u16; 2], i8)>,
}

impl Order {
    pub fn new(pairs: &[LayerPair]) -> Self {
        let mut pairs: Vec<([u16; 2], i8)> = pairs
            .iter()
            .map(|pair| match *pair {
                LayerPair::Beside([a, b]) => ([a.min(b), a.max(b)], 0),
                LayerPair::Under([a, b]) if a < b => ([a, b], -1),
                LayerPair::Under([a, b]) => ([b, a], 1),
            })
            .collect();
        pairs.sort_unstable();
        pairs.dedup_by_key(|(layers, _)| *layers);
        Self { pairs }
    }

    /// Whether the numbers alone say how the layers lie.
    pub fn by_number(&self) -> bool {
        self.pairs.is_empty()
    }

    /// The side of layer `b` that layer `a` lies on: 1 over it, −1 under
    /// it, 0 when they are one cloth.
    pub fn side(&self, a: u16, b: u16) -> i8 {
        if a == b {
            return 0;
        }
        let first = if a < b { 1 } else { -1 };
        let said = self
            .pairs
            .binary_search_by_key(&[a.min(b), a.max(b)], |(layers, _)| *layers)
            .ok()
            .and_then(|k| self.pairs.get(k));
        said.map_or(-first, |(_, side)| first * side)
    }

    /// Whether cloth of layers `a` and `b` is one cloth.
    pub fn one_cloth(&self, a: u16, b: u16) -> bool {
        self.side(a, b) == 0
    }

    /// Per particle, the lowest layer its own `layer` is one cloth with,
    /// from one to the next.
    pub fn joined(&self, layer: &[u16]) -> Vec<u16> {
        let beside: Vec<[u16; 2]> = self
            .pairs
            .iter()
            .filter(|(_, side)| *side == 0)
            .map(|(layers, _)| *layers)
            .collect();
        let mut lowest: HashMap<u16, u16> = beside.iter().flatten().map(|l| (*l, *l)).collect();
        // As many rounds as pairs reach from one end of a chain to the other.
        for _ in &beside {
            for [a, b] in &beside {
                let of = |l: &u16| lowest.get(l).copied().unwrap_or(*l);
                let least = of(a).min(of(b));
                lowest.insert(*a, least);
                lowest.insert(*b, least);
            }
        }
        layer
            .iter()
            .map(|l| lowest.get(l).copied().unwrap_or(*l))
            .collect()
    }
}

/// What contacts between garments need to know of the cloth, fixed for a
/// scene.
#[derive(Debug, Clone, Default)]
pub struct LayerContact {
    /// The garment of each particle.
    pub garment: Vec<u16>,
    pub order: Order,
    /// The cloth's triangles and their garments, then the triangles
    /// bridging seams (contacts only).
    pub triangles: Vec<[u32; 3]>,
    /// How many of `triangles` are the cloth's.
    pub cloth: usize,
    /// Per bridge (triangle `cloth + k`), the cloth triangle it continues.
    pub bridged: Vec<u32>,
    /// For each particle, the others sewn or fastened to it (its seam
    /// group, empty for most particles): those closed to within
    /// [`OPEN_SEAM`] of it move with it when a contact pushes it, as one
    /// particle of their summed mass. Pushed alone, the top of a fly
    /// zipper over a tucked shirt opened by 8 mm.
    pub sewn: Vec<Vec<u32>>,
    /// The particles on a fold ([`SimScene::folds`](crate::SimScene::folds)),
    /// sorted.
    pub folded: Vec<u32>,
    pub triangle_garment: Vec<u16>,
    /// Per triangle, its free edges: bit k for the edge opposite corner
    /// k, when no other triangle and no seam continue the cloth there;
    /// bit [`BORDER`] when a corner lies on a free edge.
    pub free: Vec<u8>,
    /// For each particle, the triangles it is a corner of.
    pub incident: Vec<Vec<u32>>,
    /// Where to look for the triangles.
    pub probes: Vec<Probe>,
    /// How far from a particle the nearest probe of a triangle it may
    /// touch can be (m): 0 for a single garment.
    pub reach: f32,
}

/// A point of a triangle it is found by in the spatial hash. Found by its
/// corners, every triangle was met three times, in cells as wide as the
/// longest edge anywhere in the cloth: one edge of 17 cm made a frame of an
/// outfit take seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    pub triangle: u32,
    /// Its weights on the triangle's corners (past the edges too, as far
    /// as [`OVERHANG`]).
    pub weights: [f32; 3],
}

/// The probes of a triangle whose farthest corner is `spread` from its
/// centre at rest, none farther than `cover` from a point over it, and how
/// far that is. The points over it ([`OVERHANG`] past its edges) are the
/// triangle grown about its centre, cut into equal triangles.
fn probes(spread: f32, cover: f32) -> (Vec<[f32; 3]>, f32) {
    let grown = 1.0 + 3.0 * OVERHANG;
    let splits = ((grown * spread / cover).ceil() as u32).clamp(1, MOST_SPLITS);
    let k = splits as f32;
    let at = |i: u32, j: u32, o: f32| {
        let (u, v) = ((i as f32 + o) / k, (j as f32 + o) / k);
        [u, v, 1.0 - u - v].map(|b| 1.0 / 3.0 + grown * (b - 1.0 / 3.0))
    };
    let mut out = Vec::with_capacity((splits * splits) as usize);
    for i in 0..splits {
        for j in 0..splits - i {
            out.push(at(i, j, 1.0 / 3.0));
            if i + j + 1 < splits {
                out.push(at(i, j, 2.0 / 3.0));
            }
        }
    }
    (out, grown * spread / k)
}

/// A particle and a triangle of another garment that may touch this
/// frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Touch {
    pub particle: u32,
    pub triangle: u32,
}

/// Where a point lies over a triangle: its normal (unit), the barycentric
/// weights of the point's foot on it (clamped to the triangle) and the
/// point's signed distance along the normal. `None` for a degenerate
/// triangle, a point farther past an edge than [`OVERHANG`] or past a
/// `free` one (bit k: the edge opposite corner k).
pub fn over(p: Vec3, [a, b, c]: [Vec3; 3], free: u8) -> Option<(Vec3, [f32; 3], f32)> {
    let (e1, e2) = (b - a, c - a);
    let n = e1.cross(e2);
    let area2 = n.length_squared();
    if area2 < 1e-16 {
        return None;
    }
    let n = n / area2.sqrt();
    let rel = p - a;
    // Barycentric coordinates of the foot (Ericson, Real-Time Collision
    // Detection, §3.4).
    let (d00, d01, d11) = (e1.dot(e1), e1.dot(e2), e2.dot(e2));
    let (d20, d21) = (rel.dot(e1), rel.dot(e2));
    let det = d00 * d11 - d01 * d01;
    if det.abs() < 1e-20 {
        return None;
    }
    let v = (d11 * d20 - d01 * d21) / det;
    let w = (d00 * d21 - d01 * d20) / det;
    let u = 1.0 - v - w;
    let limit = |k: u8| if free & (1 << k) != 0 { 0.0 } else { -OVERHANG };
    if u < limit(0) || v < limit(1) || w < limit(2) {
        return None;
    }
    let (u, v, w) = (u.max(0.0), v.max(0.0), w.max(0.0));
    let sum = u + v + w;
    Some((n, [u / sum, v / sum, w / sum], rel.dot(n)))
}

/// Triangles spanning the gap of each stretch of seam between two
/// consecutive sewn pairs `(a1, b1)`, `(a2, b2)` of `seams` whose sides
/// are mesh edges, two per stretch, wound as the cloth triangle along
/// `a1`–`a2` (returned with each).
fn bridges(seams: &[[u32; 2]], triangles: &[[u32; 3]]) -> Vec<([u32; 3], u32)> {
    // Directed edges of the cloth, and their triangle.
    let mut directed: HashMap<(u32, u32), u32> = HashMap::new();
    for (k, t) in triangles.iter().enumerate() {
        for c in 0..3 {
            directed.insert((t[c], t[(c + 1) % 3]), k as u32);
        }
    }
    let edge = |a: u32, b: u32| directed.contains_key(&(a, b)) || directed.contains_key(&(b, a));
    let mut out = Vec::new();
    for pair in seams.windows(2) {
        let ([a1, b1], [a2, b2]) = (pair[0], pair[1]);
        if a1 == a2 || b1 == b2 || !edge(b1, b2) {
            continue;
        }
        // The cloth runs a1 → a2 in its triangle: the bridge runs the
        // other way along that edge.
        if let Some(k) = directed.get(&(a1, a2)) {
            out.push(([a2, a1, b1], *k));
            out.push(([a2, b1, b2], *k));
        } else if let Some(k) = directed.get(&(a2, a1)) {
            out.push(([a1, a2, b2], *k));
            out.push(([a1, b2, b1], *k));
        }
    }
    out
}

impl LayerContact {
    /// `n` particles; `triangles` with their garments; `seams`: sewn
    /// pairs, in order along each seam; `sewn`: per particle, whether a
    /// seam or a closure holds it to another; `rest`: where they are on
    /// the flat pattern (m); `thickness`: the largest collision thickness
    /// (m). Indices are assumed valid.
    pub fn new(
        n: usize,
        triangles: &[[u32; 3]],
        garments: &[u16],
        seams: &[[u32; 2]],
        sewn: &[bool],
        rest: &[Vec2],
        thickness: f32,
    ) -> Self {
        let several = garments.windows(2).any(|w| w[0] != w[1]);
        let cloth = triangles.len();
        let mut all: Vec<[u32; 3]> = triangles.to_vec();
        let mut garments = garments.to_vec();
        let mut bridged = Vec::new();
        if several {
            for (t, k) in bridges(seams, triangles) {
                all.push(t);
                garments.push(garments.get(k as usize).copied().unwrap_or(0));
                bridged.push(k);
            }
        }
        let triangles = &all;
        let mut garment = vec![0u16; n];
        let mut incident = vec![Vec::new(); n];
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        let opposite = |t: &[u32; 3], k: usize| {
            let (a, b) = (t[(k + 1) % 3], t[(k + 2) % 3]);
            (a.min(b), a.max(b))
        };
        for (k, (t, g)) in triangles.iter().zip(&garments).enumerate() {
            for v in t {
                garment[*v as usize] = *g;
                incident[*v as usize].push(k as u32);
            }
            for c in 0..3 {
                *edges.entry(opposite(t, c)).or_default() += 1;
            }
        }
        let held = |v: u32| sewn.get(v as usize).copied().unwrap_or(false);
        let mut free: Vec<u8> = triangles
            .iter()
            .map(|t| {
                (0..3).fold(0u8, |bits, c| {
                    let (a, b) = opposite(t, c);
                    let alone = edges.get(&(a, b)).copied().unwrap_or(0) < 2;
                    if alone && !(held(a) && held(b)) {
                        bits | 1 << c
                    } else {
                        bits
                    }
                })
            })
            .collect();
        let mut edge_vertex = vec![false; n];
        for (t, bits) in triangles.iter().zip(&free) {
            for c in 0..3 {
                if bits & (1 << c) != 0 {
                    let (a, b) = opposite(t, c);
                    edge_vertex[a as usize] = true;
                    edge_vertex[b as usize] = true;
                }
            }
        }
        for (t, bits) in triangles.iter().zip(&mut free) {
            if t.iter().any(|v| edge_vertex[*v as usize]) {
                *bits |= BORDER;
            }
        }
        let (probes, reach) = if several {
            Self::probes(&all, cloth, rest, thickness)
        } else {
            (Vec::new(), 0.0)
        };
        Self {
            garment,
            order: Order::default(),
            triangle_garment: garments,
            triangles: all,
            cloth,
            bridged,
            sewn: Vec::new(),
            folded: Vec::new(),
            free,
            incident,
            probes,
            reach,
        }
    }

    /// The probes of `triangles`, of which the first `cloth` are the
    /// cloth's, the others seams' bridges; and [`Self::reach`].
    fn probes(
        triangles: &[[u32; 3]],
        cloth: usize,
        rest: &[Vec2],
        thickness: f32,
    ) -> (Vec<Probe>, f32) {
        let spreads: Vec<f32> = triangles
            .iter()
            .take(cloth)
            .map(|t| {
                let p = t.map(|v| rest[v as usize]);
                let centre = (p[0] + p[1] + p[2]) / 3.0;
                p.iter().map(|q| q.distance(centre)).fold(0.0, f32::max)
            })
            .collect();
        let mut sorted = spreads.clone();
        sorted.sort_by(f32::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let cover = ((1.0 + 3.0 * OVERHANG) * WIDE * median).max(1e-3);
        let mut out = Vec::with_capacity(triangles.len());
        let mut widest = 0.0f32;
        for (k, spread) in spreads.iter().enumerate() {
            let (points, far) = probes(*spread, cover);
            widest = widest.max(far);
            out.extend(points.into_iter().map(|weights| Probe {
                triangle: k as u32,
                weights,
            }));
        }
        // A bridge's first triangle of two has one corner across the seam
        // (its last), the second two (see [`bridges`]).
        for k in cloth..triangles.len() {
            for i in 0..BRIDGE_PROBES {
                let f = (i as f32 + 0.5) / BRIDGE_PROBES as f32;
                let weights = if (k - cloth).is_multiple_of(2) {
                    [(1.0 - f) / 2.0, (1.0 - f) / 2.0, f]
                } else {
                    [1.0 - f, f / 2.0, f / 2.0]
                };
                out.push(Probe {
                    triangle: k as u32,
                    weights,
                });
            }
        }
        let above = (2.0 * thickness + LAYER_SKIN + MARGIN).max(RECOVER);
        (out, (STRETCH * widest).hypot(above))
    }

    /// Whether the cloth has moved far enough from `gathered` (where it
    /// was when the candidates were gathered) to need new ones
    /// ([`crate::selfcollide::moved`]). The first frames move the cloth by
    /// up to 19 cm while the seams close.
    pub fn moved_on(&self, x: &[Vec3], gathered: &[Vec3]) -> bool {
        self.reach > 0.0 && crate::selfcollide::moved(x, gathered)
    }

    /// The distance particle `p` keeps from triangle `t` (m).
    pub fn gap(&self, thickness: &[f32], p: usize, t: [u32; 3]) -> f32 {
        let sheet = t.iter().map(|v| thickness[*v as usize]).sum::<f32>() / 3.0;
        thickness[p] + sheet + LAYER_SKIN
    }

    /// The particles that move with `i` when a contact pushes it: itself
    /// and those sewn to it that are closed to within [`OPEN_SEAM`].
    fn welded<'a>(&'a self, x: &'a [Vec3], i: usize) -> impl Iterator<Item = usize> + 'a {
        let partners = self.sewn.get(i).map(Vec::as_slice).unwrap_or_default();
        std::iter::once(i).chain(
            partners
                .iter()
                .map(|j| *j as usize)
                .filter(move |j| x[*j].distance_squared(x[i]) <= OPEN_SEAM * OPEN_SEAM),
        )
    }

    /// Inverse mass of `i` with what is welded to it (0 if any is pinned).
    fn welded_w(&self, x: &[Vec3], w: &[f32], i: usize) -> f32 {
        let mut mass = 0.0;
        for j in self.welded(x, i) {
            if w[j] == 0.0 {
                return 0.0;
            }
            mass += 1.0 / w[j];
        }
        1.0 / mass
    }

    /// Move `i` and what is welded to it by `delta`, and their start
    /// (`prev`) by `settle`.
    fn shift(&self, x: &mut [Vec3], prev: &mut [Vec3], i: usize, delta: Vec3, settle: Vec3) {
        let partners = self.sewn.get(i).map(Vec::as_slice).unwrap_or_default();
        let at = x[i];
        for j in partners.iter().map(|j| *j as usize) {
            if x[j].distance_squared(at) <= OPEN_SEAM * OPEN_SEAM {
                x[j] += delta;
                prev[j] += settle;
            }
        }
        x[i] += delta;
        prev[i] += settle;
    }

    /// Whether triangle `k` holds cloth off now: always for the cloth's
    /// own; a seam's bridge while the seam is open wider than
    /// [`OPEN_SEAM`] and it faces as the cloth it continues.
    fn holds(&self, k: usize, x: &[Vec3]) -> bool {
        let Some(bridge) = k.checked_sub(self.cloth) else {
            return true;
        };
        let (Some(t), Some(r)) = (
            self.triangles.get(k),
            self.bridged
                .get(bridge)
                .and_then(|r| self.triangles.get(*r as usize)),
        ) else {
            return false;
        };
        let [a, b, c] = t.map(|v| x[v as usize]);
        let [ra, rb, rc] = r.map(|v| x[v as usize]);
        let facing = (rb - ra).cross(rc - ra).normalize_or_zero();
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        (b - a).cross(c - a).dot(facing) > OPEN_SEAM * longest
    }

    /// +1 if particle `p` belongs on the side triangle `k` faces (its
    /// garment is worn over the triangle's), −1 if under it.
    fn side(&self, p: usize, k: usize) -> f32 {
        if self.order.side(self.garment[p], self.triangle_garment[k]) > 0 {
            1.0
        } else {
            -1.0
        }
    }

    /// How each triangle lies: `body` gives the body's outward normal at
    /// a point near it (`None` farther away). A seam's bridge is never
    /// turned over.
    pub fn lies(&self, x: &[Vec3], body: impl Fn(Vec3) -> Option<Vec3> + Sync, out: &mut Vec<Lie>) {
        self.triangles
            .par_iter()
            .enumerate()
            .map(|(k, t)| {
                let [a, b, c] = t.map(|v| x[v as usize]);
                let n = (b - a).cross(c - a).normalize_or_zero();
                let centre = (a + b + c) / 3.0;
                match body(centre) {
                    None => match body(centre - n * BAND) {
                        Some(g) if n.dot(g) >= -TURNED => Lie::OverBody,
                        _ => Lie::Free,
                    },
                    Some(g) if k < self.cloth && n.dot(g) < TURNED => Lie::Turned,
                    Some(_) => Lie::OnBody,
                }
            })
            .collect_into_vec(out);
    }

    /// Gather into `touches` the particles and triangles of other
    /// garments that may touch until a particle has moved
    /// [`MARGIN`] / 2 (see [`Self::moved_on`]). `lies`: how each triangle
    /// lies ([`Self::lies`]).
    ///
    /// A particle is dressed at its first gathering after the sewing
    /// where it lies on the wrong side of no other garment (but over a
    /// fold of it), and stays so: cloth comes back through another
    /// garment only until then ([`RECOVER`]).
    pub fn candidates(
        &self,
        x: &[Vec3],
        w: &[f32],
        thickness: &[f32],
        lies: &[Lie],
        dressing: Dressing,
        touches: &mut Vec<Touch>,
    ) {
        let Dressing { sewing, dressed } = dressing;
        touches.clear();
        if self.reach <= 0.0 {
            return;
        }
        let cell = |p: Vec3| crate::selfcollide::cell(p, self.reach);
        let hash = |c: IVec3| {
            u64::from(c.x as u32).wrapping_mul(73_856_093)
                ^ u64::from(c.y as u32).wrapping_mul(19_349_663)
                ^ u64::from(c.z as u32).wrapping_mul(83_492_791)
        };
        // (cell hash, triangle) of every probe, sorted: a hash shared by
        // two cells only adds candidates. Bridges over closed seams are
        // left out, a dozen probes of each at one point.
        let mut grid: Vec<(u64, u32)> = self
            .probes
            .par_iter()
            .filter(|probe| self.holds(probe.triangle as usize, x))
            .map(|probe| {
                let t = self.triangles[probe.triangle as usize];
                let at = t
                    .iter()
                    .zip(probe.weights)
                    .map(|(v, b)| x[*v as usize] * b)
                    .sum::<Vec3>();
                (hash(cell(at)), probe.triangle)
            })
            .collect();
        grid.par_sort_unstable();
        // A particle's candidates: triangle, its garment, whether the
        // particle is on its side.
        let near = |i: usize| {
            let (p, own) = (x[i], self.garment[i]);
            let done = dressed.get(i).copied().unwrap_or(true);
            let c = cell(p);
            let mut near: Vec<u32> = Vec::new();
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let h = hash(c + IVec3::new(dx, dy, dz));
                        let from = grid.partition_point(|(g, _)| *g < h);
                        near.extend(
                            grid[from..]
                                .iter()
                                .take_while(|(g, _)| *g == h)
                                .map(|(_, k)| *k)
                                .filter(|k| {
                                    !self
                                        .order
                                        .one_cloth(self.triangle_garment[*k as usize], own)
                                }),
                        );
                    }
                }
            }
            near.sort_unstable();
            near.dedup();
            let mut found: Vec<(u32, u16, bool)> = Vec::new();
            // The garments it lies on the wrong side of, kept or not.
            let mut wrong: Vec<u16> = Vec::new();
            // Whether the particle is through a garment, once asked.
            let mut through: Option<(u16, bool)> = None;
            for &k in &near {
                let t = self.triangles[k as usize];
                if self.joined(i, t) {
                    continue;
                }
                let lie = lies.get(k as usize).copied().unwrap_or(Lie::Free);
                if w[i] + t.iter().map(|v| w[*v as usize]).sum::<f32>() == 0.0
                    || lie == Lie::Turned
                    || !self.holds(k as usize, x)
                {
                    continue;
                }
                let Some((_, _, d)) = over(p, t.map(|v| x[v as usize]), self.free[k as usize])
                else {
                    continue;
                };
                let d = d * self.side(i, k as usize);
                let deepest = if done || self.free[k as usize] & BORDER != 0 {
                    0.0
                } else {
                    -RECOVER
                };
                if d >= self.gap(thickness, i, t) + MARGIN || d < deepest {
                    continue;
                }
                let g = self.triangle_garment[k as usize];
                if d < 0.0 {
                    wrong.push(g);
                    if lie == Lie::Free && !sewing {
                        continue;
                    }
                }
                if d < 0.0 && lie != Lie::OnBody {
                    let known = through.filter(|(h, _)| *h == g);
                    let (_, yes) =
                        *through.insert(known.unwrap_or((g, self.goes_through(i, g, &near, x))));
                    if !yes {
                        continue;
                    }
                }
                found.push((k, g, d >= 0.0));
            }
            let right = |g: &u16| found.iter().any(|(_, h, r)| h == g && *r);
            let kept: Vec<Touch> = found
                .iter()
                .filter(|(_, g, r)| *r || !right(g))
                .map(|(k, _, _)| Touch {
                    particle: i as u32,
                    triangle: *k,
                })
                .collect();
            (kept, done || (!sewing && wrong.iter().all(right)))
        };
        let rows: Vec<(Vec<Touch>, bool)> = (0..x.len()).into_par_iter().map(near).collect();
        for (i, (kept, now)) in rows.into_iter().enumerate() {
            touches.extend(kept);
            if let Some(d) = dressed.get_mut(i) {
                *d = now;
            }
        }
    }

    /// Whether a corner of triangle `t` is sewn or fastened to particle
    /// `i`: a garment sewn onto another (a flounce on a bodice) lies on it
    /// there, and a contact holding them a thickness apart would fight the
    /// seam without end. Nor does a particle on a fold, where one layer goes
    /// on as another, touch the triangles it is a corner of.
    fn joined(&self, i: usize, t: [u32; 3]) -> bool {
        let own = || t.iter().any(|v| *v as usize == i);
        (own() && self.folded.binary_search(&(i as u32)).is_ok())
            || self
                .sewn
                .get(i)
                .is_some_and(|group| t.iter().any(|v| group.contains(v)))
    }

    /// Whether particle `i` is through the cloth of `garment`, whose
    /// triangles near it are in `near`: the first time one of its edges
    /// goes through that cloth, it leaves from the side the particle does
    /// not belong on. An edge cutting across a fold has both its ends on
    /// the right side.
    fn goes_through(&self, i: usize, garment: u16, near: &[u32], x: &[Vec3]) -> bool {
        let mut around: Vec<u32> = self.incident[i]
            .iter()
            .filter(|k| (**k as usize) < self.cloth)
            .flat_map(|k| self.triangles[*k as usize])
            .filter(|v| *v as usize != i)
            .collect();
        around.sort_unstable();
        around.dedup();
        around.iter().any(|q| {
            near.iter()
                .map(|k| *k as usize)
                .filter(|k| self.triangle_garment[*k] == garment && self.holds(*k, x))
                .filter_map(|k| {
                    let t = self.triangles[k].map(|v| x[v as usize]);
                    crossing(x[i], x[*q as usize], t).map(|(at, above)| (at, above, k))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .is_some_and(|(_, above, k)| above != (self.side(i, k) > 0.0))
        })
    }

    /// Push the particles of `touches` that came too close back to their
    /// side, with friction against the triangle's motion since `prev`
    /// (the start of the substep, `h` long). Cloth already on the wrong
    /// side then comes back at [`RECOVERY_SPEED`].
    ///
    /// Pre-stabilised (Macklin et al. 2014, §4.4), as the body's contacts:
    /// the part of a push that removes what was already too close at the
    /// substep's start moves the start (`prev`) too, so it makes no speed,
    /// and friction is bounded by the rest (§6.1). Pushed to the whole gap
    /// in one substep as speed, a shirred bodice resting on a skirt's
    /// waist was kicked out at metres per second, friction held it where
    /// the next kick came, and it never settled (docs/physics.md, "Several
    /// garments").
    ///
    /// In the quiet sewing (`quiet`: no speed kept) the contacts only keep
    /// the garments apart: no start moves, and no friction, which dragged
    /// a shirt's buttoned bands along with the trousers while the seams
    /// closed and let them spring out through the trousers once speed was
    /// kept.
    ///
    /// The inner cloth of a contact gives way the less the closer it lies to
    /// the body, and not at all on it: the outer one takes the push (shock
    /// propagation, Guendelman, Bridson and Fedkiw 2003). Pushed by its
    /// share, a light shirt went into the body and the body (solved last)
    /// pushed it back out. Held or free with nothing between, it buzzed
    /// as it came near the skin and left it.
    pub fn solve(
        &self,
        touches: &[Touch],
        x: &mut [Vec3],
        prev: &mut [Vec3],
        cloth: Cloth,
        h: f32,
    ) {
        let Cloth {
            thickness,
            friction,
            quiet,
            ..
        } = cloth;
        for touch in touches {
            let p = touch.particle as usize;
            let Some(&t) = self.triangles.get(touch.triangle as usize) else {
                continue;
            };
            if !self.holds(touch.triangle as usize, x) {
                continue;
            }
            let free = self.free.get(touch.triangle as usize).copied().unwrap_or(0);
            let Some((n, bary, d)) = over(x[p], t.map(|v| x[v as usize]), free) else {
                continue;
            };
            let side = self.side(p, touch.triangle as usize);
            let gap = self.gap(thickness, p, t);
            if gap - side * d <= 0.0 {
                continue;
            }
            // On which side of the triangle's plane it was, and how far,
            // at the substep's start: a fast particle may then have lain
            // over a neighbour of it.
            let [a, b, c] = t.map(|v| prev[v as usize]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let before = side * (prev[p] - a).dot(normal);
            let back = side * d < 0.0 && before < 0.0;
            if back && (free & BORDER != 0 || cloth.dressed.get(p).copied().unwrap_or(true)) {
                continue;
            }
            // What was already too close at the substep's start
            // pre-stabilises; cloth coming back through moves at
            // RECOVERY_SPEED.
            let (depth, stale) = if back {
                (recovery(gap, before, side * d, h), 0.0)
            } else {
                // Measured as the contact is, over the triangle.
                let depth = gap - side * d;
                let then = over(prev[p], [a, b, c], free)
                    .map_or(0.0, |(_, _, d)| (gap - side * d).clamp(0.0, depth));
                (depth, then)
            };
            if depth <= 0.0 {
                continue;
            }
            let corners = t.map(|v| v as usize);
            // Inverse masses, with what is welded to each, the inner side's
            // less the closer it lies to the body.
            let held = |i: usize, inner: bool| {
                let close = cloth.on_body.get(i).copied().filter(|_| inner);
                self.welded_w(x, cloth.w, i) * (1.0 - close.unwrap_or(0.0))
            };
            // Cloth coming back moves alone.
            let wp = held(p, side < 0.0 && !back);
            let wc = corners.map(|v| if back { 0.0 } else { held(v, side > 0.0) });
            let denom = wp + wc.iter().zip(bary).map(|(wv, b)| b * b * wv).sum::<f32>();
            if denom <= 1e-12 {
                continue;
            }
            // XPBD on C = side·(p − q)·n − gap ≥ 0, q = Σ bᵢ·cornerᵢ, the
            // normal held constant (Bridson et al. 2002, §7.2), no
            // compliance.
            let push = n * (side * depth / denom);
            let settle = if quiet {
                Vec3::ZERO
            } else {
                push * (stale / depth)
            };
            self.shift(x, prev, p, push * wp, settle * wp);
            for ((v, wv), b) in corners.iter().zip(wc).zip(bary) {
                self.shift(x, prev, *v, -push * (b * wv), -settle * (b * wv));
            }
            // Friction: the sliding of the particle over the triangle
            // this substep, cancelled up to μ × the push that makes speed.
            let foot = |pos: &[Vec3]| {
                corners
                    .iter()
                    .zip(bary)
                    .map(|(v, b)| pos[*v] * b)
                    .sum::<Vec3>()
            };
            let moved = (x[p] - prev[p]) - (foot(x) - foot(prev));
            let tangential = moved - n * moved.dot(n);
            let sliding = tangential.length();
            if sliding <= 0.0 || quiet {
                continue;
            }
            let mu = (friction[p] + corners.iter().map(|v| friction[*v]).sum::<f32>() / 3.0) / 2.0;
            let cancel = tangential * ((mu * (depth - stale) / sliding).min(1.0) / denom);
            self.shift(x, prev, p, -cancel * wp, Vec3::ZERO);
            for ((v, wv), b) in corners.iter().zip(wc).zip(bary) {
                self.shift(x, prev, *v, cancel * (b * wv), Vec3::ZERO);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square sheet of `n`×`n` cells of side `cell` at height `y`,
    /// facing up, its particles from `first`.
    fn sheet(n: u32, cell: f32, y: f32, first: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let mut x = Vec::new();
        for j in 0..=n {
            for i in 0..=n {
                x.push(Vec3::new(i as f32 * cell, y, j as f32 * cell));
            }
        }
        let mut t = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let a = first + j * (n + 1) + i;
                let (b, c, d) = (a + 1, a + n + 1, a + n + 2);
                t.push([a, d, b]);
                t.push([a, c, d]);
            }
        }
        (x, t)
    }

    /// The sheets' pattern: they lie flat.
    fn flat(x: &[Vec3]) -> Vec<Vec2> {
        x.iter().map(|p| Vec2::new(p.x, p.z)).collect()
    }

    #[test]
    fn layers_lie_by_their_numbers_or_as_said() {
        let by_number = Order::default();
        assert_eq!([by_number.side(2, 1), by_number.side(1, 2)], [1, -1]);
        assert!(by_number.one_cloth(1, 1));
        // 0 over 1, against their numbers; 2 beside 0 and 3 beside 2.
        let order = Order::new(&[
            LayerPair::Under([1, 0]),
            LayerPair::Beside([2, 0]),
            LayerPair::Beside([2, 3]),
        ]);
        assert_eq!([order.side(0, 1), order.side(1, 0)], [1, -1]);
        assert!(order.one_cloth(0, 2) && order.one_cloth(2, 0));
        assert_eq!([order.side(1, 2), order.side(3, 0)], [-1, 1]);
        assert_eq!(order.joined(&[0, 1, 2, 3, 4]), [0, 1, 0, 0, 4]);
    }

    #[test]
    fn a_point_lies_over_a_triangle_or_not() {
        let t = [Vec3::ZERO, Vec3::X, Vec3::Z];
        let (n, b, d) = over(Vec3::new(0.25, 0.1, 0.25), t, 0).unwrap();
        // (b − a) × (c − a) = x × z = −y.
        assert!((n - Vec3::NEG_Y).length() < 1e-6);
        assert!((d + 0.1).abs() < 1e-6);
        assert!((b[0] - 0.5).abs() < 1e-6 && (b[1] - 0.25).abs() < 1e-6);
        assert!(over(Vec3::new(2.0, 0.0, 0.0), t, 0).is_none());
        assert!(over(Vec3::ZERO, [Vec3::ZERO, Vec3::X, Vec3::X * 2.0], 0).is_none());
        // Just past the edge opposite a (x + z = 1): over it, unless the
        // edge is free.
        let past = Vec3::new(0.55, 0.1, 0.55);
        assert!(over(past, t, 0).is_some());
        assert!(over(past, t, 1).is_none());
        assert!(over(past, t, 2).is_some());
    }

    /// Two sheets of 25 mm cells, the lower one (garment 0) at height 0,
    /// the upper one (garment 1) at `y`, offset by half a cell so its
    /// particles lie over the lower one's triangles, not on its
    /// particles; and where the upper one's particles start.
    fn two_sheets(y: f32) -> (Vec<Vec3>, LayerContact, usize) {
        let (mut x, mut tris) = sheet(4, 0.025, 0.0, 0);
        let (upper, upper_tris) = sheet(4, 0.025, y, x.len() as u32);
        let first_upper = x.len();
        x.extend(upper.iter().map(|p| *p + Vec3::new(0.0125, 0.0, 0.0125)));
        let garments: Vec<u16> = (0..tris.len())
            .map(|_| 0)
            .chain(upper_tris.iter().map(|_| 1))
            .collect();
        tris.extend(upper_tris);
        let contact = LayerContact::new(x.len(), &tris, &garments, &[], &[], &flat(&x), 0.0005);
        (x, contact, first_upper)
    }

    #[test]
    fn cloth_sewn_onto_another_garment_does_not_touch_it_at_the_seam() {
        let (x, mut contact, first_upper) = two_sheets(0.0);
        let n = x.len();
        let (w, thickness) = (vec![1.0; n], vec![0.0005; n]);
        // The upper sheet's middle particle, sewn to a corner of a triangle
        // it lies on.
        let i = first_upper + 12;
        let on = |contact: &LayerContact| -> Vec<u32> {
            let mut touches = Vec::new();
            contact.candidates(
                &x,
                &w,
                &thickness,
                &[],
                Dressing {
                    sewing: false,
                    dressed: &mut vec![true; n],
                },
                &mut touches,
            );
            touches
                .iter()
                .filter(|t| t.particle as usize == i)
                .map(|t| t.triangle)
                .collect()
        };
        let before = on(&contact);
        let corner = contact.triangles[before[0] as usize][0];
        contact.sewn = vec![Vec::new(); n];
        contact.sewn[i] = vec![corner];
        contact.sewn[corner as usize] = vec![i as u32];
        let after = on(&contact);
        let kept: Vec<u32> = before
            .iter()
            .copied()
            .filter(|k| !contact.triangles[*k as usize].contains(&corner))
            .collect();
        assert!(after.len() < before.len());
        assert_eq!(after, kept);
    }

    #[test]
    fn a_sheet_pressed_on_another_stays_a_few_millimetres_above_it() {
        // 3 mm apart: far closer than particle spheres allow (20 mm), and
        // between particles too.
        let (mut x, contact, first_upper) = two_sheets(0.003);
        let n = x.len();
        let (w, thickness, friction) = (vec![1.0; n], vec![0.0005; n], vec![0.3; n]);
        let mut touches = Vec::new();
        contact.candidates(
            &x,
            &w,
            &thickness,
            &[],
            Dressing {
                sewing: true,
                dressed: &mut vec![false; n],
            },
            &mut touches,
        );
        assert!(!touches.is_empty());
        // Press the upper sheet 5 mm down, through the lower one.
        let mut prev = x.clone();
        for p in &mut x[first_upper..] {
            p.y -= 0.005;
        }
        for _ in 0..20 {
            contact.solve(
                &touches,
                &mut x,
                &mut prev,
                Cloth {
                    w: &w,
                    thickness: &thickness,
                    friction: &friction,
                    on_body: &[],
                    dressed: &vec![false; n],
                    quiet: false,
                },
                1.0,
            );
        }
        let gap = 0.001 + LAYER_SKIN;
        // Interior particles of the upper sheet (over the lower one) are
        // back above it, at the contact distance.
        for (k, p) in x[first_upper..].iter().enumerate() {
            let (i, j) = (k % 5, k / 5);
            if i < 4 && j < 4 {
                let lower = x[..first_upper].iter().map(|q| q.y).sum::<f32>() / 25.0;
                assert!(p.y - lower > gap - 1e-4, "{k}: {} vs {lower}", p.y);
            }
        }
    }

    #[test]
    fn cloth_already_too_close_is_pushed_out_without_speed() {
        // 1 mm over a fixed sheet at the substep's start, within the
        // contact distance (about 3 mm), and 1 mm closer during it: all of
        // it is undone, but only the millimetre of the substep shows as
        // motion.
        let (mut x, contact, first_upper) = two_sheets(0.001);
        let n = x.len();
        let w: Vec<f32> = (0..n)
            .map(|i| if i < first_upper { 0.0 } else { 1.0 })
            .collect();
        let (thickness, friction) = (vec![0.0005; n], vec![0.3; n]);
        let mut touches = Vec::new();
        contact.candidates(
            &x,
            &w,
            &thickness,
            &[],
            Dressing {
                sewing: true,
                dressed: &mut vec![false; n],
            },
            &mut touches,
        );
        let mut prev = x.clone();
        for p in &mut x[first_upper..] {
            p.y -= 0.001;
        }
        for _ in 0..20 {
            contact.solve(
                &touches,
                &mut x,
                &mut prev,
                Cloth {
                    w: &w,
                    thickness: &thickness,
                    friction: &friction,
                    on_body: &[],
                    dressed: &vec![false; n],
                    quiet: false,
                },
                1.0 / 3600.0,
            );
        }
        let upper = first_upper + 6;
        let gap = 0.001 + LAYER_SKIN;
        assert!(x[upper].y > gap - 1e-4, "{}", x[upper].y);
        // Its motion since the (moved) start, the speed it keeps: less
        // than the millimetre of approach undone. Thrown out from its start
        // it would be 3.5 mm (the sheet's corners shared by neighbouring
        // contacts take it a little past the gap).
        let kept = x[upper].y - prev[upper].y;
        assert!(kept.abs() < 0.001, "{kept}");
    }

    #[test]
    fn an_outer_sheet_that_went_through_comes_back_over() {
        // The outer sheet starts 15 mm under the inner one: it is pulled
        // back over it, by the layer order.
        let (mut x, contact, first_upper) = two_sheets(-0.015);
        let n = x.len();
        let (w, thickness, friction) = (vec![1.0; n], vec![0.0005; n], vec![0.0; n]);
        let on_body = vec![Lie::OnBody; contact.triangles.len()];
        let mut touches = Vec::new();
        for _ in 0..10 {
            contact.candidates(
                &x,
                &w,
                &thickness,
                &on_body,
                Dressing {
                    sewing: true,
                    dressed: &mut vec![false; n],
                },
                &mut touches,
            );
            let mut prev = x.clone();
            contact.solve(
                &touches,
                &mut x,
                &mut prev,
                Cloth {
                    w: &w,
                    thickness: &thickness,
                    friction: &friction,
                    on_body: &[],
                    dressed: &vec![false; n],
                    quiet: false,
                },
                1.0,
            );
        }
        let middle = first_upper + 2 * 5 + 1;
        let lower = x[2 * 5 + 2].y;
        assert!(x[middle].y > lower, "{} vs {lower}", x[middle].y);
    }

    /// Solve `touches` `times` times, gathered where `x` was.
    fn solve_from(contact: &LayerContact, x: &mut [Vec3], prev: &mut [Vec3], on_body: &[f32]) {
        let n = x.len();
        let (w, thickness, friction) = (vec![1.0; n], vec![0.0005; n], vec![0.0; n]);
        let mut touches = Vec::new();
        contact.candidates(
            prev,
            &w,
            &thickness,
            &[],
            Dressing {
                sewing: true,
                dressed: &mut vec![false; n],
            },
            &mut touches,
        );
        for _ in 0..10 {
            contact.solve(
                &touches,
                x,
                prev,
                Cloth {
                    w: &w,
                    thickness: &thickness,
                    friction: &friction,
                    on_body,
                    dressed: &vec![false; n],
                    quiet: false,
                },
                1.0,
            );
        }
    }

    #[test]
    fn the_closer_cloth_is_to_the_body_the_less_it_gives_way() {
        // How far the lower sheet goes down under the upper one, so close
        // to the body.
        let down = |close: f32| {
            let (mut x, contact, first_upper) = two_sheets(0.003);
            let mut prev = x.clone();
            for p in &mut x[first_upper..] {
                p.y -= 0.005;
            }
            let on_body: Vec<f32> = (0..x.len())
                .map(|i| if i < first_upper { close } else { 0.0 })
                .collect();
            solve_from(&contact, &mut x, &mut prev, &on_body);
            let gap = 0.001 + LAYER_SKIN;
            let middle = first_upper + 2 * 5 + 1;
            assert!(x[middle].y - x[2 * 5 + 2].y > gap - 1e-4);
            -x[2 * 5 + 2].y
        };
        assert_eq!(down(1.0), 0.0);
        let (half, free) = (down(0.5), down(0.0));
        assert!(half > 1e-4 && half < free, "{half} {free}");
    }

    #[test]
    fn an_open_seam_is_bridged() {
        // The outer garment: two sheets 3 cm apart along x, their facing
        // edges sewn; the inner one: a small sheet under the gap, pushed
        // up through it.
        let (mut x, mut tris) = sheet(2, 0.025, 0.0, 0);
        let first_right = x.len() as u32;
        let (right, right_tris) = sheet(2, 0.025, 0.0, first_right);
        x.extend(right.iter().map(|p| *p + Vec3::X * 0.08));
        tris.extend(right_tris);
        let seams: Vec<[u32; 2]> = (0..3).map(|j| [j * 3 + 2, first_right + j * 3]).collect();
        let first_inner = x.len() as u32;
        let (inner, inner_tris) = sheet(1, 0.01, -0.004, first_inner);
        x.extend(inner.iter().map(|p| *p + Vec3::new(0.06, 0.0, 0.02)));
        let garments: Vec<u16> = tris
            .iter()
            .map(|_| 1)
            .chain(inner_tris.iter().map(|_| 0))
            .collect();
        tris.extend(inner_tris);
        let mut sewn = vec![false; x.len()];
        for [a, b] in &seams {
            sewn[*a as usize] = true;
            sewn[*b as usize] = true;
        }
        let contact =
            LayerContact::new(x.len(), &tris, &garments, &seams, &sewn, &flat(&x), 0.0005);
        assert_eq!(contact.triangles.len() - contact.cloth, 4);
        let mut prev = x.clone();
        for p in &mut x[first_inner as usize..] {
            p.y += 0.008;
        }
        solve_from(&contact, &mut x, &mut prev, &[]);
        // Each inner particle is back under the bridges it lies under.
        for p in &x[first_inner as usize..] {
            for (k, t) in contact.triangles.iter().enumerate().skip(contact.cloth) {
                let t = t.map(|v| x[v as usize]);
                if let Some((_, _, d)) = over(*p, t, 0) {
                    assert!(d < 0.0, "{p} over bridge {k}: {d}");
                }
            }
        }
        // Closed, the seam's bridges are flat and hold nothing.
        let mut closed = x.clone();
        for [a, b] in &seams {
            closed[*b as usize] = closed[*a as usize];
        }
        assert!((contact.cloth..contact.triangles.len()).all(|k| !contact.holds(k, &closed)));
    }

    #[test]
    fn cloth_turned_over_near_the_body_takes_no_part() {
        // The body below, its outward normal up: the lower sheet faces it
        // the right way; turned over, it is skipped.
        let (x, contact, _) = two_sheets(0.003);
        let up = |_: Vec3| Some(Vec3::Y);
        let mut lies = Vec::new();
        contact.lies(&x, up, &mut lies);
        assert!(lies.iter().all(|l| *l == Lie::OnBody));
        let mut flipped = contact.clone();
        for t in &mut flipped.triangles {
            t.swap(1, 2);
        }
        flipped.lies(&x, up, &mut lies);
        assert!(lies.iter().all(|l| *l == Lie::Turned));
        let n = x.len();
        let mut touches = Vec::new();
        flipped.candidates(
            &x,
            &vec![1.0; n],
            &vec![0.0005; n],
            &lies,
            Dressing {
                sewing: false,
                dressed: &mut vec![false; n],
            },
            &mut touches,
        );
        assert!(touches.is_empty());
        // Far from the body nothing is turned.
        flipped.lies(&x, |_| None, &mut lies);
        assert!(lies.iter().all(|l| *l == Lie::Free));
    }

    #[test]
    fn cloth_comes_back_until_dressed_and_away_from_the_body_only_if_through() {
        // The upper sheet under the lower one, its particle 7 above it or
        // not: one through it, or no edge between them crossing it.
        let found = |lie: Lie, sewing: bool, dressed: bool, through: bool| {
            let (mut x, contact, first_upper) = two_sheets(-0.015);
            if through {
                x[first_upper + 7].y = 0.004;
            }
            let n = x.len();
            let mut touches = Vec::new();
            let lies = vec![lie; contact.triangles.len()];
            contact.candidates(
                &x,
                &vec![1.0; n],
                &vec![0.0005; n],
                &lies,
                Dressing {
                    sewing,
                    dressed: &mut vec![dressed; n],
                },
                &mut touches,
            );
            touches
                .iter()
                .filter(|t| t.particle as usize >= first_upper && x[t.particle as usize].y < 0.0)
                .count()
        };
        assert!(found(Lie::OnBody, true, false, false) > 0);
        assert!(found(Lie::OnBody, false, false, false) > 0);
        assert_eq!(found(Lie::OnBody, false, true, true), 0);
        assert!(found(Lie::Free, true, false, true) > 0);
        assert_eq!(found(Lie::Free, true, false, false), 0);
        assert_eq!(found(Lie::Free, false, false, true), 0);
        assert!(found(Lie::OverBody, false, false, true) > 0);
        assert_eq!(found(Lie::OverBody, false, false, false), 0);
        assert_eq!(found(Lie::OverBody, false, true, true), 0);
    }

    #[test]
    fn cloth_is_dressed_once_on_its_side_after_the_sewing() {
        // The sheets 3 mm apart in their order, or the upper one 15 mm
        // under the lower one.
        let gather = |y: f32, sewing: bool, dressed: &mut Vec<bool>| {
            let (x, contact, first_upper) = two_sheets(y);
            let n = x.len();
            dressed.resize(n, false);
            let lies = vec![Lie::OnBody; contact.triangles.len()];
            let (w, thickness) = (vec![1.0; n], vec![0.0005; n]);
            let mut touches = Vec::new();
            contact.candidates(
                &x,
                &w,
                &thickness,
                &lies,
                Dressing { sewing, dressed },
                &mut touches,
            );
            first_upper
        };
        let mut dressed = Vec::new();
        gather(0.003, true, &mut dressed);
        assert!(dressed.iter().all(|d| !d), "dressed while sewing");
        gather(0.003, false, &mut dressed);
        assert!(dressed.iter().all(|d| *d));
        let mut through = Vec::new();
        let first_upper = gather(-0.015, false, &mut through);
        // Over the lower sheet's inner triangles (not at its free edges).
        assert!(!through[first_upper + 2 * 5 + 1]);
        // Once dressed, for good.
        gather(-0.015, false, &mut dressed);
        assert!(dressed.iter().all(|d| *d));
    }

    #[test]
    fn an_edge_across_a_fold_is_not_through_it() {
        // The inner cloth: a ridge along z, its two slopes facing out. The
        // outer one: a triangle, one edge of it cutting through the ridge
        // under its crest, its ends outside.
        let ridge = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let start = |outer: [Vec3; 3]| {
            let mut x = vec![
                ridge(-0.02, 0.0, -0.05),
                ridge(0.0, 0.03, -0.05),
                ridge(0.02, 0.0, -0.05),
                ridge(-0.02, 0.0, 0.05),
                ridge(0.0, 0.03, 0.05),
                ridge(0.02, 0.0, 0.05),
            ];
            x.extend(outer);
            x
        };
        let tris = [[0, 3, 1], [3, 4, 1], [1, 4, 2], [4, 5, 2], [6, 7, 8]];
        let through = |outer: [Vec3; 3]| {
            let x = start(outer);
            let contact =
                LayerContact::new(9, &tris, &[0, 0, 0, 0, 1], &[], &[], &flat(&x), 0.0005);
            contact.goes_through(6, 0, &[0, 1, 2, 3], &x)
        };
        let far = Vec3::new(0.03, 0.05, 0.0);
        let right = Vec3::new(0.03, 0.02, 0.0);
        assert!(!through([Vec3::new(-0.03, 0.02, 0.0), right, far]));
        assert!(through([Vec3::new(0.0, 0.02, 0.0), right, far]));
    }

    #[test]
    fn every_triangle_a_particle_is_over_is_found() {
        // Two crumpled sheets, one with a triangle ten times as long as
        // the others, against looking at every triangle.
        let (mut x, mut tris) = sheet(8, 0.025, 0.0, 0);
        let (upper, upper_tris) = sheet(8, 0.025, 0.006, x.len() as u32);
        let first_upper = x.len();
        x.extend(upper.iter().map(|p| *p + Vec3::new(0.011, 0.0, 0.007)));
        let mut garments = vec![0u16; tris.len()];
        garments.extend(vec![1; upper_tris.len()]);
        tris.extend(upper_tris);
        let far = x.len() as u32;
        x.extend([
            Vec3::new(-0.05, -0.004, 0.09),
            Vec3::new(0.25, -0.004, 0.09),
            Vec3::new(0.25, -0.004, 0.11),
        ]);
        tris.push([far, far + 2, far + 1]);
        garments.push(0);
        let rest = flat(&x);
        for (i, p) in x.iter_mut().enumerate() {
            p.y += 0.004 * (i as f32 * 1.7).sin();
        }
        let n = x.len();
        let contact = LayerContact::new(n, &tris, &garments, &[], &[], &rest, 0.0005);
        assert!(contact.reach < 0.08, "searched {} m around", contact.reach);
        let lies = vec![Lie::Free; tris.len()];
        let thickness = vec![0.0005; n];
        let mut touches = Vec::new();
        contact.candidates(
            &x,
            &vec![1.0; n],
            &thickness,
            &lies,
            Dressing {
                sewing: false,
                dressed: &mut vec![false; n],
            },
            &mut touches,
        );
        let mut all = Vec::new();
        for (i, p) in x.iter().enumerate() {
            for (k, t) in tris.iter().enumerate() {
                if contact.garment[i] == garments[k] {
                    continue;
                }
                let at = over(*p, t.map(|v| x[v as usize]), contact.free[k]);
                if at.is_some_and(|(_, _, d)| {
                    let d = d * contact.side(i, k);
                    d >= 0.0 && d < contact.gap(&thickness, i, *t) + MARGIN
                }) {
                    all.push(Touch {
                        particle: i as u32,
                        triangle: k as u32,
                    });
                }
            }
        }
        assert!(all.iter().any(|t| t.triangle as usize == tris.len() - 1));
        assert!(all.len() > first_upper);
        assert_eq!(touches, all);
    }

    #[test]
    fn one_garment_has_no_layer_contacts() {
        let (x, tris) = sheet(2, 0.025, 0.0, 0);
        let contact = LayerContact::new(
            x.len(),
            &tris,
            &vec![0; tris.len()],
            &[],
            &[],
            &flat(&x),
            0.0005,
        );
        let mut touches = Vec::new();
        contact.candidates(
            &x,
            &[1.0; 9],
            &[0.0005; 9],
            &[],
            Dressing {
                sewing: false,
                dressed: &mut [false; 9],
            },
            &mut touches,
        );
        assert!(touches.is_empty());
    }
}
