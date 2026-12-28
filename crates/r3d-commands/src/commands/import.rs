use r3d_core::{AnyId, EdgeId, PanelId, PathSegment, Placement, Transaction};
use r3d_geom::DVec2;
use r3d_io::import::{ImportedPiece, ImportedSeam, SeamRun, grain_angle_deg};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    InternalLineAdd, NotchAdd, PanelCreatePath, PanelPlace, PanelSetSeamAllowance, SeamAdd,
    SeamSideSpec, SegmentSpec, Vec2, v,
};
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Gap left between the pieces already on the board and imported ones (mm).
const GAP_MM: f64 = 100.0;
/// A notch further than this from the outline is dropped (mm).
const NOTCH_REACH_MM: f64 = 5.0;

/// An open path (mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineSpec {
    pub start: Vec2,
    /// At least one segment.
    pub segments: Vec<SegmentSpec>,
}

/// One piece of an imported pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PieceSpec {
    /// Piece name. Defaults to "Panel N".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The sewing line, as in `panel.create_path`: first point (mm)…
    pub start: Vec2,
    /// …and the edges in order; the last should end at `start`.
    pub segments: Vec<SegmentSpec>,
    /// Seam allowance in mm (default 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seam_allowance_mm: f64,
    /// Grainline angle in degrees from +X (default 90, vertical).
    #[serde(default = "default_grain")]
    pub grain_angle_deg: f64,
    /// Notches: points on or near the outline (within 5 mm), each put on
    /// the nearest edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notches: Vec<Vec2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub internal_lines: Vec<LineSpec>,
    /// Where the piece starts around the body, as `panel.place` takes
    /// it. Omitted: not placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

/// Edges of an imported piece: its segments `first` to `first + count -
/// 1`, in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportSeamSide {
    /// Index of the piece in `pieces`.
    pub piece: usize,
    /// Index of its first segment, as given.
    pub first: usize,
    /// How many consecutive segments (default 1).
    #[serde(default = "one")]
    pub count: usize,
}

fn one() -> usize {
    1
}

/// A seam between two imported pieces' edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportSeam {
    pub a: ImportSeamSide,
    pub b: ImportSeamSide,
    /// Side b is walked from its end: its end meets a's start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
}

impl ImportSeam {
    /// A seam as an import reader found it.
    pub fn from_imported(s: &ImportedSeam) -> ImportSeam {
        let side = |r: &SeamRun| ImportSeamSide {
            piece: r.piece,
            first: r.first,
            count: r.count,
        };
        ImportSeam {
            a: side(&s.a),
            b: side(&s.b),
            reversed: s.reversed,
        }
    }
}

impl PieceSpec {
    /// A piece as an import reader found it.
    pub fn from_imported(p: &ImportedPiece) -> PieceSpec {
        PieceSpec {
            name: p.name.clone(),
            start: xy(p.outline.start),
            segments: segments(&p.outline.segments),
            seam_allowance_mm: p.seam_allowance_mm,
            grain_angle_deg: p.grain.map_or(default_grain(), grain_angle_deg),
            notches: p.notches.iter().map(|n| xy(*n)).collect(),
            internal_lines: p
                .internal_lines
                .iter()
                .filter(|l| !l.segments.is_empty())
                .map(|l| LineSpec {
                    start: xy(l.start),
                    segments: segments(&l.segments),
                })
                .collect(),
            placement: p.placement,
        }
    }
}

fn xy(p: DVec2) -> Vec2 {
    [p.x, p.y]
}

fn segments(segs: &[PathSegment]) -> Vec<SegmentSpec> {
    segs.iter()
        .map(|s| match s {
            PathSegment::Line { to } => SegmentSpec::Line { to: xy(*to) },
            PathSegment::Cubic { c1, c2, to } => SegmentSpec::Cubic {
                c1: xy(*c1),
                c2: xy(*c2),
                to: xy(*to),
            },
        })
        .collect()
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn default_grain() -> f64 {
    super::DEFAULT_GRAIN_ANGLE_DEG
}

/// Add the pieces of a pattern made elsewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PatternImport {
    /// At least one piece.
    pub pieces: Vec<PieceSpec>,
    /// Keep the given coordinates. By default the pieces are moved, all
    /// together, to the right of the pieces already on the board.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_position: bool,
    /// Seams between the pieces' edges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seams: Vec<ImportSeam>,
}

impl Described for PatternImport {
    const SUMMARY: &'static str = "Add pattern pieces in one step: for each, its sewing line (as in panel.create_path), seam allowance, grainline angle, notches (points near the outline), internal lines and, optionally, its placement around the body (as panel.place); and seams between runs of the pieces' edges, by piece index and segment index as given (a piece stored the other way round is accounted for). Placed to the right of the existing pieces unless keep_position. `import.pattern` reads them from a DXF, SVG, PDF or GarmentCode file. Returns, for each piece, its panel, points and edges, then its notches and lines, then the seams.";
}

impl CommandSpec for PatternImport {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        if self.pieces.is_empty() {
            return Err(CommandError::invalid("pieces", Invalid::Empty));
        }
        for p in &self.pieces {
            finite("start", &p.start)?;
        }
        let shift = if self.keep_position {
            DVec2::ZERO
        } else {
            beside_existing(tx, &self.pieces)
        };
        let moved = |p: Vec2| -> Vec2 { [p[0] + shift.x, p[1] + shift.y] };
        let moved_segments = |segs: &[SegmentSpec]| -> Vec<SegmentSpec> {
            segs.iter()
                .map(|s| match s {
                    SegmentSpec::Line { to } => SegmentSpec::Line { to: moved(*to) },
                    SegmentSpec::Cubic { c1, c2, to } => SegmentSpec::Cubic {
                        c1: moved(*c1),
                        c2: moved(*c2),
                        to: moved(*to),
                    },
                })
                .collect()
        };

        let mut created: Vec<AnyId> = Vec::new();
        // Per piece: its edge for each segment as given, and whether it
        // was stored the other way round.
        let mut edges_of: Vec<Vec<(EdgeId, bool)>> = Vec::with_capacity(self.pieces.len());
        for piece in &self.pieces {
            let out = PanelCreatePath {
                name: piece.name.clone(),
                start: moved(piece.start),
                segments: moved_segments(&piece.segments),
                grain_angle_deg: piece.grain_angle_deg,
                garment: None,
                symmetric: false,
                constraints: Vec::new(),
            }
            .apply(tx)?;
            let Some(AnyId::Panel(panel)) = out.created.first().copied() else {
                return Err(CommandError::Internal {
                    detail: "panel.create_path returned no panel".into(),
                });
            };
            created.extend(out.created);
            edges_of.push(given_edges(tx, panel, piece, shift));
            if let Some(pl) = piece.placement {
                PanelPlace {
                    panel,
                    around: pl.around,
                    angle_deg: pl.angle_deg,
                    top_cm: pl.top_cm,
                    offset_mm: pl.offset_mm,
                    centre_x_mm: pl.centre_x_mm.map(|x| x + shift.x),
                }
                .apply(tx)?;
            }
            if piece.seam_allowance_mm != 0.0 {
                PanelSetSeamAllowance {
                    panel,
                    mm: piece.seam_allowance_mm,
                }
                .apply(tx)?;
            }
            for n in &piece.notches {
                finite("notches", n)?;
                if let Some(notch) = notch_on(tx, panel, v(moved(*n))) {
                    created.extend(notch.apply(tx)?.created);
                }
            }
            for line in &piece.internal_lines {
                created.extend(
                    InternalLineAdd {
                        panel,
                        start: moved(line.start),
                        segments: moved_segments(&line.segments),
                    }
                    .apply(tx)?
                    .created,
                );
            }
        }
        for seam in &self.seams {
            let (a, flip_a) = seam_side("seams.a", &edges_of, seam.a)?;
            let (b, flip_b) = seam_side("seams.b", &edges_of, seam.b)?;
            let side = |edges: Vec<EdgeId>, reversed: bool| SeamSideSpec {
                edge: None,
                edges,
                line: None,
                from_mm: None,
                to_mm: None,
                reversed: Some(reversed),
            };
            created.extend(
                SeamAdd {
                    a: side(a, false),
                    b: side(b, seam.reversed ^ flip_a ^ flip_b),
                    ease_mm: None,
                    b_goes: None,
                }
                .apply(tx)?
                .created,
            );
        }
        Ok(CommandOutput::created(created))
    }
}

/// Two points closer than this are the same (mm).
const SAME_MM: f64 = 1e-6;

/// The panel's edge for each segment of `piece` as given (moved by
/// `shift`), and whether it runs the other way: the panel is stored
/// counter-clockwise, so a clockwise outline is walked backwards.
fn given_edges(
    tx: &Transaction<'_>,
    panel: PanelId,
    piece: &PieceSpec,
    shift: DVec2,
) -> Vec<(EdgeId, bool)> {
    let project = tx.project();
    let stored: Vec<(EdgeId, DVec2, DVec2)> = project
        .panel(panel)
        .map(|p| p.contour.clone())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| {
            let line = project.edge_polyline(e)?;
            Some((e, *line.first()?, *line.last()?))
        })
        .collect();
    let mut from = v(piece.start) + shift;
    piece
        .segments
        .iter()
        .filter_map(|s| {
            let to = match s {
                SegmentSpec::Line { to } | SegmentSpec::Cubic { to, .. } => v(*to) + shift,
            };
            let found = stored.iter().find_map(|(e, a, b)| {
                if a.distance(from) < SAME_MM && b.distance(to) < SAME_MM {
                    Some((*e, false))
                } else if a.distance(to) < SAME_MM && b.distance(from) < SAME_MM {
                    Some((*e, true))
                } else {
                    None
                }
            });
            from = to;
            found
        })
        .collect()
}

/// The edges of a seam side, in their order around the piece, and
/// whether they run against the order given.
fn seam_side(
    field: &'static str,
    edges_of: &[Vec<(EdgeId, bool)>],
    side: ImportSeamSide,
) -> Result<(Vec<EdgeId>, bool), CommandError> {
    let piece = edges_of
        .get(side.piece)
        .ok_or_else(|| CommandError::invalid(field, Invalid::Range(0.0, edges_of.len() as f64)))?;
    let run = side
        .first
        .checked_add(side.count)
        .and_then(|end| piece.get(side.first..end))
        .filter(|r| !r.is_empty())
        .ok_or_else(|| CommandError::invalid(field, Invalid::Range(0.0, piece.len() as f64)))?;
    let flipped = run.first().is_some_and(|(_, f)| *f);
    let mut edges: Vec<EdgeId> = run.iter().map(|(e, _)| *e).collect();
    if flipped {
        edges.reverse();
    }
    Ok((edges, flipped))
}

/// The shift that puts the imported pieces to the right of the existing
/// ones, bottoms aligned; none on an empty board.
fn beside_existing(tx: &Transaction<'_>, pieces: &[PieceSpec]) -> DVec2 {
    let project = tx.project();
    let right = project
        .panels()
        .keys()
        .filter_map(|id| project.panel_bounding_box(*id))
        .map(|b| b.max.x)
        .fold(f64::NEG_INFINITY, f64::max);
    if !right.is_finite() {
        return DVec2::ZERO;
    }
    let points = pieces.iter().flat_map(|p| {
        std::iter::once(p.start).chain(p.segments.iter().flat_map(|s| match s {
            SegmentSpec::Line { to } => vec![*to],
            SegmentSpec::Cubic { c1, c2, to } => vec![*c1, *c2, *to],
        }))
    });
    let (min_x, min_y) = points
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .fold((f64::INFINITY, f64::INFINITY), |(x, y), p| {
            (x.min(p[0]), y.min(p[1]))
        });
    let bottom = project
        .panels()
        .keys()
        .filter_map(|id| project.panel_bounding_box(*id))
        .map(|b| b.min.y)
        .fold(f64::INFINITY, f64::min);
    if !(min_x.is_finite() && min_y.is_finite() && bottom.is_finite()) {
        return DVec2::ZERO;
    }
    DVec2::new(right + GAP_MM - min_x, bottom - min_y)
}

/// A notch at the outline point nearest to `p`, if it is close enough.
fn notch_on(tx: &Transaction<'_>, panel: PanelId, p: DVec2) -> Option<NotchAdd> {
    let project = tx.project();
    let edge = project.edge_near(panel, p, NOTCH_REACH_MM)?;
    let line = project.edge_polyline(edge)?;
    // Arc length to the nearest point of the flattened edge.
    let mut walked = 0.0;
    let mut best = (f64::INFINITY, 0.0);
    for w in line.windows(2) {
        let ab = w[1] - w[0];
        let len = ab.length();
        let t = if len > 0.0 {
            ((p - w[0]).dot(ab) / (len * len)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = (w[0] + ab * t).distance(p);
        if d < best.0 {
            best = (d, walked + t * len);
        }
        walked += len;
    }
    Some(NotchAdd {
        edge,
        offset_mm: best.1,
    })
}
