//! Untangling cloth that went through itself (docs/physics.md §5,
//! "Untangling"): a global intersection analysis as in Baraff, Witkin and
//! Kass, "Untangling Cloth" (SIGGRAPH 2003).
//!
//! Particle repulsion ([`crate::selfcollide`]) keeps particles apart but
//! knows no side: once a layer has passed through another (pieces placed
//! overlapping where they are sewn, a fold slipping between particles),
//! the repulsion holds the two layers crossed, and the knot never comes
//! undone (physics.md §5, "Crossings after sewing").
//!
//! Each analysis finds the mesh edges that cross a triangle of their own
//! garment. Where layers cross, the line where they meet runs across those
//! edges: taking them out of the cloth's graph cuts off the part of the
//! cloth that went through, as the smaller side of the line. Where the
//! line ends at a free edge and cuts nothing off, the end of the edge with
//! clearly less cloth around it went through. That end is pushed back
//! through the triangle it crosses, to the side the edge's other end lies
//! on, at a bounded speed; at the next analysis the line has moved a ring
//! further in, until the part is back. Repulsion across a crossing is off
//! meanwhile, or it would hold the two sides crossed.

use glam::Vec3;
use rayon::prelude::*;

use crate::layers::{Order, recovery};
use crate::model::Model;
use crate::selfcollide::SelfContact;
use crate::solver::SEWING_TIME;

/// How long the cloth is untangled after the drape starts or
/// [`crate::Solver::untangle`] is asked for (simulated s), at most.
pub const UNTANGLE_TIME: f32 = 3.0;

/// Rings of mesh edges around a crossing's ends weighed when the
/// crossings cut no part of the cloth off.
const RINGS: u32 = 4;

/// An end goes back through when the cloth around it is less than this
/// fraction of the cloth around the other.
const LOCAL_RATIO: f32 = 0.7;

/// A triangle or an edge spanning more grid cells than this along an
/// axis is left out (cloth torn apart, an exploding drape).
const MAX_CELLS: i32 = 8;

/// How far past a triangle untangling takes a particle (m): just through,
/// the repulsion then keeps the layers apart. A cloth's thickness counts
/// a quilting's loft: pushed that far (4 to 8 cm on a puffer), the cloth
/// was thrown through the next channel and more crossings were made than
/// undone.
pub const UNTANGLE_GAP: f32 = 0.002;

/// Crossings are undone once found this many frames in a row: cloth
/// passing through while the seams close (up to 20 m/s) mostly comes
/// out by itself within a few frames, and pushing it then sent a drape
/// down another way (joggers' waist 3 cm lower, their cuffs on the feet).
pub const MIN_AGE: u8 = 3;

/// Pushes kept per particle and frame (the lowest triangles).
pub const FIXES_PER_PARTICLE: usize = 2;

/// Untangling stops after this many frames in a row without a crossing.
pub const CLEAN_FRAMES: u32 = 10;

/// Untangling also stops once the garment is sewn and every edge still
/// crossing has crossed for this many frames in a row: what is left does
/// not come undone, and pushing it on held seams open and elastics from
/// gathering (a jeans' seam 5.7 mm open, a sleeve's hem 3 % longer).
/// Counted from the end of the sewing: the cloth keeps no speed while it
/// is sewn ([`crate::solver::quiet`]), knots born then are undone after
/// it. Until M73 it stopped after this many frames without fewer
/// crossings than ever since the sewing: knots born after the cloth was
/// let go, untangled as they came but never below the count at the
/// release, stopped it while it still undid them (a bodysuit left with 30
/// crossings on the GPU).
pub const STALL_FRAMES: u8 = 30;

/// A particle pushed back to one side of a triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fix {
    pub particle: u32,
    pub triangle: u32,
    /// +1: on the side the triangle's normal points to; −1: the other.
    pub side: f32,
}

/// What an analysis found.
#[derive(Debug, Clone, Default)]
pub struct Tangles {
    /// Edge–triangle crossings within a garment.
    pub crossings: usize,
    /// Crossings that cut no island off (a line from one free edge to the
    /// other cloth's free edge).
    pub open: usize,
    pub fixes: Vec<Fix>,
    /// Pairs of particles (lower index first, sorted) on either side of a
    /// crossing: they do not repel each other while it is undone.
    pub loose: Vec<[u32; 2]>,
}

/// What untangling needs to know of the cloth, fixed for a scene.
#[derive(Debug, Clone, Default)]
pub struct Untangler {
    edges: Vec<[u32; 2]>,
    triangles: Vec<[u32; 3]>,
    /// Per particle: its seam group (a representative), so cloth crossing
    /// at a seam is not a crossing.
    group: Vec<u32>,
    garment: Vec<u16>,
    order: Order,
    /// Per particle: its mesh edges (neighbour, edge index).
    around: Vec<Vec<(u32, u32)>>,
    /// Per particle: the particles sewn to it.
    sewn: Vec<Vec<u32>>,
    /// Per particle: the particles near it on the cloth, or lying on it
    /// on purpose (a buttoned band), sorted ([`crate::selfcollide`]):
    /// cloth crossing there is not a tangle.
    excluded: Vec<Vec<u32>>,
}

impl Untangler {
    /// `edges`: mesh edges; `triangles`: the cloth's; `sewn`: each
    /// particle's seam group; `garment`: each particle's. Indices valid.
    pub fn new(
        n: usize,
        edges: &[[u32; 2]],
        triangles: &[[u32; 3]],
        sewn: &[Vec<u32>],
        excluded: &[Vec<u32>],
        garment: &[u16],
        order: &Order,
    ) -> Self {
        let group: Vec<u32> = (0..n)
            .map(|i| {
                sewn.get(i)
                    .and_then(|g| g.iter().copied().min())
                    .map_or(i as u32, |m| m.min(i as u32))
            })
            .collect();
        let mut around = vec![Vec::new(); n];
        for (k, [a, b]) in edges.iter().enumerate() {
            around[*a as usize].push((*b, k as u32));
            around[*b as usize].push((*a, k as u32));
        }
        Self {
            edges: edges.to_vec(),
            triangles: triangles.to_vec(),
            group,
            garment: garment.to_vec(),
            order: order.clone(),
            around,
            sewn: sewn.to_vec(),
            excluded: excluded.to_vec(),
        }
    }

    /// Components of the cloth's graph without the `cut` edges: the
    /// component of each particle and each component's size.
    fn components(&self, cut: &[bool]) -> (Vec<u32>, Vec<u32>) {
        let n = self.around.len();
        let mut comp = vec![u32::MAX; n];
        let mut sizes = Vec::new();
        let mut stack = Vec::new();
        for s in 0..n {
            if comp[s] != u32::MAX {
                continue;
            }
            let c = sizes.len() as u32;
            comp[s] = c;
            let mut size = 0u32;
            stack.push(s as u32);
            while let Some(v) = stack.pop() {
                size += 1;
                let v = v as usize;
                let near = self.around[v]
                    .iter()
                    .filter(|(_, k)| !cut.get(*k as usize).copied().unwrap_or(false))
                    .map(|(u, _)| *u)
                    .chain(self.sewn[v].iter().copied());
                for u in near {
                    if comp[u as usize] == u32::MAX {
                        comp[u as usize] = c;
                        stack.push(u);
                    }
                }
            }
            sizes.push(size);
        }
        (comp, sizes)
    }

    /// The edge–triangle crossings within a garment at `x`, sorted.
    fn crossings(&self, x: &[Vec3]) -> Vec<(u32, u32)> {
        // Cells twice the median edge (most triangles in a few cells).
        let mut lengths: Vec<f32> = self
            .edges
            .iter()
            .map(|[a, b]| x[*a as usize].distance(x[*b as usize]))
            .collect();
        lengths.sort_by(f32::total_cmp);
        let cell = lengths
            .get(lengths.len() / 2)
            .copied()
            .unwrap_or(0.01)
            .max(0.002)
            * 2.0;
        let key = |p: Vec3| crate::selfcollide::cell(p, cell);
        let hash = |c: glam::IVec3| {
            (c.x as u32 as u64).wrapping_mul(73_856_093)
                ^ (c.y as u32 as u64).wrapping_mul(19_349_663)
                ^ (c.z as u32 as u64).wrapping_mul(83_492_791)
        };
        // (cell hash, triangle) for every cell a triangle's box covers,
        // sorted: a hash shared by two cells only adds candidates.
        let mut grid: Vec<(u64, u32)> = self
            .triangles
            .par_iter()
            .enumerate()
            .flat_map_iter(|(k, t)| {
                let [a, b, c] = t.map(|i| x[i as usize]);
                let (lo, hi) = (key(a.min(b).min(c)), key(a.max(b).max(c)));
                let mut out = Vec::new();
                if (hi - lo).max_element() <= MAX_CELLS {
                    for i in lo.x..=hi.x {
                        for j in lo.y..=hi.y {
                            for l in lo.z..=hi.z {
                                out.push((hash(glam::IVec3::new(i, j, l)), k as u32));
                            }
                        }
                    }
                }
                out
            })
            .collect();
        grid.par_sort_unstable();
        let cell_of = |h: u64| {
            let from = grid.partition_point(|(g, _)| *g < h);
            let to = grid.partition_point(|(g, _)| *g <= h);
            grid.get(from..to).unwrap_or_default()
        };
        let mut found: Vec<(u32, u32)> = self
            .edges
            .par_iter()
            .enumerate()
            .flat_map_iter(|(e, [p, q])| {
                let (pp, qq) = (x[*p as usize], x[*q as usize]);
                let (lo, hi) = (key(pp.min(qq)), key(pp.max(qq)));
                let mut tris: Vec<u32> = Vec::new();
                if (hi - lo).max_element() <= MAX_CELLS {
                    for i in lo.x..=hi.x {
                        for j in lo.y..=hi.y {
                            for l in lo.z..=hi.z {
                                tris.extend(
                                    cell_of(hash(glam::IVec3::new(i, j, l)))
                                        .iter()
                                        .map(|(_, k)| *k),
                                );
                            }
                        }
                    }
                }
                tris.sort_unstable();
                tris.dedup();
                let g = self.garment[*p as usize];
                let ends = [self.group[*p as usize], self.group[*q as usize]];
                tris.into_iter()
                    .filter(move |k| {
                        let t = self.triangles[*k as usize];
                        self.order.one_cloth(self.garment[t[0] as usize], g)
                            && !t.iter().any(|v| ends.contains(&self.group[*v as usize]))
                            && crosses(pp, qq, t.map(|v| x[v as usize]))
                            && !self.near(*p, t)
                            && !self.near(*q, t)
                    })
                    .map(move |k| (e as u32, k))
            })
            .collect();
        found.sort_unstable();
        found
    }

    /// Find the tangles at `x`.
    /// `age`: per edge, the analyses in a row it was found crossing,
    /// counting this one (updated); only crossings at least `min_age` old
    /// are undone.
    pub fn analyse(&self, x: &[Vec3], age: &mut [u8], min_age: u8) -> Tangles {
        let n = x.len();
        let found = self.crossings(x);
        let mut crossing = vec![false; self.edges.len()];
        for (e, _) in &found {
            crossing[*e as usize] = true;
        }
        for (a, c) in age.iter_mut().zip(&crossing) {
            *a = if *c { a.saturating_add(1) } else { 0 };
        }
        let mut tangles = Tangles {
            crossings: found.len(),
            ..Tangles::default()
        };
        if found.is_empty() {
            return tangles;
        }
        let mut cut = vec![false; self.edges.len()];
        for (e, _) in &found {
            cut[*e as usize] = true;
        }
        let (comp, sizes) = self.components(&cut);
        let mut seen = vec![u32::MAX; n];
        for (e, k) in &found {
            if age.get(*e as usize).copied().unwrap_or(0) < min_age {
                continue;
            }
            let [p, q] = self.edges[*e as usize];
            let t = self.triangles[*k as usize];
            for a in [p, q] {
                for b in t {
                    tangles.loose.push([a.min(b), a.max(b)]);
                }
            }
            // Which end went through: the one in the smaller part of the
            // cloth the crossings cut off; when they cut nothing off (a
            // line ending at a free edge), the one with less cloth around
            // it within a few rings, if clearly less.
            let (sp, sq) = (
                sizes[comp[p as usize] as usize],
                sizes[comp[q as usize] as usize],
            );
            let (sp, sq) = if sp != sq {
                (sp, sq)
            } else {
                tangles.open += 1;
                (
                    self.reach(p, &cut, &mut seen),
                    self.reach(q, &cut, &mut seen),
                )
            };
            let (inside, out) = if (sp as f32) < LOCAL_RATIO * sq as f32 {
                (p, q)
            } else if (sq as f32) < LOCAL_RATIO * sp as f32 {
                (q, p)
            } else {
                continue;
            };
            let [a, b, c] = t.map(|v| x[v as usize]);
            let normal = (b - a).cross(c - a);
            tangles.fixes.push(Fix {
                particle: inside,
                triangle: *k,
                side: (x[out as usize] - a).dot(normal).signum(),
            });
        }
        tangles.loose.sort_unstable();
        tangles.loose.dedup();
        // By particle, at most FIXES_PER_PARTICLE each (the lowest
        // triangles, as the GPU keeps).
        tangles.fixes.sort_by(|a, b| {
            a.particle
                .cmp(&b.particle)
                .then(a.triangle.cmp(&b.triangle))
        });
        let mut kept = 0;
        let mut last = u32::MAX;
        tangles.fixes.retain(|f| {
            if f.particle != last {
                last = f.particle;
                kept = 0;
            }
            kept += 1;
            kept <= FIXES_PER_PARTICLE
        });
        tangles
    }
}

impl Untangler {
    /// Whether particle `p` is near a corner of `t` on the cloth.
    fn near(&self, p: u32, t: [u32; 3]) -> bool {
        self.excluded
            .get(p as usize)
            .is_some_and(|list| t.iter().any(|v| list.binary_search(v).is_ok()))
    }

    /// How many particles lie within [`RINGS`] mesh edges of `start`
    /// without crossing a `cut` edge (seams joined). `seen` is scratch,
    /// one slot per particle.
    fn reach(&self, start: u32, cut: &[bool], seen: &mut [u32]) -> u32 {
        let mut ring = vec![start];
        seen[start as usize] = start;
        let mut count = 1;
        for _ in 0..RINGS {
            let mut next = Vec::new();
            for v in &ring {
                let v = *v as usize;
                let near = self.around[v]
                    .iter()
                    .filter(|(_, k)| !cut.get(*k as usize).copied().unwrap_or(false))
                    .map(|(u, _)| *u)
                    .chain(self.sewn[v].iter().copied());
                for u in near {
                    if seen[u as usize] != start {
                        seen[u as usize] = start;
                        next.push(u);
                    }
                }
            }
            count += next.len() as u32;
            ring = next;
        }
        count
    }
}

/// Push each fixed particle back to its side of its triangles,
/// [`UNTANGLE_GAP`] past them, by the mean of its pushes, each at a
/// bounded speed from where it was at the substep's start `prev`
/// ([`recovery`]; moved back at once, a patch dragged its neighbours
/// through after it, as between garments, [`crate::layers`]); its welded
/// seam partners move with it. `fixes` are
/// sorted by particle. Only the particle moves, as on the GPU, where a
/// push gathered per particle never writes another one.
pub fn solve(
    fixes: &[Fix],
    triangles: &[[u32; 3]],
    contact: &SelfContact,
    x: &mut [Vec3],
    prev: &[Vec3],
    w: &[f32],
    h: f32,
) {
    // The particle's distance past the triangle, on its side, and the
    // triangle's normal.
    let past = |x: &[Vec3], p: usize, t: &[u32; 3], side: f32| {
        let [a, b, c] = t.map(|v| x[v as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        (side * (x[p] - a).dot(n), n)
    };
    for row in fixes.chunk_by(|a, b| a.particle == b.particle) {
        let Some(p) = row.first().map(|f| f.particle as usize) else {
            continue;
        };
        if w.get(p).is_none_or(|w| *w == 0.0) {
            continue;
        }
        let mut sum = Vec3::ZERO;
        for fix in row {
            let Some(t) = triangles.get(fix.triangle as usize) else {
                continue;
            };
            let (at, n) = past(x, p, t, fix.side);
            if n == Vec3::ZERO {
                continue;
            }
            let (before, _) = past(prev, p, t, fix.side);
            let depth = recovery(UNTANGLE_GAP, before, at, h);
            if depth > 0.0 {
                sum += n * (fix.side * depth);
            }
        }
        contact.shift(x, p, sum / row.len() as f32);
    }
}

/// Untangling over a drape: from its start, or when asked again, for up
/// to [`UNTANGLE_TIME`], over as soon as the garment is sewn and no
/// crossing was found for [`CLEAN_FRAMES`] frames in a row.
#[derive(Debug, Clone)]
pub struct Untangling {
    untangler: Untangler,
    /// Per edge, the frames in a row it was found crossing.
    age: Vec<u8>,
    until: f32,
    clean: u32,
    /// Whether the crossings' ages were counted from the end of the
    /// sewing yet.
    since_sewn: bool,
    crossings: usize,
}

impl Untangling {
    pub fn new(model: &Model) -> Self {
        let layers = &model.layers;
        Self {
            untangler: Untangler::new(
                model.positions.len(),
                &model.edges,
                layers.triangles.get(..layers.cloth).unwrap_or_default(),
                &layers.sewn,
                &model.self_contact.excluded,
                &layers.garment,
                &layers.order,
            ),
            age: vec![0; model.edges.len()],
            until: UNTANGLE_TIME,
            clean: 0,
            since_sewn: false,
            crossings: 0,
        }
    }

    /// Untangle again from `time`.
    pub fn restart(&mut self, time: f32) {
        self.until = time + UNTANGLE_TIME;
        self.clean = 0;
        self.since_sewn = false;
        self.age.fill(0);
    }

    pub fn active(&self, time: f32) -> bool {
        time < self.until
    }

    /// Crossings found at the last frame (0 once over).
    pub fn crossings(&self) -> usize {
        self.crossings
    }

    /// The corners of cloth triangle `k`.
    pub fn triangle(&self, k: u32) -> Option<[u32; 3]> {
        self.untangler.triangles.get(k as usize).copied()
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.untangler.triangles
    }

    /// The tangles to undo during the frame starting at `time` with the
    /// cloth at `x`; `None` once untangling is over.
    pub fn frame(&mut self, x: &[Vec3], time: f32) -> Option<Tangles> {
        if !self.active(time) {
            self.crossings = 0;
            return None;
        }
        let tangles = self.untangler.analyse(x, &mut self.age, MIN_AGE);
        self.crossings = tangles.crossings;
        if tangles.crossings == 0 {
            self.clean += 1;
        } else {
            self.clean = 0;
        }
        let sewn = time > SEWING_TIME;
        if sewn && !self.since_sewn {
            for a in &mut self.age {
                *a = (*a).min(1);
            }
            self.since_sewn = true;
        }
        let stuck = self.age.iter().all(|a| *a == 0 || *a >= STALL_FRAMES);
        if sewn && (self.clean >= CLEAN_FRAMES || (self.clean == 0 && stuck)) {
            self.until = time;
        }
        Some(tangles)
    }
}

/// Edge–triangle crossings within a garment in the cloth of `model` at
/// `x`, counted as an untangling frame finds them, however long they
/// have lasted: how much cloth went through itself (the corpus report,
/// spec 43, M59).
pub fn crossings(model: &Model, x: &[Vec3]) -> usize {
    crossed(model, x).len()
}

/// The [`crossings`] themselves: the particles of the edge, then those of
/// the triangle it goes through.
pub fn crossed(model: &Model, x: &[Vec3]) -> Vec<([u32; 2], [u32; 3])> {
    let untangler = Untangling::new(model).untangler;
    untangler
        .crossings(x)
        .into_iter()
        .filter_map(|(e, t)| {
            let edge = untangler.edges.get(e as usize)?;
            Some((*edge, *untangler.triangles.get(t as usize)?))
        })
        .collect()
}

/// Whether segment `p`–`q` goes through triangle `[a, b, c]`.
pub fn crosses(p: Vec3, q: Vec3, t: [Vec3; 3]) -> bool {
    crossing(p, q, t).is_some()
}

/// Where along segment `p`–`q` (0 to 1) it goes through triangle
/// `[a, b, c]`, if it does, and whether `p` is on the side it faces.
pub fn crossing(p: Vec3, q: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, bool)> {
    let n = (b - a).cross(c - a);
    let (dp, dq) = ((p - a).dot(n), (q - a).dot(n));
    if dp * dq >= 0.0 {
        return None;
    }
    let t = dp / (dp - dq);
    let y = p + (q - p) * t;
    let s1 = (b - a).cross(y - a).dot(n);
    let s2 = (c - b).cross(y - b).dot(n);
    let s3 = (a - c).cross(y - c).dot(n);
    let inside = (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0);
    inside.then_some((t, dp > 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_through_a_triangle_crosses_it() {
        let t = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let through = |p: Vec3, q: Vec3| crosses(p, q, t);
        assert!(through(Vec3::new(0.2, 0.2, -1.0), Vec3::new(0.2, 0.2, 1.0)));
        // Beside it, on one side of it, or in its plane: no.
        assert!(!through(
            Vec3::new(0.8, 0.8, -1.0),
            Vec3::new(0.8, 0.8, 1.0)
        ));
        assert!(!through(Vec3::new(0.2, 0.2, 0.5), Vec3::new(0.2, 0.2, 1.0)));
        assert!(!through(
            Vec3::new(-1.0, 0.2, 0.0),
            Vec3::new(1.0, 0.2, 0.0)
        ));
    }

    /// An `n × n` grid of `size` m in the plane `place` maps (u, v) into:
    /// its positions, triangles and edges, numbered from `first`.
    fn grid(
        n: u32,
        first: u32,
        place: impl Fn(f32, f32) -> Vec3,
    ) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<[u32; 2]>) {
        let mut x = Vec::new();
        for j in 0..n {
            for i in 0..n {
                x.push(place(i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32));
            }
        }
        let (mut tris, mut edges) = (Vec::new(), Vec::new());
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let a = first + j * n + i;
                let (b, c, d) = (a + 1, a + n, a + n + 1);
                tris.push([a, b, d]);
                tris.push([a, d, c]);
                edges.extend([[a, b], [a, c], [a, d]]);
            }
        }
        for k in 0..n - 1 {
            let (top, right) = (first + (n - 1) * n + k, first + k * n + n - 1);
            edges.push([top, top + 1]);
            edges.push([right, right + n]);
        }
        (x, tris, edges)
    }

    #[test]
    fn the_part_through_the_cloth_goes_back() {
        // A 30 cm sheet lying flat at y = 0, and a 10 cm one standing
        // through it, 3 cm below.
        let (mut x, mut tris, mut edges) = grid(16, 0, |u, v| Vec3::new(0.3 * u, 0.0, 0.3 * v));
        let first = x.len() as u32;
        let (x2, t2, e2) = grid(6, first, |u, v| {
            Vec3::new(0.1 + 0.1 * u, 0.1 * v - 0.03, 0.15)
        });
        x.extend(x2);
        tris.extend(t2);
        edges.extend(e2);
        let n = x.len();
        let nothing = vec![Vec::new(); n];
        let excluded: Vec<Vec<u32>> = (0..n as u32).map(|i| vec![i]).collect();
        let u = Untangler::new(
            n,
            &edges,
            &tris,
            &nothing,
            &excluded,
            &vec![0; n],
            &Order::default(),
        );
        let t = u.analyse(&x, &mut vec![1; edges.len()], 1);
        assert!(t.crossings > 0, "{t:?}");
        // The standing sheet's row below goes back up through the lying
        // one: cut off by the crossings, it is the smaller part. (The
        // line ends at the standing sheet's free edges: on the lying one
        // it cuts nothing off, and the local rule moves a few of its
        // particles too.)
        let below: Vec<u32> = (first..n as u32)
            .filter(|i| x[*i as usize].y < 0.0)
            .collect();
        // The row at the crossing goes first; the rest follows it.
        let row: Vec<u32> = below
            .iter()
            .copied()
            .filter(|i| x[*i as usize].y > -0.015)
            .collect();
        assert!(!row.is_empty());
        for i in &row {
            let f = t.fixes.iter().find(|f| f.particle == *i);
            let Some(f) = f else {
                panic!("{i} not pushed: {t:?}");
            };
            let [a, b, c] = u.triangles[f.triangle as usize].map(|v| x[v as usize]);
            assert_eq!(f.side, (b - a).cross(c - a).y.signum(), "{f:?}");
        }
        assert!(
            t.fixes
                .iter()
                .all(|f| f.particle < first || below.contains(&f.particle)),
            "{t:?}"
        );
        assert!(t.loose.iter().all(|[a, b]| a < b) && !t.loose.is_empty());
    }
}
