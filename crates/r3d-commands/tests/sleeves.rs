#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! A sleeve of several pieces starts as one tube around the arm, and a
//! cuff laid out apart from its sleeve starts under it (docs/physics.md,
//! Starting positions; ROADMAP M57).

mod common;

use r3d_commands::drape::{Form, prepare};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// A rectangle placed around the left arm: its panel and its edges
/// (bottom, right, top, left).
fn piece(s: &mut Session, name: &str, size: [f64; 2], x: f64, angle: f64, top: f64) -> Vec<Value> {
    let made = run(
        s,
        json!({"type": "panel.create_rect", "name": name, "width": size[0], "height": size[1],
            "origin": [x, 0]}),
    );
    let created = made["created"].as_array().unwrap().clone();
    run(
        s,
        json!({"type": "panel.place", "panel": created[0], "around": "left_arm",
            "angle_deg": angle, "top_cm": top}),
    );
    vec![
        created[5].clone(),
        created[6].clone(),
        created[7].clone(),
        created[8].clone(),
    ]
}

fn sew(s: &mut Session, a: &Value, b: &Value) {
    run(
        s,
        json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b, "reversed": true}}),
    );
}

/// The two halves of a sleeve 34 cm around and 45 cm long, its back at
/// 90° and its front at 270°, sewn along both sides; with a cuff of two
/// halves 6 cm deep laid out about 15 cm farther down the arm, sewn to
/// the sleeve's hem and along both sides.
fn two_piece_sleeve(s: &mut Session) {
    common::women_m(s);
    let back = piece(s, "Sleeve back", [170.0, 450.0], 0.0, 90.0, 136.0);
    let front = piece(s, "Sleeve front", [170.0, 450.0], 300.0, 270.0, 136.0);
    let cuff_back = piece(s, "Cuff back", [170.0, 60.0], 600.0, 90.0, 90.0);
    let cuff_front = piece(s, "Cuff front", [170.0, 60.0], 900.0, 270.0, 90.0);
    for (a, b) in [(&back, &front), (&cuff_back, &cuff_front)] {
        sew(s, &a[1], &b[3]);
        sew(s, &b[1], &a[3]);
    }
    sew(s, &back[0], &cuff_back[2]);
    sew(s, &front[0], &cuff_front[2]);
}

#[test]
fn a_sleeve_of_two_pieces_starts_as_one_tube_its_cuff_under_it() {
    let mut s = Session::new(Project::new("t"));
    two_piece_sleeve(&mut s);
    let form = Form::of_project(s.project()).unwrap();
    let drape = prepare(s.project(), form.as_ref()).unwrap();
    let x: Vec<_> = drape.scene.particles.iter().map(|p| p.position).collect();
    let gaps: Vec<f32> = drape
        .scene
        .seams
        .iter()
        .map(|[a, b]| x[*a as usize].distance(x[*b as usize]))
        .collect();
    // Side by side around the arm, the halves' side seams start closed
    // (each a whole turn of its own, they started a tube's width apart),
    // and the cuff starts against the hem, not 15 cm below it.
    let widest = gaps.iter().copied().fold(0.0, f32::max);
    assert!(widest < 0.012, "seams start {widest} m apart");
    // Nothing starts deep in the arm: at most where the arm is thicker
    // than the sleeve, by the shoulder (half a sleeve wrapped as a whole
    // turn has half the sleeve's radius, all along the arm).
    let body = drape.scene.collider.as_ref().unwrap();
    let deep = x
        .iter()
        .filter(|p| body.sample(**p).is_some_and(|c| c.distance < -0.02))
        .count();
    assert_eq!(deep, 0, "particles start deep in the arm");

    let out =
        r3d_commands::drape::simulate(s.project(), 60, None, &r3d_commands::Progress::default())
            .unwrap();
    assert!(out.positions.iter().all(|p| p.is_finite()));
    assert!(out.stats.max_seam_gap < 0.005, "{:?}", out.stats);
}
