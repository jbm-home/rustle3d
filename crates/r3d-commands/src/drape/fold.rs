//! A front's lapel folded over along its roll line, with the pieces that
//! lie on it (spec 78; docs/physics.md, "A folded lapel").

use std::collections::BTreeMap;

use glam::{DVec2, Vec2, Vec3};
use r3d_core::{PanelId, Project};
use r3d_geom::polygon;
use r3d_sim::scene::Particle;

use super::seat::Seat;
use super::{Locator, Piece};

/// A facing cut a little smaller than its front may miss the roll line's
/// ends by this much (mm).
const REACH_MM: f64 = 1.0;
/// Points nearer the roll line than this are on it (mm).
pub(super) const ON_LINE_MM: f64 = 0.5;
/// The least area of a flap (mm²).
const LEAST_FLAP_MM2: f64 = 100.0;
/// How far each layer of the flap starts from the one under it (m).
const STEP_M: f32 = 0.004;
/// Points of the roll line checked to be inside the piece.
const LINE_POINTS: usize = 32;

/// Why a lapel cannot fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoFold {
    /// The line leaves the piece, or cuts nothing off.
    NoFlap,
    /// A piece lies on part of the flap only (a facing narrower than it).
    PartlyCovered,
}

/// How a piece folds.
#[derive(Debug, Clone)]
pub struct Fold {
    /// The front.
    pub(super) host: PanelId,
    /// The roll line on the front (mm), the flap on its left.
    line: [DVec2; 2],
    /// The same on the piece itself.
    pub(super) own: [DVec2; 2],
    /// How the piece lies on the front; none: it is the front.
    seat: Option<Seat>,
}

impl Fold {
    /// Point `p` of the piece on the front's pattern.
    fn on_front(&self, p: DVec2) -> DVec2 {
        self.seat.as_ref().map_or(p, |seat| seat.apply(p))
    }

    /// How far past the roll line point `p` of the piece is (mm), on the
    /// flap when positive.
    pub(super) fn past(&self, p: DVec2) -> f64 {
        past(self.line, self.on_front(p))
    }

    /// Where the flap's point `p` comes to lie on the front, and the point
    /// of the roll line it turns about.
    fn turned(&self, p: DVec2) -> (DVec2, DVec2) {
        let [a, b] = self.line;
        let (p, dir) = (self.on_front(p), (b - a).normalize_or_zero());
        let foot = a + dir * (p - a).dot(dir);
        (2.0 * foot - p, foot)
    }

    /// Whether the flap of `piece` hung otherwise in a drape with the folds
    /// `old`: flat, or folded along another line, the piece having moved
    /// `by` on the board since (m).
    pub(super) fn newly(&self, old: &BTreeMap<PanelId, Fold>, piece: &Piece, by: Vec2) -> bool {
        let by = by.as_dvec2() * 1000.0;
        old.get(&piece.panel).is_none_or(|was| {
            let mut ends = self.own.iter().zip(was.own);
            ends.any(|(a, b)| a.distance(b + by) > REACH_MM)
        })
    }
}

fn past([a, b]: [DVec2; 2], p: DVec2) -> f64 {
    (b - a).normalize_or_zero().perp_dot(p - a)
}

/// The roll line of piece `id`'s lapel, folded or not, the flap on its
/// left: the smaller part it cuts off.
pub(crate) fn roll_line(project: &Project, id: PanelId) -> Option<Result<[DVec2; 2], NoFold>> {
    let panel = project.panel(id)?;
    let line = project.lapel_line(id)?;
    let lapel = panel.lapel?;
    let outline = project.panel_outline(id)?;
    let holes = project.hole_outlines(id);
    let inside = (1..LINE_POINTS).all(|k| {
        let p = line[0].lerp(line[1], k as f64 / LINE_POINTS as f64);
        polygon::contains(&outline, p) && !holes.iter().any(|h| polygon::contains(h, p))
    });
    // The contour from one end to the other, on the right of the line back.
    let mut part = Vec::new();
    let first = panel
        .contour
        .iter()
        .position(|e| project.edge(*e).is_some_and(|e| e.start == lapel.from))?;
    for e in panel
        .contour
        .iter()
        .cycle()
        .skip(first)
        .take(panel.contour.len())
    {
        let pts = project.edge_polyline(*e)?;
        part.extend(pts.iter().take(pts.len().saturating_sub(1)));
        if project.edge(*e)?.end == lapel.to {
            break;
        }
    }
    part.push(line[1]);
    let area = polygon::signed_area(&part).abs();
    let rest = polygon::signed_area(&outline).abs() - area;
    if !inside || area.min(rest) < LEAST_FLAP_MM2 {
        return Some(Err(NoFold::NoFlap));
    }
    let [from, to] = line;
    Some(Ok(if area <= rest { [to, from] } else { [from, to] }))
}

/// Whether point `at` of piece `id` is on its lapel's flap.
pub(crate) fn on_flap(project: &Project, id: PanelId, at: DVec2) -> bool {
    roll_line(project, id)
        .and_then(Result::ok)
        .is_some_and(|line| past(line, at) > 0.0)
}

/// How piece `id` and those that lie on it fold, when its lapel is worn
/// folded.
pub(crate) fn folded(
    project: &Project,
    seats: &BTreeMap<PanelId, Seat>,
    id: PanelId,
) -> Result<Vec<(PanelId, Fold)>, NoFold> {
    if !project
        .panel(id)
        .and_then(|p| p.lapel)
        .is_some_and(|l| l.folded)
    {
        return Ok(Vec::new());
    }
    let Some(line) = roll_line(project, id) else {
        return Ok(Vec::new());
    };
    let line = line?;
    let mut out = vec![(
        id,
        Fold {
            host: id,
            line,
            own: line,
            seat: None,
        },
    )];
    for (piece, seat) in seats.iter().filter(|(_, s)| s.host == id) {
        let Some(outline) = project.panel_outline(*piece) else {
            continue;
        };
        if outline
            .iter()
            .all(|p| past(line, seat.apply(*p)) < REACH_MM)
        {
            continue;
        }
        // It folds along a line of its own mesh, from edge to edge.
        let ends = line.map(|p| {
            let p = seat.undo(p)?;
            let corner = outline
                .iter()
                .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))?;
            (corner.distance(p) < REACH_MM).then_some(*corner)
        });
        let [Some(a), Some(b)] = ends else {
            return Err(NoFold::PartlyCovered);
        };
        let whole = (1..LINE_POINTS)
            .all(|k| polygon::contains(&outline, a.lerp(b, k as f64 / LINE_POINTS as f64)));
        if !whole {
            return Err(NoFold::PartlyCovered);
        }
        out.push((
            *piece,
            Fold {
                host: id,
                line,
                own: [a, b],
                seat: Some(seat.clone()),
            },
        ));
    }
    Ok(out)
}

/// How each placed piece folds. The commands keep every lapel foldable; one
/// in a file made otherwise lies flat.
pub(super) fn folds(project: &Project, seats: &BTreeMap<PanelId, Seat>) -> BTreeMap<PanelId, Fold> {
    project
        .panels()
        .iter()
        .filter(|(_, p)| p.placement.is_some() && p.lapel.is_some())
        .flat_map(|(id, _)| folded(project, seats, *id).unwrap_or_default())
        .collect()
}

/// Start the flaps of `folds` that are `chosen` folded over the front,
/// where the `particles` are: each point over the one it is the mirror
/// image of across the roll line. `rank`: a piece's place among the flap's
/// layers, from the front out.
pub(super) fn fold_over(
    folds: &BTreeMap<PanelId, Fold>,
    pieces: &[Piece],
    particles: &mut [Particle],
    rank: impl Fn(&Piece) -> f32,
    chosen: impl Fn(&Piece, &Fold) -> bool,
) {
    let on: Vec<(&Fold, &Piece)> = pieces
        .iter()
        .filter_map(|p| Some((folds.get(&p.panel)?, p)))
        .filter(|(fold, piece)| chosen(piece, fold))
        .collect();
    if on.is_empty() {
        return;
    }
    let (rest, positions) = now(particles);
    let locator = Locator::of(rest, pieces);
    for (fold, piece) in on {
        let out_by = STEP_M * rank(piece);
        for p in flap(fold, piece, particles) {
            let (to, _) = fold.turned(p.rest.as_dvec2() * 1000.0);
            let Some((t, w)) = locator.locate(fold.host, (to / 1000.0).as_vec2()) else {
                continue;
            };
            if let [Some(a), Some(b), Some(c)] = t.map(|k| positions.get(k).copied()) {
                let out = (b - a).cross(c - a).normalize_or_zero();
                p.position = a * w.x + b * w.y + c * w.z + out * out_by;
            }
        }
    }
}

/// Turn the flaps of `folds`, no longer folded, back about their roll
/// lines, where the `particles` are.
pub(super) fn unfold(
    folds: &BTreeMap<PanelId, Fold>,
    pieces: &[Piece],
    particles: &mut [Particle],
    chosen: impl Fn(&Piece) -> bool,
) {
    let (rest, positions) = now(particles);
    let locator = Locator::of(rest, pieces);
    for piece in pieces.iter().filter(|p| chosen(p)) {
        let Some(fold) = folds.get(&piece.panel) else {
            continue;
        };
        for p in flap(fold, piece, particles) {
            let (_, foot) = fold.turned(p.rest.as_dvec2() * 1000.0);
            let foot = (foot / 1000.0).as_vec2();
            if let Some(about) = locator.position(fold.host, foot, &positions) {
                p.position = 2.0 * about - p.position;
            }
        }
    }
}

/// The particles of `piece` on its flap that nothing pins.
fn flap<'a>(
    fold: &'a Fold,
    piece: &Piece,
    particles: &'a mut [Particle],
) -> impl Iterator<Item = &'a mut Particle> {
    particles
        .get_mut(piece.particles.clone())
        .unwrap_or_default()
        .iter_mut()
        .filter(|p| !p.pinned && fold.past(p.rest.as_dvec2() * 1000.0) > ON_LINE_MM)
}

fn now(particles: &[Particle]) -> (Vec<Vec2>, Vec<Vec3>) {
    particles.iter().map(|p| (p.rest, p.position)).unzip()
}
