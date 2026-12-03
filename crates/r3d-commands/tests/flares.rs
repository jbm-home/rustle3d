#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Flared pieces (a circle skirt's sectors) start as a cone around the
//! waist, fluted where the cone would open wider than its limit
//! (docs/physics.md, Starting positions; ROADMAP M56).

mod common;

use r3d_commands::drape::{Form, prepare};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// A full circle skirt of two half circles, 55 cm long, its waist 74 cm,
/// sewn at the sides and placed with its waist 1 m up.
fn circle_skirt(s: &mut Session) {
    common::women_m(s);
    let mut half = |name: &str, x: f64| {
        let made = run(
            s,
            json!({"type": "panel.create_sector", "name": name, "inner_length_mm": 370,
                "length_mm": 550, "sweep_deg": 180, "centre": [x, 0]}),
        );
        let created = made["created"].as_array().unwrap().clone();
        // The panel, six points, then the edges: hem, hem, right side,
        // waist, waist, left side.
        (created[0].clone(), created[9].clone(), created[12].clone())
    };
    let (front, front_right, front_left) = half("Front", 0.0);
    let (back, back_right, back_left) = half("Back", 1500.0);
    for (a, b) in [(front_right, back_left), (front_left, back_right)] {
        run(
            s,
            json!({"type": "seam.add", "a": {"edge": a}, "b": {"edge": b, "reversed": true}}),
        );
    }
    for (panel, angle) in [(front, 0), (back, 180)] {
        run(
            s,
            json!({"type": "panel.place", "panel": panel, "angle_deg": angle, "top_cm": 100}),
        );
    }
}

#[test]
fn a_circle_skirt_starts_fluted_around_the_waist_clear_of_the_hands() {
    let mut s = Session::new(Project::new("t"));
    circle_skirt(&mut s);
    let form = Form::of_project(s.project()).unwrap();
    let drape = prepare(s.project(), form.as_ref()).unwrap();
    let x: Vec<_> = drape.scene.particles.iter().map(|p| p.position).collect();

    // On a cone no wider than 30° from the waist down: the hem 55 cm
    // down its slant, not hanging as rows of the pattern (the sides of a
    // half circle are its top) nor laid flat at the waist.
    let (low, high) = x
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    assert!(high < 1.005, "above the waist: {high}");
    assert!(
        (1.0 - 0.55 * 0.75_f32.sqrt() - low).abs() < 0.01,
        "hem at {low}"
    );
    // The side seams start together (a cylinder of rows opened them
    // 15 cm) from 5 cm below the waist, which the body holds out (as
    // any waist tighter than where it starts).
    let gap = drape
        .scene
        .seams
        .iter()
        .map(|[a, b]| (x[*a as usize], x[*b as usize]))
        .filter(|(a, b)| a.y.max(b.y) < 0.95)
        .map(|(a, b)| a.distance(b))
        .fold(0.0, f32::max);
    assert!(gap < 0.01, "seams start {gap} m apart");
    // Nothing starts in the body or the hands, at waist height in the
    // standing pose (a flat ring cut through them).
    let body = drape.scene.collider.as_ref().unwrap();
    let touching = x
        .iter()
        .filter(|p| body.sample(**p).is_some_and(|c| c.distance < 0.005))
        .count();
    assert_eq!(touching, 0, "particles start in the body");

    let out =
        r3d_commands::drape::simulate(s.project(), 60, None, &r3d_commands::Progress::default())
            .unwrap();
    assert!(out.positions.iter().all(|p| p.is_finite()));
    assert!(out.stats.max_seam_gap < 0.005, "{:?}", out.stats);
}
