//! Hoops (`docs/specs/88-volume-under-a-skirt.md`): steel strips closed
//! into rings, in channels around a skirt, which hold it open, and the tape
//! tied around its waist.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::detail::Detail;
use crate::id::{DetailId, PointId};
use crate::model::{Project, SeamSide};

/// A hoop's width (mm), whatever it is made of.
pub const HOOP_WIDTH_MM: f64 = 10.0;
/// Hoop steel's thickness (mm): a flat spring steel strip.
const STEEL_MM: f64 = 1.0;
/// Steel's Young's modulus (Pa).
const STEEL_PA: f64 = 2e11;
/// Steel's density (kg/m³).
const STEEL_KG_M3: f64 = 7850.0;
/// A cotton tape's weight (kg/m).
const TAPE_KG_M: f64 = 0.003;
/// A line's end this close to a point of the outline is on it (mm).
pub(crate) const ON_POINT_MM: f64 = 0.01;

/// What a hoop is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HoopMaterial {
    /// A spring steel strip: it springs back to a circle.
    #[default]
    Steel,
    /// A cotton tape: limp, it only keeps its length. Tied around the
    /// waist, it carries what hangs from it.
    Tape,
}

impl HoopMaterial {
    /// Its bending stiffness E·I out of round (N·m²), across its thickness.
    pub fn bending(self) -> f64 {
        match self {
            HoopMaterial::Steel => STEEL_PA * HOOP_WIDTH_MM * STEEL_MM.powi(3) * 1e-12 / 12.0,
            HoopMaterial::Tape => 0.0,
        }
    }

    /// Its weight (kg/m).
    pub fn kg_per_m(self) -> f64 {
        match self {
            HoopMaterial::Steel => STEEL_KG_M3 * HOOP_WIDTH_MM * STEEL_MM * 1e-6,
            HoopMaterial::Tape => TAPE_KG_M,
        }
    }
}

/// A hoop around a garment: its channel runs over `sides`, each a
/// stretch of a piece's outline or an internal line across it, walked one
/// after the other until they come back to the first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Hoop {
    pub sides: Vec<SeamSide>,
    #[serde(default)]
    pub material: HoopMaterial,
}

impl Project {
    /// Every hoop.
    pub fn hoops(&self) -> impl Iterator<Item = (DetailId, &Hoop)> {
        self.details.iter().filter_map(|(id, d)| match d {
            Detail::Hoop(h) => Some((*id, h)),
            _ => None,
        })
    }

    /// A hoop's length (mm), all around.
    pub fn hoop_length(&self, h: &Hoop) -> f64 {
        h.sides.iter().filter_map(|s| self.side_length(s)).sum()
    }

    /// The outline points a side is walked from and to, an internal line's
    /// being those its ends lie on.
    fn hoop_ends(&self, side: &SeamSide) -> [Option<PointId>; 2] {
        if side.line.is_none() {
            return [self.walk_start(side), self.walk_end(side)];
        }
        let line = self.side_polyline(side).unwrap_or_default();
        let panel = self.side_panel(side);
        [line.first(), line.last()].map(|end| {
            let end = end?;
            let mut on = self.points.iter().filter(|(_, p)| Some(p.panel) == panel);
            on.find(|(_, p)| p.pos.distance(*end) < ON_POINT_MM)
                .map(|(id, _)| *id)
        })
    }

    /// `sides`, one on each piece it crosses, in the order and the directions
    /// that go around and come back to the first; `None` when they do not.
    pub fn ring_of(&self, sides: &[SeamSide]) -> Option<Vec<SeamSide>> {
        let mut left = sides.to_vec();
        if left.is_empty() {
            return None;
        }
        let mut ring = vec![left.remove(0)];
        let reached = |p: PointId| -> BTreeSet<PointId> { self.sewn_points(p) };
        while let Some(last) = ring.last() {
            let on = reached(self.hoop_ends(last)[1]?);
            if left.is_empty() {
                let start = self.hoop_ends(ring.first()?)[0]?;
                return on.contains(&start).then_some(ring);
            }
            let next = left.iter().enumerate().find_map(|(k, side)| {
                let [from, to] = self.hoop_ends(side);
                let meets = |p: Option<PointId>| p.is_some_and(|p| on.contains(&p));
                if meets(from) {
                    Some((k, side.clone()))
                } else {
                    meets(to).then(|| (k, side.flipped()))
                }
            });
            let (k, side) = next?;
            left.remove(k);
            ring.push(side);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hoop_bends_and_weighs_as_its_section_says() {
        let steel = HoopMaterial::Steel;
        assert!((steel.bending() - 0.1667).abs() < 1e-3);
        assert!((steel.kg_per_m() - 0.0785).abs() < 1e-6);
    }
}
