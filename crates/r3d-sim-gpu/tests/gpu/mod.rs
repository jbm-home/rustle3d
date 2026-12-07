//! One GPU device and solver context for the whole test process, never
//! dropped: devices made and dropped on worker threads can hang some
//! Windows drivers.

use std::sync::OnceLock;

use r3d_sim_gpu::GpuContext;

static CONTEXT: OnceLock<Option<GpuContext>> = OnceLock::new();

/// The test context, or `None` on machines without any GPU adapter. A
/// GPU that refuses the solver (a shader that does not compile, a limit
/// exceeded) fails the tests rather than skipping them.
pub fn context() -> Option<&'static GpuContext> {
    CONTEXT
        .get_or_init(|| {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    ..Default::default()
                }))
                .ok()?;
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                    // As the app asks (r3d_render::Gpu::from_adapter).
                    required_limits: wgpu::Limits {
                        max_buffer_size: adapter.limits().max_buffer_size,
                        max_storage_buffer_binding_size:
                            adapter.limits().max_storage_buffer_binding_size,
                        ..Default::default()
                    },
                    ..Default::default()
                }))
                .ok()?;
            match GpuContext::new(&device, &queue) {
                Ok(context) => Some(context),
                Err(e) => panic!("{e}"),
            }
        })
        .as_ref()
}
