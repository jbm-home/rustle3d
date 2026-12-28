#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! A zipper over the seams it crosses closes on the GPU as on the CPU
//! (`r3d-commands` `a_zipper_closes_over_the_seams_it_crosses`).

#[path = "../../r3d-commands/tests/common/mod.rs"]
mod common;
mod gpu;
#[path = "../../r3d-commands/tests/common/zipped.rs"]
mod zipped;

use r3d_commands::drape::{DEFAULT_SPACING_MM, Form, build};
use r3d_sim::Solver;
use r3d_sim_gpu::GpuSolver;

#[test]
fn a_zipper_closes_over_the_seams_it_crosses_on_the_gpu() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    for open_mm in [0.0, 350.0] {
        let (s, _) = zipped::skirt(open_mm);
        let form = Form::of_project(s.project()).unwrap().unwrap();
        let scene = build(s.project(), Some(&form), DEFAULT_SPACING_MM)
            .unwrap()
            .scene;
        let mut solver = GpuSolver::new(gpu, scene).unwrap();
        for _ in 0..240 {
            solver.step(1.0 / 60.0).unwrap();
        }
        let st = solver.stats();
        assert!(st.max_closure_gap < 0.002, "{open_mm}: {st:?}");
        assert!(st.max_seam_gap < 0.002, "{open_mm}: {st:?}");
    }
}
