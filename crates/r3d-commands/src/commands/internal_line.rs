use r3d_core::{InternalLine, InternalLineId, PanelId, PathSegment, Transaction};
use r3d_geom::{DVec2, polygon};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Vec2, editable_panel, v};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// One segment of an internal line, starting where the previous one ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SegmentSpec {
    Line { to: Vec2 },
    Cubic { c1: Vec2, c2: Vec2, to: Vec2 },
}

/// Check and convert a path's segments (mm).
pub(crate) fn path_segments(
    field: &'static str,
    segments: &[SegmentSpec],
) -> Result<Vec<PathSegment>, CommandError> {
    segments
        .iter()
        .map(|s| match s {
            SegmentSpec::Line { to } => {
                finite(field, to).map(|()| PathSegment::Line { to: v(*to) })
            }
            SegmentSpec::Cubic { c1, c2, to } => {
                finite(field, &[c1[0], c1[1], c2[0], c2[1], to[0], to[1]]).map(|()| {
                    PathSegment::Cubic {
                        c1: v(*c1),
                        c2: v(*c2),
                        to: v(*to),
                    }
                })
            }
        })
        .collect()
}

/// Apply `f` to every point of a line (used for translation and mirroring).
pub(crate) fn mapped(line: &InternalLine, f: impl Fn(DVec2) -> DVec2) -> InternalLine {
    InternalLine {
        panel: line.panel,
        start: f(line.start),
        segments: line
            .segments
            .iter()
            .map(|s| match s {
                PathSegment::Line { to } => PathSegment::Line { to: f(*to) },
                PathSegment::Cubic { c1, c2, to } => PathSegment::Cubic {
                    c1: f(*c1),
                    c2: f(*c2),
                    to: f(*to),
                },
            })
            .collect(),
    }
}

/// Draw an open path inside a panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InternalLineAdd {
    pub panel: PanelId,
    /// Start point (mm).
    pub start: Vec2,
    /// At least one segment.
    pub segments: Vec<SegmentSpec>,
}

impl Described for InternalLineAdd {
    const SUMMARY: &'static str = "Draw an internal line (an open path of straight and cubic segments, in mm) on a panel, e.g. a fold or placement line. A line that leaves the piece (or runs into a hole) by more than 0.5 mm is refused (`invalid.outside_piece`). Returns the line.";
}

impl CommandSpec for InternalLineAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        editable_panel(tx, self.panel)?;
        finite("start", &self.start)?;
        if self.segments.is_empty() {
            return Err(CommandError::invalid("segments", Invalid::Empty));
        }
        let segments = path_segments("segments", &self.segments)?;
        let id = tx.new_internal_line_id();
        tx.put_internal_line(
            id,
            InternalLine {
                panel: self.panel,
                start: v(self.start),
                segments,
            },
        );
        // Inside the cloth: a line out of the piece was taken, and the
        // drape refused it later (line_outside), far from its cause.
        if !inside_piece(tx.project(), self.panel, id) {
            return Err(CommandError::invalid("segments", Invalid::OutsidePiece));
        }
        Ok(CommandOutput {
            created: vec![id.into()],
        })
    }
}

/// Remove an internal line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InternalLineRemove {
    pub line: InternalLineId,
}

impl Described for InternalLineRemove {
    const SUMMARY: &'static str = "Remove an internal line.";
}

impl CommandSpec for InternalLineRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let line = tx
            .project()
            .internal_line(self.line)
            .cloned()
            .ok_or_else(|| CommandError::not_found(self.line))?;
        editable_panel(tx, line.panel)?;
        tx.remove_internal_line(self.line);
        Ok(CommandOutput::default())
    }
}

/// How far a line may lie outside its piece's outline, or inside a hole
/// (mm): a pleat's or a pocket's line starts on the outline.
const ON_OUTLINE_MM: f64 = 0.5;
/// Points checked along a line, this far apart at most (mm).
const CHECK_STEP_MM: f64 = 2.0;

/// Whether every point of internal line `line` lies on the cloth of
/// `panel`: inside its outline and outside its holes, or on them.
fn inside_piece(p: &r3d_core::Project, panel: PanelId, line: InternalLineId) -> bool {
    let (Some(outline), Some(points)) = (p.panel_outline(panel), p.internal_line_polyline(line))
    else {
        return false;
    };
    let holes = p.hole_outlines(panel);
    let near = |l: &[DVec2], q| polygon::distance_to_loop(l, q) <= ON_OUTLINE_MM;
    let on_cloth = |q: DVec2| {
        (polygon::contains(&outline, q) || near(&outline, q))
            && holes.iter().all(|h| !polygon::contains(h, q) || near(h, q))
    };
    points.first().is_some_and(|q| on_cloth(*q))
        && points.windows(2).all(|w| match w {
            [a, b] => {
                let n = (a.distance(*b) / CHECK_STEP_MM).ceil().max(1.0) as usize;
                (1..=n).all(|k| on_cloth(a.lerp(*b, k as f64 / n as f64)))
            }
            _ => true,
        })
}
