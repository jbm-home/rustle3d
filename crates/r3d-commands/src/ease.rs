//! Ease on the flat pattern (`docs/specs/77-add-ease.md`): how much wider
//! than the body a garment is at each level, and where the points of its
//! pieces go to make it wider at one level while others stay.
//!
//! A garment is read as rings of pieces side by side around the body or a
//! limb, joined by upright seams. The seams that follow each other from
//! piece to piece are one line; the change is shared equally between the
//! lines of a ring, half of it on each side. The sides are then matched as
//! grading does (`grade_drawn`), those that grew hardly moving.

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::body::Measure;
use r3d_core::{
    Around, Avatar, Edge, EdgeCurve, EdgeId, GarmentId, Grading, PanelId, Point, PointId, Project,
    SeamId, SeamSide, Size, Transaction,
};
use r3d_geom::{CubicBez, DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::{mirrored_source, sync_derived};
use crate::error::CommandError;
use crate::grade_drawn::{
    BUST_UP, Garment, KNEE_UP, Laid, Matching, SHOULDER_UP, UPPER_ARM, between, followed, joins,
    least_moves, run_of,
};

/// A waist or a hip seam this near the body's own level is the garment's
/// level (cm).
const LEVEL_CM: f64 = 4.0;
/// A piece narrower than this is a band, not a part of the way around
/// (mm).
const BAND_MM: f64 = 60.0;
/// A ring this much narrower than the widest does not go all around: a
/// facing, a pocket.
const PARTIAL: f64 = 0.35;
/// An armhole climbs at least this far from the side seam's top (mm).
const ARMHOLE_MM: f64 = 40.0;
/// How far the armhole goes down for how far it goes out.
const ARMHOLE_DOWN: f64 = 0.5;
/// A side seam that starts under this has no chest: from the waist up to
/// the nape.
const LEAST_CHEST_UP: f64 = 0.2;
/// How far a line's top is under the shoulders for the change to stay
/// whole up to it: a side seam, not a seam that runs to the shoulder (cm).
const UNDER_SHOULDER_CM: f64 = 5.0;
/// A sleeve that ends this near the wrist tapers to its own end (cm).
const WRIST_CM: f64 = 10.0;
/// A point this near a level needs no other there (mm).
const AT_POINT_MM: f64 = 5.0;
/// Seams are matched to this (mm), in at most this many steps.
const MATCHED_MM: f64 = 0.02;
const STEPS: usize = 12;
/// The change is made in this many parts, the seams matched after each.
const STAGES: usize = 16;
/// Less cloth than this share of the body does not go around it: a strip
/// between the legs.
const AROUND: f64 = 0.6;
/// A growth smaller than this is none (mm).
const SAME_MM: f64 = 0.2;

/// A place around the body where ease is read or added.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EaseLevel {
    /// The fullest part of the bust.
    Chest,
    Waist,
    /// The fullest part of the hips.
    Hips,
    /// The top of each arm.
    UpperArm,
    /// The top of each leg.
    Thigh,
}

impl EaseLevel {
    pub const ALL: [EaseLevel; 5] = [
        EaseLevel::Chest,
        EaseLevel::Waist,
        EaseLevel::Hips,
        EaseLevel::UpperArm,
        EaseLevel::Thigh,
    ];

    /// How high it is on what goes around `around`: cm above the floor, or
    /// on an arm below the shoulder (negative). `None`: not there.
    fn up(self, avatar: &Avatar, around: Around) -> Option<f64> {
        let of = |m| avatar.measure(m).cm;
        let waist = of(Measure::WaistHeight);
        let hips = of(Measure::HipHeight).min(waist);
        match (self, limb(around)) {
            (EaseLevel::UpperArm, Limb::Arm) => Some(-of(Measure::ArmLength) * UPPER_ARM),
            (EaseLevel::UpperArm, _) | (_, Limb::Arm | Limb::None) => None,
            (EaseLevel::Thigh, Limb::Leg) => Some(of(Measure::InsideLeg).min(hips)),
            (EaseLevel::Thigh, _) => None,
            (EaseLevel::Chest, _) => Some(waist + BUST_UP * of(Measure::BackWaistLength)),
            (EaseLevel::Waist, _) => Some(waist),
            (EaseLevel::Hips, _) => Some(hips),
        }
    }

    /// The body's girth there (mm).
    fn body_mm(self, avatar: &Avatar) -> f64 {
        10.0 * match self {
            EaseLevel::Chest => avatar.body.bust_cm,
            EaseLevel::Waist => avatar.body.waist_cm,
            EaseLevel::Hips => avatar.body.hips_cm,
            EaseLevel::UpperArm => avatar.measure(Measure::UpperArm).cm,
            EaseLevel::Thigh => avatar.measure(Measure::Thigh).cm,
        }
    }

    /// Whether it is taken around each arm or leg.
    pub fn on_limb(self) -> bool {
        matches!(self, EaseLevel::UpperArm | EaseLevel::Thigh)
    }

    /// Whether a seam or a hem near it is the garment's own level.
    fn settles(self) -> bool {
        matches!(self, EaseLevel::Waist | EaseLevel::Hips)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Limb {
    Body,
    Arm,
    Leg,
    None,
}

fn limb(around: Around) -> Limb {
    match around {
        Around::Body => Limb::Body,
        Around::LeftArm | Around::RightArm => Limb::Arm,
        Around::LeftLeg | Around::RightLeg => Limb::Leg,
        Around::Neck | Around::Head | Around::Flat => Limb::None,
    }
}

/// What happens to the hem under the level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HemEase {
    /// It grows as much, so that the cloth falls straight.
    #[default]
    Straight,
    /// It stays as wide: the change runs to nothing there.
    Keep,
}

/// What `garment.add_ease` was asked.
pub(crate) struct Request {
    pub garment: GarmentId,
    pub at: EaseLevel,
    pub mm: f64,
    pub keep: Option<BTreeSet<EaseLevel>>,
    pub hem: HemEase,
    pub seams: Option<BTreeSet<SeamId>>,
    pub panels: Option<BTreeSet<PanelId>>,
}

/// The girth of the pattern at a level, and the body's (mm).
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct LevelEase {
    pub at: EaseLevel,
    pub body_mm: f64,
    pub garment_mm: f64,
    pub ease_mm: f64,
}

/// One side of an upright seam: the outline edges it runs along, in the
/// order of the outline.
struct Run {
    panel: PanelId,
    edges: Vec<EdgeId>,
}

/// A seam or a zipper from one piece to the next around the body.
struct Upright<'a> {
    seam: Option<SeamId>,
    a: &'a SeamSide,
    b: &'a SeamSide,
    /// From the left half of the body to the right one: a centre seam of
    /// trousers.
    centre: bool,
    /// The upright seams that follow each other share this.
    line: usize,
}

/// Why a line is left alone unless it is named.
#[derive(Clone, Copy, Debug, Default)]
struct Line {
    opening: bool,
    /// The crotch or the inside of the leg.
    between_legs: bool,
}

struct Reading<'a> {
    p: &'a Project,
    avatar: &'a Avatar,
    garment: Garment<'a>,
    uprights: Vec<Upright<'a>>,
    lines: BTreeMap<usize, Line>,
    /// The rings that go all around.
    whole: BTreeSet<usize>,
}

/// How high the pattern's `y` is on the body (cm; under the shoulder on an
/// arm, negative).
fn up(piece: &Laid, y: f64, shoulder_cm: f64) -> f64 {
    let place = piece.place(y, shoulder_cm);
    if piece.on_arm() { -place } else { place }
}

fn on_arm(p: &Project, panel: PanelId) -> bool {
    let place = p.panel(panel).and_then(|pn| pn.placement);
    place.is_some_and(|at| limb(at.around) == Limb::Arm)
}

/// The two ends of a dart meet at its point.
fn is_dart(p: &Project, a: &SeamSide, b: &SeamSide) -> bool {
    let shared = |x: Option<PointId>, y: Option<PointId>| x.is_some() && x == y;
    p.side_panel(a) == p.side_panel(b)
        && (shared(p.walk_start(a), p.walk_start(b)) || shared(p.walk_end(a), p.walk_end(b)))
}

fn is_upright(p: &Project, side: &SeamSide) -> bool {
    run_of(p, side).is_some_and(|d| d.y.abs() > d.x.abs())
}

/// Where a polyline crosses `y` first: the length to there and the
/// abscissa.
fn crossing(line: &[DVec2], y: f64) -> Option<(f64, f64)> {
    let mut length = 0.0;
    for w in line.windows(2) {
        let [a, b] = w else { continue };
        let step = a.distance(*b);
        if (a.y - y) * (b.y - y) <= 0.0 && a.y != b.y {
            let t = (y - a.y) / (b.y - a.y);
            return Some((length + t * step, a.x + t * (b.x - a.x)));
        }
        length += step;
    }
    None
}

/// The drawn edge an edge follows: itself, unless it is on a linked copy
/// or a reflected half.
fn drawn_edge(p: &Project, edge: EdgeId) -> EdgeId {
    let edge = mirrored_source(p, edge).map_or(edge, |(source, _)| source);
    p.edge(edge)
        .and_then(|e| p.panel(e.panel)?.symmetry.as_ref())
        .and_then(|s| s.edges.iter().find(|[_, twin]| *twin == edge))
        .map_or(edge, |[drawn, _]| *drawn)
}

impl<'a> Reading<'a> {
    fn new(p: &'a Project, avatar: &'a Avatar, id: GarmentId) -> Self {
        let mut out = Self {
            p,
            avatar,
            garment: Garment::new(p, avatar, id),
            uprights: Vec::new(),
            lines: BTreeMap::new(),
            whole: BTreeSet::new(),
        };
        out.find_uprights();
        out.find_whole_rings();
        out.join_lines();
        out
    }

    fn laid(&self, panel: PanelId) -> Option<&Laid> {
        self.garment.laid.get(&panel)
    }

    fn up(&self, piece: &Laid, y: f64) -> f64 {
        up(piece, y, self.garment.shoulder_cm)
    }

    /// The pattern's `y` at a height.
    fn y_at(&self, piece: &Laid, h: f64) -> f64 {
        piece.max.y - (self.up(piece, piece.max.y) - h) * 10.0
    }

    fn ring(&self, ring: usize) -> impl Iterator<Item = (&PanelId, &Laid)> {
        self.garment
            .laid
            .iter()
            .filter(move |(_, l)| l.ring == ring)
    }

    /// The pieces' widths at a height, added up (mm).
    fn breadth(&self, ring: usize, h: f64) -> f64 {
        self.ring(ring)
            .map(|(_, l)| {
                let place = if l.on_arm() { -h } else { h };
                l.width(place, self.garment.shoulder_cm)
            })
            .sum()
    }

    fn find_whole_rings(&mut self) {
        let mut widest: BTreeMap<usize, (Around, f64)> = BTreeMap::new();
        for l in self.garment.laid.values() {
            let at = widest.entry(l.ring).or_insert((l.around, 0.0));
            at.1 += l.max.x - l.min.x - l.gathers;
        }
        for (ring, (around, width)) in &widest {
            let most = widest
                .values()
                .filter(|(a, _)| limb(*a) == limb(*around))
                .fold(0.0, |m: f64, (_, w)| m.max(*w));
            let main = self
                .ring(*ring)
                .any(|(id, _)| self.p.panel(*id).is_some_and(|pn| pn.tier == 0));
            // Its pieces meet side by side: not a circle skirt's, whose
            // seams run away from the body.
            let closes = self.ring(*ring).any(|(id, _)| {
                let on = |s: &SeamSide| self.p.side_panel(s) == Some(*id);
                self.uprights.iter().any(|u| on(u.a) || on(u.b))
                    || self
                        .p
                        .buttons()
                        .values()
                        .any(|b| b.panel == *id || b.hole.panel == *id)
            });
            if main && closes && *width >= PARTIAL * most {
                self.whole.insert(*ring);
            }
        }
    }

    fn find_uprights(&mut self) {
        let p = self.p;
        let seams = p.seams().iter().map(|(id, s)| (Some(*id), &s.a, &s.b));
        let zippers = p.zippers().values().flat_map(|z| z.facing());
        for (seam, a, b) in seams.chain(zippers.map(|(a, b)| (None, a, b))) {
            let (Some(pa), Some(pb)) = (p.side_panel(a), p.side_panel(b)) else {
                continue;
            };
            let (Some(la), Some(lb)) = (self.laid(pa), self.laid(pb)) else {
                continue;
            };
            let centre = la.around != lb.around
                && limb(la.around) == Limb::Leg
                && limb(lb.around) == Limb::Leg;
            let tier = |id| p.panel(id).map(|pn| pn.tier);
            let band = |l: &Laid| l.max.x - l.min.x < BAND_MM;
            let around = (la.around == lb.around || centre)
                && tier(pa) == tier(pb)
                && a.line.is_none()
                && b.line.is_none()
                && !band(la)
                && !band(lb)
                && is_upright(p, a)
                && is_upright(p, b)
                && !is_dart(p, a, b);
            if around {
                let line = self.uprights.len();
                self.uprights.push(Upright {
                    seam,
                    a,
                    b,
                    centre,
                    line,
                });
            }
        }
    }

    /// Number the lines: seams that go on from piece to piece, or along
    /// the same edge. Centre seams of trousers make their own.
    fn join_lines(&mut self) {
        let p = self.p;
        // Each corner by the corners sewn to it.
        let mut corners: BTreeMap<PointId, PointId> = BTreeMap::new();
        let mut corner = |point: PointId| {
            if let Some(found) = corners.get(&point) {
                return *found;
            }
            let sewn = p.sewn_points(point);
            let first = sewn.first().copied().unwrap_or(point);
            for q in sewn {
                corners.insert(q, first);
            }
            first
        };
        let ends: Vec<(BTreeSet<PointId>, BTreeSet<EdgeId>)> = self
            .uprights
            .iter()
            .map(|u| {
                let points = [u.a, u.b]
                    .into_iter()
                    .flat_map(|s| [p.walk_start(s), p.walk_end(s)])
                    .flatten()
                    .map(&mut corner)
                    .collect();
                let edges = u.a.edges.iter().chain(&u.b.edges).copied().collect();
                (points, edges)
            })
            .collect();
        for i in 0..ends.len() {
            for j in 0..i {
                let (Some(x), Some(y)) = (ends.get(i), ends.get(j)) else {
                    continue;
                };
                let (Some(u), Some(v)) = (self.uprights.get(i), self.uprights.get(j)) else {
                    continue;
                };
                if u.centre != v.centre || (x.0.is_disjoint(&y.0) && x.1.is_disjoint(&y.1)) {
                    continue;
                }
                let (from, into) = (u.line, v.line);
                for w in self.uprights.iter_mut().filter(|w| w.line == from) {
                    w.line = into;
                }
            }
        }
        let crotch: BTreeSet<PointId> = self
            .uprights
            .iter()
            .zip(&ends)
            .filter(|(u, _)| u.centre)
            .flat_map(|(_, e)| e.0.iter().copied())
            .collect();
        for (u, e) in self.uprights.iter().zip(&ends) {
            let line = self.lines.entry(u.line).or_default();
            line.opening |= u.seam.is_none();
            let on_leg = p
                .side_panel(u.a)
                .and_then(|id| self.garment.laid.get(&id))
                .is_some_and(|l| limb(l.around) == Limb::Leg);
            line.between_legs |= u.centre || (on_leg && !e.0.is_disjoint(&crotch));
        }
    }

    /// The runs of an upright, each going on down the free edges under it
    /// (a slit, to the hem).
    fn runs(&self, u: &Upright<'_>) -> Vec<Run> {
        let p = self.p;
        [u.a, u.b]
            .into_iter()
            .filter_map(|side| {
                let panel = p.side_panel(side)?;
                let mut edges = side.edges.clone();
                let contour = &p.panel(panel)?.contour;
                let rises = run_of(
                    p,
                    &SeamSide {
                        reversed: false,
                        ..side.clone()
                    },
                )?
                .y > 0.0;
                // The outline goes up along the run: what is under it comes
                // before, else after.
                for _ in 0..contour.len() {
                    let end = if rises { edges.first() } else { edges.last() }?;
                    let k = contour.iter().position(|e| e == end)?;
                    let n = contour.len();
                    let next = *contour.get(if rises { k + n - 1 } else { k + 1 } % n)?;
                    let line = p.edge_polyline(next)?;
                    let d = *line.last()? - *line.first()?;
                    let down = if rises { d.y > 0.0 } else { d.y < 0.0 };
                    if edges.contains(&next)
                        || p.seams_of(next).next().is_some()
                        || !down
                        || d.y.abs() < 2.0 * d.x.abs()
                    {
                        break;
                    }
                    if rises {
                        edges.insert(0, next);
                    } else {
                        edges.push(next);
                    }
                }
                Some(Run { panel, edges })
            })
            .collect()
    }

    /// How high the shoulders' tips are (cm).
    fn shoulder(&self) -> f64 {
        self.avatar.measure(Measure::WaistHeight).cm
            + SHOULDER_UP * self.avatar.measure(Measure::BackWaistLength).cm
    }

    /// The lowest and the highest place of a run on the body.
    fn reach(&self, run: &Run) -> Option<(f64, f64)> {
        let piece = self.laid(run.panel)?;
        let ends = self
            .vertices(run)
            .into_iter()
            .filter_map(|v| Some(self.up(piece, self.p.point(v)?.pos.y)));
        ends.fold(None, |m: Option<(f64, f64)>, h| {
            Some(m.map_or((h, h), |(a, b)| (a.min(h), b.max(h))))
        })
    }

    /// The outline points of a run, in the outline's order.
    fn vertices(&self, run: &Run) -> Vec<PointId> {
        let mut out = Vec::new();
        for e in run.edges.iter().filter_map(|e| self.p.edge(*e)) {
            if out.last() != Some(&e.start) {
                out.push(e.start);
            }
            out.push(e.end);
        }
        out
    }

    /// Where the garment's own level is: from the lowest to the highest
    /// seam or end near the body's, or the body's.
    fn level(&self, at: EaseLevel, around: Around) -> Option<(f64, f64)> {
        let h = at.up(self.avatar, around)?;
        if matches!(
            at,
            EaseLevel::Chest | EaseLevel::UpperArm | EaseLevel::Thigh
        ) {
            // Under the armhole or the crotch, where the seam of the side,
            // of the sleeve or of the inside of the leg starts: the lowest
            // one's top, on the pieces it joins.
            let mut tops: BTreeMap<(usize, PanelId), f64> = BTreeMap::new();
            let starts = |u: &&Upright<'_>| {
                let inside = self.lines.get(&u.line).is_some_and(|l| l.between_legs);
                at != EaseLevel::Thigh || (inside && !u.centre)
            };
            for u in self.uprights.iter().filter(starts) {
                for side in [u.a, u.b] {
                    let Some(id) = self.p.side_panel(side) else {
                        continue;
                    };
                    let (Some(l), Some(line)) = (self.laid(id), self.p.side_polyline(side)) else {
                        continue;
                    };
                    if self.whole.contains(&l.ring) && limb(l.around) == limb(around) {
                        let top = line.iter().map(|q| q.y).fold(f64::MIN, f64::max);
                        let at = tops.entry((u.line, id)).or_insert(f64::MIN);
                        *at = at.max(self.up(l, top));
                    }
                }
            }
            let h = tops.values().copied().fold(h, f64::min);
            let least = self.avatar.measure(Measure::WaistHeight).cm
                + LEAST_CHEST_UP * self.avatar.measure(Measure::BackWaistLength).cm;
            return (at != EaseLevel::Chest || h > least).then_some((h, h));
        }
        if !at.settles() {
            return Some((h, h));
        }
        let mut found: Option<(f64, f64)> = None;
        for l in self.garment.laid.values() {
            if limb(l.around) != limb(around) || !self.whole.contains(&l.ring) {
                continue;
            }
            for end in [self.up(l, l.max.y), self.up(l, l.min.y)] {
                if (end - h).abs() <= LEVEL_CM {
                    found = Some(found.map_or((end, end), |(a, b)| (a.min(end), b.max(end))));
                }
            }
        }
        Some(found.unwrap_or((h, h)))
    }

    /// The whole rings at a height around parts of the kind of `kind`, but
    /// those under a wider one: the outer ring on the body, or on each
    /// leg or arm.
    fn rings_at(&self, kind: Limb, h: f64) -> Vec<usize> {
        let mut best: BTreeMap<u8, (usize, f64)> = BTreeMap::new();
        for ring in &self.whole {
            let Some((_, l)) = self.ring(*ring).next() else {
                continue;
            };
            if limb(l.around) != kind {
                continue;
            }
            let width = self.breadth(*ring, h);
            let at = best.entry(l.around as u8).or_insert((*ring, 0.0));
            if width > at.1 {
                *at = (*ring, width);
            }
        }
        best.into_values()
            .filter(|(_, w)| *w > 0.0)
            .map(|(r, _)| r)
            .collect()
    }

    /// The cloth around the body in a ring at a height (mm): its pieces'
    /// widths less darts, pleats, gathers and what overlaps at buttons.
    fn girth(&self, ring: usize, h: f64) -> f64 {
        let p = self.p;
        let mut out = self.breadth(ring, h);
        let near = |l: &Laid, y: f64| (self.up(l, y) - h).abs() < LEVEL_CM;
        let member = |id: PanelId| self.laid(id).filter(|l| l.ring == ring);
        for (a, b, gathered) in joins(p) {
            let (Some(pa), Some(pb)) = (p.side_panel(a), p.side_panel(b)) else {
                continue;
            };
            let (Some(xa), Some(xb)) = (p.side_polyline(a), p.side_polyline(b)) else {
                continue;
            };
            let middle =
                |line: &[DVec2]| line.iter().map(|q| q.y).sum::<f64>() / line.len().max(1) as f64;
            if pa == pb
                && let Some(l) = member(pa)
            {
                if is_dart(p, a, b) {
                    let y = self.y_at(l, h);
                    // Over the mouth of the dart, as wide as it is there.
                    let top = |line: &[DVec2]| line.iter().map(|q| q.y).fold(f64::MIN, f64::max);
                    let y = if near(l, top(&xa)) {
                        y.min(top(&xa)).min(top(&xb))
                    } else {
                        y
                    };
                    if let (Some((_, x)), Some((_, z))) = (crossing(&xa, y), crossing(&xb, y)) {
                        out -= (x - z).abs();
                    }
                } else if !is_upright(p, a) && near(l, middle(&xa)) {
                    // A pleat folds both its halves under.
                    out -= p.side_length(a).unwrap_or(0.0) + p.side_length(b).unwrap_or(0.0);
                }
                continue;
            }
            let (Some(la), Some(lb)) = (p.side_length(a), p.side_length(b)) else {
                continue;
            };
            let (long, id, line) = if la > lb { (a, pa, &xa) } else { (b, pb, &xb) };
            if gathered
                && !is_upright(p, long)
                && let Some(l) = member(id)
                && near(l, middle(line))
            {
                out -= (la - lb).abs();
            }
        }
        // One overlap for each pair of pieces buttoned: at the button
        // nearest to the height.
        let mut overlaps: BTreeMap<(PanelId, PanelId), (f64, f64)> = BTreeMap::new();
        for b in p.buttons().values() {
            let past = |id: PanelId, at: DVec2| {
                let l = member(id)?;
                let outline = p.panel_outline(id)?;
                let closed: Vec<DVec2> = outline.iter().chain(outline.first()).copied().collect();
                let side = closed
                    .windows(2)
                    .filter_map(|w| crossing(w, at.y))
                    .map(|(_, x)| (x - at.x).abs())
                    .fold(f64::MAX, f64::min);
                Some((side, (self.up(l, at.y) - h).abs()))
            };
            let (Some((x, dx)), Some((z, _))) =
                (past(b.panel, b.at), past(b.hole.panel, b.hole.at))
            else {
                continue;
            };
            let pair = (b.panel.min(b.hole.panel), b.panel.max(b.hole.panel));
            let at = overlaps.entry(pair).or_insert((f64::MAX, 0.0));
            if dx < at.0 {
                *at = (dx, x + z);
            }
        }
        out - overlaps.values().map(|(_, o)| o).sum::<f64>()
    }

    /// The girth of the garment at a level (mm), if it goes around there.
    fn girth_at(&self, at: EaseLevel) -> Option<f64> {
        let limbs: &[Around] = match at {
            EaseLevel::UpperArm => &[Around::LeftArm],
            EaseLevel::Thigh => &[Around::LeftLeg],
            _ => &[Around::Body, Around::LeftLeg],
        };
        limbs.iter().find_map(|around| {
            let (low, high) = self.level(at, *around)?;
            [low, high].into_iter().find_map(|h| {
                let girths: Vec<f64> = self
                    .rings_at(limb(*around), h)
                    .into_iter()
                    .map(|r| self.girth(r, h))
                    .collect();
                let mean = girths.iter().sum::<f64>() / girths.len().max(1) as f64;
                let legs = limb(*around) == Limb::Leg && !at.on_limb();
                let girth = if legs { 2.0 * mean } else { mean };
                (girth > AROUND * at.body_mm(self.avatar)).then_some(girth)
            })
        })
    }
}

/// The ease at each level the garment goes around.
pub(crate) fn levels(p: &Project, avatar: &Avatar, garment: GarmentId) -> Vec<LevelEase> {
    let reading = Reading::new(p, avatar, garment);
    EaseLevel::ALL
        .into_iter()
        .filter_map(|at| {
            let garment_mm = reading.girth_at(at)?;
            let body_mm = at.body_mm(avatar);
            Some(LevelEase {
                at,
                body_mm,
                garment_mm,
                ease_mm: garment_mm - body_mm,
            })
        })
        .collect()
}

/// The lines that take the ease, and how it runs along them.
pub(crate) struct Plan<'a> {
    reading: Reading<'a>,
    request: &'a Request,
    lines: BTreeSet<usize>,
}

/// Why no ease can be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoPlan {
    /// The garment does not go around the body there.
    NotThere,
    /// It does, but no upright seam can take it.
    NoSeam,
}

/// Where points go, and what the change did.
pub(crate) struct Moved {
    /// The project with its points moved, otherwise the same.
    pub project: Project,
    pub panels: BTreeSet<PanelId>,
    pub seams: Vec<SeamId>,
    /// How far each side moved, at most (mm).
    pub each_side_mm: f64,
    /// Seams whose sides no longer differ by as much as before: by how
    /// much more (mm).
    pub differences: Vec<(SeamId, f64)>,
}

/// The weight of the change by height (cm), whole at 1.
type Profile = Vec<(f64, f64)>;

impl<'a> Plan<'a> {
    pub fn new(p: &'a Project, avatar: &'a Avatar, request: &'a Request) -> Result<Self, NoPlan> {
        let reading = Reading::new(p, avatar, request.garment);
        if reading.girth_at(request.at).is_none() {
            return Err(NoPlan::NotThere);
        }
        let mut out = Self {
            reading,
            request,
            lines: BTreeSet::new(),
        };
        out.choose();
        // Something of a line must be where the change is.
        let takes = out
            .chosen()
            .any(|u| out.takes(u) && out.reading.runs(u).iter().any(|r| out.crosses(r)));
        if takes { Ok(out) } else { Err(NoPlan::NoSeam) }
    }

    /// Whether the level asked for is taken on this seam's own pieces.
    fn takes(&self, u: &Upright<'_>) -> bool {
        self.around(u)
            .is_some_and(|a| self.request.at.up(self.reading.avatar, a).is_some())
    }

    fn around(&self, u: &Upright<'_>) -> Option<Around> {
        let id = self.reading.p.side_panel(u.a)?;
        Some(self.reading.laid(id)?.around)
    }

    /// Whether a run reaches the level.
    fn crosses(&self, run: &Run) -> bool {
        let r = &self.reading;
        let level = r
            .laid(run.panel)
            .and_then(|l| r.level(self.request.at, l.around));
        level
            .zip(r.reach(run))
            .is_some_and(|((low, high), (a, b))| {
                let near = AT_POINT_MM / 10.0;
                a <= high + near && b >= low - near
            })
    }

    fn chosen(&self) -> impl Iterator<Item = &Upright<'a>> {
        let uprights = self.reading.uprights.iter();
        uprights.filter(|u| self.lines.contains(&u.line))
    }

    fn choose(&mut self) {
        let r = &self.reading;
        let p = r.p;
        let mut lines: BTreeSet<usize> = match &self.request.seams {
            Some(named) => r
                .uprights
                .iter()
                .filter(|u| u.seam.is_some_and(|s| named.contains(&s)))
                .map(|u| u.line)
                .collect(),
            None => r
                .lines
                .iter()
                .filter(|(_, l)| !l.opening && !l.between_legs)
                .map(|(k, _)| *k)
                .collect(),
        };
        if let Some(panels) = &self.request.panels {
            let on: BTreeSet<usize> = r
                .uprights
                .iter()
                .filter(|u| {
                    [u.a, u.b]
                        .iter()
                        .any(|s| p.side_panel(s).is_some_and(|id| panels.contains(&id)))
                })
                .map(|u| u.line)
                .collect();
            lines.retain(|l| on.contains(l));
        }
        // What is drawn once moves everywhere it shows: a line and its
        // mirror image go together.
        let mut drawn: BTreeMap<usize, BTreeSet<EdgeId>> = BTreeMap::new();
        for u in &r.uprights {
            let edges = u.a.edges.iter().chain(&u.b.edges);
            drawn
                .entry(u.line)
                .or_default()
                .extend(edges.map(|e| drawn_edge(p, *e)));
        }
        loop {
            let before = lines.len();
            let tied: Vec<(usize, usize)> = lines
                .iter()
                .flat_map(|l| {
                    let mine = drawn.get(l);
                    drawn
                        .iter()
                        .filter(move |(k, e)| *k != l && mine.is_some_and(|m| !m.is_disjoint(e)))
                        .map(move |(k, _)| (*l, *k))
                })
                .filter(|(_, k)| !lines.contains(k))
                .collect();
            for (l, k) in tied {
                if self.request.seams.is_some() || self.request.panels.is_some() {
                    lines.insert(k);
                } else {
                    // Its image is left alone: so is it.
                    lines.remove(&l);
                }
            }
            if lines.len() == before {
                break;
            }
        }
        self.lines = lines;
    }

    /// How the change runs along a line on what goes around `around`:
    /// whole up to its top when it ends under the shoulders.
    fn profile(&self, line: usize, around: Around) -> Profile {
        let r = &self.reading;
        let (end, top) = self.ends(line, around);
        // From the top of the sleeve's seam to the wrist: the sleeve's top
        // gets lower as it gets wider, its seam stays.
        let wrist = top - r.avatar.measure(Measure::ArmLength).cm * (1.0 - UPPER_ARM);
        let wrist = if (end - wrist).abs() < WRIST_CM {
            end
        } else {
            wrist
        };
        let at = self.request.at;
        let Some((low, high)) = r.level(at, around) else {
            // The sleeve under a chest made wider.
            return vec![(wrist, 0.0), (top, 1.0)];
        };
        let mut out = vec![(low, 1.0), (high, 1.0)];
        let kept: Vec<(f64, f64)> = match &self.request.keep {
            Some(keep) => keep.iter().filter_map(|k| r.level(*k, around)).collect(),
            None => {
                let near: &[EaseLevel] = match at {
                    EaseLevel::Chest => &[EaseLevel::Waist],
                    EaseLevel::Waist => &[EaseLevel::Chest, EaseLevel::Hips],
                    EaseLevel::Hips => &[EaseLevel::Waist],
                    EaseLevel::Thigh => &[EaseLevel::Hips],
                    EaseLevel::UpperArm => &[],
                };
                near.iter().filter_map(|k| r.level(*k, around)).collect()
            }
        };
        let above = kept
            .iter()
            .map(|k| k.0)
            .filter(|h| *h > high)
            .min_by(f64::total_cmp);
        let below = kept
            .iter()
            .map(|k| k.1)
            .filter(|h| *h < low)
            .max_by(f64::total_cmp);
        let shoulder = r.shoulder();
        match above {
            Some(h) => out.push((h, 0.0)),
            None if limb(around) != Limb::Arm && top > shoulder - UNDER_SHOULDER_CM => {
                out.push((shoulder, 0.0));
            }
            None => {}
        }
        let knee = r.avatar.body.height_cm * KNEE_UP;
        let below = below.or(match limb(around) {
            Limb::Arm => Some(wrist),
            Limb::Leg => Some(knee),
            _ if self.request.hem == HemEase::Keep => r
                .garment
                .laid
                .values()
                .filter(|l| limb(l.around) == limb(around) && r.whole.contains(&l.ring))
                .map(|l| r.up(l, l.min.y))
                .min_by(f64::total_cmp),
            _ => None,
        });
        if let Some(h) = below.filter(|h| *h < low) {
            out.push((h, 0.0));
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// The lowest and the highest place of a line on what goes around
    /// `around`.
    fn ends(&self, line: usize, around: Around) -> (f64, f64) {
        self.chosen()
            .filter(|u| u.line == line && self.around(u) == Some(around))
            .flat_map(|u| self.reading.runs(u))
            .filter_map(|run| self.reading.reach(&run))
            .fold((f64::MAX, f64::MIN), |(a, b), (low, high)| {
                (a.min(low), b.max(high))
            })
    }

    /// Where the drawn edges need a point for the seams to bend: mm along
    /// each, from its end back to its start.
    pub fn bends(&self) -> BTreeMap<EdgeId, Vec<f64>> {
        let r = &self.reading;
        let p = r.p;
        let mut out: BTreeMap<EdgeId, Vec<f64>> = BTreeMap::new();
        // The crotch moves with the inside of the leg: its seams bend where
        // the hips are kept.
        let inside = self.chosen().any(|u| {
            let line = r.lines.get(&u.line);
            !u.centre && line.is_some_and(|l| l.between_legs)
        });
        let centres = r
            .uprights
            .iter()
            .filter(|u| inside && u.centre && !self.lines.contains(&u.line));
        for u in self.chosen().chain(centres).filter(|u| self.takes(u)) {
            let Some(around) = self.around(u) else {
                continue;
            };
            let profile = self.profile(u.line, around);
            for run in r.runs(u) {
                let Some(piece) = r.laid(run.panel) else {
                    continue;
                };
                for (h, _) in &profile {
                    let y = r.y_at(piece, *h);
                    let found = run.edges.iter().find_map(|e| {
                        let (at, _) = crossing(&p.edge_polyline(*e)?, y)?;
                        Some((*e, at, p.edge_length(*e)?))
                    });
                    let Some((edge, at, length)) = found else {
                        continue;
                    };
                    let drawn = drawn_edge(p, edge);
                    let at = if same_way(p, edge, drawn) {
                        at
                    } else {
                        length - at
                    };
                    let there = out.entry(drawn).or_default();
                    if at > AT_POINT_MM
                        && at < length - AT_POINT_MM
                        && !there.iter().any(|t| (t - at).abs() <= AT_POINT_MM)
                    {
                        there.push(at);
                    }
                }
            }
        }
        out.retain(|_, v| !v.is_empty());
        for v in out.values_mut() {
            v.sort_by(|a, b| b.total_cmp(a));
        }
        out
    }

    /// How much more each ring takes than the one at the level: a ring
    /// gathered onto it keeps its ratio.
    fn ratios(&self) -> BTreeMap<usize, f64> {
        let r = &self.reading;
        let p = r.p;
        let mut links: Vec<(usize, usize, f64)> = Vec::new();
        for (a, b, gathered) in joins(p) {
            let ring = |s| Some(r.laid(p.side_panel(s)?)?.ring);
            let (Some(ra), Some(rb), Some(la), Some(lb)) =
                (ring(a), ring(b), p.side_length(a), p.side_length(b))
            else {
                continue;
            };
            if ra != rb && !is_upright(p, a) && la > 1.0 && lb > 1.0 {
                links.push((ra, rb, if gathered { lb / la } else { 1.0 }));
            }
        }
        let mut out = BTreeMap::new();
        // From the narrowest ring at the level on.
        let mut at_level: Vec<(f64, usize)> = Vec::new();
        for ring in &r.whole {
            let Some((_, l)) = r.ring(*ring).next() else {
                continue;
            };
            let Some((low, high)) = r.level(self.request.at, l.around) else {
                continue;
            };
            let width = r
                .breadth(*ring, low - 0.1)
                .max(r.breadth(*ring, high + 0.1));
            if width > 0.0 {
                at_level.push((width, *ring));
            }
        }
        at_level.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, seed) in at_level {
            if out.contains_key(&seed) {
                continue;
            }
            out.insert(seed, 1.0);
            let mut todo = vec![seed];
            while let Some(at) = todo.pop() {
                let from = out.get(&at).copied().unwrap_or(1.0);
                for (ra, rb, ratio) in &links {
                    let (next, k) = match at {
                        _ if *ra == at => (*rb, *ratio),
                        _ if *rb == at => (*ra, 1.0 / ratio),
                        _ => continue,
                    };
                    if let std::collections::btree_map::Entry::Vacant(e) = out.entry(next) {
                        e.insert(from * k);
                        todo.push(next);
                    }
                }
            }
        }
        out
    }

    /// How far each side of each line goes where the change is whole
    /// (mm), by ring.
    fn shares(&self) -> BTreeMap<(usize, usize), f64> {
        let r = &self.reading;
        let ratios = self.ratios();
        let mut in_ring: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for u in self.chosen().filter(|u| self.takes(u)) {
            for side in [u.a, u.b] {
                if let Some(l) = r.p.side_panel(side).and_then(|id| r.laid(id)) {
                    in_ring.entry(l.ring).or_default().insert(u.line);
                }
            }
        }
        let share = |ring: usize| {
            let legs = r.ring(ring).any(|(_, l)| limb(l.around) == Limb::Leg);
            let part = if legs && !self.request.at.on_limb() {
                0.5
            } else {
                1.0
            };
            let lines = in_ring.get(&ring).map_or(1, BTreeSet::len);
            let ratio = ratios.get(&ring).copied().unwrap_or(1.0);
            self.request.mm * part * ratio / (2.0 * lines as f64)
        };
        let mut out = BTreeMap::new();
        for (ring, lines) in &in_ring {
            for line in lines {
                // What does not go all around follows the ring it is on.
                let of = if r.whole.contains(ring) {
                    *ring
                } else {
                    let on = in_ring
                        .iter()
                        .find(|(k, l)| r.whole.contains(k) && l.contains(line));
                    on.map_or(*ring, |(k, _)| *k)
                };
                out.insert((*ring, *line), share(of));
            }
        }
        out
    }

    /// How far each drawn point of the chosen seams goes.
    fn offsets(&self) -> (BTreeMap<PointId, DVec2>, f64) {
        let r = &self.reading;
        let p = r.p;
        let shares = self.shares();
        let follows = followed(p);
        let mut out: BTreeMap<PointId, (DVec2, usize)> = BTreeMap::new();
        let mut most: f64 = 0.0;
        for u in self.chosen() {
            let Some(around) = self.around(u) else {
                continue;
            };
            // A sleeve takes at its top what the side seam it goes on from
            // takes.
            let sleeve = self.request.at == EaseLevel::Chest && limb(around) == Limb::Arm;
            if !sleeve && !self.takes(u) {
                continue;
            }
            let profile = self.profile(u.line, around);
            for run in r.runs(u) {
                let Some(piece) = r.laid(run.panel) else {
                    continue;
                };
                let share = if sleeve {
                    shares
                        .iter()
                        .find(|((ring, line), _)| *line == u.line && r.whole.contains(ring))
                        .map(|(_, s)| *s)
                } else {
                    shares.get(&(piece.ring, u.line)).copied()
                };
                let Some(share) = share else { continue };
                let vertices = self.reading.vertices(&run);
                let pos = |v: &PointId| p.point(*v).map(|q| q.pos);
                let (Some(first), Some(last)) = (
                    vertices.first().and_then(pos),
                    vertices.last().and_then(pos),
                ) else {
                    continue;
                };
                let rises = last.y > first.y;
                let outline = p.panel_outline(run.panel).unwrap_or_default();
                let turns = polygon::signed_area(&outline).signum();
                let out_x = if rises { turns } else { -turns };
                let armhole =
                    self.request.at == EaseLevel::Chest && self.meets_armhole(&run, rises, sleeve);
                for v in &vertices {
                    let Some(at) = pos(v) else { continue };
                    let k = between(&profile, r.up(piece, at.y));
                    let mut d = DVec2::new(out_x * share * k, 0.0);
                    let top = if rises {
                        vertices.last()
                    } else {
                        vertices.first()
                    };
                    if armhole && top == Some(v) {
                        d.y = -share * k * ARMHOLE_DOWN;
                    }
                    most = most.max(d.x.abs());
                    let mut drawn = *v;
                    if let Some((of, across)) = follows.get(v) {
                        for m in across.iter().rev() {
                            d = m.apply_vector(d);
                        }
                        drawn = *of;
                    }
                    let sum = out.entry(drawn).or_insert((DVec2::ZERO, 0));
                    sum.0 += d;
                    sum.1 += 1;
                }
            }
        }
        let mean = out
            .into_iter()
            .map(|(id, (sum, n))| (id, sum / n as f64))
            .collect();
        (mean, most)
    }

    /// Whether the outline goes on from a run's top up an armhole, or on a
    /// sleeve up its top.
    fn meets_armhole(&self, run: &Run, rises: bool, sleeve: bool) -> bool {
        let p = self.reading.p;
        let next = || {
            let contour = &p.panel(run.panel)?.contour;
            let n = contour.len();
            let end = if rises {
                run.edges.last()
            } else {
                run.edges.first()
            }?;
            let k = contour.iter().position(|e| e == end)?;
            let next = *contour.get(if rises { k + 1 } else { k + n - 1 } % n)?;
            // The seam itself goes on.
            if self.chosen().any(|u| {
                let edges = u.a.edges.iter().chain(&u.b.edges);
                edges.into_iter().any(|e| *e == next)
            }) {
                return None;
            }
            let e = p.edge(next)?;
            let climb = p.point(e.end)?.pos.y - p.point(e.start)?.pos.y;
            Some(if rises { climb } else { -climb })
        };
        next().is_some_and(|climb| sleeve || climb > ARMHOLE_MM)
    }

    /// Move the points: the chosen seams', then the pieces sewn to what
    /// grew, then the least that matches the seams again.
    pub fn moved(&self) -> Result<Moved, CommandError> {
        let r = &self.reading;
        let p = r.p;
        let (mut offsets, each_side_mm) = self.offsets();
        let held: BTreeSet<PointId> = offsets.keys().copied().collect();
        let mine = |id: PanelId| {
            p.panel(id)
                .is_some_and(|pn| pn.garment == self.request.garment)
        };
        let panel_of = |id: &PointId| p.point(*id).map(|q| q.panel);
        let mut changed: BTreeSet<PanelId> = offsets
            .iter()
            .filter(|(_, d)| d.length() > 1e-9)
            .filter_map(|(id, _)| panel_of(id))
            .collect();
        let with_copies = |changed: &BTreeSet<PanelId>| -> BTreeSet<PanelId> {
            let copy = |pn: &r3d_core::Panel| {
                pn.mirror_of
                    .as_ref()
                    .is_some_and(|l| changed.contains(&l.source))
            };
            let mut grown: BTreeSet<PanelId> = p
                .panels()
                .iter()
                .filter(|(id, pn)| changed.contains(id) || copy(pn))
                .map(|(id, _)| *id)
                .collect();
            let facings: Vec<PanelId> = grown.iter().flat_map(|id| p.facings_of(*id)).collect();
            grown.extend(facings);
            grown
        };
        let mut sheet = Sheet::new(p);
        loop {
            sheet.put(&offsets)?;
            let sized = sheet.moved();
            let grown = with_copies(&changed);
            let next = follower(p, &sized, &grown, &mine);
            let Some((id, stretch)) = next else { break };
            for (point, q) in p.points().iter().filter(|(_, q)| q.panel == id) {
                if !p.is_derived_point(*point) {
                    offsets.insert(*point, stretch.offset(q.pos));
                }
            }
            changed.insert(id);
        }
        let grown = with_copies(&changed);
        // What is sewn to them fits its edge to theirs; a bodice does not
        // to its sleeve.
        let mut fitting = grown.clone();
        for (a, b, _) in joins(p) {
            for (one, other) in [(a, b), (b, a)] {
                if let (Some(x), Some(y)) = (p.side_panel(one), p.side_panel(other))
                    && grown.contains(&x)
                    && mine(y)
                    && !(on_arm(p, x) && !on_arm(p, y))
                {
                    fitting.insert(y);
                }
            }
        }
        let fitting = with_copies(&fitting);
        let axis: BTreeSet<PointId> = p
            .panels()
            .values()
            .filter_map(|pn| pn.symmetry.as_ref())
            .flat_map(|s| [s.start, s.end])
            .collect();
        let free: BTreeSet<PointId> = p
            .points()
            .iter()
            .filter(|(id, q)| {
                fitting.contains(&q.panel)
                    && !held.contains(id)
                    && !axis.contains(id)
                    && !p.is_derived_point(**id)
            })
            .map(|(id, _)| *id)
            .collect();
        let on = |s: &SeamSide| p.side_panel(s).is_some_and(|id| grown.contains(&id));
        let matching = Matching {
            base: p,
            free,
            followed: followed(p),
            joins: joins(p).filter(|(a, b, _)| on(a) || on(b)).collect(),
        };
        // Little by little: the way back goes through the same shapes.
        let whole = std::mem::take(&mut offsets);
        for _ in 0..STAGES {
            for (id, d) in &whole {
                *offsets.entry(*id).or_default() += *d / STAGES as f64;
            }
            for _ in 0..STEPS {
                sheet.put(&offsets)?;
                let rows = matching.rows(&sheet.moved());
                let worst = rows.iter().map(|r| r.off.abs()).fold(0.0, f64::max);
                if worst < MATCHED_MM {
                    break;
                }
                for (id, d) in least_moves(&rows) {
                    *offsets.entry(id).or_default() += d;
                }
            }
        }
        sheet.put(&offsets)?;
        let project = sheet.moved();
        let differences = differences(p, &project);
        let seams = self
            .chosen()
            .filter(|u| {
                let runs = r.runs(u);
                let vertices = runs.iter().flat_map(|run| r.vertices(run));
                let follows = &matching.followed;
                vertices.into_iter().any(|v| {
                    let drawn = follows.get(&v).map_or(v, |(d, _)| *d);
                    offsets.get(&drawn).is_some_and(|d| d.length() > SAME_MM)
                })
            })
            .filter_map(|u| u.seam)
            .collect();
        Ok(Moved {
            project,
            panels: fitting,
            seams,
            each_side_mm,
            differences,
        })
    }

    /// The inside leg seams that could share what the side seams take.
    pub fn inside_leg(&self) -> Vec<SeamId> {
        let r = &self.reading;
        r.uprights
            .iter()
            .filter(|u| {
                let legs = r.lines.get(&u.line).is_some_and(|l| l.between_legs);
                legs && !u.centre && !self.lines.contains(&u.line)
            })
            .filter_map(|u| u.seam)
            .collect()
    }
}

/// Every seam that crosses the garment's levels upright, whether it takes
/// ease by default.
pub(crate) fn upright_seams(p: &Project, avatar: &Avatar, garment: GarmentId) -> Vec<SeamId> {
    let r = Reading::new(p, avatar, garment);
    r.uprights.iter().filter_map(|u| u.seam).collect()
}

/// Whether a derived edge runs the way of the drawn one it follows. Each
/// reflection turns the outline around.
fn same_way(p: &Project, edge: EdgeId, drawn: EdgeId) -> bool {
    let source = mirrored_source(p, edge).map(|(s, _)| s);
    let copied = source.is_some();
    let reflected = source.unwrap_or(edge) != drawn;
    copied == reflected
}

/// How much more the two sides of each seam differ than before (mm).
pub(crate) fn differences(base: &Project, moved: &Project) -> Vec<(SeamId, f64)> {
    base.seams()
        .iter()
        .filter_map(|(id, s)| {
            let t = moved.seams().get(id)?;
            let (a0, b0) = (base.side_length(&s.a)?, base.side_length(&s.b)?);
            let (a1, b1) = (moved.side_length(&t.a)?, moved.side_length(&t.b)?);
            let (ka, kb) = if s.gathered && a0 > 1.0 && b0 > 1.0 {
                (a0.min(b0) / a0, a0.min(b0) / b0)
            } else {
                (1.0, 1.0)
            };
            Some((*id, (a1 - a0) * ka - (b1 - b0) * kb))
        })
        .filter(|(_, d)| d.abs() > SAME_MM)
        .collect()
}

/// A piece made longer along the edge it is sewn by.
struct Stretch {
    middle: DVec2,
    along: DVec2,
    /// How much longer per mm.
    by: f64,
}

impl Stretch {
    fn offset(&self, at: DVec2) -> DVec2 {
        self.along * (at - self.middle).dot(self.along) * self.by
    }
}

/// A piece that did not change, sewn along most of its width to some that
/// grew (a waistband, a facing, a flounce), and how it grows with them.
fn follower(
    p: &Project,
    sized: &Project,
    changed: &BTreeSet<PanelId>,
    mine: &impl Fn(PanelId) -> bool,
) -> Option<(PanelId, Stretch)> {
    // Each piece's growth, the length it is sewn by, and which way.
    let mut found: BTreeMap<PanelId, (f64, f64, DVec2)> = BTreeMap::new();
    let there: Vec<_> = joins(sized).collect();
    for ((a, b, gathered), (a1, b1, _)) in joins(p).zip(there) {
        for (grew, to, still) in [(a, a1, b), (b, b1, a)] {
            let (Some(pg), Some(ps)) = (p.side_panel(grew), p.side_panel(still)) else {
                continue;
            };
            // A bodice does not grow with its sleeve.
            if !changed.contains(&pg)
                || changed.contains(&ps)
                || !mine(ps)
                || (on_arm(p, pg) && !on_arm(p, ps))
            {
                continue;
            }
            let (Some(l0), Some(l1), Some(ls), Some(run)) = (
                p.side_length(grew),
                sized.side_length(to),
                p.side_length(still),
                run_of(p, still),
            ) else {
                continue;
            };
            if l0 < 1.0 || ls < 1.0 {
                continue;
            }
            let ratio = if gathered { ls / l0 } else { 1.0 };
            let at = found.entry(ps).or_insert((0.0, 0.0, DVec2::ZERO));
            at.0 += (l1 - l0) * ratio;
            at.1 += ls;
            let same = if at.2.dot(run) < 0.0 { -run } else { run };
            at.2 += same;
        }
    }
    found.into_iter().find_map(|(id, (growth, sewn, run))| {
        let along = run.try_normalize()?;
        let panel = p.panel(id)?;
        let outline = p.panel_outline(id)?;
        let at = |q: &DVec2| q.dot(along);
        let (lo, hi) = outline
            .iter()
            .map(at)
            .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x), h.max(x)));
        let drawn = !panel.follows_another();
        if !drawn || growth.abs() < SAME_MM || run.length() < 0.6 * (hi - lo) {
            return None;
        }
        let middle = match &panel.symmetry {
            Some(s) => s.origin,
            None => along * (lo + hi) / 2.0,
        };
        Some((
            id,
            Stretch {
                middle,
                along,
                by: growth / sewn,
            },
        ))
    })
}

/// A copy of a project to try offsets on: they are written as the grade
/// of a second size, so that whatever lies on the pieces (buttons, lines,
/// stretches of a seam) follows as it does in another size.
pub(crate) struct Sheet(Project);

impl Sheet {
    pub fn new(p: &Project) -> Self {
        let mut project = p.clone();
        let mut tx = Transaction::begin(&mut project);
        let size = |name: &str| Size {
            name: name.to_owned(),
            height_cm: 0.0,
            bust_cm: 0.0,
            waist_cm: 0.0,
            hips_cm: 0.0,
            age_years: 0.0,
        };
        tx.set_grading(Some(Grading {
            sizes: vec![size("0"), size("1")],
            base: 0,
            shown: 0,
        }));
        for (id, q) in p.points().iter().filter(|(_, q)| !q.grade.is_empty()) {
            let grade = Vec::new();
            tx.put_point(*id, Point { grade, ..q.clone() });
        }
        for (id, e) in p.edges().iter().filter(|(_, e)| !e.grade.is_empty()) {
            let grade = Vec::new();
            tx.put_edge(*id, Edge { grade, ..e.clone() });
        }
        tx.commit();
        Self(project)
    }

    /// Move the drawn points; curve handles go with their points, so that
    /// a smooth outline stays smooth where it bends.
    fn put(&mut self, offsets: &BTreeMap<PointId, DVec2>) -> Result<(), CommandError> {
        let mut tx = Transaction::begin(&mut self.0);
        for (id, d) in offsets {
            if let Some(q) = tx.project().point(*id).cloned() {
                let grade = vec![DVec2::ZERO, *d];
                tx.put_point(*id, Point { grade, ..q });
            }
        }
        let of = |id: PointId| offsets.get(&id).copied().unwrap_or_default();
        let curves: Vec<(EdgeId, Edge)> = tx
            .project()
            .edges()
            .iter()
            .filter(|(_, e)| matches!(e.curve, EdgeCurve::Cubic { .. }))
            .filter(|(_, e)| offsets.contains_key(&e.start) || offsets.contains_key(&e.end))
            .map(|(id, e)| (*id, e.clone()))
            .collect();
        for (id, e) in curves {
            let grade = vec![[DVec2::ZERO; 2], [of(e.start), of(e.end)]];
            tx.put_edge(id, Edge { grade, ..e });
        }
        sync_derived(&mut tx)?;
        tx.commit();
        Ok(())
    }

    /// Give a piece another shape: where its points go, and its edges' new
    /// curves.
    pub fn reshape(
        &mut self,
        points: &BTreeMap<PointId, DVec2>,
        curves: &BTreeMap<EdgeId, CubicBez>,
    ) -> Result<(), CommandError> {
        let mut tx = Transaction::begin(&mut self.0);
        for (id, c) in curves {
            let (Some(e), Some(g)) = (
                tx.project().edge(*id).cloned(),
                tx.project().edge_geometry(*id),
            ) else {
                continue;
            };
            let was = crate::spread::cubic(g);
            let curve = EdgeCurve::Cubic {
                c1: was.p1,
                c2: was.p2,
            };
            let grade = vec![[DVec2::ZERO; 2], [c.p1 - was.p1, c.p2 - was.p2]];
            tx.put_edge(*id, Edge { curve, grade, ..e });
        }
        for (id, to) in points {
            if let Some(q) = tx.project().point(*id).cloned() {
                let grade = vec![DVec2::ZERO, *to - q.pos];
                tx.put_point(*id, Point { grade, ..q });
            }
        }
        sync_derived(&mut tx)?;
        tx.commit();
        Ok(())
    }

    pub fn moved(&self) -> Project {
        self.0.at_size(1)
    }
}
