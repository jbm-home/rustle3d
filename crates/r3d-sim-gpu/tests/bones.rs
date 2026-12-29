#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code
//! The bustier its bones hold up (docs/specs/82), on the GPU.

mod gpu;
#[path = "../../r3d-commands/tests/common/strapless.rs"]
mod strapless;

use r3d_sim_gpu::GpuSolver;
use serde_json::json;
use strapless::{BODIES, bustier, walk};

#[test]
fn a_bustier_stays_up_walking() {
    let Some(gpu) = gpu::context() else {
        return;
    };
    let (slip, _, _) = walk(&bustier(BODIES[3], json!({})), 1, 3.0, |scene| {
        GpuSolver::new(gpu, scene).unwrap()
    });
    assert!(slip.after < 0.01 && slip.walking < 0.01, "{slip:?}");
}
