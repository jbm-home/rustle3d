//! Bones: straight strips that keep their length and resist bending
//! (docs/physics.md, "Bones"). A bone's constraints are solved all at once,
//! by elimination along its particles, after C. Deul, T. Kugelstadt,
//! M. Weiler, J. Bender, "Direct Position-Based Solver for Stiff Rods"
//! (Computer Graphics Forum 37(6), 2018): one after the other, once a
//! substep, they leave it ten times too soft.

use glam::Vec3;

/// How hard a bone is to stretch, E·A (N): a hard plastic strip's of
/// 6 × 1 mm. A steel one's, forty times that, changes nothing to see and is
/// beyond single precision.
pub const BONE_STRETCH_N: f32 = 1.5e4;

/// A bone's particles, in order along it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rod {
    pub particles: Vec<u32>,
    /// From each particle to the next on the pattern (m).
    pub lengths: Vec<f32>,
    /// E·I (N·m²).
    pub bending: f32,
}

/// A row of a banded system `L D Lᵀ λ = b` while it is eliminated: the
/// pivot, the factors on the two rows before, and the right-hand side,
/// then the solution.
#[derive(Debug, Clone, Copy, Default)]
struct Row {
    d: f32,
    l1: f32,
    l2: f32,
    y: Vec3,
}

/// A symmetric system with two bands under its diagonal, one row per
/// constraint.
#[derive(Debug, Default)]
pub struct Band(Vec<Row>);

impl Band {
    fn clear(&mut self) {
        self.0.clear();
    }

    fn row(&self, i: Option<usize>) -> Row {
        i.and_then(|i| self.0.get(i)).copied().unwrap_or(Row {
            d: 1.0,
            ..Row::default()
        })
    }

    /// Add the next row: its diagonal, what is `one` and `two` rows before
    /// it, and its right-hand side.
    fn push(&mut self, diagonal: f32, one: f32, two: f32, b: Vec3) {
        let n = self.0.len();
        let (r1, r2) = (self.row(n.checked_sub(1)), self.row(n.checked_sub(2)));
        let l2 = two / r2.d;
        let l1 = (one - l2 * r2.d * r1.l1) / r1.d;
        self.0.push(Row {
            d: diagonal - l1 * l1 * r1.d - l2 * l2 * r2.d,
            l1,
            l2,
            y: b - r1.y * l1 - r2.y * l2,
        });
    }

    /// Solve: each row's `y` becomes its unknown.
    fn solve(&mut self) {
        let (mut one, mut two) = (Row::default(), Row::default());
        for row in self.0.iter_mut().rev() {
            row.y = row.y / row.d - one.y * one.l1 - two.y * two.l2;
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
    let v = |i: usize| rod.particles.get(i).map_or(0, |p| *p as usize);
    let stretches = rod.lengths.len();
    let pair = |i: usize| match rod.lengths.get(i..i + 2) {
        Some(&[a, b]) => [a, b],
        _ => [1.0; 2],
    };
    if rod.bending > 0.0 {
        band.clear();
        let bends = stretches.saturating_sub(1);
        for i in 0..bends {
            let [a, b, c] = bend(pair(i));
            let [p, q, r] = [v(i), v(i + 1), v(i + 2)];
            let [l0, l1] = pair(i);
            let alpha = (l0 + l1) / 2.0 / rod.bending;
            let diagonal = a * a * w[p] + b * b * w[q] + c * c * w[r] + alpha / h2;
            let one = i.checked_sub(1).map_or(0.0, |k| {
                let [_, before, last] = bend(pair(k));
                before * a * w[p] + last * b * w[q]
            });
            let two = i
                .checked_sub(2)
                .map_or(0.0, |k| bend(pair(k))[2] * a * w[p]);
            band.push(diagonal, one, two, -(x[p] * a + x[q] * b + x[r] * c));
        }
        band.solve();
        for (i, row) in band.0.iter().enumerate() {
            for (k, g) in bend(pair(i)).into_iter().enumerate() {
                let p = v(i + k);
                x[p] += row.y * (g * w[p]);
            }
        }
    }
    band.clear();
    let along = |x: &[Vec3], i: usize| {
        let d = x[v(i + 1)] - x[v(i)];
        let len = d.length();
        (d / len.max(1e-9), len)
    };
    let mut before = Vec3::ZERO;
    for (i, length) in rod.lengths.iter().enumerate() {
        let (n, len) = along(x, i);
        let (p, q) = (v(i), v(i + 1));
        let one = -before.dot(n) * w[p];
        let diagonal = w[p] + w[q] + length / (BONE_STRETCH_N * h2);
        band.push(diagonal, one, 0.0, Vec3::X * (length - len));
        before = n;
    }
    band.solve();
    // The directions are those of before any correction.
    let mut n = along(x, 0).0;
    for (i, row) in band.0.iter().enumerate() {
        let next = (i + 1 < stretches).then(|| along(x, i + 1).0);
        let (p, q) = (v(i), v(i + 1));
        x[p] -= n * (row.y.x * w[p]);
        x[q] += n * (row.y.x * w[q]);
        n = next.unwrap_or(n);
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
        };
        x[0].y = 0.0;
        x[1].y = 0.0;
        solve(&mut x, &w, &rod, 1e-6, &mut Band::default());
        for (i, p) in x.iter().enumerate() {
            let at = Vec3::new(i as f32 * 0.02, 0.0, 0.0);
            assert!(p.distance(at) < 2e-5, "{i}: {p}");
        }
    }
}
