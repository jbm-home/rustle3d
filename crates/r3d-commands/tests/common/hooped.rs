//! Hoop skirts over a walk (spec 88), for both solvers' tests.
#![allow(dead_code, clippy::unwrap_used)] // each test file uses part of it

use std::f32::consts::PI;

use glam::Vec3;
use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Drape, Form, build};
use r3d_commands::{Session, Step};
use r3d_sim::Solver;
use serde_json::{Value, json};

pub fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// A women's M wearing `templates`, each a `template.apply` without its type,
/// the first next to the body.
pub fn wearing(templates: &[Value]) -> Session {
    let mut s = Session::new(r3d_core::Project::new("t"));
    run(
        &mut s,
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    for t in templates {
        let mut t = t.clone();
        t["type"] = json!("template.apply");
        run(&mut s, t);
    }
    s
}

/// A hoop's narrowest and widest widths across, seen from above, over its
/// diameter if it were round.
pub fn widths(hoop: &r3d_sim::BoneLine, x: &[Vec3]) -> [f32; 2] {
    let round = hoop.lengths.iter().sum::<f32>() / PI;
    let across = (0..36).map(|k| {
        let way = Vec3::new(
            (k as f32 * PI / 36.0).cos(),
            0.0,
            (k as f32 * PI / 36.0).sin(),
        );
        let along = hoop.particles.iter().map(|i| x[*i as usize].dot(way));
        let (lo, hi) = along.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        (hi - lo) / round
    });
    across.fold([f32::MAX, f32::MIN], |[lo, hi], w| [lo.min(w), hi.max(w)])
}

/// A drape's steel hoops, the hem's first.
pub fn hoops(drape: &Drape) -> Vec<&r3d_sim::BoneLine> {
    drape
        .scene
        .bones
        .iter()
        .filter(|b| b.closed && b.bending > 0.0)
        .collect()
}

/// Drape for 1.5 s then walk for `walk_s`, starting from positions moved by
/// up to 1 mm, differently for each `seed`; `watch` sees the cloth after each
/// frame.
pub fn walk<S: Solver>(
    s: &Session,
    seed: u32,
    walk_s: f32,
    solver: impl FnOnce(r3d_sim::SimScene) -> S,
    mut watch: impl FnMut(&Drape, f32, &S),
) -> (Drape, S) {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let walking = Animation::starting(AvatarMotion::Walk.into(), 0.0);
    drape.scene.motion = form.body_motion(&walking);
    let mut state = seed.wrapping_mul(0x9E37_79B9) | 1;
    let mut nudge = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state as f32 / u32::MAX as f32 - 0.5) * 2e-3
    };
    if seed > 0 {
        for p in &mut drape.scene.particles {
            p.position += Vec3::new(nudge(), nudge(), nudge());
        }
    }
    let mut solver = solver(drape.scene.clone());
    let frames = ((walking.start + walk_s) * 60.0).round() as u32;
    for frame in 1..=frames {
        solver.step(1.0 / 60.0).unwrap();
        watch(&drape, frame as f32 / 60.0, &solver);
    }
    (drape, solver)
}
