//! Wrapping a texture owned by the UI compositor as a wgpu render target.
//!
//! The UI side creates a GPU texture, registers it with Flutter as an
//! external texture and passes its handle here. We open the same memory on
//! wgpu's device, so what we render is composited by Flutter without any
//! copy.
//!
//! - macOS: an `IOSurfaceRef` pointer, wrapped as a Metal texture.
//! - Windows: the NT handle of a D3D11 texture created on Flutter's
//!   adapter, opened as a D3D12 resource. The device must live on that
//!   adapter, so [`ui_gpu`] picks it by the LUID the runner reports.
//! - Linux: a pointer to the runner's descriptor of a GBM buffer (a
//!   dma-buf), imported into Vulkan with its DRM format modifier. The
//!   device must live on the GPU of Flutter's EGL display, so [`ui_gpu`]
//!   picks it by the render node the runner reports.
//!
//! Elsewhere (and whenever wrapping fails) the UI reads the pixels back.

use std::sync::Mutex;

use r3d_render::Gpu;

/// The adapter the UI composites on (Windows: its LUID; Linux: the device
/// number of its DRM render node), set by the UI before the first view.
static UI_ADAPTER: Mutex<Option<i64>> = Mutex::new(None);

/// Remember the adapter the UI composites on.
pub(crate) fn set_ui_adapter(adapter: i64) {
    if let Ok(mut slot) = UI_ADAPTER.lock() {
        *slot = Some(adapter);
    }
}

/// The app's GPU device, made once and shared by every view, engine and
/// thumbnail.
static APP_GPU: Mutex<Option<Gpu>> = Mutex::new(None);

/// The app's GPU: on the UI's adapter when it is known and found,
/// otherwise the default one. Made on first use and kept for the life of
/// the process: a device per thumbnail, made and dropped on worker
/// threads, hung the app on Windows (the GPU driver, unloading on a
/// thread's exit, waited for another thread under the loader lock).
pub(crate) fn ui_gpu() -> Result<Gpu, r3d_render::RenderError> {
    let mut slot = APP_GPU
        .lock()
        .map_err(|_| r3d_render::RenderError::Device("GPU lock poisoned".into()))?;
    if let Some(gpu) = slot.as_ref() {
        return Ok(gpu.clone());
    }
    let adapter = UI_ADAPTER.lock().ok().and_then(|slot| *slot);
    let gpu = match adapter.and_then(gpu_on_adapter) {
        Some(gpu) => gpu,
        None => Gpu::headless()?,
    };
    *slot = Some(gpu.clone());
    Ok(gpu)
}

/// The texture descriptor of a UI surface of `width × height`.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn descriptor(width: u32, height: u32) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("ui surface"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    }
}

/// Wrap the IOSurface at `surface` (an `IOSurfaceRef` pointer from this
/// process) as a `Bgra8Unorm` render target of `width × height`.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(crate) fn wrap_ui_surface(
    device: &wgpu::Device,
    surface: u64,
    width: u32,
    height: u32,
) -> Result<wgpu::Texture, String> {
    use std::ptr::NonNull;

    use objc2_core_foundation::CFRetained;
    use objc2_io_surface::IOSurfaceRef;
    use objc2_metal::{
        MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType,
        MTLTextureUsage,
    };
    use wgpu::hal::api::Metal;

    let ptr = NonNull::new(surface as usize as *mut IOSurfaceRef)
        .ok_or_else(|| "null IOSurface pointer".to_owned())?;
    // SAFETY: `surface` is an IOSurfaceRef created by the Swift side of this
    // process, which keeps it alive while the Flutter texture is registered.
    // We take our own +1 reference, released when `retained` drops below
    // (the Metal texture keeps the IOSurface alive on its own).
    let retained: CFRetained<IOSurfaceRef> = unsafe { CFRetained::retain(ptr) };

    // SAFETY: we only read the raw Metal device to create a texture on it;
    // the hal guard does not outlive this function.
    let hal_device = unsafe { device.as_hal::<Metal>() }
        .ok_or_else(|| "the GPU device is not a Metal device".to_owned())?;
    let desc = MTLTextureDescriptor::new();
    desc.setTextureType(MTLTextureType::Type2D);
    desc.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
    // SAFETY: plain setters on a fresh descriptor; sizes are in range
    // (Flutter only creates textures within the window size).
    unsafe {
        desc.setWidth(width as usize);
        desc.setHeight(height as usize);
        desc.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        desc.setStorageMode(MTLStorageMode::Shared);
    }
    let raw = hal_device
        .raw_device()
        .newTextureWithDescriptor_iosurface_plane(&desc, &retained, 0)
        .ok_or_else(|| "Metal refused the IOSurface texture".to_owned())?;

    let copy_size = wgpu::hal::CopyExtent {
        width,
        height,
        depth: 1,
    };
    // SAFETY: `raw` is a 2D, single-mip, BGRA8 texture of exactly
    // `width × height`, matching the format and size we declare.
    let hal_texture = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            raw,
            wgpu::TextureFormat::Bgra8Unorm,
            MTLTextureType::Type2D,
            1,
            1,
            copy_size,
            None,
        )
    };
    drop(hal_device);
    // SAFETY: the hal texture was created on this device with the
    // descriptor below.
    let texture = unsafe {
        device.create_texture_from_hal::<Metal>(
            hal_texture,
            &descriptor(width, height),
            wgpu::TextureUses::UNINITIALIZED,
        )
    };
    Ok(texture)
}

/// Open the shared D3D11 texture behind the NT handle `surface` (from the
/// runner, same process) as a `Bgra8Unorm` render target of
/// `width × height`. Fails when the device is not on the texture's adapter.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn wrap_ui_surface(
    device: &wgpu::Device,
    surface: u64,
    width: u32,
    height: u32,
) -> Result<wgpu::Texture, String> {
    use wgpu::hal::api::Dx12;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESOURCE_DIMENSION_TEXTURE2D, ID3D12Resource,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    let handle = HANDLE(surface as usize as *mut std::ffi::c_void);
    if handle.is_invalid() {
        return Err("invalid shared texture handle".to_owned());
    }
    // SAFETY: we only read the raw D3D12 device to open a resource on it;
    // the hal guard does not outlive this function.
    let hal_device = unsafe { device.as_hal::<Dx12>() }
        .ok_or_else(|| "the GPU device is not a D3D12 device".to_owned())?;
    let mut resource: Option<ID3D12Resource> = None;
    // SAFETY: `handle` is an NT handle the runner created for a shared
    // texture and keeps open while the Flutter texture is registered; the
    // resource takes its own reference to the memory.
    unsafe {
        hal_device
            .raw_device()
            .OpenSharedHandle(handle, &mut resource)
    }
    .map_err(|e| format!("cannot open the shared texture: {e}"))?;
    let resource = resource.ok_or_else(|| "no shared texture behind the handle".to_owned())?;
    // SAFETY: a plain query on a live resource.
    let desc = unsafe { resource.GetDesc() };
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
        || desc.Width != u64::from(width)
        || desc.Height != height
        || desc.MipLevels != 1
        || desc.SampleDesc.Count != 1
    {
        return Err("the shared texture is not the expected BGRA8 target".to_owned());
    }
    // SAFETY: just checked: a 2D, single-mip, single-sample BGRA8 texture of
    // exactly `width × height`, created with a render-target binding.
    let hal_texture = unsafe {
        wgpu::hal::dx12::Device::texture_from_raw(
            resource,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureDimension::D2,
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            1,
            1,
        )
    };
    drop(hal_device);
    // SAFETY: the hal texture was opened on this device and matches the
    // descriptor; a freshly opened shared resource is in the common state.
    let texture = unsafe {
        device.create_texture_from_hal::<Dx12>(
            hal_texture,
            &descriptor(width, height),
            wgpu::TextureUses::UNINITIALIZED,
        )
    };
    Ok(texture)
}

/// The runner's description of a shared buffer (`R3dDmaBuf` in
/// app/linux/runner/shared_texture.cc): keep both in step.
#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy)]
struct DmaBuf {
    fd: i32,
    fourcc: u32,
    width: u32,
    height: u32,
    stride: u32,
    offset: u32,
    modifier: u64,
}

/// DRM's ARGB8888: B, G, R, A bytes in memory, wgpu's `Bgra8Unorm`.
#[cfg(target_os = "linux")]
const DRM_FORMAT_ARGB8888: u32 = u32::from_le_bytes(*b"AR24");

/// Import the dma-buf the runner describes at `surface` (a pointer to its
/// `R3dDmaBuf`, same process) as a `Bgra8Unorm` render target of
/// `width × height`. Fails when the device cannot import dma-bufs or the
/// buffer's layout.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub(crate) fn wrap_ui_surface(
    device: &wgpu::Device,
    surface: u64,
    width: u32,
    height: u32,
) -> Result<wgpu::Texture, String> {
    use std::os::fd::BorrowedFd;

    use wgpu::hal::api::Vulkan;

    let ptr = surface as usize as *const DmaBuf;
    if ptr.is_null() || !ptr.is_aligned() {
        return Err("invalid dma-buf descriptor pointer".to_owned());
    }
    // SAFETY: `surface` points to the descriptor of a buffer the runner
    // made in this process and keeps while its Flutter texture may show
    // it; we copy it at once.
    let dmabuf = unsafe { ptr.read() };
    if dmabuf.fd < 0
        || dmabuf.fourcc != DRM_FORMAT_ARGB8888
        || dmabuf.width != width
        || dmabuf.height != height
    {
        return Err("the dma-buf is not the expected BGRA8 target".to_owned());
    }
    // SAFETY: the descriptor's fd stays open as long as its buffer; we only
    // duplicate it, and Vulkan takes the duplicate.
    let fd = unsafe { BorrowedFd::borrow_raw(dmabuf.fd) }
        .try_clone_to_owned()
        .map_err(|e| format!("cannot duplicate the dma-buf: {e}"))?;
    // SAFETY: we only read the raw Vulkan device to import an image on it;
    // the hal guard does not outlive this function.
    let hal_device = unsafe { device.as_hal::<Vulkan>() }
        .ok_or_else(|| "the GPU device is not a Vulkan device".to_owned())?;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let hal_desc = wgpu::hal::TextureDescriptor {
        label: Some("ui surface"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUses::COLOR_TARGET,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };
    // SAFETY: `fd` is a dma-buf of a single-plane ARGB8888 buffer of
    // `width × height` (checked above) whose modifier, stride and offset
    // the runner read from GBM. The call fails, without leaking the fd,
    // when the device lacks `VULKAN_EXTERNAL_MEMORY_DMA_BUF` or the layout.
    let hal_texture = unsafe {
        hal_device.texture_from_dmabuf_fd(
            fd,
            &hal_desc,
            dmabuf.modifier,
            u64::from(dmabuf.stride),
            u64::from(dmabuf.offset),
        )
    }
    .map_err(|e| format!("Vulkan refused the dma-buf: {e}"))?;
    drop(hal_device);
    // SAFETY: the hal texture was imported on this device with the
    // descriptor below; its contents are undefined until the first render.
    let texture = unsafe {
        device.create_texture_from_hal::<Vulkan>(
            hal_texture,
            &descriptor(width, height),
            wgpu::TextureUses::UNINITIALIZED,
        )
    };
    Ok(texture)
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub(crate) fn wrap_ui_surface(
    _device: &wgpu::Device,
    _surface: u64,
    _width: u32,
    _height: u32,
) -> Result<wgpu::Texture, String> {
    Err("shared UI textures are not implemented on this platform".to_owned())
}

/// A device on the D3D12 adapter with this LUID, if there is one.
#[cfg(windows)]
#[allow(unsafe_code)]
fn gpu_on_adapter(luid: i64) -> Option<Gpu> {
    use wgpu::hal::api::Dx12;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
    let adapter = adapters.into_iter().find(|adapter| {
        // SAFETY: we only query the raw DXGI adapter's description; the hal
        // guard does not outlive this closure.
        unsafe { adapter.as_hal::<Dx12>() }
            .and_then(|hal| unsafe { hal.raw_adapter().GetDesc1() }.ok())
            .is_some_and(|desc| {
                let id = desc.AdapterLuid;
                (i64::from(id.HighPart) << 32 | i64::from(id.LowPart)) == luid
            })
    })?;
    Gpu::from_adapter(&adapter).ok()
}

/// A device on the Vulkan adapter behind the DRM render node whose device
/// number is `rdev` (from `stat`), matched by PCI address through sysfs.
#[cfg(target_os = "linux")]
fn gpu_on_adapter(rdev: i64) -> Option<Gpu> {
    let pci = render_node_pci_address(rdev)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let adapter = adapters
        .into_iter()
        .find(|adapter| adapter.get_info().device_pci_bus_id == pci)?;
    Gpu::from_adapter(&adapter).ok()
}

/// The PCI address (`0000:00:02.0`) of the GPU behind the character device
/// `rdev`: the name of its sysfs `device` link.
#[cfg(target_os = "linux")]
fn render_node_pci_address(rdev: i64) -> Option<String> {
    let (major, minor) = major_minor(u64::try_from(rdev).ok()?);
    let link = std::fs::read_link(format!("/sys/dev/char/{major}:{minor}/device")).ok()?;
    Some(link.file_name()?.to_str()?.to_owned())
}

/// The major and minor numbers of a device number (glibc's `major` and
/// `minor`).
#[cfg(target_os = "linux")]
fn major_minor(rdev: u64) -> (u64, u64) {
    let major = ((rdev >> 32) & 0xffff_f000) | ((rdev >> 8) & 0x0000_0fff);
    let minor = ((rdev >> 12) & 0xffff_ff00) | (rdev & 0x0000_00ff);
    (major, minor)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn gpu_on_adapter(_adapter: i64) -> Option<Gpu> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn device_numbers_split_as_glibc_does() {
        // makedev(226, 128): /dev/dri/renderD128.
        assert_eq!(major_minor(0xe280), (226, 128));
        // makedev(4095, 1048575): every bit of the classic 12-bit major
        // and 20-bit minor.
        assert_eq!(major_minor(0xffff_ffff), (0xfff, 0xf_ffff));
        // makedev(4096, 1): a major past 12 bits, in the high word.
        assert_eq!(major_minor(0x1000_0000_0001), (0x1000, 1));
    }
}
