//! Geometry that follows other geometry: the reflected halves of symmetric
//! pieces, linked mirror copies and linked facings. All of it is worked out
//! again after every command ([`sync_derived`]), keeping its IDs; what is
//! sewn or drawn along an edge that became several goes on along them.

use std::collections::BTreeMap;

use r3d_core::measure::{EdgeGeometry, LENGTH_TOLERANCE_MM};
use r3d_core::{Detail, EdgeId, PanelId, PointId, Project, Seam, SeamId, SeamSide, Transaction};

use super::cut::{geometry, split_at};
use super::facing::sync_facings;
use super::mirror::sync_mirrors;
use super::print_match::follow_parts;
use super::symmetry::sync_symmetry;
use crate::error::CommandError;

/// A seam cut in two at points matched this well becomes two seams (mm).
const SAME_PLACE_MM: f64 = 1.0;

/// Work out again everything that follows other geometry.
pub(crate) fn sync_derived(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    // A facing's inner line may take another curve to follow its piece, and
    // a copy's edge becomes two when a cut splits the one it mirrors.
    let before = ends(tx.project());
    redraw(tx)?;
    let became = became(tx.project(), &before);
    follow_edges(tx, &became);
    Ok(())
}

/// Symmetric halves first, then the copies, which may copy a symmetric
/// piece, then the facings, which may be made from a copy.
fn redraw(tx: &mut Transaction<'_>) -> Result<(), CommandError> {
    sync_symmetry(tx)?;
    sync_mirrors(tx)?;
    sync_facings(tx)
}

/// Where edges start and end, to find what they became.
type Ends = BTreeMap<EdgeId, (PanelId, PointId, PointId)>;

fn ends(p: &Project) -> Ends {
    p.edges()
        .iter()
        .map(|(id, e)| (*id, (e.panel, e.start, e.end)))
        .collect()
}

/// The edges that now lie between the ends each edge of `before` had, for
/// those that have others.
fn became(p: &Project, before: &Ends) -> BTreeMap<EdgeId, Vec<EdgeId>> {
    let mut out = BTreeMap::new();
    for (id, (panel, start, end)) in before {
        let Some(contour) = p.panel(*panel).map(|pn| &pn.contour) else {
            continue;
        };
        if p.edge(*id)
            .is_none_or(|e| e.start == *start && e.end == *end)
        {
            continue;
        }
        let first = contour
            .iter()
            .position(|e| p.edge(*e).is_some_and(|e| e.start == *start));
        let Some(first) = first else { continue };
        let mut path = Vec::new();
        for e in contour.iter().cycle().skip(first).take(contour.len()) {
            path.push(*e);
            if p.edge(*e).is_some_and(|e| e.end == *end) {
                out.insert(*id, path);
                break;
            }
        }
    }
    out
}

/// What [`split_followed`] did.
pub(super) struct Split {
    pub points: Vec<PointId>,
    /// The seam each new one is a part of.
    pub part_of: BTreeMap<SeamId, SeamId>,
}

/// Points added on drawn edges (`at`: mm along each, from its end back to
/// its start), on the pieces that follow them too, and every seam and
/// detail along them kept.
pub(super) fn split_followed(
    tx: &mut Transaction<'_>,
    at: &BTreeMap<EdgeId, Vec<f64>>,
) -> Result<Split, CommandError> {
    let before = ends(tx.project());
    let mut points = Vec::new();
    for (edge, places) in at {
        for mm in places {
            let t = match geometry(tx, *edge)? {
                g @ EdgeGeometry::Line(..) => mm / g.length(),
                EdgeGeometry::Cubic(c) => c.param_at_length(*mm, LENGTH_TOLERANCE_MM),
            };
            points.push(split_at(tx, *edge, t)?.0);
        }
    }
    redraw(tx)?;
    let became = became(tx.project(), &before);
    let part_of = follow_edges(tx, &became);
    Ok(Split { points, part_of })
}

/// Every seam, zipper and detail along the edges cut goes on along what
/// they became. Returns the seam each new one is a part of.
pub(super) fn follow_edges(
    tx: &mut Transaction<'_>,
    became: &BTreeMap<EdgeId, Vec<EdgeId>>,
) -> BTreeMap<SeamId, SeamId> {
    let along = |side: &SeamSide| SeamSide {
        edges: side
            .edges
            .iter()
            .flat_map(|e| became.get(e).cloned().unwrap_or_else(|| vec![*e]))
            .collect(),
        ..side.clone()
    };
    let p = tx.project();
    let mut seams: Vec<(SeamId, Vec<Seam>)> = Vec::new();
    for (id, s) in p.seams() {
        if s.a
            .edges
            .iter()
            .chain(&s.b.edges)
            .any(|e| became.contains_key(e))
        {
            let whole = Seam {
                a: along(&s.a),
                b: along(&s.b),
                ..s.clone()
            };
            let cut = s.a.whole_edge().is_some() && s.b.whole_edge().is_some();
            let parts = cut.then(|| in_parts(p, &whole)).flatten();
            seams.push((*id, parts.unwrap_or_else(|| vec![whole])));
        }
    }
    let zippers: Vec<_> = p
        .zippers()
        .iter()
        .map(|(id, z)| {
            let run = |run: &[SeamSide]| run.iter().map(along).collect();
            (
                *id,
                r3d_core::Zipper {
                    a: run(&z.a),
                    b: run(&z.b),
                    ..z.clone()
                },
            )
        })
        .filter(|(id, z)| p.zippers().get(id) != Some(z))
        .collect();
    let details: Vec<_> = p
        .details()
        .iter()
        .map(|(id, d)| {
            let mut d = d.clone();
            match &mut d {
                Detail::Elastic(e) => e.side = along(&e.side),
                Detail::Topstitch(t) => t.side = along(&t.side),
                Detail::Bone(b) => b.side = along(&b.side),
                Detail::Binding(b) => b.sides = b.sides.iter().map(along).collect(),
                Detail::Hoop(h) => h.sides = h.sides.iter().map(along).collect(),
                _ => {}
            }
            (*id, d)
        })
        .filter(|(id, d)| p.details().get(id) != Some(d))
        .collect();
    let mut part_of = BTreeMap::new();
    for (whole, parts) in seams {
        let mut ids = Vec::with_capacity(parts.len());
        for (n, part) in parts.into_iter().enumerate() {
            let id = if n == 0 { whole } else { tx.new_seam_id() };
            tx.put_seam(id, part);
            ids.push(id);
            if n > 0 {
                part_of.insert(id, whole);
            }
        }
        if ids.len() > 1 {
            follow_parts(tx, whole, &ids);
        }
    }
    for (id, z) in zippers {
        tx.put_zipper(id, z);
    }
    for (id, d) in details {
        tx.put_detail(id, d);
    }
    part_of
}

/// A seam between two runs of edges as one seam for each pair, when their
/// points face each other: each side is a whole edge, which the tools that
/// reshape seams work on.
fn in_parts(p: &Project, seam: &Seam) -> Option<Vec<Seam>> {
    let walk = |side: &SeamSide| {
        let mut edges = side.edges.clone();
        if side.reversed {
            edges.reverse();
        }
        edges
    };
    let (a, b) = (walk(&seam.a), walk(&seam.b));
    if a.len() != b.len() || a.len() < 2 {
        return None;
    }
    let (la, lb) = (p.side_length(&seam.a)?, p.side_length(&seam.b)?);
    let (mut at_a, mut at_b) = (0.0, 0.0);
    for (x, y) in a.iter().zip(&b) {
        at_a += p.edge_length(*x)?;
        at_b += p.edge_length(*y)?;
        if (at_a / la - at_b / lb).abs() * la.min(lb) > SAME_PLACE_MM {
            return None;
        }
    }
    let n = a.len() as f64;
    let part = |(x, y): (EdgeId, EdgeId)| Seam {
        a: SeamSide::edge(x, seam.a.reversed),
        b: SeamSide::edge(y, seam.b.reversed),
        gathered: seam.gathered,
        ease_mm: seam.ease_mm / n,
    };
    Some(a.into_iter().zip(b).map(part).collect())
}
