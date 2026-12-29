//! Straps (spec 69): a four-sided piece sewn by its two short ends to two
//! other pieces, and nowhere else, starts along a taut tape over the body
//! between its two seams, whoever drew it; one placed around an arm, over
//! that arm below the shoulder (spec 82).

use std::collections::BTreeMap;

use glam::{DVec2, Vec3};
use r3d_core::{Around, EdgeCurve, PanelId, Project, SeamId, SeamSide};

use super::Form;
use crate::fit::{Over, path_length, tape_out, tape_over};

/// How far off the body a strap starts (m).
const OFF_BODY_M: f32 = 0.003;
/// How high a tape may pass (of the body's height): over the shoulders,
/// which reach 0.86 beside an adult's neck and less on a child, not across
/// the neck, where the plane goes up to the top of the head.
const CEILING: f32 = 0.875;
/// How far above the level the way out over an arm rises (degrees): square
/// to an arm hanging a little away from the body.
const OVER_ARM_DEG: f32 = 30.0;
/// Cells across a strap at least, however narrow.
pub(super) const CELLS_ACROSS: usize = 2;

/// A strap recognised from its outline and its seams.
#[derive(Debug, Clone)]
pub(crate) struct Strap {
    /// The contour index of its first end; the other is two edges on.
    pub first: usize,
    /// Each end's seam, and the side it is sewn to.
    pub ends: [(SeamId, SeamSide); 2],
    /// The middles of its two ends on the pattern (mm).
    pub middles: [DVec2; 2],
    /// How wide its two ends are (mm).
    pub widths: [f64; 2],
    /// What it is placed around.
    pub around: Around,
}

impl Strap {
    /// Piece `id` as a strap; none when it is not one.
    pub fn of(project: &Project, id: PanelId) -> Option<Self> {
        let panel = project.panel(id)?;
        let whole = !panel.follows_another() && panel.symmetry.is_none() && panel.holes.is_empty();
        let [e0, e1, e2, e3] = panel.contour.as_slice() else {
            return None;
        };
        let edges = [*e0, *e1, *e2, *e3];
        let straight = edges
            .iter()
            .all(|e| project.edge(*e).is_some_and(|e| e.curve == EdgeCurve::Line));
        if !whole || !straight {
            return None;
        }
        // Every seam on it: one on the whole of each end.
        let mut sewn: BTreeMap<usize, (SeamId, SeamSide)> = BTreeMap::new();
        for (seam, s) in project.seams() {
            for (mine, other) in [(&s.a, &s.b), (&s.b, &s.a)] {
                if project.side_panel(mine) != Some(id) {
                    continue;
                }
                let k = edges.iter().position(|e| mine.whole_edge() == Some(*e))?;
                if project.side_panel(other)? == id
                    || sewn.insert(k, (*seam, other.clone())).is_some()
                {
                    return None;
                }
            }
        }
        let (first, a) = sewn.pop_first()?;
        let (second, b) = sewn.pop_first()?;
        if !sewn.is_empty()
            || second != first + 2
            || project.side_panel(&a.1) == project.side_panel(&b.1)
        {
            return None;
        }
        let at = |k: usize| {
            let e = project.edge(*edges.get(k)?)?;
            Some((project.point(e.start)?.pos, project.point(e.end)?.pos))
        };
        let ((a0, a1), (b0, b1)) = (at(first)?, at(second)?);
        let middles = [a0.midpoint(a1), b0.midpoint(b1)];
        let widths = [a0.distance(a1), b0.distance(b1)];
        let long = middles[0].distance(middles[1]);
        widths.iter().all(|w| *w < long).then_some(Self {
            first,
            ends: [a, b],
            middles,
            widths,
            around: panel.placement.map(|p| p.around).unwrap_or_default(),
        })
    }

    /// Its middle line, from its first end to the other (mm).
    fn axis(&self) -> DVec2 {
        self.middles[1] - self.middles[0]
    }

    /// Its middle line cut about every `step` (mm), when it is too narrow
    /// for the mesh to have a vertex between its sides otherwise.
    pub(super) fn middle_line(&self, step: f64) -> Option<Vec<DVec2>> {
        let widest = self.widths[0].max(self.widths[1]);
        if widest >= CELLS_ACROSS as f64 * step {
            return None;
        }
        let n = ((self.axis().length() / step).ceil() as usize).max(1);
        Some(
            (0..=n)
                .map(|k| self.middles[0].lerp(self.middles[1], k as f64 / n as f64))
                .collect(),
        )
    }

    /// Where points `rest` of its pattern (mm) start, its ends' middles
    /// being sewn at `at` (m): along the tape, its right side out, off
    /// the body.
    pub(super) fn starts(&self, form: Option<&Form>, at: [Vec3; 2], rest: &[DVec2]) -> Vec<Vec3> {
        let over = tape(form, at, self.around);
        let axis = self.axis();
        let long = axis.length();
        let (along, right) = (axis / long, -(axis / long).perp());
        let total = path_length(&over.path);
        rest.iter()
            .map(|p| {
                let d = *p - self.middles[0];
                let share = (d.dot(along) / long).clamp(0.0, 1.0) as f32;
                let (on, tangent) = point_on(&over.path, share * total);
                let out = over.across.cross(tangent);
                let across = over.across * (d.dot(right) / 1000.0) as f32;
                lifted(form, on + across + out * OFF_BODY_M)
            })
            .collect()
    }
}

/// A taut tape over the body between two points of the start pose (m):
/// over the shoulder, or `around` an arm over that arm.
pub(crate) fn tape(form: Option<&Form>, ends: [Vec3; 2], around: Around) -> Over {
    let body = form.map(|f| (f.positions.as_slice(), f.triangles.as_slice()));
    if let Some(up) = out_of_arm(around) {
        return tape_out(body, ends, up);
    }
    let [p, q] = ends;
    let ceiling = form.map_or(f32::INFINITY, |f| {
        CEILING * f.positions.iter().map(|p| p.y).fold(0.0, f32::max)
    });
    tape_over(body, p, q, ceiling)
}

/// The way a band goes out over an arm held as a drape starts, away from
/// the body; none for what is not an arm.
pub(crate) fn out_of_arm(around: Around) -> Option<Vec3> {
    let side = match around {
        Around::LeftArm => 1.0,
        Around::RightArm => -1.0,
        _ => return None,
    };
    let (sin, cos) = OVER_ARM_DEG.to_radians().sin_cos();
    Some(Vec3::new(side * cos, sin, 0.0))
}

/// `p`, moved out of the body when nearer than a strap starts.
fn lifted(form: Option<&Form>, p: Vec3) -> Vec3 {
    match form.and_then(|f| f.collider.sample(p)) {
        Some(c) if c.distance < OFF_BODY_M => p + c.normal * (OFF_BODY_M - c.distance),
        _ => p,
    }
}

/// The point `s` along `path` (m) and the direction there.
fn point_on(path: &[Vec3], s: f32) -> (Vec3, Vec3) {
    let mut left = s;
    let mut last = (path.first().copied().unwrap_or_default(), Vec3::Y);
    for w in path.windows(2) {
        if let [a, b] = w {
            let long = a.distance(*b);
            if long <= 0.0 {
                continue;
            }
            let dir = (*b - *a) / long;
            if left <= long {
                return (*a + dir * left, dir);
            }
            left -= long;
            last = (*b, dir);
        }
    }
    last
}
