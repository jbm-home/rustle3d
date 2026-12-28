use r3d_core::{Edge, EdgeCurve, Notch, Panel, Point, PointId, Transaction};
use r3d_geom::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Vec2, editable_panel, editable_point, not_sewn, sewn_to_facings_only, v};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

fn get_point(tx: &Transaction<'_>, id: PointId) -> Result<Point, CommandError> {
    tx.project()
        .point(id)
        .cloned()
        .ok_or_else(|| CommandError::not_found(id))
}

/// Put a point at a distance from another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointSetDistance {
    /// The point that stays.
    pub from: PointId,
    /// The point that moves, along the line from `from` through it.
    pub point: PointId,
    /// The new straight-line distance between them (mm).
    pub distance_mm: f64,
}

impl Described for PointSetDistance {
    const SUMMARY: &'static str = "Set the straight-line distance between two contour points (e.g. across the shoulders, or between two pieces' corners): `point` moves along the line from `from` through it, as `point.move` does (its curve handles follow); `from` stays. `measure.distance` gives the current distance.";
}

impl CommandSpec for PointSetDistance {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        crate::error::positive("distance_mm", self.distance_mm)?;
        if self.from == self.point {
            return Err(CommandError::invalid("point", Invalid::SamePoint));
        }
        let (from, point) = (get_point(tx, self.from)?, get_point(tx, self.point)?);
        let along = point.pos - from.pos;
        if along.length() < 1e-9 {
            return Err(CommandError::invalid("point", Invalid::SamePoint));
        }
        let to = from.pos + along.normalize() * self.distance_mm;
        PointMove {
            point: self.point,
            to: [to.x, to.y],
        }
        .apply(tx)
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("point.set_distance:{}", self.point))
    }
}

/// Move a contour point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointMove {
    pub point: PointId,
    /// New position in mm.
    pub to: Vec2,
}

impl Described for PointMove {
    const SUMMARY: &'static str = "Move a contour point to a new position in mm. Curve handles attached to the point move with it. The panel may end up self-intersecting; `panel.get` reports it.";
}

impl CommandSpec for PointMove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        finite("to", &self.to)?;
        let point = editable_point(tx, self.point)?;
        let to = v(self.to);
        let d = to - point.pos;
        // Keep the handles attached to this point rigidly attached.
        let attached: Vec<_> = tx
            .project()
            .edges()
            .iter()
            .filter(|(_, e)| e.start == self.point || e.end == self.point)
            .map(|(id, e)| (*id, e.clone()))
            .collect();
        for (id, edge) in attached {
            if let EdgeCurve::Cubic { mut c1, mut c2 } = edge.curve {
                if edge.start == self.point {
                    c1 += d;
                }
                if edge.end == self.point {
                    c2 += d;
                }
                tx.put_edge(
                    id,
                    Edge {
                        curve: EdgeCurve::Cubic { c1, c2 },
                        ..edge
                    },
                );
            }
        }
        tx.put_point(self.point, Point { pos: to, ..point });
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("point.move:{}", self.point))
    }
}

/// Remove a contour point, joining its two edges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointRemove {
    pub point: PointId,
}

impl Described for PointRemove {
    const SUMMARY: &'static str = "Remove a contour point and join its two edges into one (a curve if either was curved, keeping the outer handles). The panel must keep at least 3 points.";
}

/// One curve in place of two of these lengths that meet, `ends` being
/// where they start, meet and end: the very curve they were cut from if
/// they were, else one that leaves and arrives as they do, about as long.
fn joined_curve(
    (a, a_len): (&EdgeCurve, f64),
    (b, b_len): (&EdgeCurve, f64),
    [start, middle, end]: [DVec2; 3],
) -> EdgeCurve {
    // A line's handles, at its thirds.
    let handles = |curve: &EdgeCurve, from: DVec2, to: DVec2| match curve {
        EdgeCurve::Line => [from.lerp(to, 1.0 / 3.0), from.lerp(to, 2.0 / 3.0)],
        EdgeCurve::Cubic { c1, c2 } => [*c1, *c2],
    };
    if (a, b) == (&EdgeCurve::Line, &EdgeCurve::Line) {
        return EdgeCurve::Line;
    }
    let ([c1, before], [after, c2]) = (handles(a, start, middle), handles(b, middle, end));
    // Where on the one curve they meet. Cutting a curve at `t` leaves the
    // handles there in line and `t` to `1 - t` long, and shortens the outer
    // ones by as much (de Casteljau).
    let (into, away) = (middle - before, after - middle);
    let smooth =
        into.perp_dot(away).abs() <= 1e-3 * into.length() * away.length() && into.dot(away) > 0.0;
    let (first, second) = if smooth {
        (into.length(), away.length())
    } else {
        (a_len, b_len)
    };
    let t = first / (first + second);
    if !(t > 0.0 && t < 1.0) {
        return EdgeCurve::Cubic { c1, c2 };
    }
    EdgeCurve::Cubic {
        c1: start + (c1 - start) / t,
        c2: end + (c2 - end) / (1.0 - t),
    }
}

impl CommandSpec for PointRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let point = editable_point(tx, self.point)?;
        let panel = editable_panel(tx, point.panel)?;
        if panel
            .symmetry
            .as_ref()
            .is_some_and(|s| s.start == self.point || s.end == self.point)
        {
            return Err(CommandError::invalid("point", Invalid::Symmetric));
        }
        if panel.contour.len() <= 3 {
            return Err(CommandError::invalid("point", Invalid::TooFewPoints(3)));
        }
        let p = tx.project();
        let find = |pred: &dyn Fn(&Edge) -> bool| {
            panel
                .contour
                .iter()
                .filter_map(|id| p.edge(*id).map(|e| (*id, e.clone())))
                .find(|(_, e)| pred(e))
                .ok_or_else(|| CommandError::Internal {
                    detail: format!("{} is not on its panel contour", self.point),
                })
        };
        let (a_id, a) = find(&|e| e.end == self.point)?;
        let (b_id, b) = find(&|e| e.start == self.point)?;
        // The piece's facings follow, but not where one starts or ends.
        for id in [a_id, b_id] {
            let ends_there = p
                .facings_of(point.panel)
                .filter_map(|f| p.panel(f)?.facing.as_ref())
                .any(|link| link.start == self.point || link.end == self.point);
            if ends_there {
                not_sewn(tx, id)?;
            } else {
                sewn_to_facings_only(tx, id)?;
            }
        }
        let faced: Vec<_> = p.seams_of(b_id).collect();
        let a_len = p.edge_length(a_id).unwrap_or_default();
        let pos = |id| p.point(id).map(|pt| pt.pos).unwrap_or_default();
        let b_len = p.edge_length(b_id).unwrap_or_default();
        let curve = joined_curve(
            (&a.curve, a_len),
            (&b.curve, b_len),
            [pos(a.start), point.pos, pos(b.end)],
        );
        let moved: Vec<_> = p
            .notches()
            .iter()
            .filter(|(_, n)| n.edge == b_id)
            .map(|(id, n)| (*id, n.offset_mm))
            .collect();
        for (id, offset) in moved {
            tx.put_notch(
                id,
                Notch {
                    edge: a_id,
                    offset_mm: offset + a_len,
                },
            );
        }
        tx.put_edge(
            a_id,
            Edge {
                end: b.end,
                curve,
                grade: Vec::new(),
                ..a
            },
        );
        // The first edge's seam to a facing now runs along both.
        for seam in faced {
            tx.remove_seam(seam);
        }
        tx.remove_edge(b_id);
        tx.remove_point(self.point);
        // The joined edge is a new one: what constrained its parts goes.
        super::drop_constraints_on(tx, &[a_id, b_id]);
        let contour = panel
            .contour
            .iter()
            .copied()
            .filter(|e| *e != b_id)
            .collect();
        tx.put_panel(point.panel, Panel { contour, ..panel });
        Ok(CommandOutput::default())
    }
}
