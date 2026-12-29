//! Garments in the leathers (spec 87), and what the CPU and the GPU tests
//! check of them alike.

use r3d_commands::drape::{DEFAULT_SPACING_MM, Drape, Form, build};
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::Solver;
use serde_json::json;

/// The leathers, as `garment.set_fabric` names them.
#[allow(dead_code)] // each test file uses its part
pub const LEATHERS: [&str; 5] = [
    "lambskin",
    "cowhide",
    "suede",
    "imitation_leather",
    "patent",
];

/// `template` cut in `fabric`, about to drape.
pub fn cut_in(template: &str, fabric: &str) -> Drape {
    let mut s = Session::new(Project::new("t"));
    super::common::women_m(&mut s);
    for step in [
        json!({"type": "template.apply", "template": template}),
        json!({"type": "garment.set_fabric", "fabric": fabric}),
    ] {
        s.run_step(&Step::from_value(step).unwrap()).unwrap();
    }
    let form = Form::of_project(s.project()).unwrap().unwrap();
    build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap()
}

/// Six seconds on: at rest, closed, through nothing.
pub fn settles(what: &str, drape: &Drape, solver: &mut dyn Solver) {
    for _ in 0..360 {
        solver.step(1.0 / 60.0).unwrap();
    }
    let stats = solver.stats();
    let crossed = super::common::crossings_between(&drape.scene, solver.positions());
    eprintln!("{what}: {crossed} crossings, {stats:?}");
    assert!(solver.positions().iter().all(|p| p.is_finite()), "{what}");
    assert!(stats.max_seam_gap < 0.005, "{what}: {stats:?}");
    assert!(stats.max_speed < 0.1, "{what}: {stats:?}");
    assert_eq!(crossed, 0, "{what}");
}
