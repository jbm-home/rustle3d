//! Long garments over shoes (spec 81), for both solvers' tests.
#![allow(dead_code, clippy::unwrap_used)] // each test file uses part of it

use glam::Vec3;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Drape, Form, build};
use r3d_commands::{Session, Step};
use r3d_sim::motion::{Posed, touch};
use serde_json::json;

/// Garments down to the floor: template, length (cm), shoes.
pub const LONG: [(&str, f64, &str); 7] = [
    ("trousers", 112.0, "town"),
    ("trousers", 112.0, "trainers"),
    ("dress", 153.0, "plain"),
    ("dress", 153.0, "trainers"),
    ("dress", 153.0, "ballet_flats"),
    ("trousers", 112.0, "ankle_boots"),
    ("trousers", 112.0, "long_toe_boots"),
];

/// A women's M in `shoes`, wearing `template`, `length` cm long.
pub fn dressed(template: &str, length: f64, shoes: &str) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    super::common::women_m(&mut s);
    for step in [
        json!({"type": "avatar.set_skin", "skin": "light"}),
        json!({"type": "avatar.set_shoes", "style": shoes}),
        json!({"type": "template.apply", "template": template, "sizes": {"length_cm": length}}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    s
}

/// The drape of `s`, its avatar doing `motion`.
pub fn drape(s: &Session, motion: &Animation) -> Drape {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    drape.scene.motion = form.body_motion(motion);
    drape
}

/// After `t` seconds the cloth at `x` is out of the moving body and its
/// shoes, and on the floor or above it.
pub fn clear(what: &str, drape: &Drape, x: &[Vec3], t: f32) {
    assert!(x.iter().all(|p| p.is_finite()), "{what}");
    let (body, moving) = (
        drape.scene.collider.as_ref().unwrap(),
        drape.scene.motion.as_ref().unwrap(),
    );
    let posed = Posed::new(moving.at(t - 1.0 / 1800.0), moving.at(t));
    let inside = x
        .iter()
        .filter_map(|p| touch(body, Some(&posed), *p))
        .map(|(c, _)| -c.distance)
        .fold(0.0f32, f32::max);
    let floor = drape.scene.ground.unwrap();
    let low = x.iter().map(|p| p.y - floor).fold(f32::MAX, f32::min);
    eprintln!("{what}: {inside} m inside, lowest {low} m over a floor at {floor}");
    assert!(inside < 0.003, "{what}: {inside} m inside the body");
    assert!(low > -0.001, "{what}: {low} m under the floor");
    assert!(low < 0.05, "{what}: not down to the shoes, {low} m up");
}
