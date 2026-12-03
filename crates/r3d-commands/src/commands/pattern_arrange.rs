//! Laying the pieces out on the board ("Arrange", spec 01).
//!
//! The pieces go in rows, tallest first ([`shelf_pack`], the layout the
//! PDF export prints), the row width chosen so the layout fits the
//! smallest rectangle of the chosen shape. Moving a piece on the board
//! does not change the drape, so this only tidies the board.

use std::collections::BTreeMap;

use r3d_core::{PanelId, Project, Transaction};
use r3d_geom::{Aabb, DVec2, Mirror};
use r3d_io::drawing::{cut_boxes, shelf_pack};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::PanelTranslate;
use crate::error::{CommandError, Invalid, finite, non_negative};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// Space between two pieces when none is given (mm).
const DEFAULT_GAP_MM: f64 = 20.0;
/// The narrowest and widest shapes accepted (width / height).
const MIN_ASPECT: f64 = 0.1;
const MAX_ASPECT: f64 = 10.0;
/// Moves shorter than this are left out (mm).
const STILL_MM: f64 = 1e-9;

/// The shape the pieces are laid out in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoardShape {
    Square,
    A4Portrait,
    A4Landscape,
    /// A rectangle this many times wider than tall (a window's shape).
    Aspect(f64),
}

impl BoardShape {
    /// Width over height.
    fn aspect(self) -> f64 {
        match self {
            BoardShape::Square => 1.0,
            BoardShape::A4Portrait => 210.0 / 297.0,
            BoardShape::A4Landscape => 297.0 / 210.0,
            BoardShape::Aspect(a) => a,
        }
    }
}

/// Lay every piece out on the board in rows, in a shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PatternArrange {
    pub shape: BoardShape,
    /// Space between two pieces (mm). Default 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_mm: Option<f64>,
}

impl Described for PatternArrange {
    const SUMMARY: &'static str = "Lay every piece out on the board without overlap, in rows (tallest first), as tight as possible within a shape: \"square\", \"a4_portrait\", \"a4_landscape\" or {\"aspect\": width/height} (0.1 to 10, e.g. a window's shape). Pieces keep their orientation, gap_mm apart (default 20, measured on their cutting lines); the layout's top-left corner stays where the pieces' was. Only their place on the board changes, not the drape.";
}

impl CommandSpec for PatternArrange {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let aspect = self.shape.aspect();
        finite("shape", &[aspect])?;
        if !(MIN_ASPECT..=MAX_ASPECT).contains(&aspect) {
            return Err(CommandError::invalid(
                "shape",
                Invalid::Range(MIN_ASPECT, MAX_ASPECT),
            ));
        }
        let gap = self.gap_mm.unwrap_or(DEFAULT_GAP_MM);
        finite("gap_mm", &[gap])?;
        non_negative("gap_mm", gap)?;

        let boxes = cut_boxes(tx.project());
        let Some(all) = union(boxes.iter().map(|(_, b)| *b)) else {
            return Ok(CommandOutput::default());
        };
        // The layout's top-left corner where the pieces' was.
        let corner = DVec2::new(all.min.x, all.max.y);
        let moves: BTreeMap<PanelId, DVec2> = best_layout(&boxes, aspect, gap)
            .into_iter()
            .map(|(id, by)| (id, by + corner))
            .collect();
        for (id, by) in &moves {
            // A linked copy follows its source's move, mirrored, when the
            // copies are synced: only the rest is its own.
            let by = *by - inherited(tx.project(), *id, &moves);
            if by.length() > STILL_MM {
                PanelTranslate {
                    panel: *id,
                    delta: [by.x, by.y],
                }
                .apply(tx)?;
            }
        }
        Ok(CommandOutput::default())
    }
}

/// The move a linked mirror copy gets from its source's, given every
/// piece's move.
fn inherited(p: &Project, id: PanelId, moves: &BTreeMap<PanelId, DVec2>) -> DVec2 {
    let Some(link) = p.panel(id).and_then(|pn| pn.mirror_of.as_ref()) else {
        return DVec2::ZERO;
    };
    let by = moves.get(&link.source).copied().unwrap_or(DVec2::ZERO);
    Mirror::new(link.origin, link.dir).map_or(DVec2::ZERO, |m| m.apply(by) - m.apply(DVec2::ZERO))
}

fn union(boxes: impl Iterator<Item = Aabb>) -> Option<Aabb> {
    boxes.reduce(|a, b| Aabb {
        min: a.min.min(b.min),
        max: a.max.max(b.max),
    })
}

/// The rows of `boxes` that fit the smallest rectangle `aspect` times
/// wider than tall: each box's move, the layout's top-left corner at the
/// origin. Every row width that changes the rows is tried (a run of
/// boxes in packing order, side by side); ties go to the smaller layout,
/// then the narrower.
fn best_layout(boxes: &[(PanelId, Aabb)], aspect: f64, gap: f64) -> BTreeMap<PanelId, DVec2> {
    // The packing order: tallest first, ties by ID (as shelf_pack).
    let mut order: Vec<&(PanelId, Aabb)> = boxes.iter().collect();
    order.sort_by(|a, b| {
        let h = |b: &Aabb| b.max.y - b.min.y;
        h(&b.1).total_cmp(&h(&a.1)).then(a.0.cmp(&b.0))
    });
    let widths: Vec<f64> = order.iter().map(|(_, b)| b.max.x - b.min.x).collect();
    let widest = widths.iter().copied().fold(0.0_f64, f64::max);
    let mut candidates = Vec::new();
    for start in 0..widths.len() {
        let mut run = -gap;
        for w in widths.iter().skip(start) {
            run += w + gap;
            if run >= widest {
                candidates.push(run);
            }
        }
    }
    candidates.push(widest);
    candidates.sort_by(f64::total_cmp);
    candidates.dedup_by(|a, b| (*a - *b).abs() < STILL_MM);

    // The shape's area, then the layout's, then its width.
    type Score = (f64, f64, f64);
    let mut best: Option<(Score, BTreeMap<PanelId, DVec2>)> = None;
    for w in candidates {
        // A hair over the run's width, so the run fits despite rounding.
        let moves = shelf_pack(boxes, w + 1e-6, gap);
        let placed = boxes.iter().map(|(id, b)| {
            let by = moves.get(id).copied().unwrap_or(DVec2::ZERO);
            Aabb {
                min: b.min + by,
                max: b.max + by,
            }
        });
        let Some(all) = union(placed) else {
            continue;
        };
        let size = all.max - all.min;
        // The smallest rectangle of the shape around the layout.
        let shape_w = size.x.max(size.y * aspect);
        let score = (shape_w * shape_w / aspect, size.x * size.y, size.x);
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, moves));
        }
    }
    best.map(|(_, m)| m).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(sizes: &[(f64, f64)]) -> Vec<(PanelId, Aabb)> {
        sizes
            .iter()
            .enumerate()
            .map(|(i, (w, h))| {
                let at = DVec2::new(i as f64 * 1000.0, 0.0);
                (
                    format!("panel:{}", i + 1).parse().unwrap(),
                    Aabb {
                        min: at,
                        max: at + DVec2::new(*w, *h),
                    },
                )
            })
            .collect()
    }

    fn extent(boxes: &[(PanelId, Aabb)], moves: &BTreeMap<PanelId, DVec2>) -> DVec2 {
        let all = union(boxes.iter().map(|(id, b)| {
            let by = moves.get(id).copied().unwrap_or(DVec2::ZERO);
            Aabb {
                min: b.min + by,
                max: b.max + by,
            }
        }));
        all.map_or(DVec2::ZERO, |a| a.max - a.min)
    }

    #[test]
    fn four_equal_squares_make_a_square_or_a_row() {
        let b = boxes(&[(100.0, 100.0); 4]);
        let square = extent(&b, &best_layout(&b, 1.0, 0.0));
        assert!((square - DVec2::splat(200.0)).length() < 1e-6, "{square}");
        let wide = extent(&b, &best_layout(&b, 4.0, 0.0));
        assert!((wide - DVec2::new(400.0, 100.0)).length() < 1e-6, "{wide}");
        let tall = extent(&b, &best_layout(&b, 0.25, 0.0));
        assert!((tall - DVec2::new(100.0, 400.0)).length() < 1e-6, "{tall}");
    }

    #[test]
    fn a_portrait_page_stacks_wide_pieces() {
        let b = boxes(&[(300.0, 100.0); 3]);
        let portrait = extent(&b, &best_layout(&b, 210.0 / 297.0, 10.0));
        assert!(
            (portrait - DVec2::new(300.0, 320.0)).length() < 1e-6,
            "{portrait}"
        );
    }
}
