//! Facings linked to the piece they were made from
//! (docs/specs/78-facings-and-lapels.md).
//!
//! A linked facing's outline is derived data, as a mirror copy's:
//! [`sync_facings`] works it out again from its piece after every command,
//! in every size, and keeps the ID of each edge and point that still
//! stands for the same part of the piece.

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::measure::EdgeGeometry;
use r3d_core::seam::Track;
use r3d_core::{
    AnyId, ClothId, Detail, Edge, EdgeCurve, EdgeId, FacingEdge, FacingLink, FacingPart,
    InterfacingArea, InterfacingWeight, Panel, PanelId, Point, PointId, Project, SeamId, SeamSide,
    Transaction,
};
use r3d_geom::{Aabb, DVec2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::layer::{Goes, put_beside};
use super::seam::{joined, sewn_there};
use super::{ClothChoice, InterfacingAdd, SeamAdd, SeamSideSpec, get_panel, mirror_family};
use crate::error::{CommandError, Invalid, finite, non_blank};
use crate::facing_shape::{Traced, Unfit, trace};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// A facing's width unless told otherwise, the least and the most (mm).
const WIDTH_MM: f64 = 60.0;
const WIDTHS_MM: (f64, f64) = (20.0, 200.0);
/// Between a facing and the pieces around it on the board (mm).
const GAP_MM: f64 = 40.0;
/// Places closer than this are left as they are (mm).
const STILL_MM: f64 = 1e-9;

impl From<Unfit> for CommandError {
    fn from(why: Unfit) -> Self {
        let why = match why {
            Unfit::TooTight => Invalid::OffsetTooFar,
            Unfit::TooNarrow => Invalid::TooNarrow,
        };
        CommandError::invalid("width_mm", why)
    }
}

/// The outline of piece `source` cut in two: from point `start` to `end`,
/// and the rest, both in contour order. None when it has not both points,
/// or when one of the two is empty.
fn outline(
    p: &Project,
    source: PanelId,
    start: PointId,
    end: PointId,
) -> Option<(Vec<EdgeId>, Vec<EdgeId>)> {
    let contour = &p.panel(source)?.contour;
    let at = |point| {
        contour
            .iter()
            .position(|e| p.edge(*e).is_some_and(|e| e.start == point))
    };
    let (from, to) = (at(start)?, at(end)?);
    let n = contour.len();
    let walk = |from: usize, count: usize| -> Vec<EdgeId> {
        contour
            .iter()
            .cycle()
            .skip(from)
            .take(count)
            .copied()
            .collect()
    };
    (from != to).then(|| {
        let run = (to + n - from) % n;
        (walk(from, run), walk(to, n - run))
    })
}

/// An edge of a facing as it should be, before its place on the board.
struct Drawn {
    made: FacingEdge,
    curve: EdgeGeometry,
    /// How far its start and, for a curve, its handles are in each size.
    grade: Vec<(DVec2, [DVec2; 2])>,
}

/// The facing of `source` along `run`, `was` being what its edges were made
/// from until now.
fn draw(
    p: &Project,
    run: &[EdgeId],
    rest: &[EdgeId],
    width: f64,
    was: &[FacingEdge],
) -> Result<Vec<Drawn>, Unfit> {
    let read = |edges: &[EdgeId], of: &dyn Fn(EdgeId) -> Option<EdgeGeometry>| {
        edges
            .iter()
            .map(|e| of(*e))
            .collect::<Option<Vec<_>>>()
            .ok_or(Unfit::TooNarrow)
    };
    let inner = |of: Option<&EdgeId>, edges: &mut dyn Iterator<Item = EdgeId>| {
        edges.filter(|e| Some(e) == of).count()
    };
    let parts: Vec<usize> = run
        .iter()
        .map(|e| {
            let mut of = was
                .iter()
                .filter(|m| m.part == FacingPart::Inner)
                .map(|m| m.of);
            inner(Some(e), &mut of)
        })
        .collect();
    let base = |e| p.edge_geometry(e);
    let traced = trace(
        &read(run, &base)?,
        &read(rest, &base)?,
        width,
        &parts,
        false,
    )?;

    let kinds =
        |t: &[Traced]| -> Vec<(FacingPart, usize)> { t.iter().map(|t| (t.part, t.of)).collect() };
    let mut count = vec![0; run.len()];
    for t in traced.iter().filter(|t| t.part == FacingPart::Inner) {
        if let Some(n) = count.get_mut(t.of) {
            *n += 1;
        }
    }
    let graded = run.iter().chain(rest).filter_map(|e| p.edge(*e)).any(|e| {
        !e.grade.is_empty()
            || p.point(e.start)
                .is_some_and(|point| !point.grade.is_empty())
    });
    let sizes = match p.grading().filter(|_| graded) {
        None => Vec::new(),
        Some(g) => (0..g.sizes.len())
            .map(|i| {
                if i == g.base {
                    return Ok(traced.clone());
                }
                let of = |e| p.edge_geometry_in(e, i);
                let sized = trace(&read(run, &of)?, &read(rest, &of)?, width, &count, true)?;
                // The same edges in every size, or no grade could say
                // where they are.
                if kinds(&sized) == kinds(&traced) {
                    Ok(sized)
                } else {
                    Err(Unfit::TooNarrow)
                }
            })
            .collect::<Result<_, _>>()?,
    };

    let start_of = |e: Option<&EdgeId>| p.edge(*e?).map(|e| e.start);
    let mut out: Vec<Drawn> = Vec::with_capacity(traced.len());
    for (k, t) in traced.iter().enumerate() {
        let edges = match t.part {
            FacingPart::Sewn | FacingPart::Inner => run,
            FacingPart::End | FacingPart::Start => rest,
        };
        let before = k.checked_sub(1).and_then(|k| traced.get(k));
        let first = before.is_none_or(|b| b.part != t.part);
        let from = match t.part {
            FacingPart::Sewn | FacingPart::End => start_of(edges.get(t.of)),
            FacingPart::Start if !first => start_of(edges.get(t.of)),
            // Where the parallels of two edges meet: their common point's
            // (this one's far end, the line running backwards).
            FacingPart::Inner if !first => before
                .filter(|b| b.of != t.of)
                .and_then(|b| start_of(edges.get(b.of))),
            _ => None,
        };
        let handles = |t: &Traced| match t.curve {
            EdgeGeometry::Line(..) => [DVec2::ZERO; 2],
            EdgeGeometry::Cubic(c) => [c.p1, c.p2],
        };
        let grade = sizes
            .iter()
            .filter_map(|sized| sized.get(k))
            .map(|sized| {
                let ([a, b], [c, d]) = (handles(sized), handles(t));
                (sized.start() - t.start(), [a - c, b - d])
            })
            .collect();
        let of = *edges.get(t.of).ok_or(Unfit::TooNarrow)?;
        out.push(Drawn {
            made: FacingEdge {
                part: t.part,
                of,
                from,
            },
            curve: t.curve,
            grade,
        });
    }
    Ok(out)
}

/// What an edge, then its start point, stand for: what keeps its ID.
type EdgeKey = (FacingPart, EdgeId, usize);
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum PointKey {
    /// A point of the piece, on the sewn side or on the inner line.
    Of(bool, PointId),
    /// Where the inner line meets the piece's outline, at each end.
    Meets(FacingPart),
    /// Between two curves of one parallel.
    Bend(EdgeKey),
}

fn keys(made: impl Iterator<Item = FacingEdge>) -> Vec<(EdgeKey, PointKey)> {
    let mut seen: BTreeMap<(FacingPart, EdgeId), usize> = BTreeMap::new();
    let mut before = None;
    made.map(|m| {
        let nth = seen.entry((m.part, m.of)).or_default();
        let edge = (m.part, m.of, *nth);
        *nth += 1;
        let first = before.replace(m.part) != Some(m.part);
        let point = match m.from {
            Some(point) => PointKey::Of(m.part == FacingPart::Inner, point),
            None if first => PointKey::Meets(m.part),
            None => PointKey::Bend(edge),
        };
        (edge, point)
    })
    .collect()
}

/// Draw facing `id` from its piece, or say why it no longer can be.
fn redraw(tx: &mut Transaction<'_>, id: PanelId) -> Result<Result<(), Unfit>, CommandError> {
    let panel = get_panel(tx.project(), id)?;
    let Some(link) = panel.facing.clone() else {
        return Ok(Ok(()));
    };
    let p = tx.project();
    let Some((source, (run, rest))) = p
        .facing_source(id)
        .and_then(|s| Some((s, outline(p, s, link.start, link.end)?)))
    else {
        return Ok(Err(Unfit::TooNarrow));
    };
    let drawn = match draw(p, &run, &rest, link.width_mm, &link.edges) {
        Ok(drawn) => drawn,
        Err(why) => return Ok(Err(why)),
    };
    let grain_angle_deg = get_panel(p, source)?.grain_angle_deg;

    // 1. The IDs of what still stands for the same part of the piece.
    let mut edges_were: BTreeMap<EdgeKey, EdgeId> = BTreeMap::new();
    let mut points_were: BTreeMap<PointKey, PointId> = BTreeMap::new();
    let was = keys(link.edges.iter().copied());
    for ((edge, point), own) in was.into_iter().zip(&panel.contour) {
        edges_were.insert(edge, *own);
        if let Some(e) = p.edge(*own) {
            points_were.insert(point, e.start);
        }
    }
    let mut ids: Vec<(EdgeId, PointId)> = Vec::with_capacity(drawn.len());
    for (edge, point) in keys(drawn.iter().map(|d| d.made)) {
        let edge = edges_were.remove(&edge);
        let point = points_were.remove(&point);
        ids.push((
            edge.unwrap_or_else(|| tx.new_edge_id()),
            point.unwrap_or_else(|| tx.new_point_id()),
        ));
    }

    // 2. What changed.
    let near = |a: DVec2, b: DVec2| a.distance(b) < STILL_MM;
    for ((_, point), d) in ids.iter().zip(&drawn) {
        let start = match d.curve {
            EdgeGeometry::Line(a, _) => a,
            EdgeGeometry::Cubic(c) => c.p0,
        };
        let grade: Vec<DVec2> = d.grade.iter().map(|(g, _)| *g).collect();
        let point_now = Point {
            panel: id,
            pos: start + link.offset,
            grade: if grade.iter().all(|g| near(*g, DVec2::ZERO)) {
                Vec::new()
            } else {
                grade
            },
        };
        let same = tx.project().point(*point).is_some_and(|was| {
            was.panel == id
                && near(was.pos, point_now.pos)
                && was.grade.len() == point_now.grade.len()
                && was
                    .grade
                    .iter()
                    .zip(&point_now.grade)
                    .all(|(a, b)| near(*a, *b))
        });
        if !same {
            tx.put_point(*point, point_now);
        }
    }
    let next = ids.iter().cycle().skip(1);
    for (((edge, start), (_, end)), d) in ids.iter().zip(next).zip(&drawn) {
        let (curve, grade) = match d.curve {
            EdgeGeometry::Line(..) => (EdgeCurve::Line, Vec::new()),
            EdgeGeometry::Cubic(c) => (
                EdgeCurve::Cubic {
                    c1: c.p1 + link.offset,
                    c2: c.p2 + link.offset,
                },
                d.grade.iter().map(|(_, handles)| *handles).collect(),
            ),
        };
        let edge_now = Edge {
            panel: id,
            start: *start,
            end: *end,
            curve,
            grade,
        };
        let same = tx.project().edge(*edge).is_some_and(|was| {
            let curves = match (&was.curve, &edge_now.curve) {
                (EdgeCurve::Line, EdgeCurve::Line) => true,
                (EdgeCurve::Cubic { c1: a, c2: b }, EdgeCurve::Cubic { c1: c, c2: d }) => {
                    near(*a, *c) && near(*b, *d)
                }
                _ => false,
            };
            let grades = was.grade.len() == edge_now.grade.len()
                && was
                    .grade
                    .iter()
                    .flatten()
                    .zip(edge_now.grade.iter().flatten())
                    .all(|(a, b)| near(*a, *b));
            curves && grades && (was.start, was.end) == (edge_now.start, edge_now.end)
        });
        if !same {
            tx.put_edge(*edge, edge_now);
        }
    }
    let gone: BTreeSet<EdgeId> = edges_were.into_values().collect();
    put_if_changed!(
        tx,
        panel,
        put_panel,
        id,
        Panel {
            contour: ids.iter().map(|(edge, _)| *edge).collect(),
            grain_angle_deg,
            facing: Some(FacingLink {
                edges: drawn.iter().map(|d| d.made).collect(),
                ..link
            }),
            ..panel
        }
    );

    // 3. What is no longer there.
    leave(tx, &gone);
    for edge in gone {
        tx.remove_edge(edge);
    }
    for point in points_were.into_values() {
        tx.remove_point(point);
    }
    Ok(Ok(()))
}

/// Take `gone`, edges about to be removed, out of what runs along them: it
/// goes on along the others, or goes with them.
fn leave(tx: &mut Transaction<'_>, gone: &BTreeSet<EdgeId>) {
    if gone.is_empty() {
        return;
    }
    let on = |edges: &[EdgeId]| edges.iter().any(|e| gone.contains(e));
    let left = |side: &SeamSide| -> Option<SeamSide> {
        let edges: Vec<EdgeId> = side
            .edges
            .iter()
            .copied()
            .filter(|e| !gone.contains(e))
            .collect();
        (side.line.is_some() || !edges.is_empty()).then(|| SeamSide {
            edges,
            ..side.clone()
        })
    };
    let p = tx.project();
    let notches: Vec<_> = p
        .notches()
        .iter()
        .filter(|(_, n)| gone.contains(&n.edge))
        .map(|(id, _)| *id)
        .collect();
    let seams: Vec<_> = p
        .seams()
        .iter()
        .filter(|(_, s)| on(&s.a.edges) || on(&s.b.edges))
        .map(|(id, s)| {
            let sides = left(&s.a).zip(left(&s.b));
            (
                *id,
                sides.map(|(a, b)| r3d_core::Seam { a, b, ..s.clone() }),
            )
        })
        .collect();
    let zippers: Vec<_> = p
        .zippers()
        .iter()
        .filter(|(_, z)| z.stretches().any(|s| on(&s.edges)))
        .map(|(id, z)| {
            let run = |run: &[SeamSide]| run.iter().filter_map(left).collect::<Vec<_>>();
            let (a, b) = (run(&z.a), run(&z.b));
            let whole = !a.is_empty() && !b.is_empty();
            (*id, whole.then(|| r3d_core::Zipper { a, b, ..z.clone() }))
        })
        .collect();
    let details: Vec<_> = p
        .details()
        .iter()
        .filter_map(|(id, d)| {
            let mut now = d.clone();
            let kept = match &mut now {
                Detail::Elastic(e) => left(&e.side).map(|side| e.side = side).is_some(),
                Detail::Topstitch(t) => left(&t.side).map(|side| t.side = side).is_some(),
                Detail::Bone(b) => left(&b.side).map(|side| b.side = side).is_some(),
                Detail::Binding(b) => {
                    b.sides = b.sides.iter().filter_map(left).collect();
                    !b.sides.is_empty()
                }
                Detail::Hoop(h) => {
                    let sides = h.sides.iter().map(left).collect::<Option<_>>();
                    sides.map(|sides| h.sides = sides).is_some()
                }
                Detail::Interfacing(i) => match &mut i.area {
                    InterfacingArea::Band { edges, .. } => {
                        edges.retain(|e| !gone.contains(e));
                        !edges.is_empty()
                    }
                    _ => true,
                },
                Detail::Quilting(_) | Detail::Image(_) => true,
            };
            (!kept || now != *d).then_some((*id, kept.then_some(now)))
        })
        .collect();
    for id in notches {
        tx.remove_notch(id);
    }
    for (id, seam) in seams {
        match seam {
            Some(seam) => tx.put_seam(id, seam),
            None => {
                tx.remove_seam(id);
            }
        }
    }
    for (id, zipper) in zippers {
        match zipper {
            Some(zipper) => tx.put_zipper(id, zipper),
            None => {
                tx.remove_zipper(id);
            }
        }
    }
    for (id, detail) in details {
        match detail {
            Some(detail) => tx.put_detail(id, detail),
            None => {
                tx.remove_detail(id);
            }
        }
    }
}

/// Work out every linked facing again from its piece. One its piece has no
/// room for any more, or whose run of the outline is gone, stays as it was
/// and becomes an ordinary piece.
pub(super) fn sync_facings(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    let facings: Vec<PanelId> = tx
        .project()
        .panels()
        .iter()
        .filter(|(_, p)| p.facing.is_some())
        .map(|(id, _)| *id)
        .collect();
    for id in facings {
        if redraw(tx, id)?.is_err() {
            unlink(tx, id)?;
        }
    }
    Ok(())
}

fn unlink(tx: &mut Transaction<'_>, id: PanelId) -> Result<(), CommandError> {
    let panel = get_panel(tx.project(), id)?;
    tx.put_panel(
        id,
        Panel {
            facing: None,
            lapel: None,
            ..panel
        },
    );
    Ok(())
}

/// Make the linked facing `edge` is on, if any, an ordinary piece.
pub(super) fn unlink_at(tx: &mut Transaction<'_>, edge: EdgeId) -> Result<(), CommandError> {
    match tx.project().edge(edge).map(|e| e.panel) {
        Some(id) if get_panel(tx.project(), id)?.facing.is_some() => unlink(tx, id),
        _ => Ok(()),
    }
}

/// Whether a seam joins a linked facing to its own piece.
pub(super) fn facing_seam(p: &Project, seam: SeamId) -> bool {
    let sides = p
        .seams()
        .get(&seam)
        .and_then(|s| Some((p.side_panel(&s.a)?, p.side_panel(&s.b)?)));
    sides.is_some_and(|(a, b)| p.facing_source(a) == Some(b) || p.facing_source(b) == Some(a))
}

/// How stiff the interfacing of a facing is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FacingInterfacing {
    None,
    Light,
    #[default]
    Medium,
    Heavy,
}

impl FacingInterfacing {
    fn weight(self) -> Option<InterfacingWeight> {
        match self {
            Self::None => None,
            Self::Light => Some(InterfacingWeight::Light),
            Self::Medium => Some(InterfacingWeight::Medium),
            Self::Heavy => Some(InterfacingWeight::Heavy),
        }
    }

    /// Fuse it on the whole of piece `panel`, in place of the one there.
    fn put(self, tx: &mut Transaction<'_>, panel: PanelId) -> Result<Vec<AnyId>, CommandError> {
        let there: Vec<_> = tx
            .project()
            .interfacings()
            .filter(|(_, i)| i.panel == panel && i.area == InterfacingArea::Whole)
            .map(|(id, i)| (id, i.weight))
            .collect();
        if let [(_, weight)] = there.as_slice()
            && Some(*weight) == self.weight()
        {
            return Ok(Vec::new());
        }
        for (id, _) in there {
            tx.remove_detail(id);
        }
        let Some(weight) = self.weight() else {
            return Ok(Vec::new());
        };
        let added = InterfacingAdd {
            panel,
            area: None,
            fabric: None,
            weight: Some(weight),
        };
        Ok(added.apply(tx)?.created)
    }
}

/// Make a facing along edges of a piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FacingAdd {
    /// Outline edges of one piece, in a row: a front edge, then its
    /// neckline.
    pub edges: Vec<EdgeId>,
    /// From the edges to the facing's inner line (mm, 20 to 200). Default
    /// 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// `"main"`, one of the garment's contrast cloths, or a new one to
    /// make. Omitted: the piece's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothChoice>,
    /// Fused on it: `none`, `light`, `medium` (default) or `heavy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interfacing: Option<FacingInterfacing>,
    /// Make one on the piece's linked mirror image too. Omitted: yes, when
    /// it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<bool>,
    /// Defaults to "<piece> facing".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Described for FacingAdd {
    const SUMMARY: &'static str = "Make a facing along one or more edges in a row of a piece (a front edge and its neckline, an armhole): the piece's own shape between these edges and a line `width_mm` inside them, up to the piece's ends (the shoulder, the hem). It is a piece of its own, sewn to those edges, under the piece (panel.set_layer) and interfaced; it needs no placement. It stays linked to the piece: reshape the piece and the facing follows, in every size, its seam and what is on it kept; its outline cannot be edited until facing.unlink. On a piece with a linked mirror copy the other side gets its own (`mirrored: false`: not). Edges sewn already (a collar in the neckline) are taken too, but not a zipper's. Refused: `invalid.too_narrow` or `invalid.offset_too_far` when the piece has no room for that width, `invalid.between_buttons` where it would lie between two pieces that each have buttonholes for the other's buttons. Returns the facing, its seams and its interfacing, then the other side's.";
}

/// `edges` as ranks in the contour of the piece they are on, in its order.
fn in_a_row(p: &Project, edges: &[EdgeId]) -> Result<(PanelId, Vec<usize>), CommandError> {
    let first = edges
        .first()
        .ok_or(CommandError::invalid("edges", Invalid::Empty))?;
    let source = p
        .edge(*first)
        .ok_or_else(|| CommandError::not_found(*first))?
        .panel;
    let contour = get_panel(p, source)?.contour;
    let n = contour.len();
    let mut asked = BTreeSet::new();
    for e in edges {
        p.edge(*e).ok_or_else(|| CommandError::not_found(*e))?;
        let at = contour.iter().position(|c| c == e);
        asked.insert(at.ok_or(CommandError::invalid("edges", Invalid::NotJoined))?);
    }
    let firsts: Vec<usize> = asked
        .iter()
        .copied()
        .filter(|k| !asked.contains(&((k + n - 1) % n)))
        .collect();
    // One run, and not the whole outline.
    match firsts.as_slice() {
        [first] => Ok((source, (0..asked.len()).map(|k| (first + k) % n).collect())),
        _ => Err(CommandError::invalid("edges", Invalid::NotJoined)),
    }
}

/// The run of ranks `run` of piece `source` on each linked mirror image of
/// it.
fn mirrored(p: &Project, source: PanelId, run: &[usize]) -> Vec<(PanelId, Vec<usize>)> {
    let copy = |id: PanelId| p.panel(id).is_some_and(|p| p.mirror_of.is_some());
    // A copy walks its source's outline backwards.
    let n = p.panel(source).map_or(0, |p| p.contour.len());
    mirror_family(p, source)
        .into_iter()
        .filter(|id| *id != source)
        .map(|id| {
            let run = if copy(id) == copy(source) {
                run.to_vec()
            } else {
                run.iter()
                    .rev()
                    .filter_map(|k| (n - 1).checked_sub(*k))
                    .collect()
            };
            (id, run)
        })
        .collect()
}

/// The facings linked to the mirror images of the piece `id` was made from,
/// along the same edges.
fn twins(p: &Project, id: PanelId) -> Vec<PanelId> {
    let found = || {
        let link = p.panel(id)?.facing.as_ref()?;
        let source = p.facing_source(id)?;
        let (run, _) = outline(p, source, link.start, link.end)?;
        let contour = &p.panel(source)?.contour;
        let ranks: Vec<usize> = run
            .iter()
            .filter_map(|e| contour.iter().position(|c| c == e))
            .collect();
        let same = |(image, ranks): (PanelId, Vec<usize>)| {
            let first = *p.panel(image)?.contour.get(*ranks.first()?)?;
            let start = p.edge(first)?.start;
            p.facings_of(image).find(|f| {
                p.panel(*f)
                    .and_then(|f| f.facing.as_ref())
                    .is_some_and(|l| l.start == start)
            })
        };
        Some(
            mirrored(p, source, &ranks)
                .into_iter()
                .filter_map(same)
                .collect(),
        )
    };
    found().unwrap_or_default()
}

/// Where a facing goes on the board: past the edges it was made from, clear
/// of the other pieces.
fn aside(p: &Project, id: PanelId, run: &[EdgeId]) -> DVec2 {
    let grown = |b: Aabb| Aabb {
        min: b.min - DVec2::splat(GAP_MM - 1.0),
        max: b.max + DVec2::splat(GAP_MM - 1.0),
    };
    let others: Vec<Aabb> = p
        .panels()
        .keys()
        .filter(|other| **other != id)
        .filter_map(|other| p.panel_bounding_box(*other))
        .map(grown)
        .collect();
    let Some(own) = p.panel_bounding_box(id) else {
        return DVec2::ZERO;
    };
    // Out of the piece, along the board's axis nearest to it.
    let ends = run
        .first()
        .and_then(|e| p.edge_geometry(*e))
        .zip(run.last().and_then(|e| p.edge_geometry(*e)))
        .map(|(a, b)| b.point_at_length(f64::MAX).0 - a.point_at_length(0.0).0)
        .unwrap_or_default();
    let out = -ends.perp();
    let way = if out.x.abs() >= out.y.abs() {
        DVec2::new(1.0_f64.copysign(out.x), 0.0)
    } else {
        DVec2::new(0.0, 1.0_f64.copysign(out.y))
    };
    let mut by = DVec2::ZERO;
    // Each step clears a piece for good: as many steps as pieces do.
    for _ in 0..=others.len() {
        let there = |b: &&Aabb| {
            let (min, max) = (own.min + by, own.max + by);
            b.min.cmplt(max).all() && b.max.cmpgt(min).all()
        };
        let Some(b) = others.iter().find(there) else {
            break;
        };
        by = match (way.x, way.y) {
            (x, _) if x > 0.0 => DVec2::new(b.max.x - own.min.x, 0.0),
            (x, _) if x < 0.0 => DVec2::new(b.min.x - own.max.x, 0.0),
            (_, y) if y > 0.0 => DVec2::new(0.0, b.max.y - own.min.y),
            _ => DVec2::new(0.0, b.min.y - own.max.y),
        } + way;
    }
    by
}

/// The stretches of `edge` between the ends of those sewn already: another
/// piece takes the very same ones.
fn stretches(p: &Project, edge: EdgeId) -> Vec<(Option<f64>, Option<f64>)> {
    const SAME_MM: f64 = 1e-6;
    let length = p.edge_length(edge).unwrap_or_default();
    let mut cuts: Vec<f64> = joined(p)
        .into_iter()
        .filter(|(_, span)| span.track == Track::Edge(edge))
        .flat_map(|(_, span)| [span.from, span.to])
        .filter(|s| *s > SAME_MM && *s < length - SAME_MM)
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < SAME_MM);
    let from = std::iter::once(None).chain(cuts.iter().copied().map(Some));
    let to = cuts.iter().copied().map(Some).chain([None]);
    from.zip(to).collect()
}

impl FacingAdd {
    fn make(
        &self,
        tx: &mut Transaction<'_>,
        source: PanelId,
        run: &[usize],
        width_mm: f64,
        cloth: Option<ClothId>,
    ) -> Result<Vec<AnyId>, CommandError> {
        let p = tx.project();
        let piece = get_panel(p, source)?;
        let run: Vec<EdgeId> = run
            .iter()
            .filter_map(|k| piece.contour.get(*k).copied())
            .collect();
        let ends = run
            .first()
            .and_then(|e| p.edge(*e))
            .zip(run.last().and_then(|e| p.edge(*e)));
        let (start, end) = ends
            .map(|(a, b)| (a.start, b.end))
            .ok_or(CommandError::invalid("edges", Invalid::NotJoined))?;
        let faced = p.facings_of(source).any(|f| {
            let of = p.panel(f).and_then(|f| f.facing.as_ref());
            of.is_some_and(|l| {
                l.edges
                    .iter()
                    .any(|e| e.part == FacingPart::Sewn && run.contains(&e.of))
            })
        });
        if faced {
            return Err(CommandError::invalid("edges", Invalid::HasFacing));
        }
        let id = tx.new_panel_id();
        let mut facing = Panel {
            name: match &self.name {
                Some(name) => name.trim().to_owned(),
                // English default (i18n: docs/architecture.md §7.7).
                None => format!("{} facing", piece.name),
            },
            cloth,
            contour: Vec::new(),
            mirror_of: None,
            placement: None,
            symmetry: None,
            holes: Vec::new(),
            print: Default::default(),
            template_piece: None,
            facing: Some(FacingLink {
                start,
                end,
                width_mm,
                offset: DVec2::ZERO,
                edges: Vec::new(),
            }),
            ..piece
        };
        tx.put_panel(id, facing);
        redraw(tx, id)??;
        let p = tx.project();
        let covers = |hole: &Vec<DVec2>| {
            p.panel_outline(id)
                .is_some_and(|o| super::interfacing::overlap(&o, hole))
        };
        if p.hole_outlines(source).iter().any(covers) {
            return Err(CommandError::invalid("edges", Invalid::HasHoles));
        }
        let by = aside(p, id, &run);
        facing = get_panel(p, id)?;
        if let Some(link) = &mut facing.facing {
            link.offset = by;
        }
        tx.put_panel(id, facing);
        redraw(tx, id)??;

        // Under the piece, and under what shares its edges.
        let p = tx.project();
        let spans: Vec<_> = joined(p)
            .into_iter()
            .map(|(_, span)| span)
            .filter(|span| run.iter().any(|e| span.track == Track::Edge(*e)))
            .collect();
        let there = sewn_there(p, &spans);
        put_beside(tx, &[id], Goes::Under, source, &there)?;
        let own = get_panel(tx.project(), id)?.contour;
        let mut created = vec![AnyId::from(id)];
        for (edge, facing) in run.iter().zip(own) {
            for (from_mm, to_mm) in stretches(tx.project(), *edge) {
                let side = |edge| SeamSideSpec {
                    edge: Some(edge),
                    from_mm,
                    to_mm,
                    reversed: Some(false),
                    ..SeamSideSpec::default()
                };
                let seam = SeamAdd {
                    a: side(*edge),
                    b: side(facing),
                    ease_mm: None,
                    b_goes: None,
                };
                created.extend(seam.apply(tx)?.created);
            }
        }
        created.extend(self.interfacing.unwrap_or_default().put(tx, id)?);
        Ok(created)
    }
}

fn checked_width(mm: f64) -> Result<f64, CommandError> {
    finite("width_mm", &[mm])?;
    let (least, most) = WIDTHS_MM;
    if (least..=most).contains(&mm) {
        Ok(mm)
    } else {
        Err(CommandError::invalid(
            "width_mm",
            Invalid::Range(least, most),
        ))
    }
}

impl CommandSpec for FacingAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let (source, run) = in_a_row(p, &self.edges)?;
        let piece = get_panel(p, source)?;
        if piece.facing.is_some() {
            return Err(CommandError::LinkedFacing {
                panel: source.into(),
            });
        }
        let width = checked_width(self.width_mm.unwrap_or(WIDTH_MM))?;
        if let Some(name) = &self.name {
            non_blank("name", name)?;
        }
        let mut sides = vec![(source, run.clone())];
        if self.mirrored != Some(false) {
            sides.extend(mirrored(p, source, &run));
        }
        if self.mirrored == Some(true) && sides.len() == 1 {
            return Err(CommandError::invalid("mirrored", Invalid::NoPair));
        }
        let cloth = match &self.cloth {
            Some(choice) => choice.of(tx, piece.garment)?,
            None => piece.cloth,
        };
        let mut created = Vec::new();
        for (source, run) in sides {
            created.extend(self.make(tx, source, &run, width, cloth)?);
        }
        Ok(CommandOutput::created(created))
    }
}

/// Change a linked facing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FacingSet {
    pub facing: PanelId,
    /// 20 to 200.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// `"main"`, one of the garment's contrast cloths, or a new one to
    /// make.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<ClothChoice>,
    /// `none`, `light`, `medium` or `heavy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interfacing: Option<FacingInterfacing>,
}

impl Described for FacingSet {
    const SUMMARY: &'static str = "Change a linked facing's width, cloth or interfacing, and those of the facing made with it on the mirrored piece; what is omitted stays.";
}

fn linked(p: &Project, id: PanelId) -> Result<FacingLink, CommandError> {
    get_panel(p, id)?
        .facing
        .ok_or(CommandError::invalid("facing", Invalid::NotAFacing))
}

impl CommandSpec for FacingSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        linked(tx.project(), self.facing)?;
        let width = self.width_mm.map(checked_width).transpose()?;
        let garment = get_panel(tx.project(), self.facing)?.garment;
        let cloth = match &self.cloth {
            Some(choice) => Some(choice.of(tx, garment)?),
            None => None,
        };
        let mut pair = vec![self.facing];
        pair.extend(twins(tx.project(), self.facing));
        let mut created = Vec::new();
        for id in pair {
            let mut panel = get_panel(tx.project(), id)?;
            panel.cloth = cloth.unwrap_or(panel.cloth);
            if let (Some(link), Some(width)) = (&mut panel.facing, width) {
                link.width_mm = width;
            }
            put_if_changed!(tx, panel, put_panel, id, panel);
            // Say here that the piece has no room for it, rather than
            // unlink it.
            redraw(tx, id)??;
            if let Some(interfacing) = self.interfacing {
                created.extend(interfacing.put(tx, id)?);
            }
        }
        Ok(CommandOutput::created(created))
    }

    fn merge_key(&self) -> Option<String> {
        self.width_mm.map(|_| format!("facing.set:{}", self.facing))
    }
}

/// Make a linked facing an ordinary piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FacingUnlink {
    pub facing: PanelId,
}

impl Described for FacingUnlink {
    const SUMMARY: &'static str = "Make a linked facing an ordinary piece: it keeps its shape, its seam and its place under its piece, can be edited, and no longer changes with it. The facing on the mirrored piece stays linked.";
}

impl CommandSpec for FacingUnlink {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        linked(tx.project(), self.facing)?;
        unlink(tx, self.facing)?;
        Ok(CommandOutput::default())
    }
}
