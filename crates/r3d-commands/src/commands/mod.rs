//! Command implementations, grouped by entity.

/// Write `value` only if it differs, so unchanged derived entities (mirror
/// copies, symmetric halves) record nothing.
macro_rules! put_if_changed {
    ($tx:expr, $get:ident, $put:ident, $id:expr, $value:expr) => {{
        let value = $value;
        if $tx.project().$get($id) != Some(&value) {
            $tx.$put($id, value);
        }
    }};
}

mod arrange;
mod avatar;
mod binding;
mod bone;
mod clip;
mod cloth;
mod constraint;
mod cut;
mod derived;
mod detail;
mod ease;
mod edge;
mod elastic;
mod facing;
mod fit_to;
mod flounce;
mod garment;
mod grade;
mod grading;
mod hole;
mod hoop;
mod image;
mod import;
mod interfacing;
mod internal_line;
mod lace;
mod lapel;
mod layer;
mod lengthen;
mod mirror;
mod notch;
mod object;
mod offset_line;
mod panel;
mod pattern_add;
mod pattern_arrange;
mod photo;
mod pin;
mod point;
mod print;
mod print_match;
mod project;
mod quilting;
mod seam;
mod set_length;
mod shape;
mod source;
mod spread;
mod strap;
mod symmetry;
mod take_in;
mod template;
mod topstitch;
mod transform;
mod trim;

pub use arrange::*;
pub use avatar::*;
pub use binding::*;
pub use bone::*;
pub use clip::*;
pub use cloth::*;
pub use constraint::*;
pub use cut::*;
pub(crate) use derived::sync_derived;
pub use detail::*;
pub use ease::*;
pub use edge::*;
pub use elastic::*;
pub use facing::*;
pub use fit_to::*;
pub use flounce::*;
pub use garment::*;
pub use grade::*;
pub use grading::*;
pub use hole::*;
pub use hoop::*;
pub use image::*;
pub use import::*;
pub use interfacing::*;
pub use internal_line::*;
pub use lace::*;
pub use lapel::*;
pub use layer::*;
pub use lengthen::*;
pub use mirror::*;
pub use notch::*;
pub use object::*;
pub use offset_line::*;
pub use panel::*;
pub use pattern_add::*;
pub use pattern_arrange::*;
pub use photo::*;
pub use pin::*;
pub use point::*;
pub use print::*;
pub use print_match::*;
pub use project::*;
pub use quilting::*;
pub use seam::*;
pub use set_length::*;
pub use shape::*;
pub use source::*;
pub use spread::*;
pub use strap::*;
pub use symmetry::*;
pub use take_in::*;
pub use template::*;
pub use topstitch::*;
pub use transform::*;
pub use trim::*;

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{
    Edge, EdgeCurve, EdgeId, Panel, PanelId, Point, PointId, Project, SeamId, Transaction,
};
use r3d_geom::DVec2;

use crate::error::{CommandError, Invalid};

/// A 2D position or vector in millimetres, as `[x, y]`.
pub type Vec2 = [f64; 2];

pub(crate) fn v(p: Vec2) -> DVec2 {
    DVec2::new(p[0], p[1])
}

pub(crate) fn get_panel(p: &Project, id: PanelId) -> Result<Panel, CommandError> {
    p.panel(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))
}

/// A panel, the one it mirrors and every linked copy of it.
pub(crate) fn mirror_family(p: &Project, id: PanelId) -> Vec<PanelId> {
    let root = p
        .panel(id)
        .and_then(|panel| panel.mirror_of.as_ref())
        .map_or(id, |m| m.source);
    p.panels()
        .iter()
        .filter(|(id, pn)| **id == root || pn.mirror_of.as_ref().is_some_and(|m| m.source == root))
        .map(|(id, _)| *id)
        .collect()
}

/// A panel whose geometry may be edited directly: neither a linked mirror
/// copy nor a linked facing.
pub(crate) fn editable_panel(tx: &Transaction<'_>, id: PanelId) -> Result<Panel, CommandError> {
    let panel = own_panel(tx, id)?;
    if panel.facing.is_some() {
        return Err(CommandError::LinkedFacing { panel: id.into() });
    }
    Ok(panel)
}

/// A panel on which things may be drawn: not a linked mirror copy, which
/// takes all from its source. Only a linked facing's outline is not its own.
pub(crate) fn own_panel(tx: &Transaction<'_>, id: PanelId) -> Result<Panel, CommandError> {
    let panel = get_panel(tx.project(), id)?;
    if panel.mirror_of.is_some() {
        return Err(CommandError::LinkedMirror { panel: id.into() });
    }
    Ok(panel)
}

/// Refuse to change the shape of a sewn edge (seams are whole edges).
/// Also refused when the edge mirroring it on a linked mirror copy is
/// sewn: the copy's edge changes with it.
pub(crate) fn not_sewn(tx: &Transaction<'_>, edge: EdgeId) -> Result<(), CommandError> {
    not_sewn_but(tx.project(), edge, |_| false)
}

/// [`not_sewn`], but to the piece's own linked facings, which follow.
/// Returns whether it is sewn to one.
pub(crate) fn sewn_to_facings_only(
    tx: &Transaction<'_>,
    edge: EdgeId,
) -> Result<bool, CommandError> {
    let p = tx.project();
    not_sewn_but(p, edge, |seam| facing::facing_seam(p, seam))?;
    Ok(not_sewn_but(p, edge, |_| false).is_err())
}

fn not_sewn_but(
    p: &Project,
    edge: EdgeId,
    but: impl Fn(SeamId) -> bool,
) -> Result<(), CommandError> {
    let owner = p.edge(edge).map(|e| e.panel);
    let at = owner
        .and_then(|id| p.panel(id))
        .and_then(|panel| panel.contour.iter().position(|e| *e == edge));
    // Copy edge i mirrors source edge n-1-i.
    let twins: Vec<EdgeId> = p
        .panels()
        .values()
        .filter(|c| c.mirror_of.as_ref().map(|l| l.source) == owner)
        .filter_map(|c| {
            let k = c.contour.len().checked_sub(1 + at?)?;
            c.contour.get(k).copied()
        })
        .collect();
    for e in std::iter::once(edge).chain(twins) {
        if let Some(seam) = p.seams_of(e).find(|id| !but(*id)) {
            return Err(CommandError::Sewn {
                edge: e.into(),
                seam: seam.into(),
            });
        }
    }
    Ok(())
}

/// The panel owning `edge`, if editable.
pub(crate) fn editable_edge_panel(
    tx: &Transaction<'_>,
    edge: EdgeId,
) -> Result<(r3d_core::Edge, Panel), CommandError> {
    let e = tx
        .project()
        .edge(edge)
        .cloned()
        .ok_or_else(|| CommandError::not_found(edge))?;
    let panel = editable_panel(tx, e.panel)?;
    if tx.project().is_derived_edge(edge) {
        return Err(CommandError::Derived { id: edge.into() });
    }
    Ok((e, panel))
}

/// A point whose position may be edited directly: not derived from other
/// geometry.
pub(crate) fn editable_point(tx: &Transaction<'_>, id: PointId) -> Result<Point, CommandError> {
    let point = tx
        .project()
        .point(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))?;
    editable_panel(tx, point.panel)?;
    if tx.project().is_derived_point(id) {
        return Err(CommandError::Derived { id: id.into() });
    }
    Ok(point)
}

/// Move contour points by the given offsets (mm); curve handles stay
/// attached to their points.
pub(crate) fn move_points(tx: &mut Transaction<'_>, moves: &BTreeMap<PointId, DVec2>) {
    let p = tx.project();
    let edges: Vec<(EdgeId, Edge)> = p
        .edges()
        .iter()
        .filter(|(_, e)| moves.contains_key(&e.start) || moves.contains_key(&e.end))
        .map(|(id, e)| (*id, e.clone()))
        .collect();
    let points: Vec<(PointId, Point)> = moves
        .keys()
        .filter_map(|id| Some((*id, p.point(*id)?.clone())))
        .collect();
    let at = |pt: PointId| moves.get(&pt).copied().unwrap_or_default();
    for (id, edge) in edges {
        if let EdgeCurve::Cubic { c1, c2 } = edge.curve {
            let curve = EdgeCurve::Cubic {
                c1: c1 + at(edge.start),
                c2: c2 + at(edge.end),
            };
            tx.put_edge(id, Edge { curve, ..edge });
        }
    }
    for (id, point) in points {
        tx.put_point(
            id,
            Point {
                pos: point.pos + at(id),
                ..point
            },
        );
    }
}

/// Whether each panel's outline is simple and counter-clockwise (right
/// way out).
pub(crate) fn outline_states(
    p: &Project,
    panels: &BTreeSet<PanelId>,
) -> BTreeMap<PanelId, (bool, bool)> {
    panels
        .iter()
        .map(|id| {
            let outline = p.panel_outline(*id).unwrap_or_default();
            let simple = r3d_geom::polygon::is_simple(&outline);
            (
                *id,
                (simple, r3d_geom::polygon::signed_area(&outline) > 0.0),
            )
        })
        .collect()
}

/// Refuse a change that made a panel cross itself or turn inside out
/// (compared with `before`, from [`outline_states`]; a panel that was
/// already invalid can still be edited, e.g. to fix it).
pub(crate) fn check_outlines(
    tx: &Transaction<'_>,
    before: &BTreeMap<PanelId, (bool, bool)>,
    field: &'static str,
) -> Result<(), CommandError> {
    let panels = before.keys().copied().collect();
    for (id, (simple, right_way)) in outline_states(tx.project(), &panels) {
        let (was_simple, was_right_way) = before.get(&id).copied().unwrap_or((false, false));
        if was_simple && !simple {
            return Err(CommandError::invalid(field, Invalid::NotSimple));
        }
        if was_right_way && !right_way {
            return Err(CommandError::invalid(field, Invalid::Inverted));
        }
    }
    Ok(())
}

/// The centre of a panel's outline (mm).
pub(crate) fn centre(p: &Project, panel: PanelId) -> DVec2 {
    let outline = p.panel_outline(panel).unwrap_or_default();
    outline.iter().fold(DVec2::ZERO, |a, b| a + *b) / outline.len().max(1) as f64
}
