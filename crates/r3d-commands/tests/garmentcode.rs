//! GarmentCode patterns (spec 43): imported placed and sewn, and the
//! seams `pattern.import` takes between imported pieces.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::step::parse_command;
use r3d_commands::{Session, Step, Workspace};
use r3d_core::{Around, Project, SeamSide};
use r3d_geom::DVec2;
use serde_json::{Value, json};

fn step(v: Value) -> Step {
    Step::from_value(v).unwrap()
}

/// Where a seam side starts on the board, walked as the seam walks it.
fn side_start(p: &Project, side: &SeamSide) -> DVec2 {
    if side.reversed {
        let last = side.edges.last().unwrap();
        *p.edge_polyline(*last).unwrap().last().unwrap()
    } else {
        p.edge_polyline(side.edges[0]).unwrap()[0]
    }
}

#[test]
fn seams_between_imported_pieces_follow_a_piece_given_clockwise() {
    let mut session = Session::new(Project::new("test"));
    // Two squares side by side; the right one drawn clockwise, so it is
    // stored the other way round. Its left side and the left square's
    // right side are both given from (100, 0) up, sewn start to start.
    let cmd = parse_command(json!({"type": "pattern.import", "keep_position": true,
        "pieces": [
            {"name": "Left", "start": [0, 0], "segments": [
                {"kind": "line", "to": [100, 0]}, {"kind": "line", "to": [100, 100]},
                {"kind": "line", "to": [0, 100]}, {"kind": "line", "to": [0, 0]}],
             "placement": {"around": "body", "angle_deg": 0, "top_cm": 110,
                "offset_mm": 30, "centre_x_mm": 50}},
            {"name": "Right", "start": [100, 0], "segments": [
                {"kind": "line", "to": [100, 100]}, {"kind": "line", "to": [200, 100]},
                {"kind": "line", "to": [200, 0]}, {"kind": "line", "to": [100, 0]}]}
        ],
        "seams": [{"a": {"piece": 0, "first": 1}, "b": {"piece": 1, "first": 0}}]
    }))
    .unwrap();
    session.execute(&cmd).unwrap();
    let p = session.project();
    let seam = p.seams().values().next().unwrap();
    assert_eq!(p.seams().len(), 1);
    // Start meets start, both at (100, 0).
    assert!(side_start(p, &seam.a).distance(DVec2::new(100.0, 0.0)) < 1e-9);
    assert!(side_start(p, &seam.b).distance(DVec2::new(100.0, 0.0)) < 1e-9);
    let left = p.panels().values().find(|x| x.name == "Left").unwrap();
    let place = left.placement.unwrap();
    assert_eq!((place.angle_deg, place.top_cm), (0.0, 110.0));
    assert_eq!(place.centre_x_mm, Some(50.0));
    assert!(p.panels().values().any(|x| x.placement.is_none()));
}

#[test]
fn a_seam_out_of_its_pieces_is_refused() {
    let mut session = Session::new(Project::new("test"));
    let square = json!({"start": [0, 0], "segments": [
        {"kind": "line", "to": [100, 0]}, {"kind": "line", "to": [100, 100]},
        {"kind": "line", "to": [0, 100]}]});
    for seams in [
        json!([{"a": {"piece": 0, "first": 0}, "b": {"piece": 2, "first": 0}}]),
        json!([{"a": {"piece": 0, "first": 3, "count": 2}, "b": {"piece": 1, "first": 0}}]),
    ] {
        let cmd = parse_command(json!({"type": "pattern.import",
            "pieces": [square, square], "seams": seams}))
        .unwrap();
        assert!(session.execute(&cmd).is_err());
        assert!(session.project().panels().is_empty());
    }
}

#[test]
fn a_garmentcode_skirt_comes_in_placed_sewn_and_drapes() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws = Workspace::create(&tmp.path().join("skirt.r3d"), "skirt").unwrap();
    ws.run_step(&step(
        json!({"type": "avatar.set", "body": {"masculinity": 0.5,
        "height_cm": 172, "bust_cm": 99.8, "waist_cm": 84.3, "hips_cm": 103.5}}),
    ))
    .unwrap();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/garmentcode/skirt_specification.json");
    let path = ws.adopt_pattern(&source).unwrap().pattern;
    let out = ws
        .run_step(&step(json!({"type": "import.pattern", "path": path})))
        .unwrap();
    assert_eq!(out["seams"], 2, "{out}");
    assert_eq!(out["ignored"], 0, "{out}");
    let p = ws.session().project();
    let placed = |name: &str| {
        p.panels()
            .values()
            .find(|x| x.name == name)
            .and_then(|x| x.placement)
            .unwrap()
    };
    let (front, back) = (placed("skirt_front"), placed("skirt_back"));
    assert_eq!(front.around, Around::Body);
    assert!(front.angle_deg.abs() < 1e-6 && (back.angle_deg - 180.0).abs() < 1e-6);
    assert!((front.top_cm - 100.0).abs() < 1e-6, "{front:?}");

    let draped = ws
        .run_step(&step(json!({"type": "simulate", "frames": 120})))
        .unwrap();
    assert!(
        draped["max_seam_gap_mm"].as_f64().unwrap() < 10.0,
        "{draped}"
    );
    // How much of the cloth went through itself (M59): none on a plain
    // skirt.
    assert_eq!(draped["crossings"], 0, "{draped}");
    assert_eq!(draped["crossed"], json!([]));
    let report = ws
        .run_step(&step(json!({"type": "drape.diagnose", "limit": 1})))
        .unwrap();
    assert_eq!(report["counts"]["non_finite"], 0, "{report}");
}
