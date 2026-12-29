#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

mod common;

use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, step: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(step)?)
}

fn ok(s: &mut Session, step: Value) -> Value {
    run(s, step.clone()).unwrap_or_else(|e| panic!("{step}: {e}"))
}

/// A panel 100 × 200 at the origin with a notch, mirrored to the right.
fn setup() -> (Session, String, String) {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    );
    let panel = out["created"][0].as_str().unwrap().to_owned();
    let first_edge = out["created"][5].as_str().unwrap().to_owned();
    ok(
        &mut s,
        json!({"type": "notch.add", "edge": first_edge, "offset_mm": 30}),
    );
    let out = ok(&mut s, json!({"type": "panel.mirror", "panel": panel}));
    let copy = out["created"][0].as_str().unwrap().to_owned();
    (s, panel, copy)
}

fn get(s: &mut Session, panel: &str) -> Value {
    ok(s, json!({"type": "panel.get", "panel": panel}))
}

#[test]
fn copy_is_reflected_counter_clockwise_and_carries_notches() {
    let (mut s, _, copy) = setup();
    let c = get(&mut s, &copy);
    // Default axis: vertical at x = 100 + 25 → copy spans x ∈ [150, 250].
    assert_eq!(c["bbox"]["min"], json!([150.0, 0.0]));
    assert_eq!(c["bbox"]["max"], json!([250.0, 200.0]));
    assert_eq!(c["area_mm2"], 20000.0);
    assert_eq!(c["is_simple"], true);
    assert_eq!(c["grain_angle_deg"], 90.0);
    // Source notch 30 mm along the bottom edge from (0,0) → copy at x = 220.
    assert_eq!(c["notches"][0]["pos"], json!([220.0, 0.0]));
    s.project().check_integrity().unwrap();
}

#[test]
fn copy_follows_source_edits_and_topology_changes() {
    let (mut s, panel, copy) = setup();
    let src = get(&mut s, &panel);
    let corner = src["edges"][1]["start"]["id"].clone(); // (100, 0)
    ok(
        &mut s,
        json!({"type": "point.move", "point": corner, "to": [120, 0]}),
    );
    assert_eq!(get(&mut s, &copy)["bbox"]["min"], json!([130.0, 0.0]));

    let edge = src["edges"][2]["id"].clone();
    ok(
        &mut s,
        json!({"type": "edge.split", "edge": edge, "at_mm": 50}),
    );
    let c = get(&mut s, &copy);
    assert_eq!(c["point_count"], 5);
    assert_eq!(c["is_simple"], true);

    ok(
        &mut s,
        json!({"type": "panel.set_seam_allowance", "panel": panel, "mm": 12}),
    );
    assert_eq!(get(&mut s, &copy)["seam_allowance_mm"], 12.0);
    // Set on the copy, it goes to its piece (a script setting every
    // piece's allowance runs through).
    ok(
        &mut s,
        json!({"type": "panel.set_seam_allowance", "panel": copy, "mm": 8}),
    );
    assert_eq!(get(&mut s, &panel)["seam_allowance_mm"], 8.0);
    assert_eq!(get(&mut s, &copy)["seam_allowance_mm"], 8.0);
    s.project().check_integrity().unwrap();
}

#[test]
fn unchanged_copies_record_no_changes() {
    let (mut s, panel, _) = setup();
    let undo_steps = s.history().undo_len();
    // A rename touches only the source panel record.
    ok(
        &mut s,
        json!({"type": "panel.rename", "panel": panel, "name": "Front"}),
    );
    assert_eq!(s.history().undo_len(), undo_steps + 1);
    s.undo().unwrap();
    s.redo().unwrap();
    s.project().check_integrity().unwrap();
}

#[test]
fn copy_cannot_be_edited_directly_but_can_be_moved() {
    let (mut s, _, copy) = setup();
    let c = get(&mut s, &copy);
    let point = c["edges"][0]["start"]["id"].clone();
    let err = run(
        &mut s,
        json!({"type": "point.move", "point": point, "to": [0, 0]}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "linked_mirror");
    let edge = c["edges"][0]["id"].clone();
    let err = run(
        &mut s,
        json!({"type": "notch.add", "edge": edge, "offset_mm": 1}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "linked_mirror");

    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": copy, "delta": [0, 300]}),
    );
    let c = get(&mut s, &copy);
    assert_eq!(c["bbox"]["min"], json!([150.0, 300.0]));
    assert_eq!(c["mirror_of"]["offset"], json!([0.0, 300.0]));
}

#[test]
fn unlink_and_source_deletion_make_copies_independent() {
    let (mut s, panel, copy) = setup();
    ok(
        &mut s,
        json!({"type": "panel.delete", "panel": panel, "confirm": true}),
    );
    let c = get(&mut s, &copy);
    assert!(c.get("mirror_of").is_none());
    assert_eq!(c["area_mm2"], 20000.0);
    let err = run(&mut s, json!({"type": "panel.unlink", "panel": copy})).unwrap_err();
    assert_eq!(err.message().code, "invalid.not_linked");
    s.undo().unwrap();
    assert!(get(&mut s, &copy).get("mirror_of").is_some());
}

#[test]
fn split_and_remove_keep_notch_positions() {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 400, "height": 200}),
    );
    let edge = out["created"][5].clone(); // bottom edge (0,0) → (400,0)
    ok(
        &mut s,
        json!({"type": "notch.add", "edge": edge, "offset_mm": 300}),
    );
    let split = ok(
        &mut s,
        json!({"type": "edge.split", "edge": edge, "at_mm": 100}),
    );
    let panel = out["created"][0].as_str().unwrap().to_owned();
    let notch_pos = |s: &mut Session| get(s, &panel)["notches"][0]["pos"].clone();
    assert_eq!(notch_pos(&mut s), json!([300.0, 0.0]));
    ok(
        &mut s,
        json!({"type": "point.remove", "point": split["created"][0]}),
    );
    assert_eq!(notch_pos(&mut s), json!([300.0, 0.0]));
    assert_eq!(get(&mut s, &panel)["point_count"], 4);
}

#[test]
fn split_rejects_positions_outside_the_edge_and_removal_keeps_three_points() {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_polygon", "points": [[0, 0], [100, 0], [0, 100]]}),
    );
    let err = run(
        &mut s,
        json!({"type": "edge.split", "edge": out["created"][4], "at_mm": 100}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "invalid.outside_edge");
    let err = run(
        &mut s,
        json!({"type": "point.remove", "point": out["created"][1]}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "invalid.too_few_points");
}

#[test]
fn contour_length_walks_counter_clockwise() {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    );
    let (a, c) = (out["created"][1].clone(), out["created"][3].clone());
    let r = ok(
        &mut s,
        json!({"type": "measure.contour_length", "from": a, "to": c}),
    );
    assert_eq!(r["length_mm"], 300.0);
    let r = ok(
        &mut s,
        json!({"type": "measure.contour_length", "from": c, "to": a}),
    );
    assert_eq!(r["length_mm"], 300.0);
    assert_eq!(r["edges"].as_array().unwrap().len(), 2);
}

#[test]
fn moving_a_source_leaves_its_copy_in_place() {
    let (mut s, panel, copy) = setup();
    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": panel, "delta": [-400, 500]}),
    );
    assert_eq!(get(&mut s, &panel)["bbox"]["min"], json!([-400.0, 500.0]));
    let c = get(&mut s, &copy);
    assert_eq!(c["bbox"]["min"], json!([150.0, 0.0]));
    assert_eq!(c["bbox"]["max"], json!([250.0, 200.0]));
    // The copy still follows its source's shape.
    let corner = get(&mut s, &panel)["edges"][1]["start"]["id"].clone(); // (-300, 500)
    ok(
        &mut s,
        json!({"type": "point.move", "point": corner, "to": [-280, 500]}),
    );
    assert_eq!(get(&mut s, &copy)["bbox"]["min"], json!([130.0, 0.0]));
    s.project().check_integrity().unwrap();
}

#[test]
fn a_moved_copy_takes_its_buttons_and_placement() {
    let (mut s, panel, copy) = setup();
    ok(
        &mut s,
        json!({"type": "button.add", "panel": copy, "at": [200, 100],
               "hole_panel": panel, "hole_at": [50, 100]}),
    );
    ok(
        &mut s,
        json!({"type": "button.add", "panel": panel, "at": [60, 50],
               "hole_panel": copy, "hole_at": [190, 50]}),
    );
    ok(
        &mut s,
        json!({"type": "panel.place", "panel": copy, "angle_deg": 0, "top_cm": 140,
               "centre_x_mm": 200}),
    );
    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": copy, "delta": [300, -20]}),
    );
    let p = s.project();
    let copy_id = p
        .panels()
        .iter()
        .find(|(_, pn)| pn.mirror_of.is_some())
        .map(|(id, _)| *id)
        .unwrap();
    let mut on_copy: Vec<_> = p
        .buttons()
        .values()
        .map(|b| {
            if b.panel == copy_id {
                [b.at.x, b.at.y]
            } else {
                [b.hole.at.x, b.hole.at.y]
            }
        })
        .collect();
    on_copy.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(on_copy, vec![[490.0, 30.0], [500.0, 80.0]]);
    let place = p.panel(copy_id).unwrap().placement.unwrap();
    assert_eq!(place.centre_x_mm, Some(500.0));
    // The source's side did not move.
    assert!(p.buttons().values().any(|b| b.hole.at.x == 50.0));
    assert!(p.buttons().values().any(|b| b.at.x == 60.0));
    p.check_integrity().unwrap();
}

#[test]
fn arranging_keeps_a_copys_buttons_on_it() {
    let (mut s, panel, copy) = setup();
    ok(
        &mut s,
        json!({"type": "button.add", "panel": copy, "at": [200, 100],
               "hole_panel": panel, "hole_at": [50, 100]}),
    );
    ok(
        &mut s,
        json!({"type": "panel.translate", "panel": panel, "delta": [-1000, 700]}),
    );
    ok(
        &mut s,
        json!({"type": "pattern.arrange", "shape": "square"}),
    );
    let p = s.project();
    let b = p.buttons().values().next().unwrap();
    // Each point stays at the same place in its piece: the copy's centre
    // and the source's (its bounding boxes are 100 × 200).
    let centre = |id| {
        let bb = p.panel_bounding_box(id).unwrap();
        (bb.min + bb.max) / 2.0
    };
    assert!((b.at - centre(b.panel)).length() < 1e-9);
    assert!((b.hole.at - centre(b.hole.panel)).length() < 1e-9);
    p.check_integrity().unwrap();
}

#[test]
fn a_copys_placement_abscissa_is_reflected() {
    let mut s = Session::new(Project::new("t"));
    let out = ok(
        &mut s,
        json!({"type": "panel.create_rect", "width": 100, "height": 200}),
    );
    let panel = out["created"][0].as_str().unwrap().to_owned();
    ok(
        &mut s,
        json!({"type": "panel.place", "panel": panel, "angle_deg": 20, "top_cm": 140,
               "centre_x_mm": 30}),
    );
    let out = ok(&mut s, json!({"type": "panel.mirror", "panel": panel}));
    let copy = out["created"][0].as_str().unwrap().to_owned();
    // Axis at x = 125: 30 → 220.
    let c = get(&mut s, &copy);
    assert_eq!(c["placement"]["centre_x_mm"], 220.0);
}

#[test]
fn splitting_a_source_keeps_its_copys_seams() {
    let (mut s, panel, copy) = setup();
    let src = get(&mut s, &panel);
    let c = get(&mut s, &copy);
    // Copy edge 0 mirrors source edge 3.
    ok(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": c["edges"][0]["id"]},
               "b": {"edge": src["edges"][1]["id"]}}),
    );
    ok(
        &mut s,
        json!({"type": "edge.split", "edge": src["edges"][0]["id"], "at_mm": 40}),
    );
    let after = get(&mut s, &copy);
    assert_eq!(after["edges"].as_array().unwrap().len(), 5);
    assert_eq!(s.project().seams().len(), 1);
    // The edges that still mirror the same source edges keep their IDs.
    let ids = |v: &Value| -> Vec<Value> {
        v["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].clone())
            .collect()
    };
    let (before, now) = (ids(&c), ids(&after));
    for e in &before {
        assert!(now.contains(e), "{e} replaced");
    }
    // An edge whose mirror is sewn cannot be split.
    let err = run(
        &mut s,
        json!({"type": "edge.split", "edge": src["edges"][3]["id"], "at_mm": 40}),
    )
    .unwrap_err();
    assert_eq!(err.message().code, "sewn");
    s.project().check_integrity().unwrap();
}

#[test]
fn a_copy_unlinked_in_a_batch_has_its_sources_latest_shape() {
    let steps = |s: &Session| {
        let front = common::piece(s, "Front left");
        let copy = common::piece(s, "Front right").panel;
        [
            json!({"type": "point.move", "point": front.points[0], "to": [-30, -40]}),
            json!({"type": "panel.unlink", "panel": copy}),
        ]
    };
    let shirt = || {
        let mut s = Session::new(Project::new("t"));
        common::women_m(&mut s);
        ok(
            &mut s,
            json!({"type": "template.apply", "template": "shirt"}),
        );
        s
    };
    let mut one_by_one = shirt();
    for step in steps(&one_by_one) {
        ok(&mut one_by_one, step);
    }
    let mut batch = shirt();
    let commands = steps(&batch);
    ok(&mut batch, json!({"type": "batch", "commands": commands}));
    assert_eq!(batch.project(), one_by_one.project());
}
