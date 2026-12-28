#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Pins that follow the body (docs/specs/75-pins-follow-the-body.md): a
//! dress held at both shoulders while its body walks, on both solvers.

mod gpu;

use std::time::Instant;

use glam::Vec3;
use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::{Animation, Drape, Form, prepare};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::collide::closest_feature;
use r3d_sim::motion::{Posed, touch};
use r3d_sim::{CpuSolver, Solver};
use r3d_sim_gpu::GpuSolver;
use serde_json::{Value, json};

const FRAMES: u32 = 240;

fn run(s: &mut Session, v: Value) -> Value {
    s.run_step(&Step::from_value(v).unwrap()).unwrap()
}

/// A dress walking on its body, pinned at the top of both shoulders where
/// it starts; `follows` as `pin.add` takes it.
fn pinned_dress(follows: Option<bool>) -> (Form, Drape, Animation) {
    let mut s = Session::new(Project::new("Untitled"));
    run(
        &mut s,
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
    );
    run(
        &mut s,
        json!({"type": "template.apply", "template": "dress"}),
    );
    let form = Form::of_project(s.project()).unwrap().unwrap();
    // Settle first: pins hold the dress where it lies on the shoulders.
    let drape = prepare(s.project(), Some(&form)).unwrap();
    let mut solver = CpuSolver::new(drape.scene.clone());
    for _ in 0..60 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let x = solver.positions();
    for side in [1.0f32, -1.0] {
        let (piece, i) = drape
            .pieces
            .iter()
            .flat_map(|p| p.particles.clone().map(move |i| (p, i)))
            .filter(|(_, i)| (x[*i].x * side - 0.13).abs() < 0.03)
            .max_by(|a, b| x[a.1].y.total_cmp(&x[b.1].y))
            .unwrap();
        let rest = drape.scene.particles[i].rest * 1000.0;
        let mut pin = json!({"type": "pin.add", "panel": piece.panel, "at": [rest.x, rest.y],
            "position": [x[i].x, x[i].y, x[i].z], "radius_mm": 20});
        if let Some(follows) = follows {
            pin["follows"] = json!(follows);
        }
        run(&mut s, pin);
    }
    let pins = run(&mut s, json!({"type": "pin.list"}));
    assert_eq!(pins[0]["follows"], json!(follows.unwrap_or(true)), "{pins}");
    let animation = Animation::starting(AvatarMotion::Walk.into(), 0.0);
    let mut drape = prepare(s.project(), Some(&form)).unwrap();
    drape
        .check_pins(s.project(), Some(form.surface()), None)
        .unwrap();
    drape.scene.motion = form.body_motion(&animation);
    (form, drape, animation)
}

/// A pinned particle and the point of the skin under it at the start:
/// its triangle, its weights there and how far it is (m).
struct Skin {
    particle: usize,
    triangle: [u32; 3],
    weights: Vec3,
    height: f32,
}

fn on(p: &[Vec3], t: [u32; 3], w: Vec3) -> Vec3 {
    let [a, b, c] = t.map(|i| p[i as usize]);
    a * w.x + b * w.y + c * w.z
}

impl Skin {
    fn under(form: &Form, particle: usize, p: Vec3) -> Self {
        let (positions, triangles) = form.surface();
        let (triangle, at) = triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| positions[i as usize]);
                (*t, closest_feature(p, a, b, c).0)
            })
            .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
            .unwrap();
        let [a, b, c] = triangle.map(|i| positions[i as usize]);
        let area = |u: Vec3, v: Vec3| (u - at).cross(v - at).length();
        let w = Vec3::new(area(b, c), area(c, a), area(a, b));
        Self {
            particle,
            triangle,
            weights: w / (w.x + w.y + w.z),
            height: at.distance(p),
        }
    }

    /// How much farther or nearer that point of the skin it is now (m).
    fn strays(&self, posed: &[Vec3], x: &[Vec3]) -> f32 {
        (on(posed, self.triangle, self.weights).distance(x[self.particle]) - self.height).abs()
    }
}

fn walks(name: &str, solver: &mut dyn Solver, form: &Form, drape: &Drape, a: &Animation) {
    let skins: Vec<Skin> = drape
        .pins
        .iter()
        .map(|p| Skin::under(form, p.held[0], drape.scene.particles[p.held[0]].position))
        .collect();
    let start = Instant::now();
    let (mut worst, mut moved) = (0.0f32, 0.0f32);
    let mut stepping = 0.0;
    for _ in 0..FRAMES {
        let t = Instant::now();
        solver.step(1.0 / 60.0).unwrap();
        stepping += t.elapsed().as_secs_f64();
        let posed = form.posed(Some(a), solver.time());
        for s in &skins {
            worst = worst.max(s.strays(&posed, solver.positions()));
            moved = moved.max(
                solver.positions()[s.particle].distance(drape.scene.particles[s.particle].position),
            );
        }
    }
    eprintln!(
        "{name}: strays {:.2} mm, moves {:.0} mm, {:.1} ms a frame, seam gap {:.1} mm, crossings {} ({:?})",
        worst * 1000.0,
        moved * 1000.0,
        stepping * 1000.0 / f64::from(FRAMES),
        solver.stats().max_seam_gap * 1000.0,
        solver.crossings(),
        start.elapsed()
    );
    if drape.scene.followers.is_empty() {
        assert_eq!(moved, 0.0, "a fixed pin moved");
    } else {
        assert!(moved > 0.005, "the shoulders move as the body walks");
        assert!(worst < 0.002, "{worst} m off its place on the skin");
        // Nor does the cloth held go into the body.
        let (body, moving) = (
            drape.scene.collider.as_ref().unwrap(),
            drape.scene.motion.as_ref().unwrap(),
        );
        let bones = moving.at(solver.time());
        let posed = Posed::new(bones.clone(), bones);
        for p in drape.pins.iter().flat_map(|p| &p.held) {
            let c = touch(body, Some(&posed), solver.positions()[*p]);
            assert!(c.is_none_or(|(c, _)| c.distance > 0.0), "{c:?}");
        }
    }
    assert!(solver.stats().max_seam_gap < 0.01, "{:?}", solver.stats());
}

#[test]
fn pins_go_along_with_the_shoulders_on_the_cpu() {
    let (form, drape, a) = pinned_dress(None);
    walks(
        "cpu",
        &mut CpuSolver::new(drape.scene.clone()),
        &form,
        &drape,
        &a,
    );
}

#[test]
fn pins_go_along_with_the_shoulders_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let (form, drape, a) = pinned_dress(None);
    let mut solver = GpuSolver::new(gpu, drape.scene.clone()).unwrap();
    walks("gpu", &mut solver, &form, &drape, &a);
}

#[test]
fn fixed_pins_stay_while_the_body_walks_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let (form, drape, a) = pinned_dress(Some(false));
    let mut solver = GpuSolver::new(gpu, drape.scene.clone()).unwrap();
    walks("gpu, fixed", &mut solver, &form, &drape, &a);
}
