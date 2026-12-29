//! Flounces made from the edge they go on: cut, sewn and placed in one
//! step, and set again in place (docs/specs/69-flounces-straps-bindings.md).

use std::f64::consts::FRAC_PI_2;
use std::ops::Range;

use r3d_core::seam::{Span, point_along, polyline_length};
use r3d_core::{
    AnyId, Around, ClothId, Edge, EdgeCurve, EdgeId, GarmentId, Panel, PanelId, Placement, Point,
    PointId, Project, SeamId, SeamSide, Transaction,
};
use r3d_geom::{DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::layer::Goes;
use super::panel::{Outline, create_panel};
use super::seam::overlap;
use super::shape::arcs_in;
use super::{SeamAdd, SeamSetGathered, SeamSideSpec};
use crate::drape::arm_drop;
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described, QuerySpec};

/// A straight flounce's fullness: its length over its side's.
pub const FLOUNCE_RATIO: (f64, f64) = (1.0, 3.0);
/// Its fullness when none is given.
pub const DEFAULT_FLOUNCE_RATIO: f64 = 1.5;
/// How deep a flounce may be (mm).
pub const FLOUNCE_DEPTH_MM: (f64, f64) = (20.0, 1000.0);
/// A hanging flounce's depth when none is given (mm), at most a third of
/// its sides' length.
pub const DEFAULT_FLOUNCE_DEPTH_MM: f64 = 150.0;
/// The depth of a flounce over the cloth when none is given (mm).
pub const DEFAULT_OVER_DEPTH_MM: f64 = 50.0;
/// The angle a circular flounce may turn, all its sides together
/// (degrees).
pub const FLOUNCE_SWEEP_DEG: (f64, f64) = (90.0, 360.0);
/// Its angle when none is given (degrees): a full circle.
pub const DEFAULT_FLOUNCE_SWEEP_DEG: f64 = 360.0;
/// Past this angle a side's ring is cut in two halves sewn end to end, as
/// a full circle skirt is (degrees): one piece would close on itself.
const ONE_PIECE_SWEEP_DEG: f64 = 180.0;
/// Each arc of a ring is drawn in this many cubic pieces, whatever its
/// angle (at most 180°, so at most 90° each): a ring set again keeps its
/// edges.
const ARC_PIECES: usize = 2;
/// Room between a new flounce and what it is sewn to on the board, and the
/// step it moves out by until it is clear of every other piece (mm).
pub(super) const BOARD_GAP_MM: f64 = 30.0;
/// How many steps a new flounce moves out by at most.
pub(super) const BOARD_STEPS: usize = 400;
/// An edge faces down, a hem, when its outward normal is at most 45° from
/// straight down on the board (a cosine).
const HEM_COS: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// How far a flounce's outline may be from the shape it was cut in and
/// still be recognised as a flounce (mm).
const SHAPE_TOLERANCE_MM: f64 = 0.5;
/// The name of a new flounce (English default; i18n: docs/architecture.md
/// §7.7).
const NAME: &str = "Flounce";

/// The shape of a flounce.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlounceKind {
    /// A strip gathered onto the side.
    #[default]
    Straight,
    /// A ring whose inner edge is as long as the side: it flares without
    /// gathers.
    Circular,
}

/// Where a flounce goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlounceGoes {
    /// Hanging from a free edge facing down (a hem), over the cloth
    /// anywhere else.
    #[default]
    Auto,
    /// Hanging from the edge, with the main cloth.
    Hang,
    /// Lying over the cloth it is sewn to.
    Over,
}

/// Add a flounce to each side given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlounceAdd {
    /// The sides it goes on, as `seam.add` takes a side. Several (a hem's
    /// front and back), in any order, make one flounce each, sewn to each
    /// other where their sides meet at a seam.
    pub sides: Vec<SeamSideSpec>,
    #[serde(default)]
    pub kind: FlounceKind,
    /// How deep it hangs (mm, 20 to 1000). Default: 150, at most a third
    /// of the sides' length; 50 over the cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_mm: Option<f64>,
    /// A straight flounce's length over its side's (1 to 3; default 1.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    /// The angle a circular flounce turns, all its sides together
    /// (degrees, 90 to 360; default 360): the wider, the more it flares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_deg: Option<f64>,
    #[serde(default)]
    pub goes: FlounceGoes,
    /// One of the garment's contrast cloths. Omitted: the cloth of the
    /// piece it is sewn to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
}

impl Described for FlounceAdd {
    const SUMMARY: &'static str = "Add a flounce to each side given (a side as seam.add takes it: an edge, consecutive outline edges, an internal line, all or part of it): a new piece, sewn and placed, an ordinary piece afterwards (flounce.set reshapes it). `straight` (default) is a strip `ratio` times as long as the side (1 to 3, default 1.5) gathered onto it; `circular` is a ring whose inner edge is as long as the side, not gathered: `sweep_deg` (90 to 360, default 360) is the angle of the whole flounce, shared by its sides in proportion to their lengths; a side's ring past 180° is cut in two halves sewn end to end. `depth_mm` is how deep it hangs (20 to 1000; default 150, at most a third of the sides' length, or 50 over the cloth). `goes`: `auto` (default) hangs it from a free edge facing down on the board (a hem) and lays it over the cloth anywhere else (a neckline, an internal line, a seam: give either edge of a waist seam and it goes over the piece below, a peplum); `hang` or `over` force it. On a side already sewn (a sleeve's head), give the whole stretch the seam takes: part of it is refused. A straight flounce on a round neckline stands up, as a stand collar does, unless very full; a circular one lies flat. Several sides, in any order, make one flounce each, sewn to each other where their sides meet at a seam (a hem's front and back, at the side seams). Cut in the cloth of the piece it goes on unless `cloth` names one of its garment's contrast cloths. One undo step. Returns the pieces, then the seams.";
}

impl CommandSpec for FlounceAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let ratio = in_range("ratio", self.ratio, DEFAULT_FLOUNCE_RATIO, FLOUNCE_RATIO)?;
        let sweep = in_range(
            "sweep_deg",
            self.sweep_deg,
            DEFAULT_FLOUNCE_SWEEP_DEG,
            FLOUNCE_SWEEP_DEG,
        )?;
        let hosts = self
            .sides
            .iter()
            .map(|spec| Host::new(tx.project(), spec, self.goes))
            .collect::<Result<Vec<_>, _>>()?;
        let total: f64 = hosts.iter().map(|h| h.length).sum();
        let usual = if hosts.iter().all(|h| h.hang) {
            DEFAULT_FLOUNCE_DEPTH_MM.min(total / 3.0)
        } else {
            DEFAULT_OVER_DEPTH_MM
        };
        let depth = in_range(
            "depth_mm",
            self.depth_mm,
            usual.max(FLOUNCE_DEPTH_MM.0),
            FLOUNCE_DEPTH_MM,
        )?;
        let garment = one_garment(tx.project(), &hosts)?;
        if let Some(cloth) = self.cloth {
            let ours = tx
                .project()
                .garments()
                .get(&garment)
                .is_some_and(|g| g.contrasts.contains_key(&cloth));
            if !ours {
                return Err(CommandError::invalid("cloth", Invalid::OtherGarment));
            }
        }
        let gathered = self.kind == FlounceKind::Straight && ratio > 1.0;
        let mut pieces = Vec::new();
        let mut seams = Vec::new();
        // Each side's flounces, in order along it.
        let mut made: Vec<Vec<Made>> = Vec::new();
        for host in &hosts {
            let share = sweep * host.length / total;
            let parts = match self.kind {
                FlounceKind::Circular if share > ONE_PIECE_SWEEP_DEG => 2,
                _ => 1,
            };
            let mut along = Vec::new();
            for part in 0..parts {
                let stretch = host.part(part, parts);
                let length = host.length / parts as f64;
                let shape = match self.kind {
                    FlounceKind::Straight => Shape::strip(length * ratio, depth),
                    FlounceKind::Circular => Shape::ring(length, depth, share / parts as f64),
                };
                let cloth = self
                    .cloth
                    .or_else(|| tx.project().panel(host.panel).and_then(|p| p.cloth));
                let piece = cut(tx, host, &stretch, &shape, garment, cloth)?;
                seams.push(sew_on(tx, &stretch, host.hang, &piece, gathered)?);
                pieces.push(piece.id);
                along.push(piece);
            }
            for pair in along.windows(2) {
                if let [a, b] = pair {
                    seams.push(join(tx, a.end, b.start)?);
                }
            }
            made.push(along);
        }
        // Sides that meet at a seam, in whatever order they were given:
        // their flounces are sewn there (a sleeve's hem, whose ends meet
        // at the underarm seam, makes a tube).
        for (a, on_a) in hosts.iter().zip(&made) {
            for (b, on_b) in hosts.iter().zip(&made) {
                if !meet(tx.project(), a, b) {
                    continue;
                }
                if let (Some(end), Some(start)) = (on_a.last(), on_b.first()) {
                    let (end, start) = (end.end, start.start);
                    seams.push(join(tx, end, start)?);
                }
            }
        }
        let mut created: Vec<AnyId> = pieces.into_iter().map(AnyId::from).collect();
        created.extend(seams.into_iter().map(AnyId::from));
        Ok(CommandOutput::created(created))
    }
}

/// Reshape flounces in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlounceSet {
    /// The flounces made together (a hem's front and back).
    pub panels: Vec<PanelId>,
    /// How deep they hang (mm, 20 to 1000). Omitted: as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_mm: Option<f64>,
    /// A straight flounce's length over its side's (1 to 3). Omitted: as
    /// it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    /// The angle the circular ones turn, all together (degrees, 90 to
    /// 360). Omitted: as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_deg: Option<f64>,
}

impl Described for FlounceSet {
    const SUMMARY: &'static str = "Reshape flounces in place: the same pieces, edges and seams, so what is sewn to them (the next tier) stays sewn. Give the flounces made together (a hem's front and back) and the values to change: `depth_mm`, a straight one's `ratio` (its length over its side's; it keeps its middle), the circular ones' `sweep_deg` (all of them together, shared as flounce.add shares it). A piece is a flounce while its outline is still one: a rectangle, or a ring sector, sewn by its inner arc or by a rectangle's edge to a side no longer than it; otherwise it is refused (`invalid.not_a_flounce`). A straight flounce does not become circular: remove it and add the other.";
}

impl CommandSpec for FlounceSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if self.panels.is_empty() {
            return Err(CommandError::invalid("panels", Invalid::Empty));
        }
        let found = self
            .panels
            .iter()
            .map(|id| Found::in_project(tx.project(), *id))
            .collect::<Result<Vec<_>, _>>()?;
        let check = |field, v: Option<f64>, range| match v {
            Some(v) => in_range(field, Some(v), v, range).map(Some),
            None => Ok(None),
        };
        let depth = check("depth_mm", self.depth_mm, FLOUNCE_DEPTH_MM)?;
        let ratio = check("ratio", self.ratio, FLOUNCE_RATIO)?;
        let sweep = check("sweep_deg", self.sweep_deg, FLOUNCE_SWEEP_DEG)?;
        let rings: f64 = found
            .iter()
            .filter(|f| f.kind == FlounceKind::Circular)
            .map(|f| f.host_length)
            .sum();
        for f in &found {
            let depth = depth.unwrap_or(f.depth);
            let shape = match f.kind {
                FlounceKind::Straight => {
                    Shape::strip(f.host_length * ratio.unwrap_or(f.ratio), depth)
                }
                FlounceKind::Circular => {
                    let share = sweep.map_or(f.sweep_deg, |s| s * f.host_length / rings);
                    if share > ONE_PIECE_SWEEP_DEG {
                        return Err(CommandError::invalid(
                            "sweep_deg",
                            Invalid::Range(FLOUNCE_SWEEP_DEG.0, ONE_PIECE_SWEEP_DEG),
                        ));
                    }
                    Shape::ring(f.host_length, depth, share)
                }
            };
            f.reshape(tx, &shape)?;
            if f.kind == FlounceKind::Straight
                && let Some(r) = ratio
            {
                SeamSetGathered {
                    seam: f.seam,
                    gathered: r > 1.0,
                }
                .apply(tx)?;
            }
        }
        Ok(CommandOutput::default())
    }
}

/// Whether a piece is a flounce, and its values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlounceGet {
    pub panel: PanelId,
}

impl Described for FlounceGet {
    const SUMMARY: &'static str = "Whether a piece is a flounce (recognised as flounce.set recognises one) and its values: `panels`, the flounces made with it (sewn to each other end to end, its own first), `kind`, `depth_mm`, a straight one's `ratio`, the circular ones' `sweep_deg` (all of them together), and `goes` (`hang` or `over`). Null when it is not one.";
}

impl QuerySpec for FlounceGet {
    fn run(&self, p: &Project) -> Result<Value, CommandError> {
        let Ok(found) = Found::in_project(p, self.panel) else {
            return Ok(Value::Null);
        };
        // The flounces sewn to it end to end, and theirs.
        let kind = found.kind;
        let mut group = vec![found];
        let mut k = 0;
        while let Some(f) = group.get(k) {
            for other in f.neighbours(p) {
                if group.iter().all(|g| g.id != other)
                    && let Ok(g) = Found::in_project(p, other)
                    && g.kind == kind
                {
                    group.push(g);
                }
            }
            k += 1;
        }
        let Some(first) = group.first() else {
            return Ok(Value::Null);
        };
        let tier = p.panel(first.id).map_or(0, |panel| panel.tier);
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        Ok(json!({
            "panels": group.iter().map(|g| g.id).collect::<Vec<_>>(),
            "kind": first.kind,
            "depth_mm": round(first.depth),
            "ratio": (first.kind == FlounceKind::Straight).then(|| round(first.ratio)),
            "sweep_deg": (first.kind == FlounceKind::Circular)
                .then(|| round(group.iter().map(|g| g.sweep_deg).sum())),
            "goes": if tier == 0 { "hang" } else { "over" },
        }))
    }
}

/// A value given or its default, within its range.
pub(crate) fn in_range(
    field: &'static str,
    value: Option<f64>,
    default: f64,
    (lo, hi): (f64, f64),
) -> Result<f64, CommandError> {
    let v = value.unwrap_or(default);
    finite(field, &[v])?;
    if !(lo..=hi).contains(&v) {
        return Err(CommandError::invalid(field, Invalid::Range(lo, hi)));
    }
    Ok(v)
}

/// The garment all the sides are on.
fn one_garment(p: &Project, hosts: &[Host]) -> Result<GarmentId, CommandError> {
    let mut garments = hosts
        .iter()
        .filter_map(|h| p.panel(h.panel).map(|panel| panel.garment));
    let first = garments
        .next()
        .ok_or_else(|| CommandError::invalid("sides", Invalid::Empty))?;
    if garments.any(|g| g != first) {
        return Err(CommandError::invalid("sides", Invalid::OtherGarment));
    }
    Ok(first)
}

/// A side checked, and how a flounce goes on it.
struct Host {
    side: SeamSide,
    panel: PanelId,
    length: f64,
    /// The flounce hangs from it with the main cloth; otherwise it lies
    /// over the cloth.
    hang: bool,
    /// The side faces down on the board: a hanging flounce is laid level.
    down: bool,
}

impl Host {
    fn new(p: &Project, spec: &SeamSideSpec, goes: FlounceGoes) -> Result<Self, CommandError> {
        let mut side = spec.side("sides", p)?;
        let down = side.line.is_none() && p.side_polyline(&side).is_some_and(|l| faces_down(&l));
        let spans = p.side_spans(&side).unwrap_or_default();
        let sewn = sewn(p, &spans);
        let hang = match goes {
            FlounceGoes::Auto => down && !sewn,
            FlounceGoes::Hang => true,
            FlounceGoes::Over => false,
        };
        // In a seam, the flounce goes on the piece below, over which it
        // hangs: an edge facing down there is a bodice's waist, sewn to
        // the skirt's.
        if goes == FlounceGoes::Auto
            && down
            && sewn
            && let Some(other) = sewn_to(p, &spans)
        {
            side = other;
        }
        let panel = p
            .side_panel(&side)
            .ok_or_else(|| CommandError::invalid("sides", Invalid::Empty))?;
        let length = p
            .side_length(&side)
            .filter(|l| *l > 0.0)
            .ok_or_else(|| CommandError::invalid("sides", Invalid::Empty))?;
        Ok(Self {
            side,
            panel,
            length,
            hang,
            down: down && hang,
        })
    }

    /// Part `part` of `parts` equal stretches of the side, walked forward.
    fn part(&self, part: usize, parts: usize) -> SeamSide {
        let side = SeamSide {
            reversed: false,
            ..self.side.clone()
        };
        if parts < 2 {
            return side;
        }
        let from = side.from_mm.unwrap_or(0.0);
        let step = self.length / parts as f64;
        SeamSide {
            from_mm: Some(from + step * part as f64),
            to_mm: Some(from + step * (part + 1) as f64),
            ..side
        }
    }

    /// The outline point the side starts at, unless it starts inside an
    /// edge or on an internal line.
    fn first_point(&self, p: &Project) -> Option<PointId> {
        let edge = self.side.edges.first()?;
        if self.side.from_mm.is_some_and(|f| f > 0.0) {
            return None;
        }
        p.edge(*edge).map(|e| e.start)
    }

    /// The outline point the side ends at, likewise.
    fn last_point(&self, p: &Project) -> Option<PointId> {
        let edge = self.side.edges.last()?;
        if self.side.to_mm.is_some() {
            return None;
        }
        p.edge(*edge).map(|e| e.end)
    }
}

/// The edges of `panels` that are hems: faces down on the board, sewn to
/// nothing.
pub(crate) fn hems(p: &Project, panels: &[PanelId]) -> Vec<EdgeId> {
    panels
        .iter()
        .filter_map(|id| p.panel(*id))
        .flat_map(|panel| panel.contour.iter().copied())
        .filter(|e| {
            let side = SeamSide::edge(*e, false);
            p.side_polyline(&side).is_some_and(|l| faces_down(&l))
                && !sewn(p, &p.side_spans(&side).unwrap_or_default())
        })
        .collect()
}

/// Whether an outline stretch, walked counter-clockwise (the cloth on its
/// left), faces down on the board: a hem.
fn faces_down(line: &[DVec2]) -> bool {
    let (Some(a), Some(b)) = (line.first(), line.last()) else {
        return false;
    };
    let along = (*b - *a).normalize_or_zero();
    // The outward normal: the right of the way it runs.
    DVec2::new(along.y, -along.x).y <= -HEM_COS
}

/// Whether anything is sewn or zipped to a stretch of `spans`.
fn sewn(p: &Project, spans: &[Span]) -> bool {
    p.seams()
        .values()
        .flat_map(|s| [&s.a, &s.b])
        .chain(p.zippers().values().flat_map(|z| z.stretches()))
        .filter_map(|s| p.side_spans(s))
        .any(|theirs| theirs.iter().any(|y| spans.iter().any(|x| overlap(x, y))))
}

/// The other side of the seam that sews exactly the stretch `spans`.
fn sewn_to(p: &Project, spans: &[Span]) -> Option<SeamSide> {
    const EPS_MM: f64 = 1e-6;
    let same = |theirs: &[Span]| {
        theirs.len() == spans.len()
            && theirs.iter().zip(spans).all(|(x, y)| {
                x.track == y.track
                    && (x.from - y.from).abs() < EPS_MM
                    && (x.to - y.to).abs() < EPS_MM
            })
    };
    p.seams()
        .values()
        .flat_map(|s| [(&s.a, &s.b), (&s.b, &s.a)])
        .find(|(mine, _)| p.side_spans(mine).is_some_and(|m| same(&m)))
        .map(|(_, other)| other.clone())
}

/// Whether side `a` ends where `b` starts, across a seam: one of the
/// seam's sides has `a`'s last point at one end, the other `b`'s first.
fn meet(p: &Project, a: &Host, b: &Host) -> bool {
    let (Some(end), Some(start)) = (a.last_point(p), b.first_point(p)) else {
        return false;
    };
    let ends = |side: &SeamSide| -> Vec<PointId> {
        let first = side
            .edges
            .first()
            .filter(|_| side.from_mm.is_none())
            .and_then(|e| p.edge(*e).map(|e| e.start));
        let last = side
            .edges
            .last()
            .filter(|_| side.to_mm.is_none())
            .and_then(|e| p.edge(*e).map(|e| e.end));
        first.into_iter().chain(last).collect()
    };
    p.seams().values().any(|s| {
        let (ea, eb) = (ends(&s.a), ends(&s.b));
        (ea.contains(&end) && eb.contains(&start)) || (eb.contains(&end) && ea.contains(&start))
    })
}

/// A flounce's outline in its own frame: the sewn edge on top, running
/// along +x from the side's start, the cloth below it, the outline
/// counter-clockwise. Its edges, by index: the bottom first, then the end,
/// then the sewn edge (one or more), then the start.
struct Shape {
    outline: Outline,
    end: usize,
    sewn: Range<usize>,
    start: usize,
}

impl Shape {
    /// A strip `length` long and `depth` deep.
    fn strip(length: f64, depth: f64) -> Self {
        let pts = [
            DVec2::new(0.0, -depth),
            DVec2::new(length, -depth),
            DVec2::new(length, 0.0),
            DVec2::new(0.0, 0.0),
        ];
        Self {
            outline: pts.into_iter().map(|p| (p, EdgeCurve::Line)).collect(),
            end: 1,
            sewn: 2..3,
            start: 3,
        }
    }

    /// A ring sector whose inner arc is `length` long, `depth` wide and
    /// turning `sweep_deg` (at most 180), hanging below its centre (a
    /// flared piece, which starts on its cone:
    /// docs/specs/45-flared-starts.md).
    fn ring(length: f64, depth: f64, sweep_deg: f64) -> Self {
        let sweep = sweep_deg.to_radians();
        let r = length / sweep;
        let outer = r + depth;
        let c = DVec2::ZERO;
        let (a0, a1) = (-FRAC_PI_2 - sweep / 2.0, -FRAC_PI_2 + sweep / 2.0);
        let mut outline: Outline = Vec::new();
        // The outer arc from the start's side, up the end, the inner arc
        // back, down the start: as panel.create_sector draws it.
        for (a, c1, c2) in arcs_in(c, outer, DVec2::ONE, a0, a1, ARC_PIECES) {
            outline.push((a, EdgeCurve::Cubic { c1, c2 }));
        }
        let end = outline.len();
        outline.push((c + DVec2::from_angle(a1) * outer, EdgeCurve::Line));
        for (a, c1, c2) in arcs_in(c, r, DVec2::ONE, a1, a0, ARC_PIECES) {
            outline.push((a, EdgeCurve::Cubic { c1, c2 }));
        }
        let start = outline.len();
        outline.push((c + DVec2::from_angle(a0) * r, EdgeCurve::Line));
        Self {
            outline,
            end,
            sewn: end + 1..start,
            start,
        }
    }

    /// The sewn edge's two ends, at the side's start and end.
    fn sewn_ends(&self) -> (DVec2, DVec2) {
        let at = |k: usize| self.outline.get(k).map_or(DVec2::ZERO, |(q, _)| *q);
        (at(self.sewn.end), at(self.sewn.start))
    }

    /// The sewn edge's points, from the side's start.
    fn sewn_line(&self) -> Vec<DVec2> {
        self.outline
            .get(self.sewn.start..=self.sewn.end)
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|(q, _)| *q)
            .collect()
    }

    /// The outline laid on the board in `frame`.
    fn on_board(&self, frame: &Frame) -> Outline {
        let (a, b) = self.sewn_ends();
        let local = a.midpoint(b);
        let at = |q: DVec2| frame.at(q - local);
        self.outline
            .iter()
            .map(|(q, curve)| {
                let curve = match curve {
                    EdgeCurve::Line => EdgeCurve::Line,
                    EdgeCurve::Cubic { c1, c2 } => EdgeCurve::Cubic {
                        c1: at(*c1),
                        c2: at(*c2),
                    },
                };
                (at(*q), curve)
            })
            .collect()
    }
}

/// Where a flounce lies on the board: the middle of its sewn edge's chord
/// at `anchor`, the side running along `u`.
struct Frame {
    anchor: DVec2,
    u: DVec2,
}

impl Frame {
    /// A point of the shape's frame, from the sewn chord's middle.
    fn at(&self, q: DVec2) -> DVec2 {
        self.anchor + self.u * q.x + self.u.perp() * q.y
    }
}

/// A flounce cut: its piece, its sewn edges, and its ends' edges at the
/// side's start and end.
struct Made {
    id: PanelId,
    sewn: Vec<EdgeId>,
    start: EdgeId,
    end: EdgeId,
}

/// Cut the flounce `shape` for the stretch `stretch` of `host`: lay it on
/// the board beside the stretch, clear of the other pieces, and place it
/// around the body.
fn cut(
    tx: &mut Transaction<'_>,
    host: &Host,
    stretch: &SeamSide,
    shape: &Shape,
    garment: GarmentId,
    cloth: Option<ClothId>,
) -> Result<Made, CommandError> {
    let p = tx.project();
    let line = p
        .side_polyline(stretch)
        .ok_or_else(|| CommandError::invalid("sides", Invalid::Empty))?;
    let (Some(first), Some(last)) = (line.first(), line.last()) else {
        return Err(CommandError::invalid("sides", Invalid::Empty));
    };
    // Along the side, the cloth away from the piece it is sewn to (the
    // side's outward normal: on its right). A flounce hanging from a hem
    // is laid level, so its rows start level on the body.
    let u = if host.down {
        DVec2::X
    } else {
        (*last - *first).normalize_or(DVec2::X)
    };
    let out = -u.perp();
    let length = p.side_length(stretch).unwrap_or_default();
    let (mid, _) = point_along(&line, length / 2.0);
    let others: Vec<polygon::Aabb> = p
        .panels()
        .keys()
        .filter_map(|id| p.panel_bounding_box(*id))
        .collect();
    let mut frame = Frame {
        anchor: mid + out * BOARD_GAP_MM,
        u,
    };
    for _ in 0..BOARD_STEPS {
        let here = bounds(&shape.on_board(&frame));
        if !others.iter().any(|o| crosses(o, &here)) {
            break;
        }
        frame.anchor += out * BOARD_GAP_MM;
    }
    let outline = shape.on_board(&frame);
    let flat: Vec<DVec2> = outline.iter().map(|(q, _)| *q).collect();
    if polygon::signed_area(&flat) <= 0.0 {
        return Err(CommandError::internal("a flounce drawn clockwise"));
    }
    let name = free_name(p, NAME);
    let placement = placement(p, host, &line, length, shape, &frame)?;
    let grain = u.perp().y.atan2(u.perp().x).to_degrees().rem_euclid(180.0);
    let out = create_panel(tx, Some(garment), Some(&name), outline, grain)?;
    let id = out
        .created
        .iter()
        .find_map(|a| match a {
            AnyId::Panel(p) => Some(*p),
            _ => None,
        })
        .ok_or_else(|| CommandError::internal("no flounce created"))?;
    let panel = tx
        .project()
        .panel(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))?;
    let edge = |k: usize| {
        panel
            .contour
            .get(k)
            .copied()
            .ok_or_else(|| CommandError::internal(format!("a flounce without its edge {k}")))
    };
    let made = Made {
        id,
        sewn: shape.sewn.clone().map(edge).collect::<Result<_, _>>()?,
        start: edge(shape.start)?,
        end: edge(shape.end)?,
    };
    tx.put_panel(
        id,
        Panel {
            cloth,
            placement,
            ..panel
        },
    );
    Ok(made)
}

/// The board box of an outline's points (its curves' handles included,
/// which hold the curves).
pub(super) fn bounds(outline: &Outline) -> polygon::Aabb {
    let mut b = polygon::Aabb {
        min: DVec2::splat(f64::MAX),
        max: DVec2::splat(f64::MIN),
    };
    for (q, curve) in outline {
        let handles = match curve {
            EdgeCurve::Line => vec![*q],
            EdgeCurve::Cubic { c1, c2 } => vec![*q, *c1, *c2],
        };
        for h in handles {
            b.min = b.min.min(h);
            b.max = b.max.max(h);
        }
    }
    b
}

/// Whether two boxes come closer than half a `BOARD_GAP_MM`.
pub(super) fn crosses(a: &polygon::Aabb, b: &polygon::Aabb) -> bool {
    let gap = BOARD_GAP_MM / 2.0;
    a.min.x - gap < b.max.x
        && b.min.x - gap < a.max.x
        && a.min.y - gap < b.max.y
        && b.min.y - gap < a.max.y
}

/// `name`, or `name` N with the least N no piece is named.
pub(super) fn free_name(p: &Project, name: &str) -> String {
    let taken = |name: &str| p.panels().values().any(|panel| panel.name == name);
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| name.to_owned())
}

/// Where a flounce starts around the body. Over the cloth, where the piece
/// it is sewn to starts: the drape lays it on that piece from their seam
/// (docs/specs/68-layers-on-an-edge.md). Hanging, as the next row of the
/// garment: its top at the side's height, its middle where the side's is,
/// as one more piece around the body or the limb.
fn placement(
    p: &Project,
    host: &Host,
    line: &[DVec2],
    length: f64,
    shape: &Shape,
    frame: &Frame,
) -> Result<Option<Placement>, CommandError> {
    let Some(place) = p.panel(host.panel).and_then(|panel| panel.placement) else {
        return Ok(None);
    };
    let Some(bounds) = p.panel_bounding_box(host.panel).filter(|_| host.hang) else {
        return Ok(Some(place));
    };
    let (mid, _) = point_along(line, length / 2.0);
    let drop_cm = (bounds.max.y - mid.y) / 10.0;
    let drop_cm = match place.around {
        Around::LeftArm | Around::RightArm => drop_cm * arm_drop(p)?,
        _ => drop_cm,
    };
    // The share of the side the host's middle is at goes to the same
    // share of the flounce's sewn edge.
    let centre = place
        .centre_x_mm
        .unwrap_or((bounds.min.x + bounds.max.x) / 2.0);
    let share = share_at(line, centre);
    let (a, b) = shape.sewn_ends();
    let local = a.midpoint(b);
    let sewn = shape.sewn_line();
    let (at, _) = point_along(&sewn, polyline_length(&sewn) * share);
    Ok(Some(Placement {
        top_cm: place.top_cm - drop_cm,
        centre_x_mm: Some(frame.at(at - local).x),
        ..place
    }))
}

/// The share of `line`'s length (0 to 1) where it first reaches abscissa
/// `x`; its nearer end when it does not.
fn share_at(line: &[DVec2], x: f64) -> f64 {
    let total = polyline_length(line);
    if total <= 0.0 {
        return 0.5;
    }
    let mut walked = 0.0;
    for w in line.windows(2) {
        if let [a, b] = w {
            let seg = a.distance(*b);
            if (a.x - x) * (b.x - x) <= 0.0 && (b.x - a.x).abs() > 1e-12 {
                let t = (x - a.x) / (b.x - a.x);
                return (walked + seg * t) / total;
            }
            walked += seg;
        }
    }
    let first = line.first().map_or(0.0, |a| (a.x - x).abs());
    let last = line.last().map_or(0.0, |b| (b.x - x).abs());
    if first <= last { 0.0 } else { 1.0 }
}

/// Sew the flounce `piece` to `stretch`: its sewn edge walked from the
/// side's start, with the main cloth when it hangs, over the piece
/// otherwise; gathered when it is longer.
fn sew_on(
    tx: &mut Transaction<'_>,
    stretch: &SeamSide,
    hang: bool,
    piece: &Made,
    gathered: bool,
) -> Result<SeamId, CommandError> {
    let out = SeamAdd {
        a: SeamSideSpec {
            edges: stretch.edges.clone(),
            line: stretch.line,
            from_mm: stretch.from_mm,
            to_mm: stretch.to_mm,
            reversed: Some(false),
            ..SeamSideSpec::default()
        },
        // The sewn edge runs from the side's end to its start.
        b: SeamSideSpec {
            edges: piece.sewn.clone(),
            reversed: Some(true),
            ..SeamSideSpec::default()
        },
        ease_mm: None,
        b_goes: (!hang).then_some(Goes::Over),
    }
    .apply(tx)?;
    let seam = seam_of(&out)?;
    if gathered {
        SeamSetGathered {
            seam,
            gathered: true,
        }
        .apply(tx)?;
    }
    Ok(seam)
}

/// Sew the end of one flounce to the start of the next: their tops
/// together, their bottoms together.
fn join(tx: &mut Transaction<'_>, end: EdgeId, start: EdgeId) -> Result<SeamId, CommandError> {
    // The end runs up from the bottom, the start down from the top.
    let out = SeamAdd {
        a: SeamSideSpec {
            edge: Some(end),
            reversed: Some(false),
            ..SeamSideSpec::default()
        },
        b: SeamSideSpec {
            edge: Some(start),
            reversed: Some(true),
            ..SeamSideSpec::default()
        },
        ease_mm: None,
        b_goes: None,
    }
    .apply(tx)?;
    seam_of(&out)
}

pub(super) fn seam_of(out: &CommandOutput) -> Result<SeamId, CommandError> {
    out.created
        .iter()
        .find_map(|a| match a {
            AnyId::Seam(s) => Some(*s),
            _ => None,
        })
        .ok_or_else(|| CommandError::internal("no seam created"))
}

/// A flounce recognised from its outline and its seams.
struct Found {
    id: PanelId,
    kind: FlounceKind,
    /// The contour index of the shape's first edge (its bottom).
    first: usize,
    /// The seam that sews it to its side, and that side's length.
    seam: SeamId,
    host_length: f64,
    depth: f64,
    /// A strip's length over its side's.
    ratio: f64,
    /// A ring's angle (degrees).
    sweep_deg: f64,
}

impl Found {
    fn in_project(p: &Project, id: PanelId) -> Result<Self, CommandError> {
        let panel = p.panel(id).ok_or_else(|| CommandError::not_found(id))?;
        let not = || CommandError::invalid("panels", Invalid::NotAFlounce);
        if panel.mirror_of.is_some() || panel.symmetry.is_some() || !panel.holes.is_empty() {
            return Err(not());
        }
        let contour = &panel.contour;
        let n = contour.len();
        let curve = |k: usize| {
            contour
                .get(k % n)
                .and_then(|e| p.edge(*e))
                .map(|e| &e.curve)
        };
        let at = |k: usize| {
            contour
                .get(k % n)
                .and_then(|e| p.edge(*e))
                .and_then(|e| p.point(e.start))
                .map(|pt| pt.pos)
                .unwrap_or_default()
        };
        // The seam sewing whole edges `edges` of this piece, and the
        // length of its other side.
        let sewn_by = |edges: &[EdgeId]| {
            p.seams()
                .iter()
                .flat_map(|(id, s)| [(id, &s.a, &s.b), (id, &s.b, &s.a)])
                .filter(|(_, mine, _)| {
                    mine.line.is_none()
                        && mine.from_mm.is_none()
                        && mine.to_mm.is_none()
                        && mine.edges == edges
                })
                .find_map(|(id, _, other)| Some((*id, p.side_length(other)?)))
        };
        let lines: Vec<usize> = (0..n)
            .filter(|k| matches!(curve(*k), Some(EdgeCurve::Line)))
            .collect();
        if n == 4 && lines.len() == 4 {
            // A rectangle: right angles at its corners.
            let square = (0..4).all(|k| {
                let (a, b, c) = (at(k), at(k + 1), at(k + 2));
                let (x, y) = (b - a, c - b);
                x.dot(y).abs() <= SHAPE_TOLERANCE_MM * x.length().max(y.length())
            });
            if !square {
                return Err(not());
            }
            // Its sewn edge: the first sewn to a side no longer than it
            // (the next tier, sewn to its other long edge, is longer).
            let top = (0..4)
                .filter_map(|k| {
                    let edge = *contour.get(k)?;
                    let (seam, other) = sewn_by(&[edge])?;
                    let own = p.edge_length(edge)?;
                    (other <= own + SHAPE_TOLERANCE_MM).then_some((seam, k, other, own))
                })
                .min_by_key(|(seam, ..)| *seam);
            let Some((seam, k, host_length, own)) = top else {
                return Err(not());
            };
            let depth = at(k + 1).distance(at(k + 2));
            return Ok(Self {
                id,
                kind: FlounceKind::Straight,
                first: (k + 2) % 4,
                seam,
                host_length,
                depth,
                ratio: own / host_length,
                sweep_deg: 0.0,
            });
        }
        // A ring sector: two straight ends across from each other, between
        // them two arcs of `ARC_PIECES` each about the point where the
        // ends meet.
        let pieces = ARC_PIECES;
        let [i, j] = lines.as_slice() else {
            return Err(not());
        };
        if n != 2 * pieces + 2 || j - i != pieces + 1 {
            return Err(not());
        }
        // Each arc's circle through its two ends and the point between
        // its pieces: both about one centre.
        let circle = |from: usize| through(at(from), at(from + 1), at(from + pieces));
        let (Some(centre), Some(other)) = (circle(i + 1), circle(j + 1)) else {
            return Err(not());
        };
        if centre.distance(other) > SHAPE_TOLERANCE_MM {
            return Err(not());
        }
        let radius = |from: usize| centre.distance(at(from));
        let on_circle = |from: usize, r: f64| {
            (from..=from + pieces).all(|k| (centre.distance(at(k)) - r).abs() <= SHAPE_TOLERANCE_MM)
        };
        // After each end, an arc: the one at the larger radius is the
        // outer, the shape's first edges.
        let (ri, rj) = (radius(i + 1), radius(j + 1));
        if !on_circle(i + 1, ri) || !on_circle(j + 1, rj) {
            return Err(not());
        }
        let (first, inner, outer) = if ri > rj {
            (i + 1, rj, ri)
        } else {
            (j + 1, ri, rj)
        };
        let sewn: Vec<EdgeId> = (0..pieces)
            .filter_map(|k| contour.get((first + pieces + 1 + k) % n).copied())
            .collect();
        let (seam, host_length) = sewn_by(&sewn).ok_or_else(not)?;
        let sweep = (at(first + pieces + 1) - centre).angle_to(at(first + 2 * pieces + 1) - centre);
        Ok(Self {
            id,
            kind: FlounceKind::Circular,
            first: first % n,
            seam,
            host_length,
            depth: outer - inner,
            ratio: 1.0,
            sweep_deg: sweep.abs().to_degrees(),
        })
    }

    /// The pieces sewn to its two ends' edges.
    fn neighbours(&self, p: &Project) -> Vec<PanelId> {
        let Some(panel) = p.panel(self.id) else {
            return Vec::new();
        };
        let n = panel.contour.len();
        let (end, start) = match self.kind {
            FlounceKind::Straight => (1, 3),
            FlounceKind::Circular => (ARC_PIECES, 2 * ARC_PIECES + 1),
        };
        let ends: Vec<EdgeId> = [end, start]
            .iter()
            .filter_map(|k| panel.contour.get((self.first + k) % n).copied())
            .collect();
        p.seams()
            .values()
            .flat_map(|s| [(&s.a, &s.b), (&s.b, &s.a)])
            .filter(|(mine, _)| matches!(mine.edges.as_slice(), [e] if ends.contains(e)))
            .filter_map(|(_, other)| p.side_panel(other))
            .filter(|id| *id != self.id)
            .collect()
    }

    /// Lay `shape` over the piece in place: its sewn chord's middle and
    /// direction kept, each point and curve moved, every id kept.
    fn reshape(&self, tx: &mut Transaction<'_>, shape: &Shape) -> Result<(), CommandError> {
        let p = tx.project();
        let panel = p
            .panel(self.id)
            .cloned()
            .ok_or_else(|| CommandError::not_found(self.id))?;
        let n = panel.contour.len();
        if shape.outline.len() != n {
            return Err(CommandError::invalid("panels", Invalid::NotAFlounce));
        }
        let edge_at = |k: usize| {
            panel
                .contour
                .get((self.first + k) % n)
                .and_then(|e| Some((*e, p.edge(*e)?.clone())))
                .ok_or_else(|| CommandError::internal("a flounce edge is missing"))
        };
        let pos = |k: usize| -> Result<DVec2, CommandError> {
            let (_, edge) = edge_at(k)?;
            p.point(edge.start)
                .map(|pt| pt.pos)
                .ok_or_else(|| CommandError::internal("a flounce point is missing"))
        };
        // The sewn edge runs from the side's end to its start.
        let (at_end, at_start) = (pos(shape.sewn.start)?, pos(shape.sewn.end)?);
        let frame = Frame {
            anchor: at_start.midpoint(at_end),
            u: (at_end - at_start).normalize_or(DVec2::X),
        };
        // The sewn edge's points as they are, from the side's start.
        let mut old_sewn = Vec::new();
        for k in shape.sewn.clone() {
            old_sewn.extend(p.edge_polyline(edge_at(k)?.0).unwrap_or_default());
        }
        old_sewn.reverse();
        let outline = shape.on_board(&frame);
        let placement = panel.placement.map(|place| match place.centre_x_mm {
            Some(x) if panel.tier == 0 => {
                // The same share of the sewn edge as before.
                let share = share_at(&old_sewn, x);
                let new: Vec<DVec2> = shape
                    .sewn_line()
                    .into_iter()
                    .map(|q| {
                        let (a, b) = shape.sewn_ends();
                        frame.at(q - a.midpoint(b))
                    })
                    .collect();
                let (at, _) = point_along(&new, polyline_length(&new) * share);
                Placement {
                    centre_x_mm: Some(at.x),
                    ..place
                }
            }
            _ => place,
        });
        let mut moves = Vec::new();
        for (k, (q, curve)) in outline.into_iter().enumerate() {
            let (id, edge) = edge_at(k)?;
            let point = p
                .point(edge.start)
                .cloned()
                .ok_or_else(|| CommandError::internal("a flounce point is missing"))?;
            moves.push((id, edge, curve, point, q));
        }
        for (id, edge, curve, point, q) in moves {
            let start = edge.start;
            tx.put_point(start, Point { pos: q, ..point });
            tx.put_edge(id, Edge { curve, ..edge });
        }
        if panel.placement != placement {
            tx.put_panel(self.id, Panel { placement, ..panel });
        }
        Ok(())
    }
}

/// The centre of the circle through `a`, `b` and `c`; none when they are
/// in line.
fn through(a: DVec2, b: DVec2, c: DVec2) -> Option<DVec2> {
    let (ab, ac) = (b - a, c - a);
    let den = 2.0 * ab.perp_dot(ac);
    if den.abs() < 1e-9 {
        return None;
    }
    let (l1, l2) = (ab.length_squared(), ac.length_squared());
    Some(a + DVec2::new(ac.y * l1 - ab.y * l2, ab.x * l2 - ac.x * l1) / den)
}
