#![allow(clippy::unwrap_used, clippy::indexing_slicing)] // test code
//! A piece sewn to itself around a leg or the body starts as a closed
//! ring around it, and stays on (docs/specs/03-arrangement.md).

mod common;
#[path = "common/worn.rs"]
mod worn;

use r3d_commands::Session;
use r3d_commands::drape::DEFAULT_SPACING_MM;
use r3d_commands::drape::{Drape, Form, build, fallen};
use r3d_core::{PanelId, Project};
use r3d_sim::{CpuSolver, Solver};
use serde_json::{Value, json};

use worn::{run, start_gap};

/// A straight band sewn to itself on the women's M body, and its drape.
fn ring(around: &str, width: f64, height: f64, angle: i32, top: f64) -> Drape {
    let mut s = Session::new(Project::new("t"));
    common::women_m(&mut s);
    let out = run(
        &mut s,
        json!({"type": "panel.create_rect", "name": "Band", "width": width, "height": height}),
    );
    let id: PanelId = serde_json::from_value(out["created"][0].clone()).unwrap();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": id, "around": around, "angle_deg": angle,
            "top_cm": top, "offset_mm": 10}),
    );
    let c: Vec<Value> = common::piece(&s, "Band").edges;
    run(
        &mut s,
        json!({"type": "seam.add", "a": {"edge": c[1]}, "b": {"edge": c[3]}}),
    );
    let form = Form::of_project(s.project()).unwrap().unwrap();
    build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap()
}

#[test]
fn a_band_sewn_to_itself_starts_closed_and_stays_on() {
    for (around, width, height, angle, top) in [
        ("left_leg", 380.0, 300.0, 0, 38.0),
        ("right_leg", 360.0, 300.0, 180, 38.0),
        ("left_leg", 360.0, 300.0, 90, 38.0),
        ("body", 760.0, 60.0, 180, 105.0),
        ("body", 740.0, 60.0, 0, 105.0),
        ("body", 740.0, 60.0, 90, 105.0),
    ] {
        let what = format!("{around} {width} mm at {angle}°");
        let drape = ring(around, width, height, angle, top);
        assert!(start_gap(&drape) < 1e-3, "{what}: {}", start_gap(&drape));
        let mut solver = CpuSolver::new(drape.scene.clone());
        for _ in 0..120 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let x = solver.positions();
        assert_eq!(fallen(&drape, x, None), [], "{what}");
        // Seen from above, there is cloth on every side of its middle.
        let mean = x.iter().sum::<glam::Vec3>() / x.len() as f32;
        let mut sides = [false; 8];
        for p in x {
            let turn = (p.x - mean.x).atan2(p.z - mean.z) / std::f32::consts::TAU + 0.5;
            sides[(turn * 8.0) as usize % 8] = true;
        }
        assert_eq!(sides, [true; 8], "{what}");
    }
}
