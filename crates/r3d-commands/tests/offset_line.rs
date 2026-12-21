#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Lines parallel to an edge (spec 64): straight, curved, trimmed to the
//! outline, and refused when they cannot be.

use r3d_commands::error::CommandError;
use r3d_commands::{Session, Step};
use r3d_core::{EdgeId, InternalLineId, Localizable, Project};
use r3d_geom::DVec2;
use r3d_geom::fit::distance_to_segment;
use serde_json::{Value, json};

fn run(s: &mut Session, step: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(step).unwrap())
}

/// A piece drawn as a path; its edges in order.
fn piece(s: &mut Session, start: [f64; 2], segments: Value) -> Vec<EdgeId> {
    let out = run(
        s,
        json!({"type": "panel.create_path", "start": start, "segments": segments}),
    )
    .unwrap();
    let id = out["created"][0].as_str().unwrap().parse().unwrap();
    s.project().panel(id).unwrap().contour.clone()
}

fn offset(s: &mut Session, edge: EdgeId, by: f64) -> Result<Vec<DVec2>, CommandError> {
    let out = run(
        s,
        json!({"type": "internal_line.offset", "edge": edge.to_string(), "distance_mm": by}),
    )?;
    let line: InternalLineId = out["created"][0].as_str().unwrap().parse().unwrap();
    Ok(s.project().internal_line_polyline(line).unwrap())
}

fn line_to(x: f64, y: f64) -> Value {
    json!({"kind": "line", "to": [x, y]})
}

fn close(a: DVec2, b: [f64; 2]) -> bool {
    a.distance(DVec2::from(b)) < 1e-6
}

/// The edge whose line starts and ends there.
fn edge_between(s: &Session, edges: &[EdgeId], a: [f64; 2], b: [f64; 2]) -> EdgeId {
    *edges
        .iter()
        .find(|e| {
            let line = s.project().edge_polyline(**e).unwrap();
            close(line[0], a) && close(*line.last().unwrap(), b)
        })
        .unwrap()
}

#[test]
fn a_hem_line_runs_from_side_to_side() {
    let mut s = Session::new(Project::new("t"));
    let edges = piece(
        &mut s,
        [0.0, 0.0],
        json!([
            line_to(400.0, 0.0),
            line_to(350.0, 600.0),
            line_to(50.0, 600.0),
            line_to(0.0, 0.0)
        ]),
    );
    let hem = edge_between(&s, &edges, [0.0, 0.0], [400.0, 0.0]);
    let before = s.project().clone();
    let line = offset(&mut s, hem, 60.0).unwrap();
    // Trimmed to the slanted sides: 5 mm in on each, 60 mm up.
    assert_eq!(line.len(), 2);
    assert!(
        close(line[0], [5.0, 60.0]) && close(line[1], [395.0, 60.0]),
        "{line:?}"
    );
    // The top's: extended to the sides, wider there.
    let top = edge_between(&s, &edges, [350.0, 600.0], [50.0, 600.0]);
    let line = offset(&mut s, top, 60.0).unwrap();
    assert!(
        close(line[0], [355.0, 540.0]) && close(line[1], [45.0, 540.0]),
        "{line:?}"
    );
    let after = s.project().clone();
    for _ in 0..2 {
        run(&mut s, json!({"type": "history.undo"})).unwrap();
    }
    assert_eq!(s.project(), &before);
    for _ in 0..2 {
        run(&mut s, json!({"type": "history.redo"})).unwrap();
    }
    assert_eq!(s.project(), &after);
    // Further than the piece goes.
    let err = offset(&mut s, hem, 700.0).unwrap_err();
    assert_eq!(err.message().code, "invalid.outside_piece");
    assert_eq!(s.project(), &after);
}

#[test]
fn a_curved_hem_line_keeps_its_distance() {
    let mut s = Session::new(Project::new("t"));
    let edges = piece(
        &mut s,
        [0.0, 0.0],
        json!([
            {"kind": "cubic", "c1": [130.0, -60.0], "c2": [270.0, -60.0], "to": [400.0, 0.0]},
            line_to(400.0, 600.0), line_to(0.0, 600.0), line_to(0.0, 0.0)
        ]),
    );
    let hem = edge_between(&s, &edges, [0.0, 0.0], [400.0, 0.0]);
    let line = offset(&mut s, hem, 40.0).unwrap();
    assert!(
        line[0].x.abs() < 0.5 && (line.last().unwrap().x - 400.0).abs() < 0.5,
        "{line:?}"
    );
    let edge = s.project().edge_polyline(hem).unwrap();
    for q in line.iter().filter(|q| (30.0..370.0).contains(&q.x)) {
        let d = edge
            .windows(2)
            .map(|w| distance_to_segment(*q, w[0], w[1]))
            .fold(f64::MAX, f64::min);
        assert!((d - 40.0).abs() < 0.5, "{d} mm at {q:?}");
    }
    // A few curves, not a point per millimetre.
    let lines = s.project().internal_lines();
    assert!(lines.values().next().unwrap().segments.len() <= 6);
}

#[test]
fn an_edge_hollowed_too_tightly_and_a_line_that_leaves_the_piece_are_refused() {
    let mut s = Session::new(Project::new("t"));
    // A bump out of the bottom, 60 mm across: no line runs 80 mm inside it.
    let edges = piece(
        &mut s,
        [0.0, 0.0],
        json!([
            line_to(170.0, 0.0),
            {"kind": "cubic", "c1": [170.0, -40.0], "c2": [230.0, -40.0], "to": [230.0, 0.0]},
            line_to(400.0, 0.0), line_to(400.0, 300.0), line_to(0.0, 300.0), line_to(0.0, 0.0)
        ]),
    );
    let bump = edge_between(&s, &edges, [170.0, 0.0], [230.0, 0.0]);
    let err = offset(&mut s, bump, 80.0).unwrap_err();
    assert_eq!(err.message().code, "invalid.offset_too_far");

    // A bite out of the top: the hem's line would run through it.
    let edges = piece(
        &mut s,
        [1000.0, 0.0],
        json!([
            line_to(1400.0, 0.0),
            line_to(1400.0, 300.0),
            line_to(1330.0, 300.0),
            line_to(1330.0, 100.0),
            line_to(1250.0, 100.0),
            line_to(1250.0, 300.0),
            line_to(1000.0, 300.0),
            line_to(1000.0, 0.0)
        ]),
    );
    let hem = edge_between(&s, &edges, [1000.0, 0.0], [1400.0, 0.0]);
    let before = s.project().clone();
    let err = offset(&mut s, hem, 200.0).unwrap_err();
    assert_eq!(err.message().code, "invalid.outside_piece");
    assert_eq!(s.project(), &before);
    offset(&mut s, hem, 50.0).unwrap();
}
