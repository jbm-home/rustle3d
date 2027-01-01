//! Cutting a panel in two along a line (docs/specs/16-cut.md).

use std::collections::BTreeSet;

use r3d_core::measure::{EdgeGeometry, FLATTEN_TOLERANCE_MM, LENGTH_TOLERANCE_MM};
use r3d_core::seam::Track;
use r3d_core::{
    AnyId, Around, Detail, Edge, EdgeCurve, EdgeId, InternalLine, Notch, Panel, PanelId,
    PathSegment, Pin, Placement, Point, PointId, Project, Seam, SeamId, SeamSide, Transaction,
};
use r3d_geom::{CubicBez, DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::internal_line::path_segments;
use super::print_match::follow_parts;
use super::{SegmentSpec, Vec2, editable_panel, get_panel, v};
use crate::drape::arm_drop;
use crate::error::{CommandError, Invalid, finite, non_blank};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// A crossing this close to an outline point is at that point (mm), and
/// two crossings this close are one.
const SNAP_MM: f64 = 0.5;

/// The new piece is moved this far from the other (mm), so both show.
const GAP_MM: f64 = 20.0;

/// Cut a panel in two along a straight or curved line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelCut {
    /// The panel to cut. If omitted, the one panel the line crosses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<PanelId>,
    /// Start of the cut line (mm), outside the panel.
    pub start: Vec2,
    /// The cut line's segments; it ends outside the panel too.
    pub segments: Vec<SegmentSpec>,
    /// Name of the new piece. Defaults to the panel's name followed by " 2".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Sew the two pieces together along the cut. `false` leaves it open
    /// (a slit, an opening).
    #[serde(default = "sewn", skip_serializing_if = "is_sewn")]
    pub sew: bool,
}

fn sewn() -> bool {
    true
}

fn is_sewn(sew: &bool) -> bool {
    *sew
}

impl Described for PanelCut {
    const SUMMARY: &'static str = "Cut a panel in two along an open path of straight and cubic segments (mm) that crosses its outline exactly twice, its ends outside the panel (without `panel`, the one panel it crosses). The two pieces are sewn together along the cut, unless `sew` is false. The larger piece keeps the panel's ID, its seams and pins; the other is a new panel with the same garment, grain and seam allowance, moved 20 mm away on the board and placed where it was around the body. Notches, internal lines and pins go to the piece they are on; a sewn edge that is cut is split with its partner, and the seam with them (the two sides of a sleeve's underarm seam too); a seam on part of an edge or along several goes to the half it lies on, one running across the cut becomes two; elastics and topstitching along a cut edge follow their half, one across the cut becoming one on each; a bias binding goes on across the cut. Returns the new panel, then the seams along the cut, if sewn.";
}

/// Where the cut line crosses the outline.
#[derive(Clone, Copy, Debug)]
struct Crossing {
    /// Cut segment and parameter on it.
    seg: usize,
    t: f64,
    pos: DVec2,
    at: At,
}

#[derive(Clone, Copy, Debug)]
enum At {
    Point(PointId),
    Edge(EdgeId, f64),
}

fn not_across() -> CommandError {
    CommandError::invalid("segments", Invalid::NotAcross)
}

fn cubic(g: EdgeGeometry) -> CubicBez {
    match g {
        EdgeGeometry::Line(a, b) => CubicBez::line(a, b),
        EdgeGeometry::Cubic(c) => c,
    }
}

pub(super) fn geometry(tx: &Transaction<'_>, edge: EdgeId) -> Result<EdgeGeometry, CommandError> {
    tx.project()
        .edge_geometry(edge)
        .ok_or_else(|| CommandError::not_found(edge))
}

impl CommandSpec for PanelCut {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if let Some(n) = &self.name {
            non_blank("name", n)?;
        }
        finite("start", &self.start)?;
        if self.segments.is_empty() {
            return Err(CommandError::invalid("segments", Invalid::Empty));
        }
        let path = cut_path(v(self.start), &path_segments("segments", &self.segments)?);

        // 1. The panel, and the two crossings in the cut's direction.
        let (panel_id, [a, b]) = match self.panel {
            Some(id) => {
                let panel = editable_panel(tx, id)?;
                if has_mirror_copy(tx, id) {
                    return Err(CommandError::invalid("panel", Invalid::Mirrored));
                }
                if panel.symmetry.is_some() {
                    return Err(CommandError::invalid("panel", Invalid::Symmetric));
                }
                if !panel.holes.is_empty() {
                    return Err(CommandError::invalid("panel", Invalid::HasHoles));
                }
                (id, crossings(tx, &panel, &path)?)
            }
            None => {
                let crossed: Vec<_> = tx
                    .project()
                    .panels()
                    .iter()
                    .filter_map(|(id, p)| Some((*id, crossings(tx, p, &path).ok()?)))
                    .collect();
                match crossed.as_slice() {
                    [(id, found)] => {
                        // Say why the one piece crossed cannot be cut.
                        let panel = editable_panel(tx, *id)?;
                        if has_mirror_copy(tx, *id) {
                            return Err(CommandError::invalid("panel", Invalid::Mirrored));
                        }
                        if panel.symmetry.is_some() {
                            return Err(CommandError::invalid("panel", Invalid::Symmetric));
                        }
                        if !panel.holes.is_empty() {
                            return Err(CommandError::invalid("panel", Invalid::HasHoles));
                        }
                        (*id, *found)
                    }
                    _ => return Err(not_across()),
                }
            }
        };
        let panel = get_panel(tx.project(), panel_id)?;
        let whole = tx
            .project()
            .panel_outline(panel_id)
            .ok_or_else(|| CommandError::not_found(panel_id))?;
        let inner = inner_path(&path, &a, &b);
        if inner.is_empty() {
            return Err(not_across());
        }
        if let Some((c, _)) = inner.get(inner.len() / 2)
            && !polygon::contains(&whole, c.eval(0.5))
        {
            return Err(not_across());
        }

        // 2. Points on the outline where it is cut.
        let (pa, pb) = split_outline(tx, a.at, b.at)?;
        if pa == pb {
            return Err(not_across());
        }

        // 3. The two halves: outline A → B then the cut back, and
        //    outline B → A then the cut forward. Both stay counter-clockwise.
        let contour = get_panel(tx.project(), panel_id)?.contour;
        let starts: Vec<PointId> = contour
            .iter()
            .map(|e| tx.project().edge(*e).map(|e| e.start))
            .collect::<Option<_>>()
            .ok_or_else(|| CommandError::not_found(panel_id))?;
        let ia = starts
            .iter()
            .position(|p| *p == pa)
            .ok_or_else(not_across)?;
        let ib = starts
            .iter()
            .position(|p| *p == pb)
            .ok_or_else(not_across)?;
        let run = |from: usize, to: usize| -> Vec<EdgeId> {
            let n = contour.len();
            let len = (to + n - from) % n;
            (0..len).map(|k| contour[(from + k) % n]).collect()
        };
        let (ab, ba) = (run(ia, ib), run(ib, ia));
        let pos_a = point_pos(tx, pa)?;
        let pos_b = point_pos(tx, pb)?;
        let mut forward = inner;
        if let Some((first, _)) = forward.first_mut() {
            first.p0 = pos_a;
        }
        if let Some((last, _)) = forward.last_mut() {
            last.p3 = pos_b;
        }
        let back: Vec<(CubicBez, bool)> = forward
            .iter()
            .rev()
            .map(|(c, l)| (c.reversed(), *l))
            .collect();
        let half_ab = outline(tx, &ab, &back)?;
        let half_ba = outline(tx, &ba, &forward)?;
        for half in [&half_ab, &half_ba] {
            if !polygon::is_simple(half) || polygon::signed_area(half) <= 0.0 {
                return Err(CommandError::invalid("segments", Invalid::NotSimple));
            }
        }

        // 4. The larger half keeps the panel; the other becomes a new one.
        //    Its outline runs from `x` to `y`, its cut from `y` back to `x`.
        let keep_ab = polygon::signed_area(&half_ab) >= polygon::signed_area(&half_ba);
        let (kept_edges, kept_cut, new_edges, new_cut, new_outline, x, y) = if keep_ab {
            (ab, back, ba, forward, half_ba, pb, pa)
        } else {
            (ba, forward, ab, back, half_ab, pa, pb)
        };
        let new_panel = tx.new_panel_id();
        let x_new = copy_point(tx, x, new_panel)?;
        let y_new = copy_point(tx, y, new_panel)?;
        for (k, e) in new_edges.iter().enumerate() {
            let mut edge = tx
                .project()
                .edge(*e)
                .cloned()
                .ok_or_else(|| CommandError::not_found(*e))?;
            edge.panel = new_panel;
            if k == 0 {
                edge.start = x_new;
            } else {
                let mut point = tx
                    .project()
                    .point(edge.start)
                    .cloned()
                    .ok_or_else(|| CommandError::not_found(edge.start))?;
                point.panel = new_panel;
                tx.put_point(edge.start, point);
            }
            if k + 1 == new_edges.len() {
                edge.end = y_new;
            }
            tx.put_edge(*e, edge);
        }
        // The kept half's cut runs from its outline's end (x) to its start (y).
        let kept_cut_edges = cut_edges(tx, panel_id, &kept_cut, x, y);
        let new_cut_edges = cut_edges(tx, new_panel, &new_cut, y_new, x_new);

        let mut kept = panel.clone();
        kept.contour = kept_edges.iter().chain(&kept_cut_edges).copied().collect();
        let kept_outline = outline(tx, &kept_edges, &kept_cut)?;
        let (kept_place, new_place) = match panel.placement {
            Some(place) => {
                let drop = match place.around {
                    Around::LeftArm | Around::RightArm => arm_drop(tx.project())?,
                    _ => 1.0,
                };
                (
                    Some(shifted(place, &whole, &kept_outline, drop)),
                    Some(shifted(place, &whole, &new_outline, drop)),
                )
            }
            None => (None, None),
        };
        kept.placement = kept_place;
        tx.put_panel(panel_id, kept);
        tx.put_panel(
            new_panel,
            Panel {
                name: match &self.name {
                    Some(n) => n.trim().to_owned(),
                    // English default (i18n: docs/architecture.md §7.7).
                    None => format!("{} 2", panel.name),
                },
                contour: new_edges.iter().chain(&new_cut_edges).copied().collect(),
                placement: new_place,
                mirror_of: None,
                // A piece of its own, not the template's.
                template_piece: None,
                ..panel
            },
        );

        // 5. Sew the halves along the cut: the new half's edge k pairs with
        //    the kept half's edge walked backwards.
        let mut created: Vec<AnyId> = vec![new_panel.into()];
        for (k, e) in new_cut_edges.iter().enumerate().filter(|_| self.sew) {
            let Some(partner) = kept_cut_edges.iter().rev().nth(k) else {
                continue;
            };
            let seam = tx.new_seam_id();
            tx.put_seam(
                seam,
                Seam::whole(SeamSide::edge(*e, false), SeamSide::edge(*partner, true)),
            );
            created.push(seam.into());
        }

        // 6. Internal lines and pins go with the piece they start on.
        let lines: Vec<_> = tx
            .project()
            .internal_lines()
            .iter()
            .filter(|(_, l)| l.panel == panel_id && polygon::contains(&new_outline, l.start))
            .map(|(id, l)| (*id, l.clone()))
            .collect();
        for (id, line) in lines {
            tx.put_internal_line(
                id,
                InternalLine {
                    panel: new_panel,
                    ..line
                },
            );
        }
        let pins: Vec<_> = tx
            .project()
            .pins()
            .iter()
            .filter(|(_, p)| p.panel == panel_id && polygon::contains(&new_outline, p.at))
            .map(|(id, p)| (*id, *p))
            .collect();
        // Buttons and buttonholes on the half that leaves go with it.
        let moving =
            |panel: PanelId, at: DVec2| panel == panel_id && polygon::contains(&new_outline, at);
        let buttons: Vec<_> = tx
            .project()
            .buttons()
            .iter()
            .filter(|(_, b)| moving(b.panel, b.at) || moving(b.hole.panel, b.hole.at))
            .map(|(id, b)| (*id, b.clone()))
            .collect();
        for (id, mut b) in buttons {
            if moving(b.panel, b.at) {
                b.panel = new_panel;
            }
            if moving(b.hole.panel, b.hole.at) {
                b.hole.panel = new_panel;
            }
            tx.put_button(id, b);
        }
        for (id, pin) in pins {
            tx.put_pin(
                id,
                Pin {
                    panel: new_panel,
                    ..pin
                },
            );
        }
        super::image::share_images(tx, (panel_id, &kept_outline), (new_panel, &new_outline));
        // 7. Move the new piece a little away from the other.
        if let (Some(k), Some(n)) = (
            polygon::bounding_box(&kept_outline),
            polygon::bounding_box(&new_outline),
        ) {
            let away = ((n.min + n.max) - (k.min + k.max))
                .try_normalize()
                .unwrap_or(DVec2::X)
                * GAP_MM;
            super::PanelTranslate {
                panel: new_panel,
                delta: [away.x, away.y],
            }
            .apply(tx)?;
        }
        Ok(CommandOutput::created(created))
    }
}

fn has_mirror_copy(tx: &Transaction<'_>, panel: PanelId) -> bool {
    tx.project()
        .panels()
        .values()
        .any(|p| p.mirror_of.as_ref().is_some_and(|l| l.source == panel))
}

/// The cut as cubics, each flagged when it is a straight segment.
fn cut_path(start: DVec2, segments: &[PathSegment]) -> Vec<(CubicBez, bool)> {
    let mut at = start;
    segments
        .iter()
        .map(|s| {
            let c = match s {
                PathSegment::Line { to } => (CubicBez::line(at, *to), true),
                PathSegment::Cubic { c1, c2, to } => (CubicBez::new(at, *c1, *c2, *to), false),
            };
            at = s.end();
            c
        })
        .collect()
}

/// The cut's two crossings with the panel's outline, in the cut's order.
fn crossings(
    tx: &Transaction<'_>,
    panel: &Panel,
    path: &[(CubicBez, bool)],
) -> Result<[Crossing; 2], CommandError> {
    let p = tx.project();
    let mut found: Vec<Crossing> = Vec::new();
    for e in &panel.contour {
        let edge = p.edge(*e).ok_or_else(|| CommandError::not_found(*e))?;
        let g = cubic(geometry(tx, *e)?);
        for (seg, (c, _)) in path.iter().enumerate() {
            for (t, u) in c.crossings(&g, FLATTEN_TOLERANCE_MM) {
                let pos = g.eval(u);
                let at = if pos.distance(g.p0) < SNAP_MM {
                    At::Point(edge.start)
                } else if pos.distance(g.p3) < SNAP_MM {
                    At::Point(edge.end)
                } else {
                    At::Edge(*e, u)
                };
                let pos = match at {
                    At::Point(pt) => point_pos(tx, pt)?,
                    At::Edge(..) => pos,
                };
                found.push(Crossing { seg, t, pos, at });
            }
        }
    }
    found.sort_by(|a, b| {
        (a.seg, a.t)
            .partial_cmp(&(b.seg, b.t))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut merged: Vec<Crossing> = Vec::new();
    for c in found {
        if !merged.iter().any(|m| m.pos.distance(c.pos) < SNAP_MM) {
            merged.push(c);
        }
    }
    match merged.as_slice() {
        [a, b] => Ok([*a, *b]),
        _ => Err(not_across()),
    }
}

/// The part of the cut between its two crossings, as cubics (with their
/// straight flags).
fn inner_path(path: &[(CubicBez, bool)], a: &Crossing, b: &Crossing) -> Vec<(CubicBez, bool)> {
    (a.seg..=b.seg)
        .filter_map(|k| {
            let (c, line) = path.get(k)?;
            let lo = if k == a.seg { a.t } else { 0.0 };
            let hi = if k == b.seg { b.t } else { 1.0 };
            let sub = c.sub(lo, hi);
            (sub.p0.distance(sub.p3) + sub.p0.distance(sub.p1) + sub.p2.distance(sub.p3) > 1e-6)
                .then_some((sub, *line))
        })
        .collect()
}

fn point_pos(tx: &Transaction<'_>, id: PointId) -> Result<DVec2, CommandError> {
    tx.project()
        .point(id)
        .map(|p| p.pos)
        .ok_or_else(|| CommandError::not_found(id))
}

/// A new point of `panel` where `id` is.
fn copy_point(
    tx: &mut Transaction<'_>,
    id: PointId,
    panel: PanelId,
) -> Result<PointId, CommandError> {
    let pos = point_pos(tx, id)?;
    let grade = tx
        .project()
        .point(id)
        .map(|p| p.grade.clone())
        .unwrap_or_default();
    let new = tx.new_point_id();
    tx.put_point(new, Point { panel, pos, grade });
    Ok(new)
}

/// Outline points for the cut: existing points, or edges split there.
/// Splitting at the first crossing may split the second's edge too: both
/// on one edge, or on two sewn to each other (the two sides of a sleeve).
fn split_outline(
    tx: &mut Transaction<'_>,
    a: At,
    b: At,
) -> Result<(PointId, PointId), CommandError> {
    let (first, split) = at_point(tx, a)?;
    let b = match b {
        At::Edge(edge, t) => match split.iter().find(|s| s.edge == edge) {
            Some(s) => s.locate(tx, t)?,
            None => b,
        },
        At::Point(_) => b,
    };
    Ok((first, at_point(tx, b)?.0))
}

/// The outline point at a crossing, and the edges split to have it.
fn at_point(tx: &mut Transaction<'_>, at: At) -> Result<(PointId, Vec<Split>), CommandError> {
    match at {
        At::Point(point) => {
            // What runs past the corner is on both pieces.
            let at = Break { point, split: None };
            break_details(tx, at);
            break_seams(tx, at, &BTreeSet::new())?;
            Ok((point, Vec::new()))
        }
        At::Edge(e, t) => split_edge(tx, e, t),
    }
}

/// Where the paths along an outline are broken: at `point`, the end of
/// the first edge of `split` and the start of the second when an edge was
/// just split there.
#[derive(Clone, Copy)]
pub(super) struct Break {
    pub point: PointId,
    pub split: Option<(EdgeId, EdgeId)>,
}

impl Break {
    /// `side` along both halves of the split edge, if it ran along it.
    fn along(&self, side: &SeamSide) -> SeamSide {
        let Some((edge, second)) = self.split else {
            return side.clone();
        };
        let halves = |e: &EdgeId| {
            let rest = (*e == edge).then_some(second);
            std::iter::once(*e).chain(rest)
        };
        SeamSide {
            edges: side.edges.iter().flat_map(halves).collect(),
            ..side.clone()
        }
    }

    /// `side`, which already runs along both halves of the split edge,
    /// broken at the point; `None` when it does not run past it.
    fn halves(&self, p: &Project, side: &SeamSide) -> Option<Halves> {
        let starts_here = |e: &EdgeId| p.edge(*e).is_some_and(|e| e.start == self.point);
        let k = side.edges.iter().skip(1).position(starts_here)? + 1;
        let length =
            |edges: &[EdgeId]| -> Option<f64> { edges.iter().map(|e| p.edge_length(*e)).sum() };
        let at = length(side.edges.get(..k)?)?;
        let (from, to) = range(p, side)?;
        // A side ending within the cut's snap of the break is on one half.
        Some(if to <= at + SNAP_MM {
            Halves::One(stretch(p, side, from, to.min(at))?)
        } else if from >= at - SNAP_MM {
            Halves::One(stretch(p, side, from.max(at), to)?)
        } else {
            let (first, rest) = (stretch(p, side, from, at)?, stretch(p, side, at, to)?);
            Halves::Both(walked(side, first, rest))
        })
    }
}

/// A broken side: on one half, or across the break, in two, in the order
/// it is walked.
enum Halves {
    One(SeamSide),
    Both([SeamSide; 2]),
}

/// Two stretches of `side` in the order it is walked, from that of its
/// path.
fn walked(side: &SeamSide, first: SeamSide, rest: SeamSide) -> [SeamSide; 2] {
    if side.reversed {
        [rest, first]
    } else {
        [first, rest]
    }
}

/// Where `side` starts and ends along its path (mm).
fn range(p: &Project, side: &SeamSide) -> Option<(f64, f64)> {
    let total: f64 = side
        .tracks()
        .iter()
        .map(|t| p.track_length(*t))
        .sum::<Option<_>>()?;
    let from = side.from_mm.unwrap_or(0.0).clamp(0.0, total);
    Some((from, side.to_mm.unwrap_or(total).clamp(from, total)))
}

/// `side` from `from` to `to` mm along its path, on the edges it then
/// runs along only; `None` when nothing is left of it.
fn stretch(p: &Project, side: &SeamSide, from: f64, to: f64) -> Option<SeamSide> {
    const EPS: f64 = 1e-6;
    let mut edges = Vec::new();
    // Where the path along what is kept starts and ends.
    let mut kept: Option<(f64, f64)> = None;
    let mut start = 0.0;
    for track in side.tracks() {
        let end = start + p.track_length(track)?;
        if to - start > EPS && end - from > EPS {
            if let Track::Edge(e) = track {
                edges.push(e);
            }
            kept = Some((kept.map_or(start, |(s, _)| s), end));
        }
        start = end;
    }
    let (start, end) = kept?;
    Some(SeamSide {
        edges,
        from_mm: (from - start > EPS).then_some(from - start),
        to_mm: (end - to > EPS).then_some(to - start),
        ..side.clone()
    })
}

/// The elastics, topstitching, bones, bindings and zippers along a broken
/// outline follow the half they lie on; an elastic, a topstitching or a
/// bone across the break becomes one on each half (as the cut's two pieces each have
/// theirs), a binding, a hoop or a zipper goes on across it.
pub(super) fn break_details(tx: &mut Transaction<'_>, at: Break) {
    let p = tx.project();
    let run = |sides: &[SeamSide]| -> Vec<SeamSide> {
        let broken = sides.iter().flat_map(|side| {
            let side = at.along(side);
            match at.halves(p, &side) {
                Some(Halves::One(s)) => vec![s],
                Some(Halves::Both(both)) => both.to_vec(),
                None => vec![side],
            }
        });
        broken.collect()
    };
    let mut details: Vec<(_, Vec<Detail>)> = Vec::new();
    for (id, d) in p.details() {
        let broken = match d {
            Detail::Elastic(e) => run(std::slice::from_ref(&e.side))
                .into_iter()
                .map(|side| Detail::Elastic(r3d_core::detail::Elastic { side, ..e.clone() }))
                .collect(),
            Detail::Topstitch(t) => run(std::slice::from_ref(&t.side))
                .into_iter()
                .map(|side| Detail::Topstitch(r3d_core::detail::Topstitch { side, ..t.clone() }))
                .collect(),
            Detail::Bone(b) => run(std::slice::from_ref(&b.side))
                .into_iter()
                .map(|side| Detail::Bone(r3d_core::Bone { side, ..b.clone() }))
                .collect(),
            Detail::Binding(b) => vec![Detail::Binding(r3d_core::Binding {
                sides: run(&b.sides),
                ..b.clone()
            })],
            Detail::Hoop(h) => vec![Detail::Hoop(r3d_core::Hoop {
                sides: run(&h.sides),
                ..h.clone()
            })],
            _ => continue,
        };
        if broken.as_slice() != std::slice::from_ref(d) {
            details.push((*id, broken));
        }
    }
    let zippers: Vec<_> = p
        .zippers()
        .iter()
        .map(|(id, z)| {
            let (a, b) = (run(&z.a), run(&z.b));
            (*id, r3d_core::Zipper { a, b, ..z.clone() })
        })
        .filter(|(id, z)| p.zippers().get(id) != Some(z))
        .collect();
    for (id, broken) in details {
        for (n, d) in broken.into_iter().enumerate() {
            let id = if n == 0 { id } else { tx.new_detail_id() };
            tx.put_detail(id, d);
        }
    }
    for (id, z) in zippers {
        tx.put_zipper(id, z);
    }
}

/// Split an edge at parameter `t`. A seam of the whole edge with a whole
/// edge: the partner is split at the same fraction of the seam, with what
/// else is sewn to it (the skirt's lining with its waistband), and the
/// seam in two. The other seams along it are broken there
/// ([`break_seams`]), and so is what follows it ([`break_details`]).
/// Returns the new point and the edges split.
fn split_edge(
    tx: &mut Transaction<'_>,
    edge: EdgeId,
    t: f64,
) -> Result<(PointId, Vec<Split>), CommandError> {
    let first = Split::make(tx, edge, t)?;
    let mut split = vec![first];
    // From edge to edge across whole seams; the list grows as it goes.
    let mut whole: BTreeSet<SeamId> = BTreeSet::new();
    let mut next = 0;
    while let Some(at) = split.get(next).copied() {
        next += 1;
        let seams: Vec<(SeamId, Seam)> = tx
            .project()
            .seams_of(at.edge)
            .filter_map(|id| Some((id, tx.project().seams().get(&id)?.clone())))
            .collect();
        for (id, seam) in seams {
            let Some(((_, mine_reversed), (partner, theirs_reversed))) = seam.across(at.edge)
            else {
                continue;
            };
            if whole.contains(&id) {
                continue;
            }
            if !split.iter().any(|s| s.edge == partner) {
                // A facing cannot follow a piece cut across the edge it was
                // made from: it stays as it is, an ordinary piece.
                super::facing::unlink_at(tx, partner)?;
                if super::editable_edge_panel(tx, partner).is_err() {
                    // The outline of a linked copy is not its own: it stays
                    // whole, a seam on each part of it.
                    continue;
                }
                let there = if mine_reversed == theirs_reversed {
                    at.along
                } else {
                    1.0 - at.along
                };
                let u = match geometry(tx, partner)? {
                    EdgeGeometry::Line(..) => there,
                    EdgeGeometry::Cubic(c) => c.param_at_length(
                        there * c.arc_length(LENGTH_TOLERANCE_MM),
                        LENGTH_TOLERANCE_MM,
                    ),
                };
                split.push(Split::make(tx, partner, u)?);
            }
            whole.insert(id);
        }
    }
    let mut done = whole.clone();
    for id in &whole {
        done.extend(halve_seam(tx, *id, &split));
    }
    for at in &split {
        break_seams(tx, at.place(), &done)?;
    }
    Ok((first.point, split))
}

/// An edge split at `point`, at parameter `t` and the fraction `along` of
/// its length: it keeps the first half, `second` is the other.
#[derive(Clone, Copy)]
struct Split {
    edge: EdgeId,
    second: EdgeId,
    point: PointId,
    t: f64,
    along: f64,
}

impl Split {
    /// Split `edge` at parameter `t`, with the details along it.
    fn make(tx: &mut Transaction<'_>, edge: EdgeId, t: f64) -> Result<Self, CommandError> {
        let len = geometry(tx, edge)?.length();
        let (point, second, first_len) = split_at(tx, edge, t)?;
        let split = Self {
            edge,
            second,
            point,
            t,
            along: if len > 0.0 { first_len / len } else { 0.5 },
        };
        break_details(tx, split.place());
        Ok(split)
    }

    fn place(&self) -> Break {
        Break {
            point: self.point,
            split: Some((self.edge, self.second)),
        }
    }

    /// Where parameter `t` of the edge as it was is now.
    fn locate(&self, tx: &Transaction<'_>, t: f64) -> Result<At, CommandError> {
        let at = if t < self.t {
            (self.edge, t / self.t)
        } else {
            (self.second, (t - self.t) / (1.0 - self.t).max(f64::EPSILON))
        };
        let pos = cubic(geometry(tx, at.0)?).eval(at.1);
        Ok(if pos.distance(point_pos(tx, self.point)?) < SNAP_MM {
            At::Point(self.point)
        } else {
            At::Edge(at.0, at.1)
        })
    }
}

/// Seam `id` between two whole edges of `split`: one seam per pair of
/// halves, in walking order. Returns the new one.
fn halve_seam(tx: &mut Transaction<'_>, id: SeamId, split: &[Split]) -> Option<SeamId> {
    let seam = tx.project().seams().get(&id).cloned()?;
    let walk = |side: &SeamSide| {
        let edge = side.whole_edge()?;
        let second = split.iter().find(|s| s.edge == edge)?.second;
        Some(if side.reversed {
            [second, edge]
        } else {
            [edge, second]
        })
    };
    let ([a0, a1], [b0, b1]) = (walk(&seam.a)?, walk(&seam.b)?);
    let make = |a: EdgeId, b: EdgeId| Seam {
        a: SeamSide::edge(a, seam.a.reversed),
        b: SeamSide::edge(b, seam.b.reversed),
        gathered: seam.gathered,
        ease_mm: seam.ease_mm / 2.0,
    };
    tx.put_seam(id, make(a0, b0));
    let more = tx.new_seam_id();
    tx.put_seam(more, make(a1, b1));
    follow_parts(tx, id, &[id, more]);
    Some(more)
}

/// The seams running past a broken point, but those of `done`: each goes
/// to the half it lies on (a hood sewn to each half of a neckline, cut at
/// the centre front), and one across the break becomes two, its other side
/// shared at the same fraction of the seam.
fn break_seams(
    tx: &mut Transaction<'_>,
    at: Break,
    done: &BTreeSet<SeamId>,
) -> Result<(), CommandError> {
    let p = tx.project();
    let mut broken: Vec<(SeamId, Vec<Seam>)> = Vec::new();
    for (id, seam) in p.seams().iter().filter(|(id, _)| !done.contains(id)) {
        let mut parts = Vec::new();
        // The parts to look at, the last one first.
        let mut todo = vec![Seam {
            a: at.along(&seam.a),
            b: at.along(&seam.b),
            ..seam.clone()
        }];
        while let Some(s) = todo.pop() {
            match (at.halves(p, &s.a), at.halves(p, &s.b)) {
                (Some(Halves::One(a)), _) => todo.push(Seam { a, ..s }),
                (None, Some(Halves::One(b))) => todo.push(Seam { b, ..s }),
                (Some(Halves::Both(a)), _) => {
                    let (b, share) = shared(p, &a, &s.b).ok_or_else(|| lost(*id))?;
                    todo.extend(parted(&s, a, b, share));
                }
                (None, Some(Halves::Both(b))) => {
                    let (a, share) = shared(p, &b, &s.a).ok_or_else(|| lost(*id))?;
                    todo.extend(parted(&s, a, b, share));
                }
                (None, None) => parts.push(s),
            }
        }
        if parts.as_slice() != std::slice::from_ref(seam) {
            broken.push((*id, parts));
        }
    }
    for (whole, parts) in broken {
        let mut ids = Vec::with_capacity(parts.len());
        for (n, part) in parts.into_iter().enumerate() {
            let id = if n == 0 { whole } else { tx.new_seam_id() };
            tx.put_seam(id, part);
            ids.push(id);
        }
        if ids.len() > 1 {
            follow_parts(tx, whole, &ids);
        }
    }
    Ok(())
}

fn lost(seam: SeamId) -> CommandError {
    CommandError::internal(format!("{seam} has a side that cannot be measured"))
}

/// The other side of a seam whose one side became `mine`, in two at the
/// same fraction of it, in the order it is walked, and that fraction. A
/// break within the cut's snap of a corner is at the corner.
fn shared(p: &Project, mine: &[SeamSide; 2], other: &SeamSide) -> Option<([SeamSide; 2], f64)> {
    let [first, rest] = [p.side_length(&mine[0])?, p.side_length(&mine[1])?];
    let share = first / (first + rest);
    let (from, to) = range(p, other)?;
    let along = if other.reversed { 1.0 - share } else { share };
    let mut at = from + along * (to - from);
    let mut corner = 0.0;
    for track in other.tracks() {
        corner += p.track_length(track)?;
        if (corner - at).abs() < SNAP_MM && corner - from > SNAP_MM && to - corner > SNAP_MM {
            at = corner;
            break;
        }
    }
    let (low, high) = (stretch(p, other, from, at)?, stretch(p, other, at, to)?);
    Some((walked(other, low, high), share))
}

/// The two parts of `seam`, the second first.
fn parted(seam: &Seam, a: [SeamSide; 2], b: [SeamSide; 2], share: f64) -> [Seam; 2] {
    let ([a0, a1], [b0, b1]) = (a, b);
    let part = |a: SeamSide, b: SeamSide, share: f64| Seam {
        a,
        b,
        gathered: seam.gathered,
        ease_mm: seam.ease_mm * share,
    };
    [part(a1, b1, 1.0 - share), part(a0, b0, share)]
}

/// Split an edge at parameter `t` (the shape is kept): returns the new
/// point, the new second edge and the first half's length. Notches past
/// the point move to the second edge.
pub(super) fn split_at(
    tx: &mut Transaction<'_>,
    id: EdgeId,
    t: f64,
) -> Result<(PointId, EdgeId, f64), CommandError> {
    let edge = tx
        .project()
        .edge(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))?;
    let mut panel = get_panel(tx.project(), edge.panel)?;
    let (pos, first, second, first_len) = match geometry(tx, id)? {
        EdgeGeometry::Line(a, b) => (
            a.lerp(b, t),
            EdgeCurve::Line,
            EdgeCurve::Line,
            a.distance(b) * t,
        ),
        EdgeGeometry::Cubic(c) => {
            let (l, r) = c.split(t);
            (
                l.p3,
                EdgeCurve::Cubic { c1: l.p1, c2: l.p2 },
                EdgeCurve::Cubic { c1: r.p1, c2: r.p2 },
                l.arc_length(LENGTH_TOLERANCE_MM),
            )
        }
    };
    let total = tx.project().edge_length(id).unwrap_or_default();
    let fraction = if total > 0.0 { first_len / total } else { 0.0 };
    let grade = tx.project().grade_along(id, fraction);
    let point = tx.new_point_id();
    tx.put_point(
        point,
        Point {
            panel: edge.panel,
            pos,
            grade,
        },
    );
    let new_edge = tx.new_edge_id();
    tx.put_edge(new_edge, Edge::new(edge.panel, point, edge.end, second));
    tx.put_edge(
        id,
        Edge {
            end: point,
            curve: first,
            grade: Vec::new(),
            ..edge
        },
    );
    let at = panel
        .contour
        .iter()
        .position(|e| *e == id)
        .map_or(panel.contour.len(), |i| i + 1);
    panel.contour.insert(at, new_edge);
    tx.put_panel(edge.panel, panel);
    let moved: Vec<_> = tx
        .project()
        .notches()
        .iter()
        .filter(|(_, n)| n.edge == id && n.offset_mm > first_len)
        .map(|(nid, n)| (*nid, n.offset_mm))
        .collect();
    for (nid, offset) in moved {
        tx.put_notch(
            nid,
            Notch {
                edge: new_edge,
                offset_mm: offset - first_len,
            },
        );
    }
    Ok((point, new_edge, first_len))
}

/// The outline of a half: its outline edges, then its cut (mm).
fn outline(
    tx: &Transaction<'_>,
    edges: &[EdgeId],
    cut: &[(CubicBez, bool)],
) -> Result<Vec<DVec2>, CommandError> {
    let mut out = Vec::new();
    for e in edges {
        if out.is_empty() {
            out.push(cubic(geometry(tx, *e)?).p0);
        }
        geometry(tx, *e)?.flatten_into(&mut out);
    }
    for (c, line) in cut {
        if out.is_empty() {
            out.push(c.p0);
        }
        if *line {
            out.push(c.p3);
        } else {
            c.flatten_into(FLATTEN_TOLERANCE_MM, &mut out);
        }
    }
    out.pop(); // back at the start
    Ok(out)
}

/// New edges of `panel` along `cut`, from point `from` to point `to`,
/// with new points in between.
fn cut_edges(
    tx: &mut Transaction<'_>,
    panel: PanelId,
    cut: &[(CubicBez, bool)],
    from: PointId,
    to: PointId,
) -> Vec<EdgeId> {
    let mut start = from;
    let n = cut.len();
    cut.iter()
        .enumerate()
        .map(|(k, (c, line))| {
            let end = if k + 1 == n {
                to
            } else {
                let grade = tx.project().grade_at(panel, c.p3);
                let id = tx.new_point_id();
                tx.put_point(
                    id,
                    Point {
                        panel,
                        pos: c.p3,
                        grade,
                    },
                );
                id
            };
            let id = tx.new_edge_id();
            let curve = if *line {
                EdgeCurve::Line
            } else {
                EdgeCurve::Cubic { c1: c.p1, c2: c.p2 }
            };
            tx.put_edge(id, Edge::new(panel, start, end, curve));
            start = end;
            id
        })
        .collect()
}

/// The placement of a half so it starts where it was in the whole panel:
/// the same angle for the same pattern abscissa (the whole's), and its top
/// lowered by as much as it sits below the whole's top: `drop` cm of height
/// per cm of pattern (1 around the body or a leg; less down an arm, which
/// slants: see [`arm_drop`]). Counted upright there, a forearm cut from a
/// sleeve started too far down the arm; moved back up under the sleeve, the
/// cuff below followed it by as much, onto the forearm, and shared its turn.
fn shifted(place: Placement, whole: &[DVec2], half: &[DVec2], drop: f64) -> Placement {
    let (Some(w), Some(h)) = (polygon::bounding_box(whole), polygon::bounding_box(half)) else {
        return place;
    };
    Placement {
        top_cm: place.top_cm - (w.max.y - h.max.y) / 10.0 * drop,
        centre_x_mm: Some(place.centre_x_mm.unwrap_or((w.min.x + w.max.x) / 2.0)),
        ..place
    }
}
