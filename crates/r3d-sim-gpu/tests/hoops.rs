#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! A skirt held open by hoops or a petticoat (docs/specs/88), on the GPU.

mod gpu;
#[path = "../../r3d-commands/tests/common/hooped.rs"]
mod hooped;

use hooped::{hem_width, hoops, run, walk, wearing, widths};
use r3d_sim::Solver;
use r3d_sim_gpu::GpuSolver;
use serde_json::json;

/// Ten seconds: a bell-shaped hoop skirt stood the first five, then turned
/// inside out from this same start.
#[test]
fn a_circle_skirt_stays_open_over_hoops_walking() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let worn = wearing(&[
        json!({"template": "circle_skirt", "sizes": {"length_cm": 98}}),
        json!({"template": "hoop_skirt"}),
    ]);
    let mut narrowest = f32::MAX;
    let (_, solver) = walk(
        &worn,
        2,
        10.0,
        |scene| GpuSolver::new(gpu, scene).unwrap(),
        |drape, time, s: &GpuSolver| {
            if time > 1.5 {
                let hem = hoops(drape)[0];
                narrowest = narrowest.min(widths(hem, s.positions())[0]);
            }
        },
    );
    assert!(narrowest > 0.85, "{narrowest} of its width");
    assert!(solver.crossings() <= 5, "{} crossings", solver.crossings());
}

/// Alone, a satin circle skirt's hem closes to half a metre between steps.
#[test]
fn a_satin_skirt_stands_out_over_a_petticoat_walking() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let mut worn = wearing(&[json!({"template": "circle_skirt", "sizes": {"length_cm": 98}})]);
    run(
        &mut worn,
        json!({"type": "garment.set_fabric", "fabric": "satin"}),
    );
    run(
        &mut worn,
        json!({"type": "template.apply", "template": "petticoat"}),
    );
    let mut narrowest = f32::MAX;
    let (_, solver) = walk(
        &worn,
        1,
        5.0,
        |scene| GpuSolver::new(gpu, scene).unwrap(),
        |drape, time, s: &GpuSolver| {
            if time > 1.5 {
                narrowest = narrowest.min(hem_width(&worn, drape, s.positions()));
            }
        },
    );
    assert!(narrowest > 0.72, "{narrowest} m across");
    assert!(solver.crossings() <= 5, "{} crossings", solver.crossings());
}
