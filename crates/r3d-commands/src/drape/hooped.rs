//! Pieces a hoop runs through (spec 88) start where the hoops hold them:
//! each hoop a level circle as long as its channel, the cloth drawn
//! straight from one to the next.
//!
//! Wrapped as any piece around the body, a gore hung its whole slant down
//! instead of along a cone and its hem, cut along an arc, was read too
//! narrow: the start pose was stretched, snapped shut in the first frame
//! and dragged the waistband down the hips, where friction kept it.

use glam::DVec2;
use r3d_core::seam::polyline_length;
use r3d_core::{HoopMaterial, PanelId, Project};
use std::f64::consts::TAU;

/// A line across the piece, at the top or along a hoop, and the circle it
/// starts on.
#[derive(Debug)]
struct Level {
    /// From left to right (mm).
    line: Vec<DVec2>,
    /// The circle's radius (m).
    radius: f64,
    /// How far under the top it is (m).
    drop: f64,
}

impl Level {
    /// How high the line is at `x` (mm), its ends carried on level.
    fn height(&self, x: f64) -> f64 {
        let (Some(first), Some(last)) = (self.line.first(), self.line.last()) else {
            return 0.0;
        };
        if x <= first.x {
            return first.y;
        }
        let on = self.line.windows(2).find_map(|w| match w {
            [a, b] if x <= b.x => Some(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x).max(1e-9)),
            _ => None,
        });
        on.unwrap_or(last.y)
    }

    /// Its ends' abscissas (mm).
    fn ends(&self) -> [f64; 2] {
        [self.line.first(), self.line.last()].map(|p| p.map_or(0.0, |p| p.x))
    }
}

/// Where a piece through which hoops run starts.
#[derive(Debug)]
pub struct Hooped {
    /// From the top down.
    levels: Vec<Level>,
    /// The part of the turn the piece takes (radians).
    turn: f64,
}

/// A point of the start: how far under the piece's top (m), at what angle
/// from its middle and how far out.
#[derive(Debug, Clone, Copy)]
pub struct At {
    pub drop: f32,
    pub angle: f32,
    pub radius: f32,
}

impl Hooped {
    /// The start of `panel`, if hoops that close cross it, its outline being
    /// `boundary` (mm).
    pub fn of(project: &Project, panel: PanelId, boundary: &[DVec2]) -> Option<Self> {
        let mut share = 0.0;
        let mut lines: Vec<(Vec<DVec2>, f64)> = Vec::new();
        // A tape is limp: it holds nothing open.
        let steel = project.hoops().map(|(_, h)| h);
        for hoop in steel.filter(|h| h.material == HoopMaterial::Steel) {
            if project.ring_of(&hoop.sides).is_none() {
                continue;
            }
            let round = project.hoop_length(hoop);
            for side in &hoop.sides {
                if project.side_panel(side) != Some(panel) || round <= 0.0 {
                    continue;
                }
                let line = rightward(project.side_polyline(side)?);
                share = polyline_length(&line) / round;
                lines.push((line, round / TAU / 1000.0));
            }
        }
        let highest = |line: &[DVec2]| line.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        lines.sort_by(|(a, _), (b, _)| highest(b).total_cmp(&highest(a)));
        let top = top_of(boundary, &lines.first()?.0)?;
        let radius = polyline_length(&top) / share.max(1e-6) / TAU / 1000.0;
        lines.insert(0, (top, radius));
        let mut levels: Vec<Level> = Vec::new();
        for (line, radius) in lines {
            let mut level = Level {
                line,
                radius,
                drop: 0.0,
            };
            if let Some(above) = levels.last() {
                let [a, b] = above.ends();
                let middle = (a + b) / 2.0;
                let slant = (above.height(middle) - level.height(middle)) / 1000.0;
                let out = radius - above.radius;
                level.drop = above.drop + (slant * slant - out * out).max(0.0).sqrt();
            }
            levels.push(level);
        }
        Some(Self {
            levels,
            turn: share * TAU,
        })
    }

    /// Where the pattern's point `v` (mm) starts.
    pub fn at(&self, v: DVec2) -> Option<At> {
        let first = self.levels.first()?;
        let under = self.levels.iter().position(|l| l.height(v.x) <= v.y);
        let (a, b, f) = match under {
            Some(0) => (first, first, 0.0),
            Some(k) => {
                let (a, b) = (self.levels.get(k - 1)?, self.levels.get(k)?);
                let (high, low) = (a.height(v.x), b.height(v.x));
                (a, b, (high - v.y) / (high - low).max(1e-9))
            }
            None => (self.levels.last()?, self.levels.last()?, 0.0),
        };
        let mix = |p: f64, q: f64| p + (q - p) * f;
        let (left, right) = (mix(a.ends()[0], b.ends()[0]), mix(a.ends()[1], b.ends()[1]));
        let across = (v.x - (left + right) / 2.0) / (right - left).max(1e-9);
        // Under the lowest hoop the cloth hangs straight down.
        let hanging = if under.is_none() {
            (b.height(v.x) - v.y) / 1000.0
        } else {
            0.0
        };
        Some(At {
            drop: (mix(a.drop, b.drop) + hanging) as f32,
            angle: (across * self.turn) as f32,
            radius: mix(a.radius, b.radius) as f32,
        })
    }
}

/// `line` from left to right.
fn rightward(mut line: Vec<DVec2>) -> Vec<DVec2> {
    if line
        .first()
        .zip(line.last())
        .is_some_and(|(a, b)| b.x < a.x)
    {
        line.reverse();
    }
    line
}

/// The outline's top, from corner to corner: the part of it between its
/// highest points on each side of the middle of `hoop`.
fn top_of(boundary: &[DVec2], hoop: &[DVec2]) -> Option<Vec<DVec2>> {
    let middle = (hoop.first()?.x + hoop.last()?.x) / 2.0;
    let highest = |left: bool| {
        let side = boundary.iter().enumerate();
        side.filter(|(_, p)| (p.x < middle) == left)
            .max_by(|(_, a), (_, b)| a.y.total_cmp(&b.y))
            .map(|(i, _)| i)
    };
    let (left, right) = (highest(true)?, highest(false)?);
    // The outline is counter-clockwise: its top runs from right to left.
    let n = boundary.len();
    let count = (left + n - right) % n;
    let top = (0..=count).filter_map(|k| boundary.get((right + k) % n));
    Some(rightward(top.copied().collect()))
}
