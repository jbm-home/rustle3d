#ifndef RUNNER_SHARED_TEXTURE_H_
#define RUNNER_SHARED_TEXTURE_H_

#include <flutter_linux/flutter_linux.h>

// GPU textures that the Rust core renders into and Flutter composites
// without any copy. Each one is a GBM buffer on the GPU Flutter's EGL
// display runs on, shared as a dma-buf: the Rust side imports it into
// Vulkan (crates/r3d-ffi/src/surface.rs), Flutter's GL context samples it
// through an EGL image.
//
// Method channel `dev.rustle3d/texture`, as on macOS and Windows:
// - `adapter` → the device number (st_rdev) of the DRM render node
//   Flutter's EGL display runs on, for the Rust device;
// - `create` {width, height} → {textureId, surface (a pointer to the
//   buffer's dma-buf descriptor, in this process)};
// - `resize` {textureId, width, height} → {textureId, surface}: a new
//   buffer behind the same texture, shown from its first frame on;
// - `frame` {textureId, surface} → that buffer has a new frame;
// - `dispose` {textureId}.
//
// The bridge lives as long as `view`.
void shared_texture_bridge_attach(FlView* view);

#endif  // RUNNER_SHARED_TEXTURE_H_
