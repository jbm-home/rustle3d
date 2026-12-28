//! Bias bindings (`docs/specs/69-flounces-straps-bindings.md`): a strip
//! cut at 45° to the grain, folded over free edges of a garment, along a
//! contour that may run over several pieces.

use std::collections::BTreeSet;

use glam::DVec2;
use r3d_geom::polygon;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cloth::{Cloth, ClothRef};
use crate::detail::{Detail, clip_inside, darker, densified, offset_polyline, split_near};
use crate::id::{ClothId, DetailId, EdgeId, NotchId, PanelId, PointId};
use crate::model::{Project, SeamSide};
use crate::print::UvFrame;
use crate::seam::{Span, Track, sub_polyline};

/// The narrowest and widest bindings, finished (mm).
pub const BINDING_WIDTH_MM: (f64, f64) = (3.0, 40.0);
/// The shortest and longest strips (% of their contour).
pub const BINDING_LENGTH_PCT: (f64, f64) = (90.0, 100.0);
/// The stitches of a single fold are this long (mm).
pub const BINDING_STITCH_MM: f64 = 3.0;
/// The grain's angle to the strip.
const BIAS_DEG: f64 = 45.0;
/// How hard a strip shorter than its edge pulls: newtons per unit strain
/// per millimetre of finished width. Five times an elastic
/// ([`crate::detail::ELASTIC_N_PER_MM`]): a bias strip gives a little, an
/// estimate to calibrate (docs/physics.md, "Bias bindings").
pub const BINDING_N_PER_MM: f64 = 4.0;
/// A single fold's strip has this turned in on each side (mm).
const TURNING_MM: f64 = 6.0;
/// What finishes the ends of a strip that does not close (mm).
const ENDS_MM: f64 = 20.0;
/// A length this close under a centimetre is that centimetre (cm).
const ROUNDING_CM: f64 = 1e-6;
/// Two points this close are one (mm).
const SAME_MM: f64 = 1e-6;
/// A band's inner border is checked against the outline this often (mm).
const STEP_MM: f64 = 1.0;

/// How a binding's strip is folded over the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BindingFold {
    /// Folded in four, the finished width on each face.
    #[default]
    Double,
    /// Turned to the inside, its two sides turned in: a row of stitches
    /// shows outside.
    Single,
}

/// A bias binding along a contour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    /// The contour: stretches of outline edges, one edge each, in order,
    /// walked forward; each ends where the next starts, on the same piece
    /// or across a seam.
    pub sides: Vec<SeamSide>,
    /// One of the garment's contrast cloths; `None`: its main cloth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothId>,
    /// Finished width (mm).
    pub width_mm: f64,
    #[serde(default)]
    pub fold: BindingFold,
    /// The strip's length over its contour's (%): below 100 it pulls the
    /// edge in.
    pub length_pct: f64,
}

impl Binding {
    /// Its values within their ranges.
    pub fn valid(&self) -> bool {
        (BINDING_WIDTH_MM.0..=BINDING_WIDTH_MM.1).contains(&self.width_mm)
            && (BINDING_LENGTH_PCT.0..=BINDING_LENGTH_PCT.1).contains(&self.length_pct)
            && !self.sides.is_empty()
    }

    /// The width its strip is cut at (mm).
    pub fn unfolded_mm(&self) -> f64 {
        match self.fold {
            BindingFold::Double => 4.0 * self.width_mm,
            BindingFold::Single => 2.0 * self.width_mm + 2.0 * TURNING_MM,
        }
    }

    /// Its strip's stiffness along the edge: newtons per unit strain.
    pub fn stiffness_n(&self) -> f64 {
        BINDING_N_PER_MM * self.width_mm
    }
}

/// The strip a binding is cut from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// Rounded up to the centimetre (mm).
    pub length_mm: f64,
    pub width_mm: f64,
    /// Its ends join at 45°, instead of being finished.
    pub closed: bool,
}

/// A binding on one piece: consecutive edges of it.
#[derive(Clone, Debug, PartialEq)]
pub struct BindingRun {
    pub panel: PanelId,
    /// Along the edge (mm), in the order the binding is walked.
    pub outer: Vec<DVec2>,
    /// The same, the finished width inside the piece, point for point.
    pub inner: Vec<DVec2>,
}

impl BindingRun {
    /// The band as a closed loop (mm).
    pub fn outline(&self) -> Vec<DVec2> {
        let back = self.inner.iter().rev();
        self.outer.iter().chain(back).copied().collect()
    }
}

impl Project {
    /// Every bias binding.
    pub fn bindings(&self) -> impl Iterator<Item = (DetailId, &Binding)> {
        self.details.iter().filter_map(|(id, d)| match d {
            Detail::Binding(b) => Some((*id, b)),
            _ => None,
        })
    }

    /// The garment a binding is on.
    pub fn binding_cloth(&self, b: &Binding) -> Option<ClothRef> {
        let panel = self.side_panel(b.sides.first()?)?;
        Some(ClothRef {
            garment: self.panel(panel)?.garment,
            cloth: b.cloth,
        })
    }

    /// The outline point a side starts at, unless it starts inside an
    /// edge or is on an internal line.
    fn first_point(&self, side: &SeamSide) -> Option<PointId> {
        if side.from_mm.is_some_and(|f| f > SAME_MM) {
            return None;
        }
        self.edge(*side.edges.first()?).map(|e| e.start)
    }

    /// The outline point a side ends at, likewise.
    fn last_point(&self, side: &SeamSide) -> Option<PointId> {
        let length: f64 = side
            .edges
            .iter()
            .map(|e| self.edge_length(*e))
            .sum::<Option<_>>()?;
        if side.to_mm.is_some_and(|t| t < length - SAME_MM) {
            return None;
        }
        self.edge(*side.edges.last()?).map(|e| e.end)
    }

    /// `point` and the outline points sewn to it, from seam to seam: the
    /// ends of the seams' sides, matched as they are sewn.
    pub fn sewn_points(&self, point: PointId) -> BTreeSet<PointId> {
        let ends = |side: &SeamSide| {
            let (a, b) = (self.first_point(side), self.last_point(side));
            if side.reversed { [b, a] } else { [a, b] }
        };
        let pairs: Vec<(PointId, PointId)> = self
            .seams()
            .values()
            .flat_map(|s| {
                let (a, b) = (ends(&s.a), ends(&s.b));
                a.into_iter().zip(b)
            })
            .filter_map(|(a, b)| Some((a?, b?)))
            .collect();
        let mut found = BTreeSet::from([point]);
        loop {
            let before = found.len();
            for (a, b) in &pairs {
                if found.contains(a) || found.contains(b) {
                    found.extend([*a, *b]);
                }
            }
            if found.len() == before {
                return found;
            }
        }
    }

    /// The outline point a side is walked from, if it starts at one.
    pub(crate) fn walk_start(&self, side: &SeamSide) -> Option<PointId> {
        if side.reversed {
            self.last_point(side)
        } else {
            self.first_point(side)
        }
    }

    /// The outline point a side is walked to, likewise.
    pub(crate) fn walk_end(&self, side: &SeamSide) -> Option<PointId> {
        self.walk_start(&side.flipped())
    }

    /// Whether side `b` starts where `a` ends, as they are walked: at the
    /// same point, or at one sewn to it.
    pub fn side_follows(&self, a: &SeamSide, b: &SeamSide) -> bool {
        match (self.walk_end(a), self.walk_start(b)) {
            (Some(end), Some(start)) => end == start || self.sewn_points(end).contains(&start),
            // Two stretches of one edge, end to end.
            _ => {
                let (low, high) = if a.reversed { (b, a) } else { (a, b) };
                a.reversed == b.reversed
                    && low.edges.last().is_some()
                    && low.edges.last() == high.edges.first()
                    && low
                        .to_mm
                        .zip(high.from_mm)
                        .is_some_and(|(t, f)| (t - f).abs() < SAME_MM)
            }
        }
    }

    /// Whether the contour `sides` closes on itself.
    pub fn contour_closes(&self, sides: &[SeamSide]) -> bool {
        match (sides.last(), sides.first()) {
            (Some(last), Some(first)) => {
                self.walk_start(first).is_some() && self.side_follows(last, first)
            }
            _ => false,
        }
    }

    /// The length of a binding's contour (mm).
    pub fn binding_contour_mm(&self, b: &Binding) -> f64 {
        b.sides.iter().filter_map(|s| self.side_length(s)).sum()
    }

    /// The strip a binding is cut from.
    pub fn binding_strip(&self, b: &Binding) -> Strip {
        let closed = self.contour_closes(&b.sides);
        let ends = if closed { 0.0 } else { ENDS_MM };
        let length = self.binding_contour_mm(b) * b.length_pct / 100.0 + ends;
        Strip {
            length_mm: 10.0 * (length / 10.0 - ROUNDING_CM).ceil(),
            width_mm: b.unfolded_mm(),
            closed,
        }
    }

    /// A binding piece by piece: its sides that follow each other on one
    /// piece together.
    pub fn binding_runs(&self, b: &Binding) -> Vec<BindingRun> {
        let mut lines: Vec<(PanelId, Option<EdgeId>, Vec<DVec2>)> = Vec::new();
        for side in &b.sides {
            let (Some(panel), Some(line)) = (self.side_panel(side), self.side_polyline(side))
            else {
                continue;
            };
            match lines.last_mut() {
                Some((on, _, so_far))
                    if *on == panel
                        && so_far
                            .last()
                            .zip(line.first())
                            .is_some_and(|(a, b)| a.distance(*b) < SAME_MM) =>
                {
                    so_far.extend(line.into_iter().skip(1));
                }
                _ => lines.push((panel, side.edges.first().copied(), line)),
            }
        }
        lines
            .into_iter()
            .map(|(panel, edge, outer)| {
                // An outline's cloth is on its left; a hole's on the side
                // its loop turns away from.
                let hole = self.panel(panel).and_then(|p| {
                    p.holes
                        .iter()
                        .position(|h| edge.is_some_and(|e| h.contains(&e)))
                });
                let left = match hole.and_then(|k| self.hole_outlines(panel).into_iter().nth(k)) {
                    Some(ring) => polygon::signed_area(&ring) < 0.0,
                    None => true,
                };
                let by = if left { b.width_mm } else { -b.width_mm };
                let inner = offset_loop(&outer, by);
                BindingRun {
                    panel,
                    outer,
                    inner,
                }
            })
            .collect()
    }

    /// The lines where a binding's band ends inside `panel`, for the
    /// mesh, half its width clear of the piece's outline (mm).
    pub fn binding_bounds(&self, b: &Binding, panel: PanelId) -> Vec<Vec<DVec2>> {
        let clear_mm = b.width_mm / 2.0;
        let Some(outline) = self.panel_outline(panel) else {
            return Vec::new();
        };
        let mut loops = vec![outline];
        loops.extend(self.hole_outlines(panel));
        let mut lines = Vec::new();
        for run in self.binding_runs(b).iter().filter(|r| r.panel == panel) {
            for inside in clip_inside(&run.inner, &loops) {
                let mut clear = vec![densified(&inside, STEP_MM)];
                for l in &loops {
                    clear = clear
                        .iter()
                        .flat_map(|line| split_near(line, l, clear_mm))
                        .collect();
                }
                lines.extend(clear);
            }
        }
        lines
    }

    /// The map from a strip cut in `at` (mm along it, then across) to its
    /// print's texture coordinates, in repeats: the grain at 45° to it.
    /// `aspect` is the print image's height over its width.
    pub fn strip_print_frame(&self, at: ClothRef, aspect: f64) -> Option<UvFrame> {
        let (repeat, angle) = match &self.cloth(at)?.print {
            Some(print) => (print.repeat_mm(aspect), print.angle_deg),
            None => (DVec2::splat(crate::print::PLAIN_REPEAT_MM), 0.0),
        };
        Some(UvFrame::new(BIAS_DEG + angle, DVec2::ZERO, repeat))
    }

    /// The same to its relief's.
    pub fn strip_relief_frame(&self, at: ClothRef, aspect: f64) -> Option<UvFrame> {
        let repeat = self.cloth(at)?.shown_relief().repeat_mm(aspect);
        Some(UvFrame::new(BIAS_DEG, DVec2::ZERO, repeat))
    }

    /// The rows of stitches a single fold shows outside: along its inner
    /// border, on each piece (mm).
    pub fn binding_stitches(&self, b: &Binding) -> Vec<(PanelId, Vec<DVec2>)> {
        if b.fold != BindingFold::Single {
            return Vec::new();
        }
        self.binding_runs(b)
            .into_iter()
            .flat_map(|run| {
                let mut loops: Vec<_> = self.panel_outline(run.panel).into_iter().collect();
                loops.extend(self.hole_outlines(run.panel));
                let rows = clip_inside(&run.inner, &loops);
                rows.into_iter().map(move |row| (run.panel, row))
            })
            .collect()
    }

    /// The colour of its stitches (`0xRRGGBB`): a darker shade of its
    /// cloth.
    pub fn binding_thread_rgb(&self, b: &Binding) -> u32 {
        let cloth = self.binding_cloth(b).and_then(|at| self.cloth(at));
        darker(cloth.map_or(0x808080, Cloth::rgb))
    }

    /// The bound stretches of an edge.
    fn bound_spans(&self, edge: EdgeId) -> Vec<Span> {
        self.bindings()
            .flat_map(|(_, b)| &b.sides)
            .filter(|s| s.edges.contains(&edge))
            .filter_map(|s| self.side_spans(s))
            .flatten()
            .filter(|s| s.track == Track::Edge(edge))
            .collect()
    }

    /// Whether a binding goes over part of a piece's outline.
    pub fn has_bound_edge(&self, id: PanelId) -> bool {
        self.panel(id)
            .is_some_and(|p| p.contour.iter().any(|e| !self.bound_spans(*e).is_empty()))
    }

    /// A piece's cutting line: its outline, its seam allowance out (none
    /// along a bound edge), as a counter-clockwise loop (mm).
    pub fn cutting_line(&self, id: PanelId) -> Option<Vec<DVec2>> {
        let panel = self.panel(id)?;
        let mut outline = self.panel_outline(id)?;
        if polygon::signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        let allowance = panel.seam_allowance_mm;
        if allowance <= 0.0 {
            return Some(outline);
        }
        if !self.has_bound_edge(id) {
            return Some(polygon::offset_outward(&outline, allowance));
        }
        let mut points: Vec<DVec2> = Vec::new();
        let mut by: Vec<f64> = Vec::new();
        for e in &panel.contour {
            let line = self.edge_polyline(*e)?;
            let length = self.edge_length(*e)?;
            let bound = self.bound_spans(*e);
            // The edge cut where its bound stretches start and end.
            let mut cuts = vec![0.0, length];
            cuts.extend(bound.iter().flat_map(|s| [s.from, s.to]));
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < SAME_MM);
            for w in cuts.windows(2) {
                let &[from, to] = w else { continue };
                let middle = (from + to) / 2.0;
                let is_bound = bound.iter().any(|s| s.from <= middle && middle <= s.to);
                let out = if is_bound { 0.0 } else { allowance };
                // Each point with the distance of the segment after it.
                let part = sub_polyline(&line, from, to);
                points.extend(part.iter().take(part.len().saturating_sub(1)));
                by.resize(points.len(), out);
            }
        }
        Some(polygon::offset_outward_by(&points, &by))
    }

    /// The seam allowance where a notch is: none on a bound edge.
    pub fn notch_allowance(&self, id: NotchId) -> Option<f64> {
        let notch = self.notch(id)?;
        let edge = self.edge(notch.edge)?;
        let bound = self
            .bound_spans(notch.edge)
            .iter()
            .any(|s| s.from <= notch.offset_mm && notch.offset_mm <= s.to);
        let allowance = self.panel(edge.panel)?.seam_allowance_mm;
        Some(if bound { 0.0 } else { allowance })
    }
}

/// `line` moved `by` to its left; one that ends where it starts is a
/// loop, its corner there mitred like the others.
fn offset_loop(line: &[DVec2], by: f64) -> Vec<DVec2> {
    let n = line.len();
    let closed = n > 3
        && line
            .first()
            .zip(line.last())
            .is_some_and(|(a, b)| a.distance(*b) < SAME_MM);
    match (closed, line.get(n.wrapping_sub(2)), line.get(1)) {
        (true, Some(before), Some(after)) => {
            let around: Vec<DVec2> = std::iter::once(*before)
                .chain(line.iter().copied())
                .chain(std::iter::once(*after))
                .collect();
            offset_polyline(&around, by)
                .into_iter()
                .skip(1)
                .take(n)
                .collect()
        }
        _ => offset_polyline(line, by),
    }
}
