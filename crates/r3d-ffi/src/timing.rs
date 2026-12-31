//! Where the time of a view's frame goes, for the `views` benchmark
//! (docs/physics.md §7).

use std::time::Duration;

use crate::api::engine::{ApiError, Engine};

/// The time of one frame of a view.
#[derive(Debug, Clone, Copy)]
pub struct ViewTimes {
    /// Building what is drawn, on the CPU (the locks included).
    pub build: Duration,
    /// Packing it, uploading it and encoding the draws.
    pub send: Duration,
    /// Waiting for the GPU.
    pub wait: Duration,
}

impl ViewTimes {
    pub fn total_ms(&self) -> f64 {
        (self.build + self.send + self.wait).as_secs_f64() * 1000.0
    }
}

/// [`Engine::render_view`], with where the time went.
pub fn render_view(engine: &Engine, view: u32) -> Result<Option<ViewTimes>, ApiError> {
    engine.render_timed(view)
}
