#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::{CommandError, Session, Step};
use r3d_core::Project;
use r3d_geom::{Aabb, DVec2};
use r3d_io::drawing::cut_boxes;
use serde_json::{Value, json};

fn run(s: &mut Session, step: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(step)?)
}

fn ok(s: &mut Session, step: Value) -> Value {
    run(s, step.clone()).unwrap_or_else(|e| panic!("{step}: {e}"))
}

/// Pieces scattered over the board, one of them a linked mirror copy.
fn scattered() -> Session {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 300, "height": 600}),
    );
    let front = out["created"][0].as_str().unwrap().to_owned();
    ok(&mut s, json!({"type": "panel.mirror", "panel": front}));
    for (w, h, at) in [(400, 250, [3000, 900]), (150, 150, [-2000, -1500])] {
        ok(
            &mut s,
            json!({"type": "panel.create_rect", "width": w, "height": h, "origin": at}),
        );
    }
    s
}

fn boxes(s: &Session) -> Vec<Aabb> {
    cut_boxes(s.project()).into_iter().map(|(_, b)| b).collect()
}

fn extent(boxes: &[Aabb]) -> Aabb {
    boxes
        .iter()
        .copied()
        .reduce(|a, b| Aabb {
            min: a.min.min(b.min),
            max: a.max.max(b.max),
        })
        .unwrap()
}

#[test]
fn pieces_are_laid_out_apart_in_the_shape() {
    let mut s = scattered();
    let before = extent(&boxes(&s));
    let sizes: Vec<DVec2> = boxes(&s).iter().map(|b| b.max - b.min).collect();
    ok(
        &mut s,
        json!({"type": "pattern.arrange", "shape": "square"}),
    );
    let after = boxes(&s);

    // The same pieces, moved only, none overlapping (20 mm apart).
    let moved: Vec<DVec2> = after.iter().map(|b| b.max - b.min).collect();
    for (a, b) in sizes.iter().zip(&moved) {
        assert!((*a - *b).length() < 1e-6, "{a} became {b}");
    }
    for (i, a) in after.iter().enumerate() {
        for b in after.iter().skip(i + 1) {
            let apart = a.max.x + 20.0 - 1e-6 <= b.min.x
                || b.max.x + 20.0 - 1e-6 <= a.min.x
                || a.max.y + 20.0 - 1e-6 <= b.min.y
                || b.max.y + 20.0 - 1e-6 <= a.min.y;
            assert!(apart, "{a:?} and {b:?} overlap");
        }
    }
    // Tighter than the scatter, about as tall as wide, from the same
    // top-left corner.
    let all = extent(&after);
    let size = all.max - all.min;
    assert!(size.x < 1000.0 && size.y < 1000.0, "{size}");
    assert!(size.x / size.y < 1.6 && size.y / size.x < 1.6, "{size}");
    let corner = |b: Aabb| DVec2::new(b.min.x, b.max.y);
    assert!((corner(all) - corner(before)).length() < 1e-6);

    // One step: undone and redone at once.
    s.undo().unwrap();
    assert_eq!(extent(&boxes(&s)), before);
    s.redo().unwrap();
    assert_eq!(extent(&boxes(&s)), all);
}

#[test]
fn the_shape_sets_the_rows() {
    let mut s = scattered();
    let widths: f64 = boxes(&s).iter().map(|b| b.max.x - b.min.x).sum();
    ok(
        &mut s,
        json!({"type": "pattern.arrange", "shape": {"aspect": 10}, "gap_mm": 0}),
    );
    let row = extent(&boxes(&s));
    // Every piece side by side.
    assert!(((row.max.x - row.min.x) - widths).abs() < 1e-6, "{row:?}");
    ok(
        &mut s,
        json!({"type": "pattern.arrange", "shape": "a4_portrait"}),
    );
    let page = extent(&boxes(&s));
    assert!(
        page.max.y - page.min.y > page.max.x - page.min.x,
        "{page:?}"
    );
}

#[test]
fn odd_shapes_and_gaps_are_refused() {
    let mut s = scattered();
    for step in [
        json!({"type": "pattern.arrange", "shape": {"aspect": 0}}),
        json!({"type": "pattern.arrange", "shape": {"aspect": 50}}),
        json!({"type": "pattern.arrange", "shape": "square", "gap_mm": -1}),
    ] {
        assert!(run(&mut s, step.clone()).is_err(), "{step}");
    }
}
