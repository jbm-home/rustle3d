//! Fronts buttoned over each other with pieces lying on them, facings above
//! all (spec 85; docs/physics.md, "Buttoned fronts, both faced"): how their
//! layers lie, and where the upper one starts.

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{Button, GarmentId, PanelId, Project};
use r3d_sim::SimScene;
use r3d_sim::layers::LAYER_SKIN;
use r3d_sim::scene::{LayerPair, Particle};

use super::seat::Seat;
use super::{Lap, Locator, Piece, Worn, lying};

/// A button's shank is this many times as long as the cloth it goes through
/// is thick. With none to spare the button pressed the layers on each other
/// against their contacts, and the fronts never came to rest: the points of
/// a jacket, 95 % of them slower than 0.16 m/s at 1, 0.03 at 1.5, 0.007 at
/// 1.75 (GPU).
const SHANK: f32 = 1.75;

/// Two pieces buttoned one over the other, at least one of them with a
/// piece lying on it or a lapel folded back: each with these is layers of
/// its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fronts {
    /// The buttons' piece.
    pub under: PanelId,
    /// The buttonholes' piece.
    pub over: PanelId,
}

/// The layers of a garment, or of one of its [`Fronts`] and what lies on
/// it.
pub(super) type Layer = (GarmentId, Option<PanelId>, Worn);

impl Fronts {
    /// Those of `project`, whose pieces lie on others as `seats` says. Two
    /// pieces that each have buttonholes for the other's buttons do not say
    /// which one is over the other.
    pub(crate) fn of(project: &Project, seats: &BTreeMap<PanelId, Seat>) -> Vec<Self> {
        let garment = |id: PanelId| {
            let panel = project.panel(id)?;
            panel.placement.as_ref().map(|_| panel.garment)
        };
        let buttoned: BTreeSet<Self> = project
            .buttons()
            .values()
            .map(|b| Self {
                under: b.panel,
                over: b.hole.panel,
            })
            .filter(|f| f.under != f.over && garment(f.under).is_some())
            .filter(|f| garment(f.under) == garment(f.over))
            .collect();
        let folded = |id: PanelId| {
            let lapel = project.panel(id).and_then(|p| p.lapel);
            lapel.is_some_and(|l| l.folded)
        };
        let faced = |id: PanelId| folded(id) || seats.values().any(|seat| seat.host == id);
        buttoned
            .iter()
            .filter(|f| faced(f.under) || faced(f.over))
            .filter(|f| {
                !buttoned.contains(&Self {
                    under: f.over,
                    over: f.under,
                })
            })
            .copied()
            .collect()
    }

    /// Whether button `b` closes them.
    pub(crate) fn closed_by(&self, b: &Button) -> bool {
        b.panel == self.under && b.hole.panel == self.over
    }

    /// How far apart button `b` holds them (m): the cloth between them, as
    /// far apart as the contacts between layers keep it.
    pub(super) fn length(
        &self,
        project: &Project,
        seats: &BTreeMap<PanelId, Seat>,
        pieces: &[Piece],
        scene: &SimScene,
        b: &Button,
    ) -> f32 {
        let thickness = |piece: &Piece| {
            scene
                .triangles
                .iter()
                .filter(|t| piece.particles.contains(&(t.vertices[0] as usize)))
                .filter_map(|t| scene.fabrics.get(usize::from(t.fabric)))
                .map(|f| f.thickness)
                .fold(0.0, f32::max)
        };
        let through: Vec<f32> = pieces
            .iter()
            .filter(|p| match seats.get(&p.panel) {
                None => p.panel == self.under || p.panel == self.over,
                Some(seat) if seat.host == self.under => {
                    p.tier > 0 && seat.covers(project, p.panel, b.at)
                }
                Some(seat) if seat.host == self.over => {
                    p.tier < 0 && seat.covers(project, p.panel, b.hole.at)
                }
                Some(_) => false,
            })
            .map(thickness)
            .collect();
        // Every gap takes the thickness of the cloth on each side of it: the
        // two outer pieces have one gap, the others two.
        let ends: f32 = pieces
            .iter()
            .filter(|p| p.panel == self.under || p.panel == self.over)
            .map(thickness)
            .sum();
        let gaps = through.len().saturating_sub(1) as f32;
        SHANK * (2.0 * through.iter().sum::<f32>() - ends + gaps * LAYER_SKIN)
    }
}

/// Two fronts closed by buttons that lay one flat on the other.
#[derive(Debug, Clone)]
pub struct Overlap {
    pub fronts: Fronts,
    /// How the upper one lies on the lower.
    pub(super) lap: Lap,
    /// How far apart their buttons hold them (m).
    pub(super) off: f32,
}

impl Overlap {
    /// Start the upper front over the lower one, where its buttonholes put
    /// it, with room for what lies between.
    pub(super) fn lift(&self, pieces: &[Piece], particles: &mut [Particle]) {
        let locator = Locator::of(particles.iter().map(|p| p.rest).collect(), pieces);
        let Fronts { under, over } = self.fronts;
        for s in lying(over, under, &self.lap, true, pieces, &locator) {
            let [a, b, c] = s
                .triangle
                .map(|v| particles.get(v as usize).map(|p| p.position));
            let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                continue;
            };
            let out = (b - a).cross(c - a).normalize_or_zero();
            let at = a * s.bary[0] + b * s.bary[1] + c * s.bary[2];
            let point = particles.get_mut(s.particle as usize);
            if let Some(p) = point.filter(|p| !p.pinned) {
                p.position = at + out * self.off;
            }
        }
    }
}

/// The front of `fronts` that piece `id` is or lies on.
pub(super) fn front_of(
    fronts: &[Fronts],
    seats: &BTreeMap<PanelId, Seat>,
    id: PanelId,
) -> Option<PanelId> {
    let host = seats.get(&id).map_or(id, |seat| seat.host);
    fronts
        .iter()
        .any(|f| f.under == host || f.over == host)
        .then_some(host)
}

/// How the `layers`, numbered in their order, lie where their numbers do
/// not say it. All of a front lies under all of the one buttoned over it.
/// Else two pieces lie to each other as each does to its garment's main
/// cloth: a back beside a front, over the front's facing.
pub(super) fn pairs(fronts: &[Fronts], layers: &[Layer]) -> Vec<LayerPair> {
    let mut out = Vec::new();
    for (i, a) in layers.iter().enumerate() {
        for (j, b) in layers.iter().enumerate().skip(i + 1) {
            let (Ok(i), Ok(j)) = (u16::try_from(i), u16::try_from(j)) else {
                continue;
            };
            if a.0 != b.0 || a.1 == b.1 {
                continue;
            }
            let buttoned = |under: &Layer, over: &Layer| {
                fronts
                    .iter()
                    .any(|f| under.1 == Some(f.under) && over.1 == Some(f.over))
            };
            if buttoned(a, b) {
                continue;
            }
            if buttoned(b, a) || a.2 > b.2 {
                out.push(LayerPair::Under([j, i]));
            } else if a.2 == b.2 {
                out.push(LayerPair::Beside([i, j]));
            }
        }
    }
    out
}
