//! Prints matched across seams (`docs/specs/79-matched-prints.md`): a piece
//! that follows another is shifted on the cloth so that both show the same
//! place of the print at one point of their seam. The shift is worked out
//! each time ([`Project::print_frame`]), never stored.

use std::collections::BTreeSet;

use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::id::{ButtonId, PanelId, SeamId};
use crate::model::Project;
use crate::print::{BuiltinPrint, PrintSource, UvFrame};
use crate::seam::{point_along, polyline_length};

/// Where a piece's print meets the print of the piece on the other side,
/// which it follows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum PrintMatch {
    /// At a point of the seam between them.
    Seam {
        id: SeamId,
        /// How far along the seam's side `a`, the way it is walked (mm);
        /// none: its middle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_mm: Option<f64>,
    },
    /// Where a button of one sits on the other.
    Button { id: ButtonId },
}

impl PrintMatch {
    /// The middle of a seam.
    pub fn middle(id: SeamId) -> Self {
        PrintMatch::Seam { id, at_mm: None }
    }
}

/// A place where two pieces meet: each one, and the point of its pattern
/// there (mm).
pub type Meeting = [(PanelId, DVec2); 2];

/// A piece's print following another's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Followed {
    /// The piece followed.
    pub to: PanelId,
    /// Where they meet on the piece that follows (mm).
    pub here: DVec2,
    /// The same place on the piece followed (mm).
    pub there: DVec2,
}

impl Project {
    /// Where the two pieces of `at` meet; none when it names something
    /// missing, or joins a piece to itself.
    pub fn meeting(&self, at: &PrintMatch) -> Option<Meeting> {
        let [a, b] = match at {
            PrintMatch::Seam { id, at_mm } => {
                let seam = self.seams().get(id)?;
                let sides = [&seam.a, &seam.b];
                let [Some(a), Some(b)] = sides.map(|s| self.side_polyline(s)) else {
                    return None;
                };
                let length = polyline_length(&a);
                // Sides are sewn point for point along their lengths.
                let share = match at_mm {
                    Some(mm) if length > 0.0 => (mm / length).clamp(0.0, 1.0),
                    _ => 0.5,
                };
                let on = |line: &[DVec2]| point_along(line, share * polyline_length(line)).0;
                [
                    (self.side_panel(&seam.a)?, on(&a)),
                    (self.side_panel(&seam.b)?, on(&b)),
                ]
            }
            PrintMatch::Button { id } => {
                let b = self.buttons().get(id)?;
                [(b.panel, b.at), (b.hole.panel, b.hole.at)]
            }
        };
        (a.0 != b.0).then_some([a, b])
    }

    /// The piece whose print `panel`'s follows, and where they meet: what
    /// its match says, whether its cloth has a print now or not.
    pub fn print_followed(&self, panel: PanelId) -> Option<Followed> {
        let follows = self.panel(panel)?.print.follows?;
        let [a, b] = self.meeting(&follows)?;
        let (own, other) = match panel {
            p if p == a.0 => (a, b),
            p if p == b.0 => (b, a),
            _ => return None,
        };
        (self.cloth_ref(own.0) == self.cloth_ref(other.0)).then_some(Followed {
            to: other.0,
            here: own.1,
            there: other.1,
        })
    }

    /// Whether `panel`'s print follows `other`'s, directly or through
    /// other pieces.
    pub fn print_descends(&self, panel: PanelId, other: PanelId) -> bool {
        let mut seen = BTreeSet::new();
        let mut at = panel;
        while let Some(f) = self.print_followed(at) {
            if f.to == other {
                return true;
            }
            if !seen.insert(at) {
                return false;
            }
            at = f.to;
        }
        false
    }

    /// The map from `panel`'s pattern (mm) to its print's texture
    /// coordinates: its cloth's print turned to the piece's grainline,
    /// turned by the piece (spec 25), then shifted by the piece, or as the
    /// piece it follows wants it (spec 79). `aspect` is the print image's
    /// height over its width (for a print without a height). Without a
    /// print, one unit per metre along the grain.
    pub fn print_frame(&self, panel: PanelId, aspect: f64) -> Option<UvFrame> {
        // From the piece up to the one that follows none.
        let mut chain = Vec::new();
        let mut at = panel;
        if self.cloth_of(panel).is_some_and(|c| c.print.is_some()) {
            // A project never holds a circle; were there one, stop.
            while let Some(f) = self
                .print_followed(at)
                .filter(|_| chain.len() < self.panels().len())
            {
                chain.push((at, f));
                at = f.to;
            }
        }
        let mut frame = self.own_print_frame(at, aspect)?;
        for (id, f) in chain.into_iter().rev() {
            let there = frame.uv(f.there);
            frame = self.own_print_frame(id, aspect)?.showing(there, f.here);
        }
        Some(frame)
    }

    /// How far the print is off where two pieces meet (mm): across the
    /// grain, then along it. Zero: it runs on. Stripes are never off along
    /// themselves. `aspect` as in [`Project::print_frame`]; none when the
    /// pieces are in different cloths, or in one without a print.
    pub fn print_gap(&self, meeting: &Meeting, aspect: f64) -> Option<DVec2> {
        let [a, b] = *meeting;
        let cloth = self
            .cloth_ref(a.0)
            .filter(|c| self.cloth_ref(b.0) == Some(*c))?;
        let print = self.cloth(cloth)?.print.as_ref()?;
        let uv = |(panel, p): (PanelId, DVec2)| Some(self.print_frame(panel, aspect)?.uv(p));
        let off = uv(a)? - uv(b)?;
        let off = (off - off.round()) * print.repeat_mm(aspect);
        // In the print's axes, right then up; then in the grain's.
        let up = match print.source {
            PrintSource::Builtin(BuiltinPrint::Stripes) => 0.0,
            _ => -off.y,
        };
        Some(DVec2::from_angle(print.angle_deg.to_radians()).rotate(DVec2::new(off.x, up)))
    }

    /// The points of `panel` where a print is matched, on it or on the piece
    /// that follows it (mm): marked on the patterns.
    pub fn print_marks(&self, panel: PanelId) -> Vec<DVec2> {
        if self.cloth_of(panel).is_none_or(|c| c.print.is_none()) {
            return Vec::new();
        }
        self.panels()
            .keys()
            .filter_map(|id| {
                let f = self.print_followed(*id)?;
                if *id == panel {
                    Some(f.here)
                } else {
                    (f.to == panel).then_some(f.there)
                }
            })
            .collect()
    }
}

impl UvFrame {
    /// This frame shifted so that the pattern point `p` shows `uv`, but for
    /// whole repeats: the smallest such shift from the board's origin.
    pub fn showing(&self, uv: DVec2, p: DVec2) -> UvFrame {
        // The frame's axes are square: what one repeat of each is (mm).
        let along = |axis: DVec2| axis / axis.length_squared();
        let at = DVec2::new(p.dot(self.u), p.dot(self.v)) - uv;
        let at = at - at.round();
        UvFrame {
            origin: along(self.u) * at.x + along(self.v) * at.y,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_shows_what_is_asked_by_the_smallest_shift() {
        for angle in [0.0, 30.0, 90.0, -135.0] {
            let repeat = DVec2::new(20.0, 50.0);
            let frame = UvFrame::new(angle, DVec2::new(3.0, 4.0), repeat);
            let p = DVec2::new(812.0, -377.0);
            let shown = frame.showing(DVec2::new(5.3, -2.8), p);
            let off = shown.uv(p) - DVec2::new(5.3, -2.8);
            assert!((off - off.round()).length() < 1e-9, "{angle}: {off}");
            assert_eq!((shown.u, shown.v), (frame.u, frame.v));
            // At most half a repeat each way.
            assert!(shown.origin.length() <= repeat.length() / 2.0 + 1e-9);
        }
    }
}
