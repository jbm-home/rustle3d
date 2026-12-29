#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! Every starter garment drapes on the GPU as on the CPU: the template
//! checks of `r3d-commands` (nothing inside the body, triangles not cut
//! into it, seams and closures closed, the T-shirt at rest), and the same
//! extent as the CPU drape within a couple of centimetres.

#[path = "../../r3d-commands/tests/common/mod.rs"]
mod common;
#[path = "../../r3d-commands/tests/common/faced.rs"]
mod faced;
mod gpu;
#[path = "../../r3d-commands/tests/common/hide.rs"]
mod hide;
#[path = "../../r3d-commands/tests/common/shod.rs"]
mod shod;
#[path = "../../r3d-commands/tests/common/worn.rs"]
mod worn;

use glam::Vec3;
use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::{CpuSolver, SimScene, Solver};
use r3d_sim_gpu::GpuSolver;
use serde_json::json;

fn garment(template: &str) -> SimScene {
    let mut s = Session::new(Project::new("Untitled"));
    for step in [
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
        json!({"type": "template.apply", "template": template}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene
}

/// A skirt 19 cm too wide at the waist stays on the hips on the GPU too
/// (`r3d-commands` `a_skirt_loose_at_the_waist_stays_on_the_hips`).
#[test]
fn a_skirt_loose_at_the_waist_stays_on_the_hips_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    s.run_step(
        &Step::from_value(
            json!({"type": "template.apply", "template": "straight_skirt",
            "sizes": {"waist_cm": 92}}),
        )
        .unwrap(),
    )
    .unwrap();
    let got = s
        .run_step(&Step::from_value(json!({"type": "avatar.get"})).unwrap())
        .unwrap();
    let hips = got["heights_cm"]["hips"].as_f64().unwrap() as f32 / 100.0;
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    let (_, high) = drape(&mut solver, &scene, 180);
    eprintln!("loose skirt on the GPU: top at {high:.3}, hips at {hips:.3}");
    assert!(high > hips + 0.08, "slid: top at {high}, hips at {hips}");
}

/// Trousers and dresses down to the floor walk over shoes, nothing in them
/// (spec 81), as on the CPU (`r3d-commands` `tests/shoes.rs`).
#[test]
fn long_garments_walk_over_shoes_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let walk = Animation::starting(AvatarMotion::Walk.into(), 0.0);
    for (template, length, shoes) in shod::LONG {
        let s = shod::dressed(template, length, shoes);
        let drape = shod::drape(&s, &walk);
        let mut solver = GpuSolver::new(gpu, drape.scene.clone()).unwrap();
        for _ in 0..220 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let what = format!("{template} over {shoes} on the GPU");
        shod::clear(&what, &drape, solver.positions(), 220.0 / 60.0);
    }
}

/// Bands around the neck and hats on the hair stay there without a pin
/// (spec 80), as on the CPU (`r3d-commands` `tests/hats.rs`).
#[test]
fn hats_and_neck_bands_stay_on_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let bands = worn::BANDS.map(|(width, height, angle, top)| {
        let s = worn::band(width, height, angle, top);
        (format!("{width} x {height} at {angle}, {top}"), s)
    });
    let hats = [("beret", "none"), ("beret", "long"), ("bucket_hat", "bob1")];
    let hats = hats.map(|(t, hair)| (format!("{t} on {hair}"), worn::worn(t, hair)));
    for (what, s) in bands.into_iter().chain(hats) {
        let drape = worn::drape(&s, None);
        let mut solver = GpuSolver::new(gpu, drape.scene.clone()).unwrap();
        for _ in 0..300 {
            solver.step(1.0 / 60.0).unwrap();
        }
        worn::stays(&what, &s, &drape, solver.positions(), None);
    }
}

/// Lapels folded back on a jacket worn open stay so over a walk, nothing
/// through anything (docs/physics.md, "A folded lapel").
#[test]
fn lapels_stay_folded_over_a_walk_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let s = faced::open_jacket(true);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let mut scene = drape.scene.clone();
    scene.motion = form.body_motion(&Animation::starting(AvatarMotion::Walk.into(), 0.0));
    let mut solver = GpuSolver::new(gpu, scene).unwrap();
    let mut widest = 0.0f32;
    for frame in 1..=390 {
        solver.step(1.0 / 60.0).unwrap();
        if frame >= 60 && frame % 30 == 0 {
            widest = widest.max(faced::lapel_opening(&s, &drape, solver.positions()));
        }
    }
    let through = faced::layer_crossings(&drape, solver.positions());
    eprintln!("lapels: {widest:.0} degrees open at most, {through} crossings");
    assert!(widest < 75.0, "{widest}");
    assert!(through < 15, "{through}");
}

/// A facing drawn mirrored and elsewhere on the board, and a lining sewn
/// to its other edge, drape inside the dress on the GPU as on the CPU
/// (`r3d-commands` `tests/layers.rs`), from starts moved by 10 µm.
#[test]
fn a_facing_and_a_lining_drape_inside_the_dress_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let drawn = |lined| faced::faced_dress(faced::Drawn::Elsewhere, lined);
    // The last by `facing.add`.
    for (lined, s) in [
        ("no", drawn(false)),
        ("yes", drawn(true)),
        ("made", faced::made_facings()),
    ] {
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
        for start in 0..3 {
            let mut scene = drape.scene.clone();
            for (i, p) in scene.particles.iter_mut().enumerate() {
                p.position.x += ((i * 7919 + start * 31) % 21) as f32 * 1e-6 - 1e-5;
            }
            let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
            for _ in 0..180 {
                solver.step(1.0 / 60.0).unwrap();
            }
            let x = solver.positions();
            let stats = solver.stats();
            let (through, wrong) = (faced::crossings(&drape, x), faced::wrong_side(&drape, x));
            eprintln!("lined {lined}, start {start}: {through} crossings, {wrong} wrong");
            assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
            assert!(through <= 5 && wrong == 0, "{through} crossings, {wrong}");
        }
    }
}

/// A facing and a lining in one neckline seam, over 8 starts moved by
/// 10 µm. A few small pinches come as they settle, depending on the start:
/// the facing's free lower corner, a shoulder, a side seam (6 crossings at
/// most between two layers).
#[test]
fn a_facing_and_a_lining_share_a_seam_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let s = faced::lined_neckline(faced::Drawn::Elsewhere);
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    for start in 0..8 {
        let mut scene = drape.scene.clone();
        for (i, p) in scene.particles.iter_mut().enumerate() {
            p.position.x += ((i * 7919 + start * 31) % 21) as f32 * 1e-6 - 1e-5;
        }
        let mut solver = GpuSolver::new(gpu, scene).unwrap();
        for _ in 0..180 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let x = solver.positions();
        let stats = solver.stats();
        let through = faced::crossings_by_pair(&drape, x);
        let wrong = faced::wrong_side(&drape, x);
        eprintln!("shared, start {start}: {through:?} crossings, {wrong} wrong");
        assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
        assert!(
            through.values().all(|n| *n <= 10) && wrong == 0,
            "{through:?}, {wrong}"
        );
    }
}

/// Lowest and highest point after `frames` frames, after the checks.
fn drape(solver: &mut dyn Solver, scene: &SimScene, frames: u32) -> (f32, f32) {
    for _ in 0..frames {
        solver.step(1.0 / 60.0).unwrap();
    }
    let p = solver.positions();
    assert!(p.iter().all(|v| v.is_finite()));
    let body = scene.collider.as_ref().unwrap();
    let inside = p
        .iter()
        .filter(|q| body.sample(**q).is_some_and(|c| c.distance < 0.0))
        .count();
    assert_eq!(inside, 0, "particles inside the body");
    let sunk = scene
        .triangles
        .iter()
        .map(|t| t.vertices.map(|i| p[i as usize]))
        .flat_map(|[a, b, c]| {
            [
                (a + b + c) / 3.0,
                (a + b) / 2.0,
                (b + c) / 2.0,
                (c + a) / 2.0,
            ]
        })
        .filter_map(|q| body.sample(q).map(|c| -c.distance))
        .fold(0.0f32, f32::max);
    assert!(sunk < 0.001, "triangles cut {sunk} m into the body");
    let stats = solver.stats();
    assert!(stats.max_seam_gap < 0.005, "seams open: {stats:?}");
    assert!(stats.max_closure_gap < 0.005, "unbuttoned: {stats:?}");
    let low = p.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let high = p.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    (low, high)
}

#[test]
fn starter_garments_drape_on_the_gpu_as_on_the_cpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    for template in [
        "t_shirt",
        "shirt",
        "trousers",
        "dress",
        "straight_skirt",
        "a_line_skirt",
        "circle_skirt",
        "leggings",
        "tote_bag",
    ] {
        let scene = garment(template);
        let on_gpu = drape(
            &mut GpuSolver::new(gpu, scene.clone()).unwrap(),
            &scene,
            180,
        );
        let on_cpu = drape(&mut CpuSolver::new(scene.clone()), &scene, 180);
        eprintln!("{template}: gpu {on_gpu:.3?}, cpu {on_cpu:.3?}");
        // Trousers hang from the waist by friction alone: the two contact
        // solvers let them settle about 3 cm apart (both at rest by 180
        // frames).
        let within = if template == "trousers" { 0.04 } else { 0.02 };
        assert!(
            (on_gpu.0 - on_cpu.0).abs() < within && (on_gpu.1 - on_cpu.1).abs() < within,
            "{template}: gpu {on_gpu:?} vs cpu {on_cpu:?}"
        );
    }
}

/// Skirts cut in three gathered tiers (spec 69) come to rest closed and
/// not through themselves on the GPU too (`r3d-commands`
/// `tests/flounces.rs`), at the CPU's height.
#[test]
fn tiered_skirts_come_to_rest_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    for template in ["straight_skirt", "a_line_skirt"] {
        let mut s = Session::new(Project::new("Untitled"));
        common::women_m(&mut s);
        s.run_step(
            &Step::from_value(json!({"type": "template.apply", "template": template,
                "sizes": {"length_cm": 60}, "tiers": 3}))
            .unwrap(),
        )
        .unwrap();
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
            .unwrap()
            .scene;
        let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
        let on_gpu = drape(&mut solver, &scene, 240);
        let (speed, through) = (solver.stats().max_speed, solver.crossings());
        let on_cpu = drape(&mut CpuSolver::new(scene.clone()), &scene, 240);
        eprintln!(
            "{template}, 3 tiers: gpu {on_gpu:.3?}, cpu {on_cpu:.3?}, \
             {speed:.3} m/s, {through} crossings"
        );
        assert!(speed < 0.3, "still moving at 4 s: {speed} m/s");
        assert_eq!(through, 0, "cloth through itself");
        assert!(
            (on_gpu.0 - on_cpu.0).abs() < 0.02 && (on_gpu.1 - on_cpu.1).abs() < 0.02,
            "gpu {on_gpu:?} vs cpu {on_cpu:?}"
        );
    }
}

/// Straps hold up on the GPU too a strapless dress that falls without
/// them (`r3d-commands` `tests/straps.rs`).
#[test]
fn straps_hold_a_dress_up_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    for width in [10, 6] {
        let (mut s, [front, back]) = common::tube();
        s.run_step(
            &Step::from_value(json!({"type": "strap.add",
                "front": {"edge": front, "at_mm": 180},
                "back": {"edge": back, "at_mm": 340}, "width_mm": width}))
            .unwrap(),
        )
        .unwrap();
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
            .unwrap()
            .scene;
        let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
        let on_gpu = drape(&mut solver, &scene, 240);
        let speed = solver.stats().max_speed;
        let on_cpu = drape(&mut CpuSolver::new(scene.clone()), &scene, 240);
        eprintln!("{width} mm straps: gpu {on_gpu:.4?}, cpu {on_cpu:.4?}, {speed:.3} m/s");
        assert!(speed < 0.3, "still moving at 4 s: {speed} m/s");
        // The hem hangs where the straps hold it: 48 cm up at the start.
        assert!(on_gpu.0 > 0.45, "fell: {on_gpu:?}");
        assert!(
            (on_gpu.0 - on_cpu.0).abs() < 0.01 && (on_gpu.1 - on_cpu.1).abs() < 0.01,
            "gpu {on_gpu:?} vs cpu {on_cpu:?}"
        );
    }
}

#[test]
fn a_t_shirt_drapes_on_an_imported_body_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    // The built-in body written in centimetres, Z up, its soles open.
    let body: r3d_core::Body = serde_json::from_value(json!({"masculinity": 0,
        "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}))
    .unwrap();
    let form = Form::of_body(
        &body,
        &Default::default(),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let mut obj = String::new();
    for p in &form.positions {
        obj += &format!(
            "v {} {} {}
",
            p.x * 100.0,
            -p.z * 100.0,
            p.y * 100.0
        );
    }
    for t in &form.triangles {
        if t.iter().any(|v| form.positions[*v as usize].y > 0.015) {
            obj += &format!(
                "f {} {} {}
",
                t[0] + 1,
                t[1] + 1,
                t[2] + 1
            );
        }
    }
    let loaded =
        r3d_commands::bodies::register(obj.as_bytes(), r3d_io::model::ModelFormat::Obj).unwrap();
    let mut s = Session::new(Project::new("Untitled"));
    for step in [
        json!({"type": "avatar.import_mesh", "file": "avatars/body.obj", "hash": loaded.hash}),
        json!({"type": "template.apply", "template": "t_shirt"}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let on_gpu = drape(
        &mut GpuSolver::new(gpu, scene.clone()).unwrap(),
        &scene,
        180,
    );
    let on_cpu = drape(&mut CpuSolver::new(scene.clone()), &scene, 180);
    assert!(
        (on_gpu.0 - on_cpu.0).abs() < 0.02 && (on_gpu.1 - on_cpu.1).abs() < 0.02,
        "gpu {on_gpu:?} vs cpu {on_cpu:?}"
    );
}

#[test]
fn a_t_shirt_comes_to_rest_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut solver = GpuSolver::new(gpu, garment("t_shirt")).unwrap();
    for _ in 0..240 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let before: Vec<Vec3> = solver.positions().to_vec();
    solver.step(1.0 / 60.0).unwrap();
    let speed = solver
        .positions()
        .iter()
        .zip(&before)
        .map(|(a, b)| a.distance(*b) * 60.0)
        .sum::<f32>()
        / before.len() as f32;
    assert!(speed < 0.01, "still moving at {speed} m/s on average");
}

#[test]
fn a_dress_walks_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("Untitled"));
    for step in [
        json!({"type": "avatar.set", "preset": "Women M", "body": {"masculinity": 0,
            "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}}),
        json!({"type": "template.apply", "template": "dress"}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    dress_walks(gpu, &s);
}

/// The built-in body imported from an OBJ (no skeleton in the file: ours
/// is placed on it, spec 27) walks in a dress on the GPU.
#[test]
fn a_dress_walks_on_an_imported_body_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let body: r3d_core::Body = serde_json::from_value(json!({"masculinity": 0,
        "height_cm": 168, "bust_cm": 90, "waist_cm": 73, "hips_cm": 98}))
    .unwrap();
    let form = Form::of_body(
        &body,
        &Default::default(),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let mut obj = String::new();
    for p in &form.positions {
        obj += &format!(
            "v {} {} {}
",
            p.x, p.y, p.z
        );
    }
    for t in &form.triangles {
        obj += &format!(
            "f {} {} {}
",
            t[0] + 1,
            t[1] + 1,
            t[2] + 1
        );
    }
    let loaded =
        r3d_commands::bodies::register(obj.as_bytes(), r3d_io::model::ModelFormat::Obj).unwrap();
    let mut s = Session::new(Project::new("Untitled"));
    for step in [
        json!({"type": "avatar.import_mesh", "file": "avatars/walker.obj", "hash": loaded.hash}),
        json!({"type": "template.apply", "template": "dress"}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    dress_walks(gpu, &s);
}

/// The dress of `s` walks on the GPU: 1.5 s of draping, a second of
/// easing in, a step cycle; it stays finite, outside the moving body,
/// sewn, and up on the shoulders.
fn dress_walks(gpu: &'static r3d_sim_gpu::GpuContext, s: &Session) {
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    scene.motion = form.body_motion(&Animation::starting(AvatarMotion::Walk.into(), 0.0));
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    let frames = 220;
    for _ in 0..frames {
        solver.step(1.0 / 60.0).unwrap();
    }
    let p = solver.positions();
    assert!(p.iter().all(|v| v.is_finite()));
    let (body, moving) = (
        scene.collider.as_ref().unwrap(),
        scene.motion.as_ref().unwrap(),
    );
    let t = frames as f32 / 60.0;
    let posed = r3d_sim::motion::Posed::new(moving.at(t - 1.0 / 1800.0), moving.at(t));
    let inside = p
        .iter()
        .filter_map(|q| r3d_sim::motion::touch(body, Some(&posed), *q))
        .map(|(c, _)| -c.distance)
        .fold(0.0f32, f32::max);
    assert!(inside < 0.003, "{inside} m inside the walking body");
    assert!(solver.stats().max_seam_gap < 0.01, "{:?}", solver.stats());
    let top = p.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    assert!(top > 1.2, "the dress slid down: {top}");
}

/// A shirt worn under trousers drapes tucked into them on the GPU as on
/// the CPU (`r3d-commands`' `a_shirt_under_trousers_is_tucked_in`): no
/// shirt shows through the trousers from the hips to under the waistband.
#[test]
fn a_shirt_under_trousers_is_tucked_in_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    for template in ["shirt", "trousers"] {
        s.run_step(
            &Step::from_value(json!({"type": "template.apply", "template": template})).unwrap(),
        )
        .unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    drape(&mut solver, &scene, 150);
    let x = solver.positions();
    let top = scene
        .triangles
        .iter()
        .filter(|t| t.garment == 1)
        .flat_map(|t| t.vertices)
        .map(|v| x[v as usize])
        .filter(|p| p.x.abs() < 0.1)
        .map(|p| p.y)
        .fold(0.0f32, f32::max);
    let seen = common::seen_through(&scene, x, 0, 1, 0.85, top - 0.03);
    assert!(
        seen.is_empty(),
        "shirt showing through the trousers below {top}: {:?}",
        seen.iter().map(|i| (i, x[*i])).collect::<Vec<_>>()
    );
}

/// Circle skirts worn over each other hang apart on the GPU as on the CPU
/// (`r3d-commands`' `a_circle_skirt_over_another_hangs_in_its_folds`).
#[test]
fn a_circle_skirt_over_another_hangs_in_its_folds_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    for _ in 0..2 {
        s.run_step(
            &Step::from_value(json!({"type": "template.apply", "template": "circle_skirt"}))
                .unwrap(),
        )
        .unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    drape(&mut solver, &scene, 180);
    let crossings = common::crossings_between(&scene, solver.positions());
    assert!(crossings < 100, "{crossings} crossings");
}

/// Five garments worn over each other, four of them gathered at the waist:
/// pushed all at once, the contacts between them let the layers through
/// one another (about 800 crossings against 200; docs/physics.md §6).
#[test]
fn layers_worn_over_each_other_do_not_go_through_one_another_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    for template in [
        "leggings",
        "dress",
        "circle_skirt",
        "circle_skirt",
        "circle_skirt",
    ] {
        s.run_step(
            &Step::from_value(json!({"type": "template.apply", "template": template})).unwrap(),
        )
        .unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    for _ in 0..60 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let crossings = common::crossings_between(&scene, solver.positions());
    assert!(crossings < 400, "{crossings} crossings");
}

/// A neckline bound at 95 % drapes on the GPU as on the CPU
/// (`r3d-commands` `tests/bindings.rs`).
#[test]
fn a_bound_neckline_drapes_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let s = common::bound_t_shirt(Some(95.0));
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let laid = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
    let scene = laid.scene.clone();
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    let on_gpu = drape(&mut solver, &scene, 240);
    let speed = solver.stats().max_speed;
    let mut cpu = CpuSolver::new(scene.clone());
    let on_cpu = drape(&mut cpu, &scene, 240);
    // How long the neckline is on the cloth, against its strip.
    let length = |x: &[Vec3]| -> f32 { laid.elastic_lengths(x).iter().map(|l| l.1).sum() };
    let strip: f32 = laid
        .elastic_lengths(cpu.positions())
        .iter()
        .map(|l| l.2)
        .sum();
    let (a, b) = (length(solver.positions()), length(cpu.positions()));
    eprintln!(
        "gpu {on_gpu:.4?} neck {a:.4}, cpu {on_cpu:.4?} neck {b:.4}, strip {strip:.4}, {speed:.3} m/s"
    );
    assert!(speed < 0.3, "still moving at 4 s: {speed} m/s");
    assert!((on_gpu.0 - on_cpu.0).abs() < 0.01 && (on_gpu.1 - on_cpu.1).abs() < 0.01);
    assert!((a - b).abs() < 0.01 && a < 1.04 * strip);
}

/// Three gathered tiers start in folds and come to rest on the GPU as on
/// the CPU (`r3d-commands` `tests/flounces.rs`).
#[test]
fn a_tiered_skirt_drapes_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    s.run_step(
        &Step::from_value(
            json!({"type": "template.apply", "template": "straight_skirt",
            "sizes": {"length_cm": 60}, "tiers": 3, "tier_ratio": 2}),
        )
        .unwrap(),
    )
    .unwrap();
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
    let on_gpu = drape(&mut solver, &scene, 240);
    let speed = solver.stats().max_speed;
    let on_cpu = drape(&mut CpuSolver::new(scene.clone()), &scene, 240);
    eprintln!("tiers: gpu {on_gpu:.4?}, cpu {on_cpu:.4?}, {speed:.3} m/s");
    assert!(speed < 0.3, "still moving at 4 s: {speed} m/s");
    assert!((on_gpu.0 - on_cpu.0).abs() < 0.02 && (on_gpu.1 - on_cpu.1).abs() < 0.02);
}

/// Garments in the leathers settle on the GPU as on the CPU
/// (`r3d-commands` `tests/leather.rs`).
#[test]
fn leathers_settle_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let skirts = hide::LEATHERS.map(|fabric| ("a_line_skirt", fabric));
    for (template, fabric) in skirts.into_iter().chain([("shirt", "cowhide")]) {
        let drape = hide::cut_in(template, fabric);
        let mut solver = GpuSolver::new(gpu, drape.scene.clone()).unwrap();
        hide::settles(&format!("{template} in {fabric}"), &drape, &mut solver);
    }
}
