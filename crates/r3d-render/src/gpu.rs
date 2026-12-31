//! GPU device and queue.

/// Errors from GPU setup or readback.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no suitable GPU adapter: {0}")]
    Adapter(String),
    #[error("cannot create the GPU device: {0}")]
    Device(String),
    #[error("GPU readback failed: {0}")]
    Readback(String),
    #[error("cannot encode PNG: {0}")]
    Png(String),
    #[error("an image of {width} × {height} pixels is too large")]
    TooLarge { width: u32, height: u32 },
}

/// A device and its queue, shared by every renderer.
#[derive(Debug, Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// A device without any window (CLI, MCP, tests).
    pub fn headless() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .map_err(|e| RenderError::Adapter(e.to_string()))?;
        Self::from_adapter(&adapter)
    }

    /// A device on a given adapter (e.g. the one the UI texture lives on),
    /// with buffers as large as the adapter allows: the cloth solver's
    /// self-collision lists outgrow wgpu's default 128 MiB on a smocked
    /// top. Where Vulkan can import dma-bufs, that too: the Linux app
    /// renders its views into buffers shared with the UI.
    pub fn from_adapter(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rustle3d"),
            required_features: adapter.features() & wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF,
            required_limits: large_buffers(adapter),
            ..Default::default()
        }))
        .map_err(|e| RenderError::Device(e.to_string()))?;
        Ok(Self { device, queue })
    }

    /// Wait until `work` is done, and not what others sent after it: the
    /// cloth solver shares this device.
    pub fn wait(&self, work: wgpu::SubmissionIndex) -> Result<(), RenderError> {
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(work),
                timeout: None,
            })
            .map(|_| ())
            .map_err(|e| RenderError::Readback(e.to_string()))
    }
}

/// wgpu's default limits, with the adapter's own largest buffer sizes.
fn large_buffers(adapter: &wgpu::Adapter) -> wgpu::Limits {
    let own = adapter.limits();
    wgpu::Limits {
        max_buffer_size: own.max_buffer_size,
        max_storage_buffer_binding_size: own.max_storage_buffer_binding_size,
        ..Default::default()
    }
}
