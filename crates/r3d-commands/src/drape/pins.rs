//! The pins of a drape, and those that cannot be right
//! (docs/specs/74-blow-up-stops.md): a pin puts its cloth in place before
//! the first frame, so one far off throws the cloth, one inside the body
//! drags it there, and two too far apart tear it.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use glam::{Vec2, Vec3};
use r3d_core::{PanelId, PinId, Project};
use r3d_geom::winding::Winding;
use r3d_sim::collide::closest_feature;

use super::{Drape, Locator, Piece};
use crate::error::CommandError;

/// A pin farther than this from its cloth is refused (m).
const FAR_M: f32 = 1.0;
/// A pin deeper than this in the body is refused (m): as deep as the body
/// pushes cloth out ([`r3d_sim::collide::BAND`]).
const DEEP_M: f32 = r3d_sim::collide::BAND;
/// Two pins of a piece farther apart than this many times their distance
/// on the pattern are refused.
const APART: f32 = 1.5;
/// How often the line between two pins is checked to lie on the piece (m).
const LINE_STEP_M: f32 = 0.01;

/// A pin on a drape's cloth.
#[derive(Debug, Clone)]
pub struct Pinned {
    pub id: PinId,
    pub panel: PanelId,
    /// Its place on the pattern (m).
    pub(super) at: Vec2,
    /// Where it holds the cloth (m).
    pub(super) position: Vec3,
    /// The particles it holds, the closest first.
    pub held: Vec<usize>,
    /// Where its cloth would be without it (m): where it starts, or where
    /// it hangs in the drape this one goes on from.
    pub(super) from: Vec3,
    /// The drape this one goes on from had it, at the same place.
    pub(super) kept: bool,
}

/// Why a pin cannot be right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PinFault {
    /// This far from its cloth (mm).
    Far(f64),
    /// This deep inside the body (mm).
    InBody(f64),
    /// This far from another pin of its piece (mm), whose cloth is only
    /// `cloth_mm` away.
    Apart {
        other: PinId,
        mm: f64,
        cloth_mm: f64,
    },
}

impl PinFault {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Far(_) => "pin.far",
            Self::InBody(_) => "pin.in_body",
            Self::Apart { .. } => "pin.apart",
        }
    }

    /// The distance at fault (mm).
    pub fn mm(&self) -> f64 {
        match self {
            Self::Far(mm) | Self::InBody(mm) | Self::Apart { mm, .. } => *mm,
        }
    }
}

/// A pin that cannot be right, and the piece it is on.
#[derive(Debug, Clone, PartialEq)]
pub struct BadPin {
    pub pin: PinId,
    pub panel: PanelId,
    pub name: String,
    pub fault: PinFault,
}

impl std::fmt::Display for BadPin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} on {} ({}) is ", self.pin, self.name, self.panel)?;
        match self.fault {
            PinFault::Far(mm) => write!(
                f,
                "{mm:.0} mm from its cloth (at most {:.0})",
                FAR_M * 1000.0
            ),
            PinFault::InBody(mm) => write!(
                f,
                "{mm:.0} mm inside the body (at most {:.0})",
                DEEP_M * 1000.0
            ),
            PinFault::Apart {
                other,
                mm,
                cloth_mm,
            } => write!(
                f,
                "{mm:.0} mm from {other}, for {cloth_mm:.0} mm of cloth between them (at most {:.0})",
                cloth_mm * f64::from(APART)
            ),
        }
    }
}

/// A closed surface, to tell how deep a point is inside it.
type Body<'a> = (&'a [Vec3], &'a [[u32; 3]]);

impl Drape {
    /// Refuse the pins that cannot be right, all of them named, on a body
    /// whose surface is `body`. Those the drape goes on with are not
    /// looked for in the body, which may have moved since.
    pub fn check_pins(
        &self,
        project: &Project,
        body: Option<Body<'_>>,
    ) -> Result<(), CommandError> {
        if self.pins.is_empty() {
            return Ok(());
        }
        let inside = body.map(|(p, t)| (Winding::new(p, t), p, t));
        let mut faults: Vec<(&Pinned, PinFault)> = Vec::new();
        let mut sound: Vec<&Pinned> = Vec::new();
        for pin in &self.pins {
            let far = pin.position.distance(pin.from);
            if far > FAR_M {
                faults.push((pin, PinFault::Far(mm(far))));
                continue;
            }
            let depth = inside
                .as_ref()
                .filter(|(w, ..)| !pin.kept && w.inside(pin.position))
                .map(|(_, p, t)| to_surface(pin.position, p, t));
            match depth {
                Some(d) if d > DEEP_M => faults.push((pin, PinFault::InBody(mm(d)))),
                _ => sound.push(pin),
            }
        }
        // Only between pins right on their own: a stray one is far from
        // all the others, which are not at fault.
        let locator = Locator::new(self);
        for (k, a) in sound.iter().enumerate() {
            for b in sound.iter().skip(k + 1).filter(|b| b.panel == a.panel) {
                let gap = a.position.distance(b.position);
                if gap <= APART * a.at.distance(b.at) {
                    continue;
                }
                let cloth = self.between(&locator, a, b);
                if gap > APART * cloth {
                    let fault = |other: PinId| PinFault::Apart {
                        other,
                        mm: mm(gap),
                        cloth_mm: mm(cloth),
                    };
                    faults.push((a, fault(b.id)));
                }
            }
        }
        if faults.is_empty() {
            return Ok(());
        }
        Err(CommandError::BadPins {
            pins: faults
                .into_iter()
                .map(|(pin, fault)| BadPin {
                    pin: pin.id,
                    panel: pin.panel,
                    name: project
                        .panel(pin.panel)
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                    fault,
                })
                .collect(),
        })
    }

    /// How much cloth there is between two pins of a piece (m): straight
    /// on the pattern, or round its notches, slits and holes when the
    /// straight line leaves it.
    fn between(&self, locator: &Locator<'_>, a: &Pinned, b: &Pinned) -> f32 {
        let straight = a.at.distance(b.at);
        let steps = (straight / LINE_STEP_M).ceil().max(1.0) as usize;
        let on_piece = (0..=steps).all(|k| {
            locator
                .locate(a.panel, a.at.lerp(b.at, k as f32 / steps as f32))
                .is_some_and(|(_, w)| w.min_element() >= -1e-3)
        });
        if on_piece {
            return straight;
        }
        let piece = self.pieces.iter().find(|p| p.panel == a.panel);
        let ends = a.held.first().zip(b.held.first());
        piece
            .zip(ends)
            .and_then(|(piece, (from, to))| self.along(piece, *from, *to))
            .map_or(straight, |l| l.max(straight))
    }

    /// The shortest way along `piece`'s mesh edges between two of its
    /// particles, on the pattern (m; Dijkstra).
    fn along(&self, piece: &Piece, from: usize, to: usize) -> Option<f32> {
        let rest = |i: usize| self.scene.particles.get(i).map(|p| p.rest);
        let mut next: HashMap<usize, Vec<usize>> = HashMap::new();
        for t in piece.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| piece.particles.start + i as usize);
            for (i, j) in [(a, b), (b, c), (c, a)] {
                next.entry(i).or_default().push(j);
                next.entry(j).or_default().push(i);
            }
        }
        // Whole nanometres: ordered, unlike floats.
        let length = |i: usize, j: usize| Some((rest(i)?.distance(rest(j)?) * 1e9) as u64);
        let mut best: HashMap<usize, u64> = HashMap::from([(from, 0)]);
        let mut queue = BinaryHeap::from([Reverse((0u64, from))]);
        while let Some(Reverse((d, i))) = queue.pop() {
            if i == to {
                return Some(d as f32 * 1e-9);
            }
            if best.get(&i).is_some_and(|b| *b < d) {
                continue;
            }
            for &j in next.get(&i).into_iter().flatten() {
                let Some(l) = length(i, j) else { continue };
                if best.get(&j).is_none_or(|b| d + l < *b) {
                    best.insert(j, d + l);
                    queue.push(Reverse((d + l, j)));
                }
            }
        }
        None
    }
}

fn mm(m: f32) -> f64 {
    f64::from(m) * 1000.0
}

/// How far `p` is from a surface (m).
fn to_surface(p: Vec3, positions: &[Vec3], triangles: &[[u32; 3]]) -> f32 {
    triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|v| positions.get(v as usize).copied());
            Some(closest_feature(p, a?, b?, c?).0.distance(p))
        })
        .fold(f32::MAX, f32::min)
}
