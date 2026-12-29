//! Leathers (spec 87): how garments in them settle, and the longer stitches
//! suggested on them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

mod common;
#[path = "common/hide.rs"]
mod hide;

use r3d_commands::fabric_fit::cantilever_drop;
use r3d_commands::{Session, Step};
use r3d_core::Project;
use r3d_sim::{CpuSolver, FabricPreset};
use serde_json::{Value, json};

fn settle(template: &str, fabric: &str) {
    let drape = hide::cut_in(template, fabric);
    let mut solver = CpuSolver::new(drape.scene.clone());
    hide::settles(&format!("{template} in {fabric}"), &drape, &mut solver);
}

/// The softest, the stiffest and the stretchiest; all five on the GPU
/// (`r3d-sim-gpu` `tests/garments.rs`).
#[test]
fn skirts_in_leather_settle() {
    for fabric in ["suede", "cowhide", "imitation_leather"] {
        settle("a_line_skirt", fabric);
    }
}

#[test]
fn a_buttoned_shirt_in_cowhide_settles() {
    settle("shirt", "cowhide");
}

#[test]
fn stitches_are_longer_on_a_leather() {
    let mut s = Session::new(Project::new("t"));
    let mut run = |v: Value| s.run_step(&Step::from_value(v).unwrap()).unwrap();
    let square = json!({"type": "panel.create_rect", "origin": [0, 0], "width": 400,
        "height": 300});
    let made = run(square);
    let stitch = |made: &Value, edge: usize| json!({"type": "topstitch.add", "side": {"edge": made["created"][edge]}});
    run(stitch(&made, 5));
    run(json!({"type": "garment.set_fabric", "fabric": "suede"}));
    run(stitch(&made, 7));
    let list = run(json!({"type": "detail.list"}));
    let lengths: Vec<_> = list["topstitches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["stitch_mm"].as_f64().unwrap())
        .collect();
    assert_eq!(lengths, [3.0, 3.5]);
}

/// Strips held out 7.5 cm past a table's edge fall by their stiffness for
/// their weight: the three supple ones alike, then the patent, the cowhide
/// the least.
#[test]
fn leathers_fall_by_their_stiffness() {
    use FabricPreset::{Cowhide, ImitationLeather, Lambskin, Patent, Suede};
    let [lamb, suede, film, patent, cow] = [Lambskin, Suede, ImitationLeather, Patent, Cowhide]
        .map(|fabric| cantilever_drop(fabric.params(), 75.0).unwrap());
    eprintln!("drops: {lamb:.1} {suede:.1} {film:.1} {patent:.1} {cow:.1} mm");
    for supple in [lamb, suede, film] {
        assert!(supple > patent + 5.0, "{supple} {patent}");
    }
    assert!(patent > cow + 5.0, "{patent} {cow}");
}
