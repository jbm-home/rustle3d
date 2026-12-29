//! Hair under a hat (spec 80). A hat presses the hair it covers: above its
//! line every lock is drawn closer to the skull, the thicker the more, and
//! the cloth meets a smooth surface around that pressed hair. Both come
//! from the same measure of the head and its hair, so no lock shows
//! through the hat.

use glam::Vec3;

use crate::pack::Look;

/// Directions around the head's middle: rows from straight down to
/// straight up, columns around.
const ROWS: usize = 18;
const COLUMNS: usize = 36;
/// Pressed hair never gets this thick (over the head's width: 16 mm on an
/// adult); thin hair hardly changes.
const PRESSED: f32 = 0.095;
/// The surface the cloth meets is this far over the hair (likewise).
const OVER: f32 = 0.012;
/// The middle of the head, up from between the temples, and how far a hat
/// leans back from the head's own axis (rad).
const MIDDLE: f32 = 0.24;
const TILT: f32 = 0.3;
/// Hair is pressed from the hat's line up, less and less down to the
/// lowest point under it (over the head's width, from the middle).
const LINE: f32 = -0.1;
const LOWEST: f32 = -0.4;

type Grid = [[f32; COLUMNS]; ROWS];

/// A head and the hair on it.
pub(crate) struct Covered {
    middle: Vec3,
    /// Across, up as the hat leans, and to the front.
    axes: [Vec3; 3],
    width: f32,
    skull: Grid,
    hair: Grid,
}

impl Covered {
    /// The head of `body` with `hair` on it (points of its surface).
    pub fn new(body: &[Vec3], look: &Look, hair: &[Vec3]) -> Option<Self> {
        let (width, [x, y, z]) = look.head_frame(body)?;
        let [l, r, _] = look.head.map(|i| body.get(i as usize).copied());
        let up = y * TILT.cos() - z * TILT.sin();
        let mut covered = Self {
            middle: (l? + r?) * 0.5 + y * MIDDLE * width,
            axes: [x, up, x.cross(up)],
            width,
            skull: [[0.0; COLUMNS]; ROWS],
            hair: [[0.0; COLUMNS]; ROWS],
        };
        // Nothing else of the body is so near the middle of the head.
        let head: Vec<Vec3> = body
            .iter()
            .copied()
            .filter(|p| p.distance(covered.middle) < width && covered.up(*p) > LOWEST * width)
            .collect();
        covered.skull = covered.farthest(&head);
        covered.hair = covered.farthest(hair);
        Some(covered)
    }

    /// How far up the hat's axis `p` is from the middle (m).
    fn up(&self, p: Vec3) -> f32 {
        (p - self.middle).dot(self.axes[1])
    }

    /// The row and the column of a point, with their fractions.
    fn cell(&self, p: Vec3) -> (f32, f32) {
        let d = (p - self.middle).normalize_or(self.axes[1]);
        let [x, up, z] = self.axes.map(|a| d.dot(a));
        let row = up.clamp(-1.0, 1.0).asin() / std::f32::consts::PI + 0.5;
        let column = x.atan2(z).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        (row * ROWS as f32, column * COLUMNS as f32)
    }

    /// The farthest of `points` from the middle in each direction (m), and
    /// between those that have none; 0 far from any.
    fn farthest(&self, points: &[Vec3]) -> Grid {
        let mut grid = [[0.0f32; COLUMNS]; ROWS];
        for p in points {
            let (row, column) = self.cell(*p);
            let slot = grid
                .get_mut((row as usize).min(ROWS - 1))
                .and_then(|g| g.get_mut(column as usize % COLUMNS));
            if let Some(slot) = slot {
                *slot = slot.max(p.distance(self.middle));
            }
        }
        for _ in 0..2 {
            let from = grid;
            for (r, row) in grid.iter_mut().enumerate() {
                for (c, slot) in row.iter_mut().enumerate() {
                    let near = (r.saturating_sub(1)..=(r + 1).min(ROWS - 1))
                        .flat_map(|i| (0..3).map(move |j| (i, (c + COLUMNS + j - 1) % COLUMNS)))
                        .filter_map(|(i, j)| from.get(i)?.get(j).copied())
                        .filter(|v| *v > 0.0);
                    let (n, sum) = near.fold((0, 0.0), |(n, s), v| (n + 1, s + v));
                    *slot = if n > 0 { sum / n as f32 } else { 0.0 };
                }
            }
        }
        grid
    }

    /// What `grid` says towards `p`, between the directions around it.
    fn towards(&self, grid: &Grid, p: Vec3) -> f32 {
        let (row, column) = self.cell(p);
        let r = (row - 0.5).clamp(0.0, ROWS as f32 - 1.0);
        let c = (column - 0.5).rem_euclid(COLUMNS as f32);
        let at = |i: usize, j: usize| {
            grid.get(i.min(ROWS - 1))
                .and_then(|g| g.get(j % COLUMNS))
                .copied()
                .unwrap_or(0.0)
        };
        let (i, j) = (r as usize, c as usize);
        let low = at(i, j) * (1.0 - c.fract()) + at(i, j + 1) * c.fract();
        let high = at(i + 1, j) * (1.0 - c.fract()) + at(i + 1, j + 1) * c.fract();
        low * (1.0 - r.fract()) + high * r.fract()
    }

    /// How much of the hat's pressure there is at `p`: 1 from its line up.
    fn share(&self, p: Vec3) -> f32 {
        let t = (self.up(p) / self.width - LOWEST) / (LINE - LOWEST);
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Hair `thick` over the skull (m), under a hat.
    fn pressed(&self, thick: f32) -> f32 {
        let most = PRESSED * self.width;
        most * (1.0 - (-thick / most).exp())
    }

    /// Where a point of the hair goes under the hat.
    pub fn press(&self, p: Vec3) -> Vec3 {
        let from = p.distance(self.middle);
        let thick = from - self.towards(&self.skull, p);
        if thick <= 0.0 {
            return p;
        }
        let less = (thick - self.pressed(thick)) * self.share(p);
        p - (p - self.middle) / from * less
    }

    /// Where a point of the body goes for the cloth to meet the hair.
    pub fn swell(&self, p: Vec3) -> Vec3 {
        let from = p.distance(self.middle).max(1e-6);
        let hair = self.towards(&self.hair, p);
        let thick = hair - self.towards(&self.skull, p);
        if hair <= 0.0 || thick <= 0.0 || from > hair {
            return p;
        }
        let more = (self.pressed(thick) + OVER * self.width) * self.share(p);
        p + (p - self.middle) / from * more
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BodyModel;
    use r3d_core::Hairstyle;

    /// Above a hat's line, hair stays within what the cloth meets, but for
    /// a few locks: the surface is smooth. (The flower of one hairstyle
    /// is 8 % of its points.)
    #[test]
    fn pressed_hair_stays_under_the_surface_the_hat_meets() {
        let model = BodyModel::shared().unwrap();
        let look = model.look();
        let body = model.positions(&crate::model::BodyShape::default());
        let frame = look.head_frame(&body).unwrap();
        for style in Hairstyle::ALL {
            let Some(asset) = style.asset() else { continue };
            let hair = look.proxy(&format!("hair-{asset}")).unwrap();
            let hair = hair.place(&body, frame).unwrap();
            let covered = Covered::new(&body, look, &hair).unwrap();
            let swollen: Vec<Vec3> = body.iter().map(|p| covered.swell(*p)).collect();
            let surface = covered.farthest(&swollen);
            let above: Vec<Vec3> = hair
                .iter()
                .filter(|p| covered.up(**p) > 0.0)
                .map(|p| covered.press(*p))
                .collect();
            let out =
                |p: &&Vec3| p.distance(covered.middle) > covered.towards(&surface, **p) + 0.004;
            let count = above.iter().filter(out).count();
            assert!(
                count * 10 <= above.len(),
                "{asset}: {count} of {}",
                above.len()
            );
        }
    }
}
