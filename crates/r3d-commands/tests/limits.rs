//! Sizes no garment has: refused by commands and on load, rather than
//! computed until the memory is full.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use r3d_commands::drape::{DEFAULT_SPACING_MM, build};
use r3d_commands::{CommandError, Session, Step};
use r3d_core::{Localizable, Project};
use serde_json::{Value, json};

fn run(s: &mut Session, v: Value) -> Result<Value, CommandError> {
    s.run_step(&Step::from_value(v).unwrap())
}

fn square(side: f64) -> Value {
    json!({"type": "panel.create_polygon", "name": "P",
           "points": [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]})
}

#[test]
fn commands_refuse_sizes_out_of_reach() {
    let mut s = Session::new(Project::new("P"));
    let e = run(&mut s, square(3_000_000.0)).unwrap_err();
    assert_eq!(e.message().code, "too_large");
    assert!(s.project().panels().is_empty());
    let panel = run(&mut s, square(500.0)).unwrap()["created"][0].clone();
    let allowance = json!({"type": "panel.set_seam_allowance", "panel": panel, "mm": 1e13});
    let e = run(&mut s, allowance).unwrap_err();
    assert_eq!(e.message().code, "too_large");
}

#[test]
fn files_with_sizes_out_of_reach_are_refused() {
    let mut s = Session::new(Project::new("P"));
    run(&mut s, square(500.0)).unwrap();
    run(
        &mut s,
        json!({"type": "avatar.set", "body": {"masculinity": 0.0,
        "height_cm": 171.0, "bust_cm": 90.0, "waist_cm": 72.0, "hips_cm": 98.0}}),
    )
    .unwrap();
    let text = r3d_core::file::to_json(s.project()).unwrap();
    assert!(r3d_core::file::from_json(&text).is_ok());
    for (from, to) in [("500.0", "5e12"), ("171.0", "3000.0")] {
        assert!(text.contains(from));
        assert!(
            r3d_core::file::from_json(&text.replace(from, to)).is_err(),
            "{to}"
        );
    }
}

#[test]
fn too_much_cloth_is_refused_not_meshed() {
    let mut s = Session::new(Project::new("P"));
    let panel = run(&mut s, square(90_000.0)).unwrap()["created"][0].clone();
    run(
        &mut s,
        json!({"type": "panel.place", "panel": panel, "angle_deg": 0, "top_cm": 100}),
    )
    .unwrap();
    let e = build(s.project(), None, DEFAULT_SPACING_MM).err().unwrap();
    assert_eq!(e.message().code, "too_much_cloth");
}
