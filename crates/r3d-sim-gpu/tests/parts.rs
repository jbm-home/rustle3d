#![allow(clippy::unwrap_used, clippy::panic)] // test code
//! A frame sent in parts (spec 90) gives the same drape, to the bit, as in
//! one go, whatever the parts' size; and it is given up between two parts.

#[path = "../../r3d-commands/tests/common/mod.rs"]
mod common;
mod gpu;

use r3d_commands::actions::AvatarMotion;
use r3d_commands::drape::{Animation, DEFAULT_SPACING_MM, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::{SUBSTEPS, SimScene, Solver, StepError, Superseded};
use r3d_sim_gpu::GpuSolver;
use serde_json::json;

fn outfit(templates: &[&str], walks: bool) -> SimScene {
    let mut s = Session::new(Project::new("Untitled"));
    common::women_m(&mut s);
    for t in templates {
        let step = json!({"type": "template.apply", "template": t});
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    let mut scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
        .unwrap()
        .scene;
    if walks {
        scene.motion = form.body_motion(&Animation::starting(AvatarMotion::Walk.into(), 0.0));
    }
    scene
}

fn same_in_parts(scene: &SimScene) {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut solvers = [Some(SUBSTEPS), Some(1), None].map(|part| {
        let mut solver = GpuSolver::new(gpu, scene.clone()).unwrap();
        solver.set_part_substeps(part);
        solver
    });
    for frame in 0..300 {
        for s in &mut solvers {
            s.step(1.0 / 60.0).unwrap();
        }
        let [whole, single, timed] = &solvers;
        for other in [single, timed] {
            let bits = |s: &GpuSolver| -> Vec<[u32; 3]> {
                let of = |p: &glam::Vec3| p.to_array().map(f32::to_bits);
                s.positions().iter().map(of).collect()
            };
            assert!(bits(whole) == bits(other), "frame {frame} differs");
        }
    }
}

#[test]
fn a_t_shirt_is_the_same_in_parts() {
    same_in_parts(&outfit(&["t_shirt"], false));
}

#[test]
fn a_shirt_and_trousers_are_the_same_in_parts() {
    same_in_parts(&outfit(&["trousers", "shirt"], false));
}

#[test]
fn a_walking_dress_is_the_same_in_parts() {
    same_in_parts(&outfit(&["dress"], true));
}

#[test]
fn a_frame_is_given_up_between_two_parts() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut solver = GpuSolver::new(gpu, outfit(&["t_shirt"], false)).unwrap();
    let orders = Superseded::default();
    solver.heed(orders.clone());
    solver.step(1.0 / 60.0).unwrap();
    let (time, before) = (solver.time(), solver.positions().to_vec());
    solver.set_part_substeps(Some(1));
    orders.sent();
    assert_eq!(solver.step(1.0 / 60.0), Err(StepError::GivenUp));
    assert_eq!((solver.time(), solver.positions()), (time, &before[..]));
}
