#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_core::{Edge, EdgeCurve, Notch, Panel, Point, Project, Transaction};
use r3d_geom::DVec2;
use r3d_io::drawing::{Stroke, TEST_SQUARE_MM, pattern_drawing, shelf_pack};
use r3d_io::pdf::{Paper, layout, print_drawing, printed, to_pdf};
use r3d_io::svg::to_svg;

/// One rectangular panel `w × h` with a seam allowance and a notch.
fn project(w: f64, h: f64, allowance: f64) -> Project {
    let mut p = Project::new("Test");
    let mut tx = Transaction::begin(&mut p);
    let garment = tx.project().default_garment().unwrap();
    let panel = tx.new_panel_id();
    let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let pts: Vec<_> = corners
        .iter()
        .map(|&(x, y)| {
            let id = tx.new_point_id();
            tx.put_point(id, Point::new(panel, DVec2::new(x, y)));
            id
        })
        .collect();
    let contour: Vec<_> = (0..4)
        .map(|i| {
            let id = tx.new_edge_id();
            tx.put_edge(
                id,
                Edge::new(panel, pts[i], pts[(i + 1) % 4], EdgeCurve::Line),
            );
            id
        })
        .collect();
    let notch = tx.new_notch_id();
    tx.put_notch(
        notch,
        Notch {
            edge: contour[0],
            offset_mm: w / 2.0,
        },
    );
    tx.put_panel(
        panel,
        Panel {
            name: "Front & <back>".into(),
            garment,
            cloth: None,
            tier: 0,
            contour,
            grain_angle_deg: 90.0,
            seam_allowance_mm: allowance,
            mirror_of: None,
            placement: None,
            symmetry: None,
            holes: Vec::new(),
            print: Default::default(),
            template_piece: None,
            facing: None,
            lapel: None,
        },
    );
    tx.commit();
    p
}

#[test]
fn drawing_has_cut_sew_notch_grain_and_test_square() {
    let d = pattern_drawing(&project(400.0, 600.0, 10.0));
    let count = |s| d.lines.iter().filter(|l| l.stroke == s).count();
    assert_eq!(count(Stroke::Cut), 1);
    assert_eq!(count(Stroke::Sew), 1);
    assert_eq!(count(Stroke::Notch), 1);
    assert!(count(Stroke::Grain) >= 1);
    let square = d.lines.iter().find(|l| l.stroke == Stroke::Mark).unwrap();
    assert!((square.points[1].x - square.points[0].x - TEST_SQUARE_MM).abs() < 1e-9);
    // The cutting line is the sewing line grown by the allowance.
    let cut = d.lines.iter().find(|l| l.stroke == Stroke::Cut).unwrap();
    let area = r3d_geom::polygon::signed_area(&cut.points);
    assert!((area - 420.0 * 620.0).abs() < 1e-6);
    // The notch is cut inward from the cutting line, at mid-width.
    let notch = d.lines.iter().find(|l| l.stroke == Stroke::Notch).unwrap();
    assert_eq!(notch.points[0], DVec2::new(200.0, -10.0));
}

#[test]
fn svg_is_one_to_one_and_escapes_text() {
    let d = pattern_drawing(&project(400.0, 600.0, 0.0));
    let svg = to_svg(&d);
    let size = d.bounds.max - d.bounds.min;
    assert!(svg.contains(&format!(r#"width="{:.3}mm""#, size.x)));
    assert!(svg.contains(&format!(r#"viewBox="0 0 {:.3} {:.3}""#, size.x, size.y)));
    assert!(svg.contains("Front &amp; &lt;back&gt;"));
    assert!(svg.contains(">100 mm<"));
}

#[test]
fn tiles_cover_the_drawing_with_overlap() {
    let d = pattern_drawing(&project(1000.0, 700.0, 10.0));
    let (page, window, tiles) = layout(&d, Paper::A4);
    assert_eq!(page, DVec2::new(210.0, 297.0));
    let size = d.bounds.max - d.bounds.min;
    let right = tiles
        .iter()
        .map(|t| t.origin.x + window.x)
        .fold(f64::MIN, f64::max);
    let bottom = tiles.iter().map(|t| t.origin.y).fold(f64::MAX, f64::min);
    assert!(
        right >= d.bounds.max.x && bottom <= d.bounds.min.y,
        "tiles do not cover"
    );
    assert!(tiles.len() >= ((size.x / window.x).ceil() * (size.y / window.y).ceil()) as usize);
    assert_eq!(tiles[0].label, "A1");
    // Top-left tile contains the test square (placed above the panels).
    assert!(tiles[0].origin.y + window.y >= d.bounds.max.y);

    let (_, _, single) = layout(&d, Paper::Single);
    assert_eq!(single.len(), 1);
}

#[test]
fn pdf_has_one_page_per_tile() {
    let d = pattern_drawing(&project(1000.0, 700.0, 10.0));
    let (_, _, tiles) = layout(&d, Paper::A4);
    let bytes = to_pdf(&d, Paper::A4).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(
        text.matches("/Type /Page\n").count() + text.matches("/Type /Page ").count(),
        tiles.len()
    );
    // A4 = 210 × 297 mm = 595.28 × 841.89 pt.
    let media: Vec<f64> = text
        .split("/MediaBox [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap()
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(
        (media[2] - 595.28).abs() < 0.01 && (media[3] - 841.89).abs() < 0.01,
        "{media:?}"
    );
}

/// Two copies of `project`'s panel, the second moved `by` on the board.
fn two_pieces(w: f64, h: f64, by: DVec2) -> Project {
    let mut p = project(w, h, 10.0);
    let first = *p.panels().keys().next().unwrap();
    let mut tx = Transaction::begin(&mut p);
    let panel = tx.new_panel_id();
    let src = tx.project().panel(first).unwrap().clone();
    let mut contour = Vec::new();
    let pts: Vec<_> = src
        .contour
        .iter()
        .map(|e| {
            let start = tx.project().edge(*e).unwrap().start;
            let pos = tx.project().point(start).unwrap().pos + by;
            let id = tx.new_point_id();
            tx.put_point(id, Point::new(panel, pos));
            id
        })
        .collect();
    for i in 0..pts.len() {
        let id = tx.new_edge_id();
        tx.put_edge(
            id,
            Edge::new(panel, pts[i], pts[(i + 1) % pts.len()], EdgeCurve::Line),
        );
        contour.push(id);
    }
    tx.put_panel(panel, Panel { contour, ..src });
    tx.commit();
    p
}

#[test]
fn blank_tiles_around_the_pieces_are_not_printed() {
    // Two small pieces 3 m apart: the grid between them is blank.
    let p = two_pieces(150.0, 200.0, DVec2::new(3000.0, 0.0));
    let d = pattern_drawing(&p);
    let (_, _, all) = layout(&d, Paper::A4);
    let (_, _, kept) = printed(&d, Paper::A4);
    assert!(
        kept.len() < all.len() / 2,
        "{} of {} printed",
        kept.len(),
        all.len()
    );
    // The first page keeps the test square; labels stay the grid's.
    assert_eq!(kept[0].label, "A1");
    let bytes = to_pdf(&d, Paper::A4).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(
        text.matches("/Type /Page\n").count() + text.matches("/Type /Page ").count(),
        kept.len()
    );
    // Inside a large piece, a page with no line on it is still printed.
    let big = pattern_drawing(&project(1000.0, 1000.0, 10.0));
    assert_eq!(
        printed(&big, Paper::A4).2.len(),
        layout(&big, Paper::A4).2.len()
    );
}

#[test]
fn a_piece_too_large_to_print_is_refused_at_once() {
    let huge = project(190_000.0, 190_000.0, 10.0);
    let d = print_drawing(&huge, None, Paper::A4);
    assert!(to_pdf(&d, Paper::A4).is_err());
}

#[test]
fn the_pattern_is_written_once_and_shown_on_every_page() {
    let d = pattern_drawing(&project(1000.0, 700.0, 10.0));
    let bytes = to_pdf(&d, Paper::A4).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let pages = printed(&d, Paper::A4).2.len();
    assert!(pages > 10);
    assert_eq!(text.matches("/P1 Do").count(), pages);
    assert_eq!(text.matches("(100 mm)").count(), 1);
}

#[test]
fn print_layout_packs_the_pieces_without_overlap_and_prints_fewer_pages() {
    let p = two_pieces(150.0, 200.0, DVec2::new(3000.0, 0.0));
    let board = pattern_drawing(&p);
    let packed = print_drawing(&p, None, Paper::A4);
    assert!(printed(&packed, Paper::A4).2.len() < printed(&board, Paper::A4).2.len());
    // The two cutting lines do not overlap.
    let cuts: Vec<_> = packed
        .lines
        .iter()
        .filter(|l| l.stroke == Stroke::Cut)
        .map(|l| r3d_geom::polygon::bounding_box(&l.points).unwrap())
        .collect();
    assert_eq!(cuts.len(), 2);
    let (a, b) = (cuts[0], cuts[1]);
    assert!(a.max.x <= b.min.x || b.max.x <= a.min.x || a.max.y <= b.min.y || b.max.y <= a.min.y);
    // The board is left as it is.
    assert_eq!(pattern_drawing(&p), board);
    // One page: the pieces fit a 36 in roll.
    let single = print_drawing(&p, None, Paper::Single);
    assert!(single.bounds.max.x - single.bounds.min.x <= 914.0 + 50.0);
}

#[test]
fn shelf_pack_keeps_rows_within_the_width() {
    let b = |w: f64, h: f64| r3d_geom::Aabb {
        min: DVec2::ZERO,
        max: DVec2::new(w, h),
    };
    let p = two_pieces(10.0, 10.0, DVec2::ZERO);
    let ids: Vec<_> = p.panels().keys().copied().collect();
    let moves = shelf_pack(
        &[(ids[0], b(300.0, 100.0)), (ids[1], b(300.0, 200.0))],
        500.0,
        10.0,
    );
    // The taller first, top-left; the other in the next row, below it.
    assert_eq!(moves[&ids[1]], DVec2::new(0.0, -200.0));
    assert_eq!(moves[&ids[0]], DVec2::new(0.0, -210.0 - 100.0));
}
