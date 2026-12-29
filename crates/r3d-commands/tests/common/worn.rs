//! Hats and chokers (spec 80), for both solvers' tests.
#![allow(dead_code, clippy::unwrap_used)] // each test file uses part of it

use glam::Vec3;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Drape, Form, build, fallen};
use r3d_commands::{Session, Step};
use serde_json::{Value, json};

pub fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// A women's M with `hair`, wearing `template`.
pub fn worn(template: &str, hair: &str) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    super::common::women_m(&mut s);
    run(&mut s, json!({"type": "avatar.set_skin", "skin": "light"}));
    run(&mut s, json!({"type": "avatar.set_hair", "style": hair}));
    run(
        &mut s,
        json!({"type": "template.apply", "template": template}),
    );
    s
}

/// A band `width` by `height` mm in one piece, sewn to itself around the
/// neck: its middle at `angle`, its top at `top` cm.
pub fn band(width: f64, height: f64, angle: i32, top: f64) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    super::common::women_m(&mut s);
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Band", "origin": [0, 0],
            "width": width, "height": height}),
    );
    let id: r3d_core::PanelId = out["created"][0].as_str().unwrap().parse().unwrap();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": id, "around": "neck", "angle_deg": angle,
            "top_cm": top, "offset_mm": 12}),
    );
    let c = s.project().panel(id).unwrap().contour.clone();
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": c[1]}, "b": {"edge": c[3]}}),
    );
    s
}

/// How each of ten bands is made and placed.
pub const BANDS: [(f64, f64, i32, f64); 10] = [
    (350.0, 20.0, 0, 146.0),
    (350.0, 20.0, 180, 146.0),
    (350.0, 20.0, 180, 147.0),
    (350.0, 20.0, 0, 144.0),
    (350.0, 20.0, 180, 144.0),
    (370.0, 20.0, 180, 146.0),
    (330.0, 20.0, 180, 146.0),
    (350.0, 40.0, 180, 146.0),
    (350.0, 40.0, 0, 146.0),
    (350.0, 20.0, 0, 150.0),
];

pub fn drape(s: &Session, motion: Option<&Animation>) -> Drape {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    if let Some(animation) = motion {
        drape.scene.motion = form.body_motion(animation);
    }
    drape
}

/// How far apart the seams start (m).
pub fn start_gap(drape: &Drape) -> f32 {
    let at = |i: u32| drape.scene.particles[i as usize].position;
    let gaps = drape
        .scene
        .seams
        .iter()
        .map(|[a, b]| at(*a).distance(at(*b)));
    gaps.fold(0.0, f32::max)
}

/// The cloth at `positions` is where it was put: nothing down, nothing
/// through itself.
pub fn stays(
    what: &str,
    s: &Session,
    drape: &Drape,
    positions: &[Vec3],
    motion: Option<&Animation>,
) {
    assert!(positions.iter().all(|p| p.is_finite()), "{what}");
    assert!(fallen(drape, positions, motion).is_empty(), "{what}: fell");
    let crossed = drape.crossed(s.project(), positions);
    assert!(crossed.is_empty(), "{what}: {crossed:?}");
    let mean =
        |at: &mut dyn Iterator<Item = Vec3>| at.map(|p| p.y).sum::<f32>() / positions.len() as f32;
    let start = mean(&mut drape.scene.particles.iter().map(|p| p.position));
    let end = mean(&mut positions.iter().copied());
    // A band put under the chin slides down to where it fits; the bust is
    // 20 cm down.
    assert!((end - start).abs() < 0.06, "{what}: from {start} to {end}");
}
