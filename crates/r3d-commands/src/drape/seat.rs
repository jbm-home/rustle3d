//! Where the pieces that lie under or over others start (spec 68): on the
//! piece they are sewn to, found from their seams, wherever they are drawn
//! on the board. Point for point on it, a facing or a lining has nothing
//! to cross to reach its place.

use std::collections::BTreeMap;

use glam::{DVec2, Vec2, Vec3};
use r3d_core::seam::{point_along, polyline_length};
use r3d_core::{PanelId, Project};
use r3d_geom::boolean::{Op, Region, boolean};
use r3d_geom::polygon;

use super::{Lap, Locator, Piece};

/// Two sides sewn together may differ by this much from one piece laid on
/// the other (mm): a facing cut a little smaller, a curve redrawn by hand.
/// Beyond it (a gathered lining, a collar on a neckline) the piece does
/// not lie flat on the other, and starts where it is placed.
const FIT_MM: f64 = 5.0;
/// A piece may stick out of the one it starts on by this much (mm): its
/// cloth there continues the other's nearest triangle, flat.
const OVERHANG_MM: f64 = 30.0;
/// Points compared along each seam.
const SEAM_POINTS: usize = 16;
/// Pieces overlapping by less than this part of the smaller one lie side
/// by side (a lining along its facing's other edge, drawn by hand).
const SIDE_BY_SIDE: f64 = 0.1;
/// How far apart two pieces start for each one between them (m).
const STEP_M: f32 = 0.003;

/// How a piece lies on one of the main cloth's pieces.
#[derive(Debug, Clone)]
pub struct Seat {
    pub host: PanelId,
    /// From its pattern to the host's, one motion after the other (a
    /// lining on a facing, the facing on the dress).
    laps: Vec<Way>,
}

/// Points along a seam, on a piece and on the other.
type Ends = Vec<(DVec2, DVec2)>;

/// How a piece is laid on another by the points it is sewn by.
#[derive(Debug, Clone)]
enum Way {
    /// As it is, moved or mirrored.
    Flat(Lap),
    /// Along the seam: what no motion lays there, a gathered lining, a
    /// strip on a curve.
    Along(Along),
}

impl Way {
    fn turned(&self) -> bool {
        match self {
            Self::Flat(lap) => lap.mirrored,
            Self::Along(along) => along.turned,
        }
    }

    fn apply(&self, p: DVec2) -> DVec2 {
        match self {
            Self::Flat(lap) => lap.apply(p),
            Self::Along(along) => along.apply(p),
        }
    }
}

/// Each point as far from the other piece's side of the seam, into it, as
/// it is from its own piece's side, across from the same place of the seam.
#[derive(Debug, Clone)]
struct Along {
    /// The seam's points on the two pieces, in order.
    ends: Ends,
    /// The two pieces lie on opposite sides of their edges.
    turned: bool,
}

impl Along {
    /// Along the seam `ends`, from the piece outlined `own` into the one
    /// outlined `other`.
    fn new(ends: &[(DVec2, DVec2)], own: &[DVec2], other: &[DVec2]) -> Option<Self> {
        let (a, b) = (ends.get(ends.len() / 2)?, ends.get(ends.len() / 2 + 1)?);
        // Whether the piece lies on the left of its edge there.
        let left = |from: DVec2, to: DVec2, outline: &[DVec2]| {
            let into = (to - from).normalize_or_zero().perp();
            polygon::contains(outline, from.midpoint(to) + into)
        };
        Some(Self {
            turned: left(a.0, b.0, own) != left(a.1, b.1, other),
            ends: ends.to_vec(),
        })
    }

    fn apply(&self, p: DVec2) -> DVec2 {
        let last = self.ends.len().saturating_sub(2);
        let side = if self.turned { -1.0 } else { 1.0 };
        self.ends
            .windows(2)
            .enumerate()
            .filter_map(|(k, pair)| {
                let [(a, c), (b, d)] = pair else {
                    return None;
                };
                let (along, out) = (*b - *a, (*d - *c).normalize_or_zero().perp());
                // Past its ends, the seam goes on straight.
                let from = if k == 0 { f64::NEG_INFINITY } else { 0.0 };
                let to = if k == last { f64::INFINITY } else { 1.0 };
                let t = ((p - *a).dot(along) / along.length_squared().max(1e-9)).clamp(from, to);
                let foot = *a + along * t;
                let far = p.distance(foot).copysign(along.perp_dot(p - *a));
                Some((p.distance(foot), *c + (*d - *c) * t + out * far * side))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(p, |(_, at)| at)
    }
}

impl Seat {
    /// The piece lies face to face with its host: its right side to the
    /// body, as a facing or a lining cut from the pattern's right side.
    pub(super) fn turned(&self) -> bool {
        self.laps.iter().filter(|lap| lap.turned()).count() % 2 == 1
    }

    /// Whether piece `id`, lying so, covers point `at` of its host (mm).
    pub(crate) fn covers(&self, project: &Project, id: PanelId, at: DVec2) -> bool {
        self.outline(project, id)
            .is_some_and(|outline| polygon::contains(&outline, at))
    }

    /// The outline of piece `id` lying so (mm).
    fn outline(&self, project: &Project, id: PanelId) -> Option<Vec<DVec2>> {
        let mut outline: Vec<DVec2> = project
            .panel_outline(id)?
            .iter()
            .map(|p| self.apply(*p))
            .collect();
        if polygon::signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        Some(outline)
    }

    pub(super) fn apply(&self, p: DVec2) -> DVec2 {
        self.laps.iter().fold(p, |p, lap| lap.apply(p))
    }

    /// The other way round: a point of the host on the piece's pattern.
    /// None when no motion lays the piece there.
    pub(super) fn undo(&self, p: DVec2) -> Option<DVec2> {
        self.laps.iter().rev().try_fold(p, |p, lap| match lap {
            Way::Flat(lap) => Some(lap.undo(p)),
            Way::Along(_) => None,
        })
    }
}

/// The pieces of `project` that start on another: those placed, under or
/// over the main cloth, whose seams lay them flat on one of its pieces,
/// directly or through pieces that do.
pub(crate) fn seats(project: &Project) -> BTreeMap<PanelId, Seat> {
    let placed = |id: PanelId| project.panel(id).filter(|p| p.placement.is_some());
    // The points two pieces are sewn by, each way.
    let mut sewn: BTreeMap<(PanelId, PanelId), Vec<Ends>> = BTreeMap::new();
    let mut lengths: BTreeMap<(PanelId, PanelId), f64> = BTreeMap::new();
    for seam in project.seams().values() {
        let (Some(a), Some(b)) = (project.side_panel(&seam.a), project.side_panel(&seam.b)) else {
            continue;
        };
        let (Some(pa), Some(pb)) = (placed(a), placed(b)) else {
            continue;
        };
        if a == b || pa.garment != pb.garment || (pa.tier == 0 && pb.tier == 0) {
            continue;
        }
        let (Some(la), Some(lb)) = (
            project.side_polyline(&seam.a),
            project.side_polyline(&seam.b),
        ) else {
            continue;
        };
        let (na, nb) = (polyline_length(&la), polyline_length(&lb));
        let ends: Ends = (0..=SEAM_POINTS)
            .map(|k| {
                let t = k as f64 / SEAM_POINTS as f64;
                (point_along(&la, na * t).0, point_along(&lb, nb * t).0)
            })
            .collect();
        let back = ends.iter().map(|(p, q)| (*q, *p)).collect();
        sewn.entry((a, b)).or_default().push(ends);
        sewn.entry((b, a)).or_default().push(back);
        *lengths.entry((a, b)).or_default() += na;
        *lengths.entry((b, a)).or_default() += nb;
    }
    let mut out: BTreeMap<PanelId, Seat> = BTreeMap::new();
    loop {
        // Those that lie on a main piece first, then on these, and so on.
        let found: BTreeMap<PanelId, Seat> = project
            .panels()
            .iter()
            .filter(|(id, p)| p.tier != 0 && p.placement.is_some() && !out.contains_key(id))
            .filter_map(|(id, _)| {
                let mut on: Vec<(PanelId, f64)> = lengths
                    .iter()
                    .filter(|((piece, _), _)| piece == id)
                    .map(|((_, other), length)| (*other, *length))
                    .collect();
                on.sort_by(|a, b| b.1.total_cmp(&a.1));
                on.into_iter().find_map(|(other, _)| {
                    let through = match project.panel(other)?.tier {
                        0 => Seat {
                            host: other,
                            laps: Vec::new(),
                        },
                        _ => out.get(&other)?.clone(),
                    };
                    let seat = lay(project, *id, other, sewn.get(&(*id, other))?, &through)?;
                    Some((*id, seat))
                })
            })
            .collect();
        if found.is_empty() {
            return out;
        }
        out.extend(found);
    }
}

/// Which layer each placed piece is in the scene, from the main cloth (0):
/// as its `tier` says, but seated pieces count only those they cover. A
/// lining under its facing, sewn along the facing's other edge, lies beside
/// it under the dress: held apart there, the two pushed each other through
/// the dress near their seam (46 crossings, none in one layer).
pub(super) fn layers(project: &Project, seats: &BTreeMap<PanelId, Seat>) -> BTreeMap<PanelId, i8> {
    let mut out: BTreeMap<PanelId, i8> = project
        .panels()
        .iter()
        .filter(|(id, p)| p.placement.is_some() && !seats.contains_key(id))
        .map(|(id, p)| (*id, p.tier))
        .collect();
    let mut seated: Vec<(PanelId, i8, &Seat, Vec<DVec2>)> = seats
        .iter()
        .filter_map(|(id, seat)| {
            let tier = project.panel(*id)?.tier;
            Some((*id, tier, seat, seat.outline(project, *id)?))
        })
        .collect();
    // From the main cloth out: each lies past those it covers.
    seated.sort_by_key(|(_, tier, ..)| tier.unsigned_abs());
    for (k, (id, tier, seat, outline)) in seated.iter().enumerate() {
        let past = seated
            .iter()
            .take(k)
            .filter(|(_, other, on, _)| {
                on.host == seat.host
                    && other.signum() == tier.signum()
                    && other.unsigned_abs() < tier.unsigned_abs()
            })
            .filter(|(.., other)| cover(outline, other))
            .filter_map(|(other, ..)| out.get(other).copied())
            .max_by_key(|layer| layer.unsigned_abs())
            .unwrap_or(0);
        out.insert(*id, past + tier.signum());
    }
    out
}

/// Whether one of two outlines lies over the other, not beside it.
fn cover(a: &[DVec2], b: &[DVec2]) -> bool {
    let region = |outline: &[DVec2]| Region {
        outline: outline.to_vec(),
        holes: Vec::new(),
    };
    let area = |loops: &[Vec<DVec2>]| loops.iter().map(|l| polygon::signed_area(l)).sum::<f64>();
    let whole = polygon::signed_area(a);
    let least = whole.min(polygon::signed_area(b));
    // Outlines that cannot be cut are taken as lying over each other.
    boolean(&region(a), &region(b), Op::Difference)
        .is_none_or(|left| whole - area(&left) > SIDE_BY_SIDE * least)
}

/// Piece `id` laid by its `seams` to piece `other` (the points of each:
/// its own, the other's), which lies `through` its host; none when it
/// would stick out of the host. A straight seam fits turned as well as
/// mirrored: the one that lies over the host's cloth is kept.
fn lay(
    project: &Project,
    id: PanelId,
    other: PanelId,
    seams: &[Ends],
    through: &Seat,
) -> Option<Seat> {
    let outline = project.panel_outline(id)?;
    let host = project.panel_outline(through.host)?;
    let all = seams.concat();
    let mut ways: Vec<Way> = [false, true]
        .into_iter()
        .filter_map(|mirrored| Lap::fit(&all, mirrored, FIT_MM).map(Way::Flat))
        .collect();
    if ways.is_empty() {
        let long = |ends: &[(DVec2, DVec2)]| -> f64 {
            ends.array_windows().map(|[a, b]| a.0.distance(b.0)).sum()
        };
        let longest = seams.iter().max_by(|a, b| long(a).total_cmp(&long(b)))?;
        let along = Along::new(longest, &outline, &project.panel_outline(other)?)?;
        ways.push(Way::Along(along));
    }
    ways.into_iter()
        .filter_map(|way| {
            let mut laps = vec![way];
            laps.extend(through.laps.iter().cloned());
            let seat = Seat {
                host: through.host,
                laps,
            };
            // How deep in the host's outline each corner lies (mm).
            let depths: Vec<f64> = outline
                .iter()
                .map(|p| {
                    let p = seat.apply(*p);
                    let edge = polygon::distance_to_loop(&host, p);
                    if polygon::contains(&host, p) {
                        edge
                    } else {
                        -edge
                    }
                })
                .collect();
            let least = depths.iter().copied().fold(f64::INFINITY, f64::min);
            (least >= -OVERHANG_MM).then(|| (seat, depths.iter().sum::<f64>()))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(seat, _)| seat)
}

/// Where the particles of `piece` start on its host, the cloth being at
/// `positions` (`rest`: on the pattern, m): point for point on it, a few
/// millimetres in or out.
pub(super) fn starts(
    seat: &Seat,
    piece: &Piece,
    locator: &Locator,
    rest: &[Vec2],
    positions: &[Vec3],
) -> Vec<(usize, Vec3)> {
    piece
        .particles
        .clone()
        .filter_map(|i| {
            let on = seat.apply(rest.get(i)?.as_dvec2() * 1000.0) / 1000.0;
            let (t, w) = locator.locate(seat.host, on.as_vec2())?;
            let [a, b, c] = t.map(|k| positions.get(k).copied());
            let (a, b, c) = (a?, b?, c?);
            let out = (b - a).cross(c - a).normalize_or_zero();
            let at = a * w.x + b * w.y + c * w.z;
            Some((i, at + out * STEP_M * f32::from(piece.tier)))
        })
        .collect()
}
