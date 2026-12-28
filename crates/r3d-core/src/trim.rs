//! Trims: buttons and zippers (`docs/specs/26-trims.md`). Both are
//! closures: a button through its buttonhole holds two points of the
//! garment together; a zipper joins two stretches of outline from its
//! bottom stop up to its slider. Open, they hold nothing.

use glam::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::PanelId;
use crate::model::{Project, SeamSide};

/// A buttonhole is this much longer than its button is wide (mm): room
/// for the button's thickness (general sewing practice).
pub const BUTTONHOLE_EXTRA_MM: f64 = 3.0;

/// A button sewn on a piece and the buttonhole it goes through: a closure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    /// The piece the button is sewn on.
    pub panel: PanelId,
    /// Where it is sewn (mm, board coordinates).
    pub at: DVec2,
    /// Its diameter (mm, > 0).
    pub diameter_mm: f64,
    pub hole: Buttonhole,
    /// Buttoned: the button point and the buttonhole's end are held
    /// together in the drape.
    pub closed: bool,
}

/// Where a button goes through: a slit on a piece (usually the one that
/// overlaps the button's).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buttonhole {
    pub panel: PanelId,
    /// The slit's end where the button sits once buttoned (mm, board
    /// coordinates): on a front, the end nearest the edge.
    pub at: DVec2,
    /// Direction of the slit from `at` (degrees from the board's +X).
    pub angle_deg: f64,
}

impl Button {
    /// The buttonhole's slit on the pattern: from where the button sits to
    /// the other end, the button's diameter plus [`BUTTONHOLE_EXTRA_MM`].
    pub fn slit(&self) -> [DVec2; 2] {
        let dir = DVec2::from_angle(self.hole.angle_deg.to_radians());
        let len = self.diameter_mm + BUTTONHOLE_EXTRA_MM;
        [self.hole.at, self.hole.at + dir * len]
    }
}

/// Where a zipper's two sides cross seams this close to each other along
/// it, the seams meet at it (mm): the sides are eased between crossings.
pub const SEAMS_MEET_MM: f64 = 10.0;
/// Seams farther apart than this along a zipper are not one line across it
/// (a yoke's on one side, the waist's on the other; mm).
const SEAMS_APART_MM: f64 = 50.0;

/// A zipper joining two runs of outline (or internal lines), point for
/// point along their lengths like a seam, from their starts (the bottom
/// stop) up to the slider; open above it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Zipper {
    /// A side: one or more stretches from the bottom stop up, each starting
    /// where the one before ends, on the same piece or across a seam, which
    /// stays sewn.
    pub a: Vec<SeamSide>,
    pub b: Vec<SeamSide>,
    /// How much of it is open, from its top end down to the slider (mm,
    /// ≥ 0). 0: closed; its length or more: open all the way. Measured
    /// from the top so a closed zipper stays closed when its sides change
    /// length.
    pub open_mm: f64,
}

impl Zipper {
    /// Its stretches, side `a`'s then side `b`'s.
    pub fn stretches(&self) -> impl Iterator<Item = &SeamSide> {
        self.a.iter().chain(&self.b)
    }

    pub(crate) fn stretches_mut(&mut self) -> impl Iterator<Item = &mut SeamSide> {
        self.a.iter_mut().chain(&mut self.b)
    }

    /// The stretches that face each other, when both sides have as many.
    pub fn facing(&self) -> impl Iterator<Item = (&SeamSide, &SeamSide)> {
        let as_many = self.a.len() == self.b.len();
        self.a.iter().zip(&self.b).filter(move |_| as_many)
    }
}

/// Seams that meet at a zipper, one on each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZipperCrossing {
    /// Where side `a` crosses, from the bottom stop (mm).
    pub a_mm: f64,
    pub b_mm: f64,
    /// The stretch of each side that starts there.
    starts: [usize; 2],
}

impl ZipperCrossing {
    /// How far apart the two seams are along the zipper (mm).
    pub fn apart_mm(&self) -> f64 {
        (self.a_mm - self.b_mm).abs()
    }
}

impl Project {
    /// The length of a run of stretches (mm).
    pub fn run_length(&self, run: &[SeamSide]) -> Option<f64> {
        run.iter().map(|s| self.side_length(s)).sum()
    }

    /// A zipper's length: its shorter side's (mm).
    pub fn zipper_length(&self, z: &Zipper) -> Option<f64> {
        Some(self.run_length(&z.a)?.min(self.run_length(&z.b)?))
    }

    /// Where a run crosses seams: the stretch that starts there, and how
    /// far along the run (mm).
    pub fn run_crossings(&self, run: &[SeamSide]) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        let mut along = 0.0;
        for (k, w) in run.windows(2).enumerate() {
            let [before, after] = w else { continue };
            along += self.side_length(before).unwrap_or_default();
            let [end, start] = [self.walk_end(before), self.walk_start(after)];
            if end.is_some() && start.is_some() && end != start {
                out.push((k + 1, along));
            }
        }
        out
    }

    /// The seams that meet at a zipper, from its bottom stop: each one the
    /// side that crosses fewer does, with the nearest on the other side.
    pub fn zipper_crossings(&self, z: &Zipper) -> Vec<ZipperCrossing> {
        let (a, b) = (self.run_crossings(&z.a), self.run_crossings(&z.b));
        let swapped = a.len() > b.len();
        let (few, many) = if swapped { (b, a) } else { (a, b) };
        let mut left = many.as_slice();
        let mut out = Vec::new();
        for (k, (start, at)) in few.iter().enumerate() {
            // One is left for each of the seams further up.
            let open = left.len().saturating_sub(few.len() - k - 1);
            let nearest = left
                .iter()
                .take(open)
                .enumerate()
                .min_by(|(_, x), (_, y)| (x.1 - at).abs().total_cmp(&(y.1 - at).abs()));
            let Some((n, (other, there))) = nearest else {
                break;
            };
            left = left.get(n + 1..).unwrap_or_default();
            if (there - at).abs() > SEAMS_APART_MM {
                continue;
            }
            out.push(if swapped {
                ZipperCrossing {
                    a_mm: *there,
                    b_mm: *at,
                    starts: [*other, *start],
                }
            } else {
                ZipperCrossing {
                    a_mm: *at,
                    b_mm: *there,
                    starts: [*start, *other],
                }
            });
        }
        out
    }

    /// A zipper in sections, each joined along its length like a seam: its
    /// sides cut where the seams they cross meet ([`SEAMS_MEET_MM`]).
    pub fn zipper_sections<'a>(&self, z: &'a Zipper) -> Vec<[&'a [SeamSide]; 2]> {
        let mut out = Vec::new();
        let mut from = [0, 0];
        let ends = [z.a.len(), z.b.len()];
        let meets = self
            .zipper_crossings(z)
            .into_iter()
            .filter(|c| c.apart_mm() <= SEAMS_MEET_MM)
            .map(|c| c.starts);
        for to in meets.chain([ends]) {
            let ([a0, b0], [a1, b1]) = (from, to);
            if let (Some(a), Some(b)) = (z.a.get(a0..a1), z.b.get(b0..b1)) {
                out.push([a, b]);
            }
            from = to;
        }
        out
    }

    /// The share of a zipper that is closed, from its bottom stop (0–1).
    pub fn zipper_closed(&self, z: &Zipper) -> f64 {
        match self.zipper_length(z) {
            Some(len) if len > 0.0 => (1.0 - z.open_mm / len).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slit_runs_from_the_button_end() {
        let b = Button {
            panel: PanelId::from_raw(1),
            at: DVec2::ZERO,
            diameter_mm: 11.0,
            hole: Buttonhole {
                panel: PanelId::from_raw(2),
                at: DVec2::new(10.0, 20.0),
                angle_deg: 90.0,
            },
            closed: true,
        };
        let [a, z] = b.slit();
        assert_eq!(a, DVec2::new(10.0, 20.0));
        assert!((z - DVec2::new(10.0, 34.0)).length() < 1e-9);
    }
}
