//! Bones: straight strips that keep their length and resist bending
//! (docs/physics.md, "Bones"). A bone's constraints are solved all at once,
//! by elimination along its particles, after C. Deul, T. Kugelstadt,
//! M. Weiler, J. Bender, "Direct Position-Based Solver for Stiff Rods"
//! (Computer Graphics Forum 37(6), 2018): one after the other, once a
//! substep, they leave it ten times too soft.

use glam::{Vec2, Vec3};

/// How hard a bone is to stretch, E·A (N): a hard plastic strip's of
/// 6 × 1 mm. A steel one's, forty times that, changes nothing to see and is
/// beyond single precision.
pub const BONE_STRETCH_N: f32 = 1.5e4;

/// A bone's particles, in order along it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rod {
    pub particles: Vec<u32>,
    /// From each particle to the next on the pattern (m), the last one's
    /// to the first if it is closed.
    pub lengths: Vec<f32>,
    /// E·I (N·m²).
    pub bending: f32,
    /// A hoop: its ends are joined.
    pub closed: bool,
}

/// The fewest particles of a hoop: with fewer, its bends overlap.
pub const LEAST_HOOP: usize = 5;

/// The most particles a hoop is solved on. Solved one after the other on
/// the GPU, each costs time; between two of them, 7.5° apart, the cloth is
/// 0.2 % of the hoop's radius inside its circle.
const HOOP_NODES: usize = 48;

/// The particles of a hoop it is solved on, spread evenly along it, and how
/// far each is from the next along it.
pub(crate) fn hoop_nodes(particles: &[u32], lengths: &[f32]) -> (Vec<u32>, Vec<f32>) {
    let step = lengths.iter().sum::<f32>() / HOOP_NODES as f32;
    let (mut nodes, mut gaps) = (Vec::new(), Vec::<f32>::new());
    let mut at = 0.0;
    for (i, l) in particles.iter().zip(lengths) {
        if particles.len() <= HOOP_NODES || at >= step * (nodes.len() as f32 - 1e-3) {
            nodes.push(*i);
            gaps.push(0.0);
        }
        if let Some(gap) = gaps.last_mut() {
            *gap += l;
        }
        at += l;
    }
    (nodes, gaps)
}

/// One equation of a bone: its diagonal, what ties it to the ones `one`
/// and `two` before it, and its right-hand side.
struct Equation {
    diagonal: f32,
    one: f32,
    two: f32,
    b: Vec3,
}

/// A row of a banded system `L D Lᵀ λ = b` while it is eliminated: the
/// pivot, the factors on the two rows before, and the right-hand side,
/// then the solution. On a hoop, also the factors of its last two rows,
/// which its first ones are tied to, on this one.
#[derive(Debug, Clone, Copy, Default)]
struct Row {
    d: f32,
    l1: f32,
    l2: f32,
    y: Vec3,
    last: Vec2,
}

/// A symmetric system with two bands under its diagonal, one row per
/// constraint; on a hoop the bands go on around its corners.
#[derive(Debug, Default)]
pub struct Band(Vec<Row>);

impl Band {
    fn row(&self, i: Option<usize>) -> Row {
        i.and_then(|i| self.0.get(i)).copied().unwrap_or(Row {
            d: 1.0,
            ..Row::default()
        })
    }

    /// Add the next row, and what ties it to a hoop's last two.
    fn push(&mut self, e: &Equation, last: Vec2) {
        let n = self.0.len();
        let (r1, r2) = (self.row(n.checked_sub(1)), self.row(n.checked_sub(2)));
        let l2 = e.two / r2.d;
        let l1 = (e.one - l2 * r2.d * r1.l1) / r1.d;
        let d = e.diagonal - l1 * l1 * r1.d - l2 * l2 * r2.d;
        self.0.push(Row {
            d,
            l1,
            l2,
            y: e.b - r1.y * l1 - r2.y * l2,
            last: (last - r1.last * (r1.d * l1) - r2.last * (r2.d * l2)) / d,
        });
    }

    /// Solve `n` equations: each row's `y` becomes its unknown.
    fn solve(&mut self, n: usize, closed: bool, equation: impl Fn(usize) -> Equation) {
        self.0.clear();
        if !closed {
            for i in 0..n {
                self.push(&equation(i), Vec2::ZERO);
            }
            self.back([Vec3::ZERO; 2]);
            return;
        }
        // The last two rows are left out of the band, and solved for once
        // the others are eliminated from them.
        let inner = n.saturating_sub(2);
        let [low, high] = [equation(inner), equation(inner + 1)];
        for i in 0..inner {
            let mut e = equation(i);
            let mut last = Vec2::ZERO;
            if i == 0 {
                last += Vec2::new(e.two, e.one);
                (e.one, e.two) = (0.0, 0.0);
            }
            if i == 1 {
                last.y += e.two;
                e.two = 0.0;
            }
            if i + 2 == inner {
                last.x += low.two;
            }
            if i + 1 == inner {
                last += Vec2::new(low.one, high.two);
            }
            self.push(&e, last);
        }
        let (mut a, mut b, mut c) = (low.diagonal, high.one, high.diagonal);
        let (mut y0, mut y1) = (low.b, high.b);
        for r in &self.0 {
            a -= r.last.x * r.last.x * r.d;
            b -= r.last.x * r.last.y * r.d;
            c -= r.last.y * r.last.y * r.d;
            y0 -= r.y * r.last.x;
            y1 -= r.y * r.last.y;
        }
        let f = b / a;
        let end = (y1 - y0 * f) / (c - b * f);
        let ends = [y0 / a - end * f, end];
        self.back(ends);
        self.0.extend(ends.map(|y| Row {
            y,
            ..Row::default()
        }));
    }

    /// Back up the band, a hoop's last two unknowns being `ends`.
    fn back(&mut self, ends: [Vec3; 2]) {
        let (mut one, mut two) = (Row::default(), Row::default());
        for row in self.0.iter_mut().rev() {
            row.y = row.y / row.d - one.y * one.l1 - two.y * two.l2;
            row.y -= ends[0] * row.last.x + ends[1] * row.last.y;
            (two, one) = (one, *row);
        }
    }
}

/// Three particles in a row: the angle between their two stretches is
/// `|a x₀ + b x₁ + c x₂|` while it is small.
fn bend([l0, l1]: [f32; 2]) -> [f32; 3] {
    let (a, c) = (1.0 / l0, 1.0 / l1);
    [a, -(a + c), c]
}

/// Solve one bone for a substep: its bends, linear in the positions, then
/// its stretches. `w`: the inverse masses; `h2`: the substep squared.
pub fn solve(x: &mut [Vec3], w: &[f32], rod: &Rod, h2: f32, band: &mut Band) {
    // Past a hoop's last particle comes its first.
    let around = |i: usize, n: usize| if rod.closed { i % n.max(1) } else { i };
    let v = |i: usize| {
        let i = around(i, rod.particles.len());
        rod.particles.get(i).map_or(0, |p| *p as usize)
    };
    let stretches = rod.lengths.len();
    let pair = |i: usize| {
        [i, i + 1].map(|i| {
            let l = rod.lengths.get(around(i, stretches));
            l.copied().unwrap_or(1.0)
        })
    };
    // The constraint `k` before constraint `i`, if there is one.
    let before = |i: usize, k: usize| {
        if rod.closed {
            Some((i + stretches - k) % stretches)
        } else {
            i.checked_sub(k)
        }
    };
    if rod.bending > 0.0 {
        let bends = if rod.closed {
            stretches
        } else {
            stretches.saturating_sub(1)
        };
        band.solve(bends, rod.closed, |i| {
            let [a, b, c] = bend(pair(i));
            let [p, q, r] = [v(i), v(i + 1), v(i + 2)];
            let [l0, l1] = pair(i);
            let alpha = (l0 + l1) / 2.0 / rod.bending;
            Equation {
                diagonal: a * a * w[p] + b * b * w[q] + c * c * w[r] + alpha / h2,
                one: before(i, 1).map_or(0.0, |k| {
                    let [_, middle, last] = bend(pair(k));
                    middle * a * w[p] + last * b * w[q]
                }),
                two: before(i, 2).map_or(0.0, |k| bend(pair(k))[2] * a * w[p]),
                b: -(x[p] * a + x[q] * b + x[r] * c),
            }
        });
        for (i, row) in band.0.iter().enumerate() {
            for (k, g) in bend(pair(i)).into_iter().enumerate() {
                let p = v(i + k);
                x[p] += row.y * (g * w[p]);
            }
        }
    }
    let along = |x: &[Vec3], i: usize| {
        let d = x[v(i + 1)] - x[v(i)];
        let len = d.length();
        (d / len.max(1e-9), len)
    };
    band.solve(stretches, rod.closed, |i| {
        let (n, len) = along(x, i);
        let (p, q) = (v(i), v(i + 1));
        let length = rod.lengths.get(i).copied().unwrap_or(len);
        Equation {
            diagonal: w[p] + w[q] + length / (BONE_STRETCH_N * h2),
            one: before(i, 1).map_or(0.0, |k| -along(x, k).0.dot(n) * w[p]),
            two: 0.0,
            b: Vec3::X * (length - len),
        }
    });
    // The directions are those of before any correction: a hoop's last
    // stretch ends on its first particle.
    let end = along(x, stretches.saturating_sub(1)).0;
    let mut n = along(x, 0).0;
    for (i, row) in band.0.iter().enumerate() {
        let next = if i + 2 < stretches {
            along(x, i + 1).0
        } else {
            end
        };
        let (p, q) = (v(i), v(i + 1));
        x[p] -= n * (row.y.x * w[p]);
        x[q] += n * (row.y.x * w[q]);
        n = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crooked bone, held at one end and carrying unequal weights, is
    /// back at its lengths at once, and as good as straight if very stiff.
    #[test]
    fn a_bone_is_solved_in_one_go() {
        let n = 20;
        let mut x: Vec<Vec3> = (0..n)
            .map(|i| Vec3::new(i as f32 * 0.02, 1e-4 * ((i * 7) % 5) as f32, 0.0))
            .collect();
        let w: Vec<f32> = (0..n)
            .map(|i| if i < 2 { 0.0 } else { 1e4 * (1 + i % 3) as f32 })
            .collect();
        let rod = Rod {
            particles: (0..n as u32).collect(),
            lengths: vec![0.02; n - 1],
            bending: 1e3,
            closed: false,
        };
        x[0].y = 0.0;
        x[1].y = 0.0;
        solve(&mut x, &w, &rod, 1e-6, &mut Band::default());
        for (i, p) in x.iter().enumerate() {
            let at = Vec3::new(i as f32 * 0.02, 0.0, 0.0);
            assert!(p.distance(at) < 2e-5, "{i}: {p}");
        }
    }

    /// A hoop of unequal stretches and weights, knocked out of round and out
    /// of its plane, is back at its lengths at once, its centre of mass
    /// where it was.
    #[test]
    fn a_hoop_is_solved_in_one_go() {
        let n = 40;
        let angle = |i: usize| (i as f32 + 0.3 * (i % 2) as f32) * std::f32::consts::TAU / n as f32;
        let round = |i: usize| Vec3::new(angle(i).cos(), 0.0, angle(i).sin()) * 0.5;
        let lengths = (0..n).map(|i| round(i).distance(round((i + 1) % n)));
        let rod = Rod {
            particles: (0..n as u32).collect(),
            lengths: lengths.collect(),
            bending: 0.1,
            closed: true,
        };
        let w: Vec<f32> = (0..n).map(|i| 1e4 * (1 + i % 3) as f32).collect();
        let mut x: Vec<Vec3> = (0..n)
            .map(|i| round(i) + Vec3::new(0.0, 5e-4, 3e-4) * ((i * 7) % 5) as f32)
            .collect();
        let centre = |x: &[Vec3]| {
            let sum: Vec3 = x.iter().zip(&w).map(|(x, w)| *x / *w).sum();
            sum / w.iter().map(|w| 1.0 / w).sum::<f32>()
        };
        let was = centre(&x);
        solve(&mut x, &w, &rod, 1e-7, &mut Band::default());
        assert!(centre(&x).distance(was) < 1e-6);
        for (i, l) in rod.lengths.iter().enumerate() {
            let now = x[i].distance(x[(i + 1) % n]);
            assert!((now - l).abs() < 2e-5, "{i}: {now} for {l}");
        }
    }
}
