#![allow(clippy::unwrap_used, clippy::panic)] // test code
//! Shoes on the avatar (docs/specs/81).

mod common;
#[path = "common/shod.rs"]
mod shod;

use glam::Vec3;
use r3d_avatar::look::{Appearance, Kind};
use r3d_avatar::motion::Motion;
use r3d_commands::drape::{Animation, Form, scene3d};
use r3d_commands::prints::Looks;
use r3d_commands::{Session, Step};
use r3d_core::{Project, ShoeColour, ShoeStyle};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};
use shod::LONG;

fn run(s: &mut Session, v: Value) -> Result<Value, r3d_commands::CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn walk() -> Animation {
    Animation::starting(Motion::Walk, 0.0)
}

#[test]
fn the_shoes_stay_with_new_measurements_and_keep_their_colour() {
    let mut s = Session::new(Project::new("shoes"));
    assert!(run(&mut s, json!({"type": "avatar.set_shoes", "style": "town"})).is_err());
    common::women_m(&mut s);
    let barefoot = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    assert_eq!(barefoot["shoes"]["style"], "none");
    assert_eq!(barefoot["sole_cm"], 0.0);
    run(
        &mut s,
        json!({"type": "avatar.set_shoes", "style": "trainers", "colour": "red"}),
    )
    .unwrap();
    // On the dress form they wait for a skin.
    assert!(Form::of_project(s.project()).unwrap().unwrap().floor() == 0.0);
    run(&mut s, json!({"type": "avatar.set_skin", "skin": "medium"})).unwrap();
    // Another kind keeps the colour, and new measurements both.
    run(
        &mut s,
        json!({"type": "avatar.set_shoes", "style": "plain"}),
    )
    .unwrap();
    let body =
        json!({"masculinity": 0, "height_cm": 160, "bust_cm": 98, "waist_cm": 81, "hips_cm": 106});
    run(&mut s, json!({"type": "avatar.set", "body": body})).unwrap();
    let shoes = s.project().avatar().unwrap().shoes;
    assert_eq!(
        (shoes.style, shoes.colour),
        (ShoeStyle::Plain, ShoeColour::Red)
    );
    // Every height is still the bare body's; the sole is told beside them.
    let shod = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    let sole = shod["sole_cm"].as_f64().unwrap();
    assert!((1.0..4.0).contains(&sole), "{sole}");
    run(&mut s, json!({"type": "avatar.set_shoes", "style": "none"})).unwrap();
    let bare = run(&mut s, json!({"type": "avatar.get"})).unwrap();
    assert_eq!(bare["heights_cm"], shod["heights_cm"]);
}

/// Standing and over a walk, the soles are on the floor, never under it.
#[test]
fn the_soles_stay_on_the_floor_over_a_walk() {
    for style in &ShoeStyle::ALL[1..] {
        let style = serde_json::to_value(style).unwrap();
        let style = style.as_str().unwrap();
        let s = shod::dressed("trousers", 100.0, style);
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let appearance = Appearance::of(s.project());
        assert!(form.floor() < 0.0);
        for k in 0..=20 {
            let t = k as f32 * 0.15;
            let body = form.posed(Some(&walk()), t);
            let normals = vec![Vec3::Y; body.len()];
            let parts = r3d_avatar::look::parts(
                Some(&form.positions),
                &body,
                &normals,
                &form.triangles,
                appearance,
            );
            let shoes = parts.iter().find(|p| p.kind == Kind::Shoe).unwrap();
            let low = shoes.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let off = (low - form.floor()).abs();
            assert!(off < 0.002, "{style} at {t} s: {off} m off the floor");
        }
    }
}

#[test]
fn long_garments_walk_over_shoes() {
    std::thread::scope(|scope| {
        for (template, length, shoes) in LONG {
            scope.spawn(move || {
                let s = shod::dressed(template, length, shoes);
                let drape = shod::drape(&s, &walk());
                let mut solver = CpuSolver::new(drape.scene.clone());
                let what = format!("{template} over {shoes}");
                for frame in 1..=220 {
                    solver.step(1.0 / 60.0).unwrap();
                    // Standing, then walking.
                    if frame == 88 || frame == 220 {
                        let t = frame as f32 / 60.0;
                        shod::clear(&what, &drape, solver.positions(), t);
                    }
                }
                let gap = solver.stats().max_seam_gap;
                assert!(gap < 0.01, "{what}: {gap} m open");
            });
        }
    });
}

/// Exports stand on their own floor, at 0, on the soles.
#[test]
fn exports_stand_on_the_soles() {
    let s = shod::dressed("trousers", 104.0, "trainers");
    let drape = shod::drape(&s, &walk());
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let x: Vec<Vec3> = drape.scene.particles.iter().map(|p| p.position).collect();
    let looks = Looks::default();
    let scene = scene3d(
        s.project(),
        &drape,
        &x,
        Some(&form),
        Some(&form.positions),
        &looks,
    );
    let low = |name: &str| {
        let mesh = scene.avatar.iter().find(|m| m.name == name).unwrap();
        mesh.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min)
    };
    assert!(low("Shoes").abs() < 1e-4, "{}", low("Shoes"));
    assert!(low("Avatar") > 0.0);
}

/// The town shoes' bumps go into the exports, on coordinates of their own;
/// the trainers have none.
#[test]
fn exports_carry_the_bumps_of_the_leather() {
    for (style, bumpy) in [("town", true), ("trainers", false)] {
        let s = shod::dressed("trousers", 104.0, style);
        let drape = shod::drape(&s, &walk());
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let x: Vec<Vec3> = drape.scene.particles.iter().map(|p| p.position).collect();
        let looks = Looks::default();
        let body = Some(&form.positions[..]);
        let scene = scene3d(s.project(), &drape, &x, Some(&form), body, &looks);
        let shoes = scene.avatar.iter().find(|m| m.name == "Shoes").unwrap();
        let relief = &scene.materials[shoes.material].relief;
        assert_eq!(relief.is_some(), bumpy, "{style}");
        let uvs = if bumpy { shoes.positions.len() } else { 0 };
        assert_eq!(shoes.relief_uvs.len(), uvs, "{style}");
    }
}
