//! Give an edge an exact length, typed in the inspector, and make the two
//! sides of a seam the same length (docs/specs/13-3d-to-2d-editing.md).

use std::collections::{BTreeMap, BTreeSet};

use r3d_core::{Edge, EdgeCurve, EdgeId, PointId, Project, SeamId, Transaction};
use r3d_geom::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::mirror::{mirror_twin, mirrored_source};
use super::{check_outlines, move_points, outline_states};
use crate::error::{CommandError, Invalid, positive};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Scale an edge about its middle to a given length.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EdgeSetLength {
    pub edge: EdgeId,
    /// The new length along the edge (mm).
    pub length_mm: f64,
}

impl Described for EdgeSetLength {
    const SUMMARY: &'static str = "Give an edge a new length (mm): it is scaled about its middle, curve included, so its end points move along it. A sewn edge's partner is scaled in the same ratio so the seam stays matched, and so are the symmetric seams of linked mirror copies (which follow their source).";
}

/// The edge itself, if it is on an ordinary panel, or the source edge it
/// mirrors.
fn source(p: &Project, edge: EdgeId) -> EdgeId {
    mirrored_source(p, edge).map_or(edge, |(src, _)| src)
}

/// The other sides of the seams `edge` is on.
fn partners(p: &Project, edge: EdgeId) -> impl Iterator<Item = EdgeId> {
    p.seams_of(edge)
        .filter_map(move |id| p.seams().get(&id)?.across(edge))
        .map(|(_, (other, _))| other)
}

/// The source edges to scale with `start` so that every seam stays
/// matched: across seams, and across linked mirrors.
fn linked_edges(p: &Project, start: EdgeId) -> BTreeSet<EdgeId> {
    let mut found = BTreeSet::new();
    let mut todo = vec![start];
    while let Some(edge) = todo.pop() {
        let edge = source(p, edge);
        if !found.insert(edge) {
            continue;
        }
        let twin = mirror_twin(p, edge).map(|(twin, _)| twin);
        todo.extend(
            [Some(edge), twin]
                .into_iter()
                .flatten()
                .flat_map(|e| partners(p, e)),
        );
    }
    found
}

impl CommandSpec for EdgeSetLength {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        positive("length_mm", self.length_mm)?;
        let p = tx.project();
        let current = p
            .edge_length(self.edge)
            .ok_or_else(|| CommandError::not_found(self.edge))?;
        if current <= 0.0 {
            return Err(CommandError::invalid("edge", Invalid::NotPositive));
        }
        let ratio = self.length_mm / current;
        let edges: Vec<(EdgeId, f64)> = linked_edges(p, self.edge)
            .into_iter()
            .map(|e| (e, ratio))
            .collect();
        scale_edges(tx, &edges, "length_mm")?;
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("edge.set_length:{}", self.edge))
    }
}

/// Scale each edge about its middle by its ratio, curve included (its end
/// points move along it, carrying the neighbouring edges' handles).
fn scale_edges(
    tx: &mut Transaction<'_>,
    edges: &[(EdgeId, f64)],
    field: &'static str,
) -> Result<(), CommandError> {
    let p = tx.project();
    // A linked facing follows its piece; a line of its own does not change.
    let follows = |id: &EdgeId| {
        let panel = p.edge(*id)?.panel;
        p.panel(panel)?.facing.as_ref().map(|_| panel)
    };
    let edges: Vec<(EdgeId, f64)> = match edges.iter().find_map(|(id, _)| follows(id)) {
        Some(panel) => {
            let own = edges.iter().filter(|(id, _)| follows(id).is_none());
            let own: Vec<_> = own.copied().collect();
            if own.is_empty() {
                return Err(CommandError::LinkedFacing {
                    panel: panel.into(),
                });
            }
            own
        }
        None => edges.to_vec(),
    };
    let mut moves: BTreeMap<PointId, DVec2> = BTreeMap::new();
    let mut scaled: Vec<(EdgeId, Edge)> = Vec::new();
    let mut panels = BTreeSet::new();
    for (id, ratio) in &edges {
        let Some(edge) = p.edge(*id).cloned() else {
            continue;
        };
        let [a, b] =
            [edge.start, edge.end].map(|pt| p.point(pt).map(|x| x.pos).unwrap_or_default());
        let middle = (a + b) / 2.0;
        let scale = |x: DVec2| middle + (x - middle) * *ratio;
        moves.insert(edge.start, scale(a) - a);
        moves.insert(edge.end, scale(b) - b);
        let curve = match edge.curve {
            EdgeCurve::Line => EdgeCurve::Line,
            EdgeCurve::Cubic { c1, c2 } => EdgeCurve::Cubic {
                c1: scale(c1),
                c2: scale(c2),
            },
        };
        panels.insert(edge.panel);
        scaled.push((*id, Edge { curve, ..edge }));
    }
    let before = outline_states(tx.project(), &panels);
    // Moving the end points carries the neighbouring edges' control points
    // along; the scaled edges then get their own shape.
    move_points(tx, &moves);
    for (id, edge) in scaled {
        tx.put_edge(id, edge);
    }
    check_outlines(tx, &before, field)
}

/// Make a seam's other side as long as `keep`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeamMatchLength {
    pub seam: SeamId,
    /// The side that keeps its length: one of the seam's two edges.
    pub keep: EdgeId,
}

impl Described for SeamMatchLength {
    const SUMMARY: &'static str = "Make the two sides of a seam the same length: the side other than `keep` is scaled about its middle to `keep`'s length (on a linked mirror copy, its source is). Afterwards `edge.set_length` keeps them equal.";
}

impl CommandSpec for SeamMatchLength {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let seam = p
            .seams()
            .get(&self.seam)
            .ok_or_else(|| CommandError::not_found(self.seam))?;
        let (_, (other, _)) = seam
            .across(self.keep)
            .ok_or_else(|| CommandError::invalid("keep", Invalid::NotSeamSide))?;
        let other = source(p, other);
        let (Some(target), Some(current)) = (p.edge_length(self.keep), p.edge_length(other)) else {
            return Err(CommandError::not_found(other));
        };
        if current <= 0.0 {
            return Err(CommandError::invalid("seam", Invalid::NotPositive));
        }
        scale_edges(tx, &[(other, target / current)], "keep")?;
        Ok(CommandOutput::default())
    }
}
