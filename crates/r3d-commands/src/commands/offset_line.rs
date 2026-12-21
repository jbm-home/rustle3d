//! A line parallel to an edge, inside its piece: a hem's fold, a facing,
//! a placement line (docs/specs/64-small-drafting-tools.md).

use r3d_core::measure::EdgeGeometry;
use r3d_core::{EdgeId, Transaction};
use r3d_geom::fit::{Fitted, fit_polyline};
use r3d_geom::{CubicBez, DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{InternalLineAdd, SegmentSpec, editable_edge_panel};
use crate::error::{CommandError, Invalid, positive};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// How far the fitted curves may lie from the exact offset (mm).
const FIT_TOLERANCE_MM: f64 = 0.1;
/// A curve is offset at points this far apart at most (mm).
const STEP_MM: f64 = 1.0;
/// Stretches on or off the cloth shorter than this do not count (mm).
const SLIVER_MM: f64 = 0.5;

/// Draw a line parallel to an edge, inside its piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InternalLineOffset {
    pub edge: EdgeId,
    /// How far into the piece (mm, > 0).
    pub distance_mm: f64,
}

impl Described for InternalLineOffset {
    const SUMMARY: &'static str = "Draw an internal line parallel to an outline edge, `distance_mm` into its piece (a hem's fold, a facing, a placement line), extended or trimmed to end on the outline. It is an ordinary internal line afterwards: it does not follow the edge. Refused when it would leave the piece or run into a hole on its way (`invalid.outside_piece`), or when the edge curves too tightly for the distance (`invalid.offset_too_far`). Returns the line.";
}

impl CommandSpec for InternalLineOffset {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        positive("distance_mm", self.distance_mm)?;
        let (edge, _) = editable_edge_panel(tx, self.edge)?;
        let p = tx.project();
        let geometry = p
            .edge_geometry(self.edge)
            .ok_or_else(|| CommandError::not_found(self.edge))?;
        let mut rings = p.hole_outlines(edge.panel);
        rings.push(
            p.panel_outline(edge.panel)
                .ok_or_else(|| CommandError::not_found(edge.panel))?,
        );
        let refused = |why| CommandError::invalid("distance_mm", why);
        let line = parallel(geometry, self.distance_mm).ok_or(refused(Invalid::OffsetTooFar))?;
        let line = across(&line, &rings).ok_or(refused(Invalid::OutsidePiece))?;
        let pieces = match (geometry, line.first(), line.last()) {
            (EdgeGeometry::Line(..), Some(a), Some(b)) => vec![Fitted::Line(*a, *b)],
            _ => fit_polyline(&line, false, FIT_TOLERANCE_MM),
        };
        let start = pieces
            .first()
            .ok_or(refused(Invalid::OutsidePiece))?
            .start();
        InternalLineAdd {
            panel: edge.panel,
            start: start.into(),
            segments: pieces
                .iter()
                .map(|piece| match piece {
                    Fitted::Line(_, to) => SegmentSpec::Line { to: (*to).into() },
                    Fitted::Cubic(c) => SegmentSpec::Cubic {
                        c1: c.p1.into(),
                        c2: c.p2.into(),
                        to: c.p3.into(),
                    },
                })
                .collect(),
        }
        .apply(tx)
    }
}

/// The edge moved `by` mm into its piece (its left: the cloth's side of
/// outlines and holes alike). None when it folds back on itself: the
/// edge's hollow is tighter than the distance.
fn parallel(edge: EdgeGeometry, by: f64) -> Option<Vec<DVec2>> {
    let curve = match edge {
        EdgeGeometry::Line(a, b) => CubicBez::line(a, b),
        EdgeGeometry::Cubic(c) => c,
    };
    let steps = match edge {
        EdgeGeometry::Line(..) => 1,
        EdgeGeometry::Cubic(c) => (c.arc_length(0.01) / STEP_MM).ceil().max(8.0) as usize,
    };
    let at = |i: usize| {
        let t = i as f64 / steps as f64;
        (curve.eval(t), curve.tangent(t).normalize_or_zero())
    };
    let mut out: Vec<DVec2> = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let (p, along) = at(i);
        let q = p + along.perp() * by;
        if let Some(last) = out.last()
            && (q - *last).dot(along) <= 0.0
        {
            return None;
        }
        out.push(q);
    }
    Some(out)
}

/// `line`, extended straight at both ends, from where it enters the cloth
/// that `rings` bound to where it leaves it. None when its middle is off
/// the cloth, or when it leaves the cloth and comes back on its way.
fn across(line: &[DVec2], rings: &[Vec<DVec2>]) -> Option<Vec<DVec2>> {
    let [first, second, ..] = line else {
        return None;
    };
    let [.., before, last] = line else {
        return None;
    };
    // Far enough to reach the outline from anywhere in the piece.
    let bounds = polygon::bounding_box(&rings.concat())?;
    let far = (bounds.max - bounds.min).length() + 1.0;
    let mut path = vec![*first - (*second - *first).normalize_or_zero() * far];
    path.extend_from_slice(line);
    path.push(*last + (*last - *before).normalize_or_zero() * far);

    // Where the path crosses the rings, as lengths along it.
    let mut lengths = vec![0.0];
    let mut cuts = Vec::new();
    let mut run = 0.0;
    for w in path.windows(2) {
        let [a, b] = w else { continue };
        let len = a.distance(*b);
        for ring in rings {
            let next = ring.iter().skip(1).chain(ring.first());
            cuts.extend(
                ring.iter()
                    .zip(next)
                    .filter_map(|(c, d)| crossing(*a, *b, *c, *d))
                    .map(|t| run + t * len),
            );
        }
        run += len;
        lengths.push(run);
    }
    cuts.sort_by(f64::total_cmp);
    let on_cloth = |s: f64| {
        point_at(&path, &lengths, s).is_some_and(|q| {
            // Even-odd over the outline and its holes.
            rings.iter().filter(|r| polygon::contains(r, q)).count() % 2 == 1
        })
    };
    let ends: Vec<f64> = [0.0].into_iter().chain(cuts).chain([run]).collect();
    // Stretches on the cloth, those that touch made one.
    let mut inside: Vec<(f64, f64)> = Vec::new();
    for w in ends.windows(2) {
        let [a, b] = w else { continue };
        if b - a < 1e-9 || !on_cloth((a + b) / 2.0) {
            continue;
        }
        match inside.last_mut() {
            Some(stretch) if a - stretch.1 < 1e-6 => stretch.1 = *b,
            _ => inside.push((*a, *b)),
        }
    }
    let (from, to) = (far, run - far);
    let middle = (from + to) / 2.0;
    let kept = *inside.iter().find(|(a, b)| (*a..=*b).contains(&middle))?;
    let comes_back = inside
        .iter()
        .any(|s| *s != kept && s.1.min(to) - s.0.max(from) > SLIVER_MM);
    if comes_back || kept.1 - kept.0 < SLIVER_MM {
        return None;
    }
    let mut out = vec![point_at(&path, &lengths, kept.0)?];
    out.extend(
        path.iter()
            .zip(&lengths)
            .filter(|(_, s)| **s > kept.0 + 1e-6 && **s < kept.1 - 1e-6)
            .map(|(q, _)| *q),
    );
    out.push(point_at(&path, &lengths, kept.1)?);
    Some(out)
}

/// The fraction of `a`–`b` where it crosses `c`–`d`.
fn crossing(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<f64> {
    let (u, v) = (b - a, d - c);
    let det = u.perp_dot(v);
    if det == 0.0 {
        return None;
    }
    let t = (c - a).perp_dot(v) / det;
    let s = (c - a).perp_dot(u) / det;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s)).then_some(t)
}

/// The point `s` along `path`, whose vertices are at `lengths`.
fn point_at(path: &[DVec2], lengths: &[f64], s: f64) -> Option<DVec2> {
    let i = lengths
        .partition_point(|l| *l <= s)
        .clamp(1, path.len() - 1);
    let (a, b) = (path.get(i - 1)?, path.get(i)?);
    let (la, lb) = (lengths.get(i - 1)?, lengths.get(i)?);
    Some(a.lerp(*b, ((s - la) / (lb - la).max(1e-12)).clamp(0.0, 1.0)))
}
