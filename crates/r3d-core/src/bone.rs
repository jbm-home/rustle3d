//! Bones (`docs/specs/82-bustier.md`): narrow stiff strips sewn along an
//! edge, a seam or a line, which keep the cloth from folding there.

use glam::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::detail::{Detail, Topstitch};
use crate::hoop::HOOP_WIDTH_MM;
use crate::id::{DetailId, InternalLineId, PanelId};
use crate::model::{Project, SeamSide};
use crate::seam::polyline_length;

/// How far a bone may stop from each end of its side (mm).
pub const BONE_END_MM: (f64, f64) = (0.0, 100.0);
/// How far the channel's nearer row of stitches is from an outline edge,
/// and how much wider than the strip the channel is (mm).
const CHANNEL_IN_MM: f64 = 2.0;
const CHANNEL_ROOM_MM: f64 = 2.0;
/// The channel's stitches (mm).
const CHANNEL_STITCH_MM: f64 = 2.5;

/// What a bone is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoneMaterial {
    /// Supple: it follows the body.
    #[default]
    Plastic,
    /// Firm: it draws the cloth straight.
    Steel,
}

impl BoneMaterial {
    /// Its width and thickness (mm).
    pub fn section_mm(self) -> (f64, f64) {
        match self {
            BoneMaterial::Plastic => (6.0, 1.0),
            BoneMaterial::Steel => (6.0, 0.5),
        }
    }

    /// Its bending stiffness E·I (N·m²): the width times the thickness
    /// cubed over 12, times Young's modulus (hard plastics 2 to 3 GPa,
    /// steel 200 GPa).
    pub fn bending(self) -> f64 {
        let pascals = match self {
            BoneMaterial::Plastic => 2.5e9,
            BoneMaterial::Steel => 2e11,
        };
        let (w, t) = self.section_mm();
        pascals * w * t.powi(3) * 1e-12 / 12.0
    }
}

/// A bone in a channel stitched along a side. On an edge sewn to another,
/// it is the seam's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    pub side: SeamSide,
    #[serde(default)]
    pub material: BoneMaterial,
    /// How far it stops from each end of the side (mm).
    pub end_mm: f64,
}

impl Bone {
    pub fn valid(&self) -> bool {
        (BONE_END_MM.0..=BONE_END_MM.1).contains(&self.end_mm)
    }
}

/// The channel of a strip `width_mm` wide along `side`, as the topstitching
/// it is: two rows inside an outline edge, one on each side of an internal
/// line.
fn channel(side: &SeamSide, width_mm: f64) -> Vec<Topstitch> {
    let gap_mm = width_mm + CHANNEL_ROOM_MM;
    let row = |rows, offset_mm| Topstitch {
        side: side.clone(),
        rows,
        offset_mm,
        gap_mm,
        stitch_mm: CHANNEL_STITCH_MM,
        color: None,
        thread: Default::default(),
    };
    if side.line.is_some() {
        vec![row(1, gap_mm / 2.0), row(1, -gap_mm / 2.0)]
    } else {
        vec![row(2, CHANNEL_IN_MM)]
    }
}

impl Project {
    /// Every bone.
    pub fn bones(&self) -> impl Iterator<Item = (DetailId, &Bone)> {
        self.details.iter().filter_map(|(id, d)| match d {
            Detail::Bone(b) => Some((*id, b)),
            _ => None,
        })
    }

    /// Every row of stitches along a side: the topstitches, then the
    /// bones' and the hoops' channels.
    pub fn sewn_rows(&self) -> impl Iterator<Item = Topstitch> {
        let topstitches = self.topstitches().map(|(_, t)| t.clone());
        let bones = self
            .bones()
            .flat_map(|(_, b)| channel(&b.side, b.material.section_mm().0));
        let hoops = self.hoops().flat_map(|(_, h)| &h.sides);
        let hoops = hoops.flat_map(|side| channel(side, HOOP_WIDTH_MM));
        topstitches.chain(bones).chain(hoops)
    }

    /// The internal lines that are a bone's or a hoop's channel.
    pub fn boned_lines(&self) -> impl Iterator<Item = InternalLineId> {
        let bones = self.bones().map(|(_, b)| &b.side);
        let hoops = self.hoops().flat_map(|(_, h)| &h.sides);
        bones.chain(hoops).filter_map(|side| side.line)
    }

    /// Where the bones and the hoops lie on a piece (mm), for its drawing.
    pub fn strips_on(&self, panel: PanelId) -> Vec<Vec<DVec2>> {
        let on = |side: &SeamSide| self.side_panel(side) == Some(panel);
        let bones = self.bones().filter(|(_, b)| on(&b.side));
        let hoops = self.hoops().flat_map(|(_, h)| &h.sides);
        let hoops = hoops.filter(|s| on(s));
        bones
            .map(|(_, b)| self.bone_line(b))
            .chain(hoops.map(|s| self.strip_line(s, HOOP_WIDTH_MM, 0.0)))
            .collect()
    }

    /// A bone's length (mm): its side's, less what it stops short of.
    pub fn bone_length(&self, b: &Bone) -> Option<f64> {
        Some((self.side_length(&b.side)? - 2.0 * b.end_mm).max(0.0))
    }

    /// Where a bone lies on its piece (mm): the middle of its channel.
    pub fn bone_line(&self, b: &Bone) -> Vec<DVec2> {
        self.strip_line(&b.side, b.material.section_mm().0, b.end_mm)
    }

    /// The middle of the channel along `side` of a strip `width_mm` wide
    /// that stops `end_mm` short of its ends.
    fn strip_line(&self, side: &SeamSide, width_mm: f64, end_mm: f64) -> Vec<DVec2> {
        let gap_mm = width_mm + CHANNEL_ROOM_MM;
        let line = if side.line.is_some() {
            self.side_polyline(side).unwrap_or_default()
        } else {
            let middle = Topstitch {
                rows: 1,
                offset_mm: CHANNEL_IN_MM + gap_mm / 2.0,
                gap_mm,
                stitch_mm: CHANNEL_STITCH_MM,
                color: None,
                thread: Default::default(),
                side: side.clone(),
            };
            let rows = self.topstitch_rows(&middle);
            rows.into_iter()
                .max_by(|a, b| polyline_length(a).total_cmp(&polyline_length(b)))
                .unwrap_or_default()
        };
        between(&line, end_mm, polyline_length(&line) - end_mm)
    }
}

/// The part of `line` from `from` to `to` along it; empty when there is
/// none.
fn between(line: &[DVec2], from: f64, to: f64) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::new();
    let mut s = 0.0;
    for w in line.windows(2) {
        let &[a, b] = w else { continue };
        let l = a.distance(b);
        let (lo, hi) = ((from - s).max(0.0), (to - s).min(l));
        if l > 0.0 && lo < hi {
            if out.is_empty() {
                out.push(a.lerp(b, lo / l));
            }
            out.push(a.lerp(b, hi / l));
        }
        s += l;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bone_bends_as_its_section_says() {
        assert!((BoneMaterial::Plastic.bending() - 1.25e-3).abs() < 1e-9);
        assert!((BoneMaterial::Steel.bending() - 1.25e-2).abs() < 1e-9);
    }

    #[test]
    fn a_line_is_cut_at_both_ends() {
        let line = [0.0, 10.0, 30.0].map(|x| DVec2::new(x, 0.0));
        let cut = between(&line, 5.0, 25.0);
        assert_eq!(cut, [5.0, 10.0, 25.0].map(|x| DVec2::new(x, 0.0)));
        assert!(between(&line, 20.0, 10.0).is_empty());
    }
}
