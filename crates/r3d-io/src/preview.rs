//! A picture of a pattern's pieces (spec 41), for a pattern file and the
//! shops that list it. Drawn on the processor, with no graphics card, so
//! the command line and servers write the same picture as the app.

use r3d_core::{Localizable, Message, Project};
use r3d_geom::DVec2;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Transform};

use crate::drawing::{Drawing, Stroke, pieces_drawing};

/// Side of the square picture (px).
pub const PREVIEW_PX: u32 = 1200;
/// White space on each side, as a share of the side.
const MARGIN: f64 = 0.05;
/// Cutting lines and notches.
const INK: u32 = 0x2B2B2B;
/// Sewing lines, internal lines and grainlines.
const SOFT_INK: u32 = 0x767676;
/// How much white the pieces' fill takes over the garment's colour.
const TINT: f64 = 0.7;

#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    #[error("the pattern has no piece to draw")]
    NoPieces,
    #[error("the picture of the pieces could not be written: {detail}")]
    Encode { detail: String },
}

impl Localizable for PreviewError {
    fn message(&self) -> Message {
        match self {
            Self::NoPieces => Message::new("preview.no_pieces", self.to_string()),
            Self::Encode { detail } => {
                Message::new("preview.failed", self.to_string()).arg("detail", detail)
            }
        }
    }
}

/// A PNG of `project`'s pieces in the size they are drawn in, on white,
/// [`PREVIEW_PX`] square: laid out in rows, tallest first, to fill the
/// square whatever their places on the board; each filled with its
/// cloth's colour lightened, its cutting line dark, its sewing line dashed,
/// its internal lines, notches and grainline.
pub fn pieces_png(project: &Project) -> Result<Vec<u8>, PreviewError> {
    let (pieces, colours): (Vec<Drawing>, Vec<u32>) = project
        .panels()
        .keys()
        .map(|id| {
            (
                pieces_drawing(project, &[], Some(&[*id])),
                project.cloth_of(*id).map_or(0, |c| c.rgb()),
            )
        })
        .filter(|(d, _)| d.lines.iter().any(|l| l.closed && l.stroke == Stroke::Cut))
        .unzip();
    let (places, extent) = shelves(&pieces);
    if pieces.is_empty() || extent.min_element() <= 0.0 {
        return Err(PreviewError::NoPieces);
    }
    let side = f64::from(PREVIEW_PX);
    let scale = side * (1.0 - 2.0 * MARGIN) / extent.max_element();
    let offset = (DVec2::splat(side) - extent * scale) / 2.0;

    let mut pixmap = Pixmap::new(PREVIEW_PX, PREVIEW_PX).ok_or_else(|| PreviewError::Encode {
        detail: "no memory for the picture".into(),
    })?;
    pixmap.fill(Color::WHITE);
    for ((d, rgb), place) in pieces.iter().zip(&colours).zip(&places) {
        let fill = paint(tint(*rgb));
        // Board millimetres (y up) to pixels (y down), at its place.
        let to_px = |p: DVec2| {
            (
                (offset.x + (place.x + p.x - d.bounds.min.x) * scale) as f32,
                (offset.y + (place.y + d.bounds.max.y - p.y) * scale) as f32,
            )
        };
        for line in d
            .lines
            .iter()
            .filter(|l| l.closed && l.stroke == Stroke::Cut)
        {
            if let Some(path) = path(&line.points, true, &to_px) {
                pixmap.fill_path(&path, &fill, FillRule::EvenOdd, Transform::identity(), None);
            }
        }
        for line in &d.lines {
            let (color, width, dash) = match line.stroke {
                Stroke::Cut => (INK, 2.5, None),
                Stroke::Sew => (SOFT_INK, 1.25, Some(vec![8.0, 5.0])),
                Stroke::Internal | Stroke::Grain => (SOFT_INK, 1.25, None),
                Stroke::Notch => (INK, 1.5, None),
                // Not in a drawing of the pieces alone.
                Stroke::Mark | Stroke::Size(_) => continue,
            };
            let Some(path) = path(&line.points, line.closed, &to_px) else {
                continue;
            };
            let pen = tiny_skia::Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                dash: dash.and_then(|d| tiny_skia::StrokeDash::new(d, 0.0)),
                ..tiny_skia::Stroke::default()
            };
            pixmap.stroke_path(&path, &paint(color), &pen, Transform::identity(), None);
        }
    }
    pixmap.encode_png().map_err(|e| PreviewError::Encode {
        detail: e.to_string(),
    })
}

/// Where each drawing's top-left corner goes (mm, y down), in rows,
/// tallest first, and the extent of it all: of a few row widths, the one
/// whose layout is the nearest to a square fills the picture best. Each
/// drawing's bounds carry its margin, which spaces them.
fn shelves(pieces: &[Drawing]) -> (Vec<DVec2>, DVec2) {
    const TRIES: usize = 40;
    let widest = pieces.iter().map(|d| size(d).x).fold(0.0, f64::max);
    let total: f64 = pieces.iter().map(|d| size(d).x).sum();
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| {
        let h = |k: &usize| pieces.get(*k).map_or(0.0, |d| size(d).y);
        h(b).total_cmp(&h(a))
    });
    (0..=TRIES)
        .map(|k| widest + (total - widest) * k as f64 / TRIES as f64)
        .map(|row_width| shelves_at(pieces, &order, row_width))
        .min_by(|a, b| a.1.max_element().total_cmp(&b.1.max_element()))
        .unwrap_or_default()
}

fn size(d: &Drawing) -> DVec2 {
    d.bounds.max - d.bounds.min
}

/// The rows of [`shelves`], `row_width` wide at most (or one piece).
fn shelves_at(pieces: &[Drawing], order: &[usize], row_width: f64) -> (Vec<DVec2>, DVec2) {
    let mut places = vec![DVec2::ZERO; pieces.len()];
    let (mut x, mut y, mut row_height, mut width) = (0.0, 0.0, 0.0_f64, 0.0_f64);
    for &k in order {
        let Some(s) = pieces.get(k).map(size) else {
            continue;
        };
        if x > 0.0 && x + s.x > row_width {
            y += row_height;
            x = 0.0;
            row_height = 0.0;
        }
        if let Some(place) = places.get_mut(k) {
            *place = DVec2::new(x, y);
        }
        x += s.x;
        width = width.max(x);
        row_height = row_height.max(s.y);
    }
    (places, DVec2::new(width, y + row_height))
}

/// The width and height of the PNG `bytes` start with, from its header
/// alone; `None` when they are not a PNG.
pub fn png_size(mut bytes: impl std::io::Read) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    // Signature, then the IHDR chunk: length, type, width, height.
    let mut head = [0u8; 24];
    bytes.read_exact(&mut head).ok()?;
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?))
    };
    (head.starts_with(&SIGNATURE) && head.get(12..16) == Some(b"IHDR".as_slice())).then_some(())?;
    Some((word(16)?, word(20)?))
}

/// An opaque, anti-aliased paint of `rgb`.
fn paint(rgb: u32) -> Paint<'static> {
    let [_, r, g, b] = rgb.to_be_bytes();
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, 255);
    paint.anti_alias = true;
    paint
}

/// `rgb` mixed with white ([`TINT`] white).
fn tint(rgb: u32) -> u32 {
    let lighten = |c: u8| (f64::from(c) + (255.0 - f64::from(c)) * TINT).round() as u32;
    let [_, r, g, b] = rgb.to_be_bytes();
    (lighten(r) << 16) | (lighten(g) << 8) | lighten(b)
}

fn path(
    points: &[DVec2],
    closed: bool,
    to_px: &impl Fn(DVec2) -> (f32, f32),
) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    let mut it = points.iter().map(|p| to_px(*p));
    let (x, y) = it.next()?;
    pb.move_to(x, y);
    for (x, y) in it {
        pb.line_to(x, y);
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_without_pieces_has_no_picture() {
        assert!(matches!(
            pieces_png(&Project::new("Empty")),
            Err(PreviewError::NoPieces)
        ));
    }

    #[test]
    fn a_picture_reads_its_size() {
        let png = Pixmap::new(30, 20)
            .and_then(|p| p.encode_png().ok())
            .unwrap();
        assert_eq!(png_size(png.as_slice()), Some((30, 20)));
        assert_eq!(png_size(b"not a png at all, no".as_slice()), None);
    }

    #[test]
    fn the_tint_goes_toward_white() {
        assert_eq!(tint(0x000000), 0xB3B3B3);
        assert_eq!(tint(0xFFFFFF), 0xFFFFFF);
    }
}
