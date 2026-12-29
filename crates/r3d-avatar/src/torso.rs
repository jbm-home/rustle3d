//! The torso as a fitted bodice lies on it (docs/specs/82): horizontal
//! sections under a tape (convex hulls), the left half of each walked from
//! the centre front to the centre back. Our own method.

use r3d_geom::DVec2;

use crate::fit::{Fit, fitted_body, upper_body};
use crate::measure::{fold_height, torso_hull};
use crate::model::BodyModel;

/// Sections are taken this far apart (m).
const STEP_M: f64 = 0.005;

/// Half a section: from the centre front round the left side (x > 0) to
/// the centre back, as (x, z) in metres.
#[derive(Debug, Clone)]
pub struct Half(Vec<DVec2>);

impl Half {
    /// The left half of `hull`, kept within `widest` of the median plane.
    fn of(hull: &[DVec2], widest: f64) -> Option<Half> {
        // Cut the hull along the median plane, both cuts kept.
        let mut half: Vec<DVec2> = Vec::new();
        for (a, b) in hull.iter().zip(hull.iter().cycle().skip(1)) {
            if a.x >= 0.0 {
                half.push(*a);
            }
            if (a.x >= 0.0) != (b.x >= 0.0) {
                half.push(a.lerp(*b, a.x / (a.x - b.x)));
            }
        }
        // From the front cut to the back one.
        let front = half
            .iter()
            .enumerate()
            .filter(|(_, p)| p.x.abs() < 1e-9)
            .max_by(|(_, a), (_, b)| a.y.total_cmp(&b.y))?
            .0;
        half.rotate_left(front);
        if half.get(1).is_some_and(|p| p.x.abs() < 1e-9) {
            // Walked the other way round.
            half.rotate_left(1);
            half.reverse();
        }
        for p in &mut half {
            p.x = p.x.min(widest);
        }
        (half.len() > 2).then_some(Half(half))
    }

    /// The point where the half section first is `enough` along.
    fn first(&self, enough: impl Fn(DVec2) -> f64) -> Option<f64> {
        let mut s = 0.0;
        for w in self.0.windows(2) {
            let &[a, b] = w else { continue };
            let (fa, fb) = (enough(a), enough(b));
            if fa < 0.0 && fb >= 0.0 {
                return Some(s + a.distance(b) * fa / (fa - fb));
            }
            s += a.distance(b);
        }
        None
    }

    fn length(&self) -> f64 {
        self.0
            .windows(2)
            .map(|w| match w {
                [a, b] => a.distance(*b),
                _ => 0.0,
            })
            .sum()
    }

    /// The point `s` along.
    fn at(&self, s: f64) -> DVec2 {
        let mut left = s.max(0.0);
        for w in self.0.windows(2) {
            let &[a, b] = w else { continue };
            let l = a.distance(b);
            if left <= l && l > 0.0 {
                return a.lerp(b, left / l);
            }
            left -= l;
        }
        self.0.last().copied().unwrap_or(DVec2::ZERO)
    }
}

/// A line down the bodice, as it crosses a section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line {
    CentreFront,
    /// `x` metres from the median plane, on the front.
    Front(f64),
    /// Halfway from the front to the back.
    Side,
    /// `x` metres from the median plane, on the back.
    Back(f64),
    CentreBack,
}

/// A body's torso and the heights a bodice is drafted from (m).
#[derive(Debug, Clone)]
pub struct Torso {
    from: f64,
    sections: Vec<Half>,
    /// The middle of the waist's depth: the side seam's plane.
    side_z: f64,
    pub apex_x: f64,
    pub apex_y: f64,
    /// Under the breasts.
    pub fold_y: f64,
    pub waist_y: f64,
    /// Where the arms part from the torso.
    pub armpit_y: f64,
}

impl Torso {
    /// The torso of `fit`'s body from `below` metres under its waist to
    /// `above` metres over its bust's apex.
    pub fn new(model: &BodyModel, fit: &Fit, below: f64, above: f64) -> Option<Torso> {
        let body = fitted_body(model, fit);
        let (p, t) = (&body.positions, model.triangles());
        let apex = p.get(*model.landmarks().bust.first()? as usize)?.as_dvec3();
        let height = p.iter().map(|p| p.y).fold(0.0, f32::max);
        let fold_y = f64::from(fold_height(p, t, apex.y as f32, height));
        let armpit_y = f64::from(upper_body(model, fit)?.armpit_cm) / 100.0;
        let waist_y = f64::from(fit.achieved.waist_height_cm) / 100.0;
        let hull = |y: f64| torso_hull(p, t, y as f32, 0.0);
        let widest = |h: &[DVec2]| h.iter().map(|p| p.x).fold(0.0, f64::max);
        // Above the armpits the arms are in the section: cut off there.
        let clear = armpit_y - STEP_M;
        let chest = widest(&hull(clear)?);
        let from = waist_y - below - STEP_M;
        let count = ((apex.y + above + STEP_M - from) / STEP_M).ceil() as usize;
        let sections = (0..=count)
            .map(|k| {
                let y = from + STEP_M * k as f64;
                Half::of(&hull(y)?, if y > clear { chest } else { f64::MAX })
            })
            .collect::<Option<Vec<_>>>()?;
        let waist = Half::of(&hull(waist_y)?, f64::MAX)?;
        let side_z = (waist.0.first()?.y + waist.0.last()?.y) / 2.0;
        Some(Torso {
            from,
            sections,
            side_z,
            apex_x: apex.x.abs(),
            apex_y: apex.y,
            fold_y,
            waist_y,
            armpit_y,
        })
    }

    fn section(&self, y: f64) -> Option<&Half> {
        let k = ((y - self.from) / STEP_M).round().max(0.0) as usize;
        self.sections
            .get(k.min(self.sections.len().checked_sub(1)?))
    }

    /// Where `line` crosses the section at `y`, as the share of the half
    /// section from the centre front.
    pub fn share(&self, y: f64, line: Line) -> Option<f64> {
        let half = self.section(y)?;
        let whole = half.length();
        let s = match line {
            Line::CentreFront => 0.0,
            Line::Front(x) => half.first(|p| p.x - x)?,
            Line::Side => half.first(|p| self.side_z - p.y)?,
            Line::Back(x) => half.first(|p| if p.y < self.side_z { x - p.x } else { -1.0 })?,
            Line::CentreBack => whole,
        };
        Some(s / whole)
    }

    /// The point (m) at height `y`, `share` of the way round from the
    /// centre front to the centre back: between two sections, in between.
    pub fn at(&self, y: f64, share: f64) -> Option<glam::DVec3> {
        let k = ((y - self.from) / STEP_M).max(0.0);
        let (lo, t) = (k.floor() as usize, k.fract());
        let last = self.sections.len().checked_sub(1)?;
        let of = |i: usize| {
            let half = self.sections.get(i.min(last))?;
            Some(half.at(share * half.length()))
        };
        let q = of(lo)?.lerp(of(lo + 1)?, t);
        Some(glam::DVec3::new(q.x, y, q.y))
    }

    /// The girth (m) at height `y`.
    pub fn girth(&self, y: f64) -> Option<f64> {
        Some(2.0 * self.section(y)?.length())
    }
}
