//! Grading a garment drawn by hand (`docs/specs/72-grade-drawn-garments.md`):
//! where each point of its pieces goes in every size of the range.
//!
//! A piece grows in width by its share of the body's growth at the height
//! of each of its points, so the ease in cm stays; the pieces sewn side by
//! side around the body share that growth by their widths. The points are
//! then moved as little as possible (least squares, a few Gauss-Newton
//! steps on the lengths measured) until the two sides of each seam grow
//! alike. Strips keep their width.

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::body::Measure;
use r3d_core::seam::Track;
use r3d_core::{
    Around, Avatar, Body, FacingPart, GarmentId, Panel, PanelId, PointId, Project, SeamSide,
    Transaction,
};
use r3d_geom::{DVec2, Mirror};

use crate::error::CommandError;

/// Pieces narrower than this keep their width (mm).
const STRIP_MM: f64 = 40.0;
/// Widths closer than this are the same (mm).
const SAME_WIDTH_MM: f64 = 0.5;
/// A side longer than this many widths of a strip is a long side.
const LONG_SIDE: f64 = 1.5;
/// Two pieces are side by side when what joins them upright covers this
/// share of the shorter one's height.
const BESIDE: f64 = 0.4;
/// Where the bust and the underbust are, from the waist up to the nape.
pub(crate) const BUST_UP: f64 = 0.32;
const UNDERBUST_UP: f64 = 0.2;
/// The shoulders' tips, likewise: the body there is twice its shoulder
/// width around, which hardly grows with its build.
pub(crate) const SHOULDER_UP: f64 = 0.85;
/// The knee's and the ankle's heights over the stature.
pub(crate) const KNEE_UP: f64 = 0.28;
const ANKLE_UP: f64 = 0.05;
/// Around an adult's head (cm): only its changes from size to size count.
const HEAD_CM: f64 = 56.0;
/// How far down the arm its girth is the upper arm's, over its length.
pub(crate) const UPPER_ARM: f64 = 0.35;
/// How much lower a place on the avatar's arm is, per cm along it.
const ARM_FALL: f64 = 0.7;
/// A piece's centre line is the body's when it starts this near the
/// front's or the back's middle (degrees).
const NEAR_MIDDLE_DEG: f64 = 60.0;
/// Seams are matched to this (mm), in at most this many steps.
const MATCHED_MM: f64 = 0.05;
const STEPS: usize = 8;
/// How far along the outline a point moved to match a seam takes its
/// neighbours with it (mm).
const CARRIED_MM: f64 = 20.0;
/// Points nearer than this are carried as if this far (mm).
const LEAST_EDGE_MM: f64 = 0.01;
/// Heights a ring's width is read at, from the hips down.
const RING_ROWS: usize = 24;

/// What `garment.grade` was asked.
pub(crate) struct Request {
    pub garment: GarmentId,
    /// The pieces to grade.
    pub panels: BTreeSet<PanelId>,
    /// Those that keep their size; `None`: the strips.
    pub keep: Option<BTreeSet<PanelId>>,
}

/// Each point's offset in every size.
pub(crate) type Grades = BTreeMap<PointId, Vec<DVec2>>;

/// The width of a piece seen as a strip: the short side of the rectangle
/// with its area and perimeter; a compact piece's is its area's root.
fn strip_width(p: &Project, panel: PanelId) -> Option<f64> {
    let (area, half) = (p.panel_area(panel)?, p.panel_perimeter(panel)? / 2.0);
    let d = half * half - 4.0 * area;
    Some(if d > 0.0 {
        (half - d.sqrt()) / 2.0
    } else {
        area.max(0.0).sqrt()
    })
}

/// The pieces of graded garments that keep their size: not graded at
/// all, or a strap or a lace as wide in every size, only longer.
pub(crate) fn kept_pieces(p: &Project) -> BTreeSet<PanelId> {
    let (Some(g), Some(avatar)) = (p.grading(), p.avatar()) else {
        return BTreeSet::new();
    };
    let ungraded = p.ungraded_garments();
    let graded: BTreeSet<PanelId> = p
        .points()
        .values()
        .filter(|q| !q.grade.is_empty())
        .map(|q| q.panel)
        .collect();
    let ends = [p.at_size(0), p.at_size(g.sizes.len().saturating_sub(1))];
    let as_wide = |id: PanelId| {
        ends.iter()
            .all(|q| match (strip_width(p, id), strip_width(q, id)) {
                (Some(a), Some(b)) => (a - b).abs() < SAME_WIDTH_MM,
                _ => false,
            })
    };
    let mut out = BTreeSet::new();
    for garment in p.garments().keys().filter(|id| !ungraded.contains(id)) {
        let pieces: BTreeSet<PanelId> = p
            .panels()
            .iter()
            .filter(|(_, pn)| pn.garment == *garment && wrapped(pn))
            .map(|(id, _)| *id)
            .collect();
        let strips = Garment::new(p, avatar, *garment).strips(&pieces, f64::MAX);
        out.extend(
            pieces
                .into_iter()
                .filter(|id| !graded.contains(id) || (strips.contains(id) && as_wide(*id))),
        );
    }
    out
}

/// Around the body or a limb, not flat nor left unplaced.
pub(crate) fn wrapped(panel: &Panel) -> bool {
    panel
        .placement
        .is_some_and(|place| place.around != Around::Flat)
}

/// Linear between the points of `line` (by rising x), flat outside.
pub(crate) fn between(line: &[(f64, f64)], x: f64) -> f64 {
    let mut last: Option<(f64, f64)> = None;
    for &(at, v) in line {
        if x <= at {
            return match last {
                Some((a, u)) if at > a => u + (v - u) * (x - a) / (at - a),
                _ => v,
            };
        }
        last = Some((at, v));
    }
    last.map_or(0.0, |(_, v)| v)
}

/// The body in the base size and in another.
struct Bodies {
    base: Avatar,
    sized: Avatar,
    /// As tall and as old as the other size, as stout as the base: what
    /// lengths follow.
    taller: Avatar,
}

impl Bodies {
    fn new(p: &Project, size: usize) -> Option<Self> {
        let base = p.avatar()?.clone();
        let body = p.size_body(size)?;
        let of = |body: Body| Avatar {
            measures: r3d_core::body::regraded(&base.measures, &base.body, &body),
            body,
            ..base.clone()
        };
        Some(Self {
            sized: of(body),
            taller: of(Body {
                height_cm: body.height_cm,
                age_years: body.age_years,
                ..base.body
            }),
            base,
        })
    }

    /// Girths (cm) of `a` by height above the floor around the body or a
    /// leg, by distance from the shoulder along an arm, at the base
    /// body's heights.
    fn girths(&self, a: &Avatar, around: Around) -> Vec<(f64, f64)> {
        let at = |m| self.base.measure(m).cm;
        let of = |m| a.measure(m).cm;
        let (waist, spine) = (at(Measure::WaistHeight), at(Measure::BackWaistLength));
        let hips = at(Measure::HipHeight).min(waist);
        match around {
            Around::LeftArm | Around::RightArm => vec![
                (at(Measure::ArmLength) * UPPER_ARM, of(Measure::UpperArm)),
                (at(Measure::ArmLength), of(Measure::Wrist)),
            ],
            Around::LeftLeg | Around::RightLeg => vec![
                (self.base.body.height_cm * ANKLE_UP, of(Measure::Ankle)),
                (self.base.body.height_cm * KNEE_UP, of(Measure::Knee)),
                (at(Measure::InsideLeg).min(hips), of(Measure::Thigh)),
                (hips, a.body.hips_cm / 2.0),
                (waist, a.body.waist_cm / 2.0),
            ],
            Around::Neck => vec![(0.0, of(Measure::Neck))],
            // A head hardly changes from one size to the next.
            Around::Head => vec![(0.0, HEAD_CM)],
            Around::Body | Around::Flat => vec![
                (hips, a.body.hips_cm),
                (waist, a.body.waist_cm),
                (waist + UNDERBUST_UP * spine, of(Measure::Underbust)),
                (waist + BUST_UP * spine, a.body.bust_cm),
                (
                    waist + SHOULDER_UP * spine,
                    2.0 * of(Measure::ShoulderWidth),
                ),
                (waist + spine, of(Measure::Neck)),
            ],
        }
    }

    /// How much higher (cm) a place `h` above the floor is on the taller
    /// body.
    fn rise(&self, h: f64) -> f64 {
        let levels = |a: &Avatar| {
            let of = |m| a.measure(m).cm;
            let waist = of(Measure::WaistHeight);
            [
                0.0,
                of(Measure::InsideLeg),
                of(Measure::HipHeight),
                waist,
                waist + of(Measure::BackWaistLength),
            ]
        };
        let line: Vec<(f64, f64)> = levels(&self.base)
            .into_iter()
            .zip(levels(&self.taller))
            .map(|(a, b)| (a, b - a))
            .collect();
        between(&line, h)
    }

    /// How much longer a strap over the shoulder is, from `front` to
    /// `back` cm above the floor.
    fn over_shoulder(&self, front: f64, back: f64) -> f64 {
        let waist = self.base.measure(Measure::WaistHeight).cm;
        let spine = self.base.measure(Measure::BackWaistLength).cm;
        let growth = |m, h: f64| {
            let left = 1.0 - ((h - waist) / spine).clamp(0.0, 1.0);
            left * (self.sized.measure(m).cm - self.base.measure(m).cm)
        };
        growth(Measure::FrontWaistLength, front) + growth(Measure::BackWaistLength, back)
    }
}

/// A piece as it lies around the body.
pub(crate) struct Laid {
    pub around: Around,
    angle_deg: f64,
    top_cm: f64,
    outline: Vec<DVec2>,
    pub min: DVec2,
    pub max: DVec2,
    /// Where it stays as it widens (mm).
    middle: f64,
    /// What its gathers take up (mm).
    pub gathers: f64,
    /// The pieces side by side around the same part, itself included.
    pub ring: usize,
}

impl Laid {
    pub fn on_arm(&self) -> bool {
        matches!(self.around, Around::LeftArm | Around::RightArm)
    }

    /// The place of the pattern's `y`: cm above the floor, or along the
    /// arm.
    pub fn place(&self, y: f64, shoulder_cm: f64) -> f64 {
        let below = (self.max.y - y) / 10.0;
        if self.on_arm() {
            (shoulder_cm - self.top_cm).max(0.0) / ARM_FALL + below
        } else {
            self.top_cm - below
        }
    }

    /// Its width (mm) at a place; nothing past its ends.
    pub fn width(&self, place: f64, shoulder_cm: f64) -> f64 {
        let (top, bottom) = (
            self.place(self.max.y, shoulder_cm),
            self.place(self.min.y, shoulder_cm),
        );
        let share = (place - bottom) / (top - bottom);
        if !(-1e-6..=1.0 + 1e-6).contains(&share) {
            return 0.0;
        }
        let tall = self.max.y - self.min.y;
        let y =
            (self.min.y + share * tall).clamp(self.min.y + 0.001 * tall, self.max.y - 0.001 * tall);
        let mut span = (f64::MAX, f64::MIN);
        let next = self.outline.iter().cycle().skip(1);
        for (a, b) in self.outline.iter().zip(next) {
            if (a.y - y) * (b.y - y) <= 0.0 && a.y != b.y {
                let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
                span = (span.0.min(x), span.1.max(x));
            }
        }
        (span.1 - span.0).max(0.0)
    }
}

pub(crate) struct Garment<'a> {
    p: &'a Project,
    pub laid: BTreeMap<PanelId, Laid>,
    kept: BTreeSet<PanelId>,
    pub shoulder_cm: f64,
}

/// The two sides of a seam or a zipper; whether one is gathered.
pub(crate) type Join<'a> = (&'a SeamSide, &'a SeamSide, bool);

pub(crate) fn joins(p: &Project) -> impl Iterator<Item = Join<'_>> {
    let seams = p.seams().values().map(|s| (&s.a, &s.b, s.gathered));
    let zippers = p.zippers().values().flat_map(|z| z.facing());
    seams.chain(zippers.map(|(a, b)| (a, b, false)))
}

/// From one end of a side to the other.
pub(crate) fn run_of(p: &Project, side: &SeamSide) -> Option<DVec2> {
    let line = p.side_polyline(side)?;
    Some(*line.last()? - *line.first()?)
}

fn middle_of(p: &Project, side: &SeamSide) -> Option<DVec2> {
    let line = p.side_polyline(side)?;
    Some((*line.last()? + *line.first()?) / 2.0)
}

impl<'a> Garment<'a> {
    pub fn new(p: &'a Project, avatar: &Avatar, garment: GarmentId) -> Self {
        let mut laid = BTreeMap::new();
        for (id, panel) in p.panels() {
            let (Some(place), Some(b), Some(outline)) = (
                panel.placement.filter(|_| wrapped(panel)),
                p.panel_bounding_box(*id),
                p.panel_outline(*id),
            ) else {
                continue;
            };
            if panel.garment != garment || b.max.y - b.min.y < 1e-6 {
                continue;
            }
            laid.insert(
                *id,
                Laid {
                    around: place.around,
                    angle_deg: place.angle_deg,
                    top_cm: place.top_cm,
                    outline,
                    min: b.min,
                    max: b.max,
                    middle: place.centre_x_mm.unwrap_or((b.min.x + b.max.x) / 2.0),
                    gathers: 0.0,
                    ring: 0,
                },
            );
        }
        let mut out = Self {
            p,
            laid,
            kept: BTreeSet::new(),
            shoulder_cm: avatar.measure(Measure::WaistHeight).cm
                + avatar.measure(Measure::BackWaistLength).cm,
        };
        out.gather();
        out.join_rings();
        out.settle_middles(avatar);
        out
    }

    /// What the gathers across each piece take up.
    fn gather(&mut self) {
        let p = self.p;
        for (a, b, gathered) in joins(p) {
            let (Some(la), Some(lb)) = (p.side_length(a), p.side_length(b)) else {
                continue;
            };
            let long = if la > lb { a } else { b };
            let across = run_of(p, long).is_some_and(|d| d.x.abs() > d.y.abs());
            if let Some(piece) = p
                .side_panel(long)
                .filter(|_| gathered && across)
                .and_then(|id| self.laid.get_mut(&id))
            {
                piece.gathers += (la - lb).abs();
            }
        }
    }

    /// Number the rings: pieces side by side around the same part.
    fn join_rings(&mut self) {
        let p = self.p;
        let mut upright: BTreeMap<(PanelId, PanelId), f64> = BTreeMap::new();
        for (a, b, _) in joins(p) {
            if let (Some(pa), Some(pb), Some(d)) = (p.side_panel(a), p.side_panel(b), run_of(p, a))
                && pa != pb
                && d.y.abs() > d.x.abs()
            {
                *upright.entry((pa.min(pb), pa.max(pb))).or_default() += d.y.abs();
            }
        }
        for b in p.buttons().values().filter(|b| b.panel != b.hole.panel) {
            let pair = (b.panel.min(b.hole.panel), b.panel.max(b.hole.panel));
            upright.insert(pair, f64::MAX);
        }
        for (k, piece) in self.laid.values_mut().enumerate() {
            piece.ring = k;
        }
        for ((a, b), joined) in upright {
            let (Some(pa), Some(pb)) = (self.laid.get(&a), self.laid.get(&b)) else {
                continue;
            };
            let shorter = (pa.max.y - pa.min.y).min(pb.max.y - pb.min.y);
            if pa.around != pb.around || joined < BESIDE * shorter {
                continue;
            }
            let (into, from) = (pa.ring, pb.ring);
            for piece in self.laid.values_mut().filter(|q| q.ring == from) {
                piece.ring = into;
            }
        }
    }

    /// A piece near the front's or the back's middle widens from there: a
    /// centre back seam stays straight.
    fn settle_middles(&mut self, avatar: &Avatar) {
        let p = self.p;
        let round = avatar.body.waist_cm.max(1.0) * 10.0 / 360.0;
        for (id, piece) in &mut self.laid {
            if let Some(s) = p.panel(*id).and_then(|pn| pn.symmetry.as_ref())
                && s.dir.x.abs() < 1e-6 * s.dir.y.abs()
            {
                piece.middle = s.origin.x;
                continue;
            }
            if piece.around != Around::Body {
                continue;
            }
            let angle = piece.angle_deg.rem_euclid(360.0);
            let to_middle =
                [0.0, 180.0, 360.0]
                    .into_iter()
                    .map(|m| m - angle)
                    .fold(
                        f64::MAX,
                        |best, d| if d.abs() < best.abs() { d } else { best },
                    );
            if to_middle.abs() < NEAR_MIDDLE_DEG {
                piece.middle = (piece.middle + to_middle * round).clamp(piece.min.x, piece.max.x);
            }
        }
    }

    /// The strips among `panels`, narrower than `limit` (mm), held by their ends alone: straps, laces,
    /// pendants. A band sewn along its length, or closed in a ring, goes
    /// around the body.
    fn strips(&self, panels: &BTreeSet<PanelId>, limit: f64) -> BTreeSet<PanelId> {
        let p = self.p;
        panels
            .iter()
            .filter(|id| {
                let Some(width) = strip_width(p, **id).filter(|w| *w < limit) else {
                    return false;
                };
                let long_side = joins(p).any(|(a, b, _)| {
                    [a, b].into_iter().any(|s| {
                        p.side_panel(s) == Some(**id)
                            && p.side_length(s).is_some_and(|l| l > LONG_SIDE * width)
                    })
                });
                let ringed = self
                    .laid
                    .get(id)
                    .is_some_and(|l| self.laid.iter().any(|(o, q)| o != *id && q.ring == l.ring));
                !long_side && !ringed
            })
            .copied()
            .collect()
    }

    /// The width (mm) of cloth around the body at a place of `piece`, its
    /// gathers pulled in. Below the hips a skirt's is its widest so far: a
    /// hem cut in points is as wide there as above.
    fn ring_width(&self, piece: &Laid, place: f64, hips: f64) -> f64 {
        let ring = || self.laid.values().filter(|q| q.ring == piece.ring);
        let at = |h: f64| ring().map(|q| q.width(h, self.shoulder_cm)).sum::<f64>();
        let gathers: f64 = ring().map(|q| q.gathers).sum();
        let mut width = at(place);
        if piece.around == Around::Body && place < hips {
            let top = ring().map(|q| q.top_cm).fold(f64::MIN, f64::max).min(hips);
            for k in 0..RING_ROWS {
                let h = place + (top - place) * k as f64 / RING_ROWS as f64;
                width = width.max(at(h));
            }
        }
        width - gathers
    }

    /// Where a point of a piece goes with the body alone, from its base
    /// position (mm).
    fn target(&self, piece: &Laid, at: DVec2, bodies: &Bodies) -> DVec2 {
        let (base, sized) = (
            bodies.girths(&bodies.base, piece.around),
            bodies.girths(&bodies.sized, piece.around),
        );
        let place = piece.place(at.y, self.shoulder_cm);
        let girth = between(&base, place) * 10.0;
        let growth = between(&sized, place) * 10.0 - girth;
        let hips = bodies.base.measure(Measure::HipHeight).cm;
        let around = self.ring_width(piece, place, hips).max(girth).max(1.0);
        let up = if piece.on_arm() {
            let m = Measure::ArmLength;
            let ratio = bodies.taller.measure(m).cm / bodies.base.measure(m).cm;
            (at.y - piece.max.y) * (ratio - 1.0)
        } else {
            (bodies.rise(place) - bodies.rise(piece.top_cm)) * 10.0
        };
        DVec2::new((at.x - piece.middle) * growth / around, up)
    }

    /// How much longer a kept strip sewn at both ends is in the size:
    /// each end moves by half of the returned vector, the first one back.
    fn strip_growth(&self, id: PanelId, sized: &Project, bodies: &Bodies) -> Option<Strip> {
        let p = self.p;
        let mut ends: Vec<(DVec2, &SeamSide)> = Vec::new();
        for (a, b, _) in joins(p) {
            for (mine, other) in [(a, b), (b, a)] {
                if p.side_panel(mine) == Some(id) && p.side_panel(other) != Some(id) {
                    ends.push((middle_of(p, mine)?, other));
                }
            }
        }
        let [(from, a), (to, b)] = ends.as_slice() else {
            return None;
        };
        let along = *to - *from;
        let length = along.length();
        if length < strip_width(p, id)? {
            return None;
        }
        let (pa, pb) = (p.side_panel(a)?, p.side_panel(b)?);
        let growth = if pa == pb {
            let apart = |q: &Project| Some(middle_of(q, a)?.distance(middle_of(q, b)?));
            apart(sized)? - apart(p)?
        } else {
            let (la, lb) = (self.laid.get(&pa)?, self.laid.get(&pb)?);
            let front = |l: &Laid| l.angle_deg.to_radians().cos() > 0.0;
            if front(la) == front(lb) || la.around != Around::Body || lb.around != Around::Body {
                return None;
            }
            let height = |l: &Laid, s| Some(l.place(middle_of(p, s)?.y, self.shoulder_cm));
            let (ha, hb) = (height(la, a)?, height(lb, b)?);
            let (f, k) = if front(la) { (ha, hb) } else { (hb, ha) };
            bodies.over_shoulder(f, k) * 10.0
        };
        Some(Strip {
            centre: (*from + *to) / 2.0,
            along: along / length,
            stretch: growth / length,
        })
    }
}

/// A strip that lengthens along itself.
struct Strip {
    centre: DVec2,
    along: DVec2,
    /// How much longer it is per mm.
    stretch: f64,
}

impl Strip {
    fn offset(&self, at: DVec2) -> DVec2 {
        self.along * (at - self.centre).dot(self.along) * self.stretch
    }
}

/// A point that follows another: the drawn one, and what its moves are
/// reflected across, in order.
pub(crate) type Followed = (PointId, Vec<Mirror>);

/// For every point of a reflected half, a linked copy or a facing's sewn
/// edges, the drawn point it follows.
pub(crate) fn followed(p: &Project) -> BTreeMap<PointId, Followed> {
    let mut out: BTreeMap<PointId, Followed> = BTreeMap::new();
    for panel in p.panels().values() {
        if let Some(s) = &panel.symmetry
            && let Some(m) = Mirror::new(s.origin, s.dir)
        {
            for [drawn, twin] in &s.points {
                out.insert(*twin, (*drawn, vec![m]));
            }
        }
    }
    for panel in p.panels().values() {
        let Some((link, m)) = panel
            .mirror_of
            .as_ref()
            .and_then(|l| Some((l, Mirror::new(l.origin, l.dir)?)))
        else {
            continue;
        };
        for edge in &panel.contour {
            let Some((_, pairs)) = crate::commands::mirrored_source(p, *edge) else {
                continue;
            };
            for (mine, theirs) in pairs {
                let (drawn, mut across) = out
                    .get(&theirs)
                    .filter(|_| p.point(theirs).is_some_and(|q| q.panel == link.source))
                    .cloned()
                    .unwrap_or((theirs, Vec::new()));
                across.push(m);
                out.insert(mine, (drawn, across));
            }
        }
    }
    // A facing's outline is its piece's, but for the inner line.
    for panel in p.panels().values() {
        let Some(link) = &panel.facing else { continue };
        for (edge, made) in panel.contour.iter().zip(&link.edges) {
            let from = made.from.filter(|_| made.part != FacingPart::Inner);
            if let (Some(from), Some(edge)) = (from, p.edge(*edge)) {
                let of = out.get(&from).cloned().unwrap_or((from, Vec::new()));
                out.insert(edge.start, of);
            }
        }
    }
    out
}

/// One seam to match in one size: how far its sides are from growing
/// alike (mm), and how a move of each free point changes that.
pub(crate) struct Row {
    pub off: f64,
    pub pull: BTreeMap<PointId, DVec2>,
}

pub(crate) struct Matching<'a> {
    pub base: &'a Project,
    /// Points that may move.
    pub free: BTreeSet<PointId>,
    pub followed: BTreeMap<PointId, Followed>,
    pub joins: Vec<Join<'a>>,
    /// What a free point is tied to by its edges, and how strongly.
    ties: BTreeMap<PointId, Vec<(PointId, f64)>>,
}

impl<'a> Matching<'a> {
    pub fn new(base: &'a Project, free: BTreeSet<PointId>, joins: Vec<Join<'a>>) -> Self {
        let mut ties: BTreeMap<PointId, Vec<(PointId, f64)>> = BTreeMap::new();
        for (id, edge) in base.edges() {
            let Some(length) = base.edge_length(*id) else {
                continue;
            };
            let tie = (CARRIED_MM / length.max(LEAST_EDGE_MM)).powi(2);
            for (a, b) in [(edge.start, edge.end), (edge.end, edge.start)] {
                if free.contains(&a) {
                    ties.entry(a).or_default().push((b, tie));
                }
            }
        }
        Self {
            base,
            free,
            followed: followed(base),
            joins,
            ties,
        }
    }

    /// `v` with what the ties add: for moves x, the size to keep small is
    /// Σ|xᵢ|² + Σ tie·|xᵢ − xⱼ|², a point that is not free not moving.
    fn tied(&self, v: &BTreeMap<PointId, DVec2>) -> BTreeMap<PointId, DVec2> {
        let mut out = v.clone();
        for (id, x) in v {
            for (other, tie) in self.ties.get(id).into_iter().flatten() {
                *out.entry(*id).or_default() += *x * *tie;
                if self.free.contains(other) {
                    *out.entry(*other).or_default() -= *x * *tie;
                }
            }
        }
        out
    }

    /// The moves `pull` gives once the ties share them: `tied` undone, by
    /// conjugate gradients scaled by the diagonal.
    fn shared(&self, pull: &BTreeMap<PointId, DVec2>) -> BTreeMap<PointId, DVec2> {
        let dot = |a: &BTreeMap<PointId, DVec2>, b: &BTreeMap<PointId, DVec2>| -> f64 {
            a.iter()
                .filter_map(|(id, d)| Some(d.dot(*b.get(id)?)))
                .sum()
        };
        let add = |to: &mut BTreeMap<PointId, DVec2>, d: &BTreeMap<PointId, DVec2>, by: f64| {
            for (id, d) in d {
                *to.entry(*id).or_default() += *d * by;
            }
        };
        let scaled = |r: &BTreeMap<PointId, DVec2>| -> BTreeMap<PointId, DVec2> {
            r.iter()
                .map(|(id, d)| {
                    let ties = self.ties.get(id).into_iter().flatten();
                    (*id, *d / (1.0 + ties.map(|(_, tie)| tie).sum::<f64>()))
                })
                .collect()
        };
        let mut out = BTreeMap::new();
        let mut left = pull.clone();
        let mut along = scaled(&left);
        let mut size = dot(&left, &along);
        let enough = size * 1e-16;
        for _ in 0..2 * self.free.len() {
            if size <= enough {
                break;
            }
            let image = self.tied(&along);
            let step = size / dot(&along, &image);
            add(&mut out, &along, step);
            add(&mut left, &image, -step);
            let next = scaled(&left);
            let was = std::mem::replace(&mut size, dot(&left, &next));
            let mut turned = next;
            add(&mut turned, &along, size / was);
            along = turned;
        }
        out
    }

    /// The smallest moves that bring every row to zero, neighbours moving
    /// alike: x = −WJᵀ(JWJᵀ)⁻¹r with W the inverse of `tied`, a trace of
    /// damping for seams that say the same thing twice.
    pub fn least_moves(&self, rows: &[Row]) -> BTreeMap<PointId, DVec2> {
        let moves: Vec<BTreeMap<PointId, DVec2>> =
            rows.iter().map(|r| self.shared(&r.pull)).collect();
        let n = rows.len();
        // Gaussian elimination on [JWJᵀ | r]; symmetric positive definite,
        // so without pivoting.
        let mut m: Vec<Vec<f64>> = rows
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut line: Vec<f64> = moves
                    .iter()
                    .map(|b| {
                        let both = a.pull.iter();
                        both.filter_map(|(id, d)| Some(d.dot(*b.get(id)?))).sum()
                    })
                    .collect();
                if let Some(d) = line.get_mut(i) {
                    *d += 1e-6;
                }
                line.push(a.off);
                line
            })
            .collect();
        for i in 0..n {
            let Some((top, below)) = m.split_at_mut_checked(i + 1) else {
                continue;
            };
            let Some(pivot) = top.last() else { continue };
            for line in below {
                let k = line[i] / pivot[i];
                for (v, u) in line.iter_mut().zip(pivot).skip(i) {
                    *v -= k * u;
                }
            }
        }
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let known: f64 = (i + 1..n).map(|j| m[i][j] * x[j]).sum();
            x[i] = (m[i][n] - known) / m[i][i];
        }
        let mut out: BTreeMap<PointId, DVec2> = BTreeMap::new();
        for (moves, x) in moves.iter().zip(x) {
            for (id, d) in moves {
                *out.entry(*id).or_default() -= *d * x;
            }
        }
        out
    }

    /// Add `by` times how a side's length in `sized` changes with the
    /// free points.
    fn pull(&self, sized: &Project, side: &SeamSide, by: f64, out: &mut BTreeMap<PointId, DVec2>) {
        for span in sized.side_spans(side).unwrap_or_default() {
            let Track::Edge(id) = span.track else {
                continue;
            };
            let (Some(edge), Some(length)) = (sized.edge(id), sized.edge_length(id)) else {
                continue;
            };
            let (Some(a), Some(b)) = (sized.point(edge.start), sized.point(edge.end)) else {
                continue;
            };
            let chord = b.pos - a.pos;
            if chord.length() < 1e-6 || length < 1e-6 {
                continue;
            }
            // A curve scales with its chord.
            let d = chord.normalize() * (span.length() / chord.length()) * by;
            for (point, mut d) in [(edge.start, -d), (edge.end, d)] {
                let mut drawn = point;
                if let Some((of, across)) = self.followed.get(&point) {
                    for m in across.iter().rev() {
                        d = m.apply_vector(d);
                    }
                    drawn = *of;
                }
                if self.free.contains(&drawn) {
                    *out.entry(drawn).or_default() += d;
                }
            }
        }
    }

    pub fn rows(&self, sized: &Project) -> Vec<Row> {
        // The sides as they are in the size: their stretches moved.
        let there: Vec<Join<'_>> = joins(sized).collect();
        let all: Vec<Join<'_>> = joins(self.base).collect();
        let mut out = Vec::new();
        for (join, (a, b, gathered)) in all.iter().zip(there) {
            if !self.joins.contains(join) {
                continue;
            }
            let (Some(a0), Some(b0), Some(a1), Some(b1)) = (
                self.base.side_length(join.0),
                self.base.side_length(join.1),
                sized.side_length(a),
                sized.side_length(b),
            ) else {
                continue;
            };
            if a0 < 1.0 || b0 < 1.0 {
                continue;
            }
            // Gathered sides grow in the same ratio, others by the same
            // length.
            let (ka, kb) = if gathered {
                (a0.min(b0) / a0, a0.min(b0) / b0)
            } else {
                (1.0, 1.0)
            };
            let mut pull = BTreeMap::new();
            self.pull(sized, a, ka, &mut pull);
            self.pull(sized, b, -kb, &mut pull);
            if pull.values().any(|d| d.length_squared() > 1e-12) {
                out.push(Row {
                    off: (a1 - a0) * ka - (b1 - b0) * kb,
                    pull,
                });
            }
        }
        out
    }
}

/// Write `grades` on the points of `p` and what follows them, the graded
/// curves' own handles given up.
pub(crate) fn write(
    tx: &mut Transaction<'_>,
    grades: &Grades,
    panels: &BTreeSet<PanelId>,
) -> Result<(), CommandError> {
    for (id, grade) in grades {
        let Some(point) = tx.project().point(*id).cloned() else {
            continue;
        };
        let zero = grade.iter().all(|g| g.length_squared() < 1e-18);
        let grade = if zero { Vec::new() } else { grade.clone() };
        if point.grade != grade {
            tx.put_point(*id, r3d_core::Point { grade, ..point });
        }
    }
    let curves: Vec<_> = tx
        .project()
        .edges()
        .iter()
        .filter(|(_, e)| panels.contains(&e.panel) && !e.grade.is_empty())
        .filter(|(_, e)| grades.contains_key(&e.start) && grades.contains_key(&e.end))
        .map(|(id, e)| (*id, e.clone()))
        .collect();
    for (id, edge) in curves {
        tx.put_edge(
            id,
            r3d_core::Edge {
                grade: Vec::new(),
                ..edge
            },
        );
    }
    crate::commands::sync_derived(tx)
}

/// The grade of every drawn point of the pieces asked for. Nothing when
/// there is no size range or no body.
pub(crate) fn grades(p: &Project, request: &Request) -> Result<Grades, CommandError> {
    let (Some(g), Some(avatar)) = (p.grading(), p.avatar()) else {
        return Ok(Grades::new());
    };
    let mut garment = Garment::new(p, avatar, request.garment);
    garment.kept = match &request.keep {
        Some(keep) => keep.clone(),
        None => garment.strips(&request.panels, STRIP_MM),
    };
    let n = g.sizes.len();
    let bodies: Vec<Option<Bodies>> = (0..n)
        .map(|i| Bodies::new(p, i).filter(|_| i != g.base))
        .collect();
    let formulas = r3d_core::constraints::formula_graded_points(p);
    let drawn: Vec<(PointId, PanelId, DVec2)> = p
        .points()
        .iter()
        .filter(|(id, q)| {
            request.panels.contains(&q.panel) && !formulas.contains(id) && !p.is_derived_point(**id)
        })
        .map(|(id, q)| (*id, q.panel, q.pos))
        .collect();
    let widens = |panel: &PanelId| {
        garment
            .laid
            .get(panel)
            .filter(|_| !garment.kept.contains(panel))
    };
    let mut out: Grades = drawn
        .iter()
        .map(|(id, panel, at)| {
            let grade = bodies
                .iter()
                .map(|b| match (b, widens(panel)) {
                    (Some(b), Some(piece)) => garment.target(piece, *at, b),
                    _ => DVec2::ZERO,
                })
                .collect();
            (*id, grade)
        })
        .collect();

    // Both sides on pieces with a size of their own in every size; a side
    // on a piece left out says nothing of how the other should grow.
    let sized_piece = |side: &SeamSide| {
        p.side_panel(side).is_some_and(|id| {
            garment.kept.contains(&id)
                || p.panel(id)
                    .is_some_and(|pn| pn.garment == request.garment && wrapped(pn))
        })
    };
    // The drawn half's ends slide along the axis only: left where the
    // body puts them.
    let on_axis: BTreeSet<PointId> = p
        .panels()
        .values()
        .filter_map(|pn| pn.symmetry.as_ref())
        .flat_map(|s| [s.start, s.end])
        .collect();
    let free = drawn
        .iter()
        .filter(|(id, panel, _)| widens(panel).is_some() && !on_axis.contains(id))
        .map(|(id, ..)| *id)
        .collect();
    let flat = joins(p)
        .filter(|(a, b, _)| sized_piece(a) && sized_piece(b))
        .collect();
    let matching = Matching::new(p, free, flat);
    let mut scratch = p.clone();
    for _ in 0..STEPS {
        let mut tx = Transaction::begin(&mut scratch);
        write(&mut tx, &out, &request.panels)?;
        tx.commit();
        let mut worst: f64 = 0.0;
        for i in (0..n).filter(|i| *i != g.base) {
            let rows = matching.rows(&scratch.at_size(i));
            worst = rows.iter().map(|r| r.off.abs()).fold(worst, f64::max);
            for (id, d) in matching.least_moves(&rows) {
                if let Some(at) = out.get_mut(&id).and_then(|v| v.get_mut(i)) {
                    *at += d;
                }
            }
        }
        if worst < MATCHED_MM {
            break;
        }
    }
    // The strips last: between where their ends now are.
    let mut tx = Transaction::begin(&mut scratch);
    write(&mut tx, &out, &request.panels)?;
    tx.commit();
    for (i, bodies) in bodies.iter().enumerate() {
        let Some(bodies) = bodies else { continue };
        let sized = scratch.at_size(i);
        for id in garment.kept.intersection(&request.panels) {
            let Some(strip) = garment.strip_growth(*id, &sized, bodies) else {
                continue;
            };
            for (point, _, at) in drawn.iter().filter(|(_, panel, _)| panel == id) {
                if let Some(o) = out.get_mut(point).and_then(|v| v.get_mut(i)) {
                    *o = strip.offset(*at);
                }
            }
        }
    }
    Ok(out)
}
