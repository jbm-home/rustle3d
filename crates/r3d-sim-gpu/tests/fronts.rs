#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)] // test code
//! Buttoned fronts, both faced (docs/specs/85), on the GPU.

#[path = "../../r3d-commands/tests/common/mod.rs"]
mod common;
#[path = "../../r3d-commands/tests/common/faced.rs"]
mod faced;
mod gpu;

use faced::{Lapels, buttoned_jacket, lapel_opening, layer_crossings};
use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_sim::Solver;
use r3d_sim_gpu::GpuSolver;

/// A jacket buttoned up, then one with its lapels folded back above the
/// buttons, on two bodies: no tangle, and the lapels stay folded.
#[test]
fn buttoned_jackets_drape_with_both_fronts_faced() {
    let Some(context) = gpu::context() else {
        return;
    };
    for (lapels, size) in [
        (Lapels::None, None),
        (Lapels::Folded, None),
        (Lapels::Folded, Some(["women", "48"])),
        (Lapels::None, Some(["men", "50"])),
    ] {
        let s = buttoned_jacket(lapels, size);
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let drape = build(s.project(), Some(&form), DEFAULT_SPACING_MM).unwrap();
        let mut solver = GpuSolver::new(context, drape.scene.clone()).unwrap();
        for _ in 0..180 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let through = layer_crossings(&drape, solver.positions());
        let opened = lapel_opening(&s, &drape, solver.positions());
        eprintln!("{lapels:?} {size:?}: {through} crossings, lapels {opened} degrees open");
        assert!(through <= 10, "{lapels:?} {size:?}: {through} crossings");
        assert!(opened < 60.0, "{lapels:?} {size:?}: {opened} degrees");
    }
}
