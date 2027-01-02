//! PDF export at 1:1 scale: one large page (plotter) or tiled pages
//! (home printing) with overlap, page labels and assembly guides.

use std::collections::BTreeMap;

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use r3d_core::{PanelId, Project};
use r3d_geom::{Aabb, DVec2, polygon};

use crate::drawing::{
    Drawing, Stroke, TEST_SQUARE_MM, approx_text_width, arranged_drawing, shelf_pack,
};

const PT_PER_MM: f64 = 72.0 / 25.4;
/// Unprintable border kept on every tiled page (mm).
pub const PAGE_MARGIN_MM: f64 = 10.0;
/// Overlap between neighbouring tiles, used to align the pages (mm).
pub const TILE_OVERLAP_MM: f64 = 10.0;
const FONT: Name<'static> = Name(b"F1");
/// The pattern, drawn once and shown by every page.
const PATTERN: Name<'static> = Name(b"P1");

/// The most pages a pattern is printed on: a mistake in its size beyond
/// that, and a file that would fill the memory.
pub const MAX_PAGES: usize = 2000;
/// The largest grid of tiles looked at, blank ones included.
const MAX_TILES: usize = 10 * MAX_PAGES;

/// A pattern too large to print ([`MAX_PAGES`]).
#[derive(Debug, thiserror::Error)]
#[error("more than {MAX_PAGES} pages")]
pub struct TooManyPages;

/// Output page layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    Letter,
    /// One page as large as the pattern (plotters, print shops).
    Single,
}

impl Paper {
    /// Portrait page size in mm (`None` for `Single`).
    fn size_mm(self) -> Option<DVec2> {
        match self {
            Paper::A4 => Some(DVec2::new(210.0, 297.0)),
            Paper::Letter => Some(DVec2::new(215.9, 279.4)),
            Paper::Single => None,
        }
    }
}

/// One page: the board window it shows and its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// Bottom-left corner of the window, in board mm.
    pub origin: DVec2,
    pub label: String,
}

/// Gap between pieces laid out for print (mm).
const PRINT_GAP_MM: f64 = 15.0;
/// Room the test square, the title and a nest's legend take above the
/// pieces (mm): the square, the legend beside it, the margins.
const HEADER_MM: DVec2 = DVec2::new(TEST_SQUARE_MM + 80.0, TEST_SQUARE_MM + 30.0);
/// A single page is laid out for the usual plotter roll, 36 in (914 mm)
/// wide, or as wide as the widest piece.
const ROLL_MM: f64 = 914.0;

/// A tiled paper's printable window and the step from one tile to the next.
fn grid(paper: Paper) -> Option<(DVec2, DVec2, DVec2)> {
    let page = paper.size_mm()?;
    let window = page - DVec2::splat(2.0 * PAGE_MARGIN_MM);
    Some((page, window, window - DVec2::splat(TILE_OVERLAP_MM)))
}

/// How many tiles of `step` (each `window` wide) cover `total`.
fn tile_count(total: f64, window: f64, step: f64) -> usize {
    if total <= window {
        1
    } else {
        ((total - window) / step).ceil() as usize + 1
    }
}

/// How many columns and rows of tiles cover `size`; `None` past
/// [`MAX_TILES`].
fn tile_counts(size: DVec2, window: DVec2, step: DVec2) -> Option<(usize, usize)> {
    let cols = tile_count(size.x, window.x, step.x);
    let rows = tile_count(size.y, window.y, step.y);
    (cols.saturating_mul(rows) <= MAX_TILES).then_some((cols, rows))
}

/// Page size and windows for a drawing: every tile of the grid over its
/// bounds, blank or not. Tiles go left to right, top to bottom; rows are
/// lettered and columns numbered (`A1`, `A2`, … `B1`).
pub fn layout(d: &Drawing, paper: Paper) -> (DVec2, DVec2, Vec<Tile>) {
    let size = d.bounds.max - d.bounds.min;
    let Some((page, window, step)) = grid(paper) else {
        let page = size + DVec2::splat(2.0 * PAGE_MARGIN_MM);
        let tile = Tile {
            origin: d.bounds.min,
            label: "A1".into(),
        };
        return (page, size, vec![tile]);
    };
    let cols = tile_count(size.x, window.x, step.x);
    let rows = tile_count(size.y, window.y, step.y);
    let mut tiles = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let top = d.bounds.max.y - r as f64 * step.y;
            tiles.push(Tile {
                origin: DVec2::new(d.bounds.min.x + c as f64 * step.x, top - window.y),
                label: format!("{}{}", row_letter(r), c + 1),
            });
        }
    }
    (page, window, tiles)
}

/// The tiles of [`layout`] that something is drawn on or that lie inside
/// a piece: the blank ones around the pieces are not printed. Labels stay
/// those of the grid, so the pages still assemble.
pub fn printed(d: &Drawing, paper: Paper) -> (DVec2, DVec2, Vec<Tile>) {
    let (page, window, tiles) = layout(d, paper);
    let Some((_, _, step)) = grid(paper) else {
        return (page, window, tiles);
    };
    let cols = tile_count(d.bounds.max.x - d.bounds.min.x, window.x, step.x);
    let drawn = drawn_on(d, &tiles, cols, window, step);
    let pieces: Vec<&[DVec2]> = d
        .lines
        .iter()
        .filter(|l| l.closed && matches!(l.stroke, Stroke::Cut | Stroke::Size(_)))
        .map(|l| l.points.as_slice())
        .collect();
    // A tile overlaps the one on its left: without a line on either, both
    // are inside a piece or neither is.
    let mut left = None;
    let mut kept = Vec::new();
    for (i, (tile, drawn)) in tiles.into_iter().zip(drawn).enumerate() {
        if i % cols == 0 {
            left = None;
        }
        let keep = if drawn {
            left = None;
            true
        } else {
            let middle = tile.origin + window * 0.5;
            *left.get_or_insert_with(|| pieces.iter().any(|p| polygon::contains(p, middle)))
        };
        if keep {
            kept.push(tile);
        }
    }
    (page, window, kept)
}

/// Whether a line of `d` passes through each of `tiles`, `cols` to a row.
fn drawn_on(d: &Drawing, tiles: &[Tile], cols: usize, window: DVec2, step: DVec2) -> Vec<bool> {
    let mut drawn = vec![false; tiles.len()];
    let rows = tiles.len() / cols.max(1);
    // The tiles that reach from `from` to `to`, distances from the edge the
    // tiles start at.
    let reach = |from: f64, to: f64, window: f64, step: f64, count: usize| {
        let first = ((from - window) / step).floor().max(0.0) as usize;
        let last = (to / step).ceil().max(0.0) as usize;
        first..last.saturating_add(1).min(count)
    };
    let corner = DVec2::new(d.bounds.min.x, d.bounds.max.y);
    for line in &d.lines {
        let n = line.points.len();
        let segments = if line.closed || n == 1 {
            n
        } else {
            n.saturating_sub(1)
        };
        for (i, &a) in line.points.iter().enumerate().take(segments) {
            let b = line
                .points
                .get(i + 1)
                .or(line.points.first())
                .copied()
                .unwrap_or(a);
            let (min, max) = (a.min(b), a.max(b));
            let across = reach(min.x - corner.x, max.x - corner.x, window.x, step.x, cols);
            for r in reach(corner.y - max.y, corner.y - min.y, window.y, step.y, rows) {
                for c in across.clone() {
                    let at = r * cols + c;
                    let (Some(drawn), Some(tile)) = (drawn.get_mut(at), tiles.get(at)) else {
                        continue;
                    };
                    *drawn = *drawn || segment_meets(a, b, &shown(tile, window));
                }
            }
        }
    }
    drawn
}

/// The part of the board `tile` shows.
fn shown(tile: &Tile, window: DVec2) -> Aabb {
    Aabb {
        min: tile.origin,
        max: tile.origin + window,
    }
}

/// Whether segment `a`–`b` passes through rectangle `r` (Liang–Barsky clip).
fn segment_meets(a: DVec2, b: DVec2, r: &Aabb) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-d.x, a.x - r.min.x),
        (d.x, r.max.x - a.x),
        (-d.y, a.y - r.min.y),
        (d.y, r.max.y - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// The pattern laid out for `paper`, the board left as it is: pieces in
/// rows, the row width that prints the fewest pages on tiles, or one page
/// as wide as a 36 in plotter roll. `sizes` as `graded_drawing` takes
/// them, or `None` for the pattern as drawn.
pub fn print_drawing(project: &Project, sizes: Option<&[usize]>, paper: Paper) -> Drawing {
    arranged_drawing(project, sizes, &|boxes| best_layout(boxes, paper))
}

/// The moves of the best layout of `boxes` for `paper`.
fn best_layout(boxes: &[(PanelId, Aabb)], paper: Paper) -> BTreeMap<PanelId, DVec2> {
    let widest = boxes
        .iter()
        .map(|(_, b)| b.max.x - b.min.x)
        .fold(0.0_f64, f64::max);
    let candidates: Vec<f64> = match grid(paper) {
        // Rows as wide as 1 to 10 columns of pages (less the margins).
        Some((_, window, step)) => (0..10)
            .map(|c| window.x + c as f64 * step.x - 2.0 * PRINT_GAP_MM)
            .collect(),
        None => vec![ROLL_MM - 2.0 * PRINT_GAP_MM],
    };
    let mut best: Option<((usize, f64), BTreeMap<PanelId, DVec2>)> = None;
    for w in candidates {
        // A row is never narrower than the widest piece.
        let moves = shelf_pack(boxes, w.max(widest), PRINT_GAP_MM);
        let score = cost(boxes, &moves, paper);
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, moves));
        }
    }
    best.map(|(_, m)| m).unwrap_or_default()
}

/// A layout's cost: the tiles its pieces and header touch (then the
/// area), or on one page the sheet's area.
fn cost(boxes: &[(PanelId, Aabb)], moves: &BTreeMap<PanelId, DVec2>, paper: Paper) -> (usize, f64) {
    let mut placed: Vec<Aabb> = boxes
        .iter()
        .map(|(id, b)| {
            let by = moves.get(id).copied().unwrap_or(DVec2::ZERO);
            Aabb {
                min: b.min + by,
                max: b.max + by,
            }
        })
        .collect();
    let Some(all) = placed.iter().copied().reduce(|a, b| Aabb {
        min: a.min.min(b.min),
        max: a.max.max(b.max),
    }) else {
        return (0, 0.0);
    };
    // The test square, title and legend go above the top-left corner.
    let header = Aabb {
        min: DVec2::new(all.min.x, all.max.y),
        max: DVec2::new(all.min.x + HEADER_MM.x, all.max.y + HEADER_MM.y),
    };
    placed.push(header);
    let bounds = Aabb {
        min: all.min - DVec2::splat(PRINT_GAP_MM),
        max: DVec2::new(all.max.x.max(header.max.x), header.max.y) + DVec2::splat(PRINT_GAP_MM),
    };
    let size = bounds.max - bounds.min;
    let area = size.x * size.y;
    let Some((_, window, step)) = grid(paper) else {
        return (1, area);
    };
    let Some((cols, rows)) = tile_counts(size, window, step) else {
        return (usize::MAX, area);
    };
    let mut touched = 0;
    for r in 0..rows {
        for c in 0..cols {
            let top = bounds.max.y - r as f64 * step.y;
            let min = DVec2::new(bounds.min.x + c as f64 * step.x, top - window.y);
            let max = min + window;
            if placed
                .iter()
                .any(|b| b.min.x < max.x && b.max.x > min.x && b.min.y < max.y && b.max.y > min.y)
            {
                touched += 1;
            }
        }
    }
    (touched, area)
}

fn row_letter(r: usize) -> String {
    // A..Z, then AA, AB… (more than enough rows for any garment).
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut n = r;
    let mut s = Vec::new();
    loop {
        s.push(letters[n % 26]);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8_lossy(&s).into_owned()
}

/// Text for the built-in Helvetica (WinAnsi): Latin-1 maps directly, as
/// do the typographic signs WinAnsi adds (’ “ ” … – — € œ); other
/// characters become `?`.
pub(crate) fn win_ansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
            '€' => 0x80,
            '‚' => 0x82,
            '„' => 0x84,
            '…' => 0x85,
            '‰' => 0x89,
            'Š' => 0x8A,
            '‹' => 0x8B,
            'Œ' => 0x8C,
            'Ž' => 0x8E,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '™' => 0x99,
            'š' => 0x9A,
            '›' => 0x9B,
            'œ' => 0x9C,
            'ž' => 0x9E,
            'Ÿ' => 0x9F,
            _ => b'?',
        })
        .collect()
}

/// `unit`: drawing units per millimetre of paper (1 at 1:1).
fn line_style(c: &mut Content, stroke: Stroke, unit: f32) {
    let (width, gray, dash): (f32, f32, &[f32]) = match stroke {
        Stroke::Cut | Stroke::Notch => (0.5, 0.0, &[]),
        Stroke::Sew => (0.3, 0.0, &[4.0, 2.0]),
        Stroke::Internal => (0.3, 0.25, &[6.0, 2.0, 1.0, 2.0]),
        Stroke::Grain => (0.3, 0.25, &[]),
        Stroke::Mark => (0.3, 0.0, &[]),
        Stroke::Size(_) => (0.4, 0.0, &[]),
    };
    c.set_line_width(width * unit);
    if let Stroke::Size(k) = stroke {
        let rgb = Stroke::size_color(k);
        let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
        c.set_stroke_rgb(channel(16), channel(8), channel(0));
    } else {
        c.set_stroke_gray(gray);
    }
    c.set_dash_pattern(dash.iter().map(|d| d * unit), 0.0);
}

/// Draw the drawing in board millimetres (the caller sets the transform).
/// `unit` is how many board millimetres one millimetre of paper shows
/// (1 at 1:1): lines keep their printed width at any scale, and labels
/// are at least `min_label_mm` tall on paper.
pub(crate) fn draw(c: &mut Content, d: &Drawing, unit: f32, min_label_mm: f64) {
    for line in &d.lines {
        let Some((first, rest)) = line.points.split_first() else {
            continue;
        };
        line_style(c, line.stroke, unit);
        c.move_to(first.x as f32, first.y as f32);
        for p in rest {
            c.line_to(p.x as f32, p.y as f32);
        }
        if line.closed {
            c.close_path();
        }
        c.stroke();
    }
    c.set_fill_gray(0.0);
    for label in &d.labels {
        let bytes = win_ansi(&label.text);
        let size = label.size_mm.max(min_label_mm * f64::from(unit));
        let width = approx_text_width(&label.text, size);
        c.begin_text();
        c.set_font(FONT, size as f32);
        c.next_line(
            (label.pos.x - width / 2.0) as f32,
            (label.pos.y - size * 0.35) as f32,
        );
        c.show(Str(&bytes));
        c.end_text();
    }
}

/// Render the drawing as a PDF document.
pub fn to_pdf(d: &Drawing, paper: Paper) -> Result<Vec<u8>, TooManyPages> {
    if let Some((_, window, step)) = grid(paper)
        && tile_counts(d.bounds.max - d.bounds.min, window, step).is_none()
    {
        return Err(TooManyPages);
    }
    let (page_mm, window, tiles) = printed(d, paper);
    if tiles.len() > MAX_PAGES {
        return Err(TooManyPages);
    }
    let k = PT_PER_MM as f32;
    let m = PAGE_MARGIN_MM;
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let font = Ref::new(3);
    let pattern = Ref::new(4);
    let page_ids: Vec<Ref> = (0..tiles.len())
        .map(|i| Ref::new(5 + 2 * i as i32))
        .collect();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(page_ids.iter().copied())
        .count(tiles.len() as i32);
    pdf.type1_font(font)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    // Every page draws the whole pattern, shifted to its tile: that is what
    // puts a tiled pattern back together when it is imported.
    let mut whole = Content::new();
    draw(&mut whole, d, 1.0, 0.0);
    let whole = whole.finish();
    let mut form = pdf.form_xobject(pattern, &whole);
    // All a tile can show.
    let (min, max) = (d.bounds.min - window, d.bounds.max + window);
    form.bbox(Rect::new(
        min.x as f32,
        min.y as f32,
        max.x as f32,
        max.y as f32,
    ));
    form.resources().fonts().pair(FONT, font);
    form.finish();

    for (i, tile) in tiles.iter().enumerate() {
        let page_id = page_ids[i];
        let content_id = Ref::new(page_id.get() + 1);
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(
            0.0,
            0.0,
            (page_mm.x * PT_PER_MM) as f32,
            (page_mm.y * PT_PER_MM) as f32,
        ));
        page.parent(tree);
        page.contents(content_id);
        let mut resources = page.resources();
        resources.fonts().pair(FONT, font);
        resources.x_objects().pair(PATTERN, pattern);
        resources.finish();
        page.finish();

        let mut c = Content::new();
        // Page decorations in page millimetres.
        c.save_state();
        c.transform([k, 0.0, 0.0, k, 0.0, 0.0]);
        if paper != Paper::Single {
            c.set_line_width(0.2);
            c.set_stroke_gray(0.6);
            c.set_dash_pattern([2.0, 2.0], 0.0);
            // Overlap guides: align these with the neighbouring page.
            let (x0, y0, x1, y1) = (m, m, m + window.x, m + window.y);
            let o = TILE_OVERLAP_MM;
            for (ax, ay, bx, by) in [
                (x0 + o, y0, x0 + o, y1),
                (x1 - o, y0, x1 - o, y1),
                (x0, y0 + o, x1, y0 + o),
                (x0, y1 - o, x1, y1 - o),
            ] {
                c.move_to(ax as f32, ay as f32);
                c.line_to(bx as f32, by as f32);
            }
            c.stroke();
            c.set_dash_pattern([], 0.0);
            c.rect(x0 as f32, y0 as f32, window.x as f32, window.y as f32);
            c.stroke();
            let label = format!("{}  ({}/{})", tile.label, i + 1, tiles.len());
            c.set_fill_gray(0.3);
            c.begin_text();
            c.set_font(FONT, 4.0);
            c.next_line(m as f32, (m + window.y + 3.0) as f32);
            c.show(Str(&win_ansi(&label)));
            c.end_text();
        }
        c.restore_state();

        // Pattern, clipped to the window, in board millimetres.
        c.save_state();
        c.transform([
            k,
            0.0,
            0.0,
            k,
            (k as f64 * (m - tile.origin.x)) as f32,
            (k as f64 * (m - tile.origin.y)) as f32,
        ]);
        c.rect(
            tile.origin.x as f32,
            tile.origin.y as f32,
            window.x as f32,
            window.y as f32,
        );
        c.clip_nonzero();
        c.end_path();
        c.x_object(PATTERN);
        c.restore_state();
        pdf.stream(content_id, &c.finish());
    }
    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_letters() {
        assert_eq!(row_letter(0), "A");
        assert_eq!(row_letter(25), "Z");
        assert_eq!(row_letter(26), "AA");
    }

    #[test]
    fn win_ansi_keeps_latin1() {
        assert_eq!(win_ansi("Dos é"), b"Dos \xe9".to_vec());
        assert_eq!(win_ansi("l’œil…"), b"l\x92\x9cil\x85".to_vec());
        assert_eq!(win_ansi("袖"), b"?".to_vec());
    }
}
