#include "shared_texture.h"

#include <drm_fourcc.h>
#include <epoxy/egl.h>
#include <epoxy/gl.h>
#include <fcntl.h>
#include <gbm.h>
#include <gdk/gdk.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif
#ifdef GDK_WINDOWING_WAYLAND
#include <gdk/gdkwayland.h>
#endif
#include <sys/stat.h>
#include <unistd.h>

#include <cstdint>
#include <cstring>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <utility>
#include <vector>

// EGL_EXT_device_drm_render_node, newer than some libepoxy headers.
#ifndef EGL_DRM_RENDER_NODE_FILE_EXT
#define EGL_DRM_RENDER_NODE_FILE_EXT 0x3377
#endif

namespace {

// The layout of one dma-buf, read by the Rust side through the `surface`
// pointer (`DmaBuf` in crates/r3d-ffi/src/surface.rs): keep both in step.
struct R3dDmaBuf {
  int32_t fd;
  uint32_t fourcc;
  uint32_t width;
  uint32_t height;
  uint32_t stride;
  uint32_t offset;
  uint64_t modifier;
};

// The GBM device on Flutter's render node, shared by its buffers. Every
// GBM call holds `lock`: buffers are made on the platform thread and may
// be freed on the raster thread.
struct Gbm {
  int fd = -1;
  gbm_device* device = nullptr;
  std::mutex lock;

  ~Gbm() {
    if (device != nullptr) {
      gbm_device_destroy(device);
    }
    if (fd >= 0) {
      close(fd);
    }
  }
};

// One shared buffer: a single-plane BGRA8 (DRM ARGB8888) GBM buffer and
// its dma-buf.
struct Buffer {
  std::shared_ptr<Gbm> gbm;
  gbm_bo* bo = nullptr;
  R3dDmaBuf dmabuf = {-1, 0, 0, 0, 0, 0, 0};

  ~Buffer() {
    if (dmabuf.fd >= 0) {
      close(dmabuf.fd);
    }
    if (bo != nullptr) {
      std::lock_guard<std::mutex> guard(gbm->lock);
      gbm_bo_destroy(bo);
    }
  }

  int64_t pointer() const {
    return static_cast<int64_t>(reinterpret_cast<intptr_t>(&dmabuf));
  }
};

// Whether the Rust side can import `bo`: one plane, a known layout.
bool Importable(gbm_bo* bo) {
  return gbm_bo_get_plane_count(bo) == 1 &&
         gbm_bo_get_modifier(bo) != DRM_FORMAT_MOD_INVALID;
}

// A render-target buffer of `width × height` in the driver's own layout,
// or linear when that layout has more than one plane.
std::shared_ptr<Buffer> MakeBuffer(const std::shared_ptr<Gbm>& gbm, int width,
                                   int height) {
  if (width <= 0 || height <= 0) {
    return nullptr;
  }
  auto buffer = std::make_shared<Buffer>();
  buffer->gbm = gbm;
  {
    std::lock_guard<std::mutex> guard(gbm->lock);
    gbm_bo* bo = gbm_bo_create(gbm->device, width, height, GBM_FORMAT_ARGB8888,
                               GBM_BO_USE_RENDERING);
    if (bo != nullptr && !Importable(bo)) {
      gbm_bo_destroy(bo);
      bo = nullptr;
    }
    if (bo == nullptr) {
      const uint64_t linear = DRM_FORMAT_MOD_LINEAR;
      bo = gbm_bo_create_with_modifiers2(gbm->device, width, height,
                                         GBM_FORMAT_ARGB8888, &linear, 1,
                                         GBM_BO_USE_RENDERING);
    }
    if (bo == nullptr) {
      return nullptr;
    }
    // Owned by the buffer from here on (freed by its destructor, which
    // takes the lock again: the guard ends first).
    buffer->bo = bo;
    if (!Importable(bo)) {
      return nullptr;
    }
    buffer->dmabuf.fd = gbm_bo_get_fd(bo);
    buffer->dmabuf.fourcc = GBM_FORMAT_ARGB8888;
    buffer->dmabuf.width = static_cast<uint32_t>(width);
    buffer->dmabuf.height = static_cast<uint32_t>(height);
    buffer->dmabuf.stride = gbm_bo_get_stride_for_plane(bo, 0);
    buffer->dmabuf.offset = gbm_bo_get_offset(bo, 0);
    buffer->dmabuf.modifier = gbm_bo_get_modifier(bo);
  }
  return buffer->dmabuf.fd >= 0 ? buffer : nullptr;
}

// The render node of the GPU Flutter's EGL display runs on (the display
// Flutter makes for the GDK display), or "" when EGL cannot tell.
std::string FlutterRenderNode() {
  if (!epoxy_has_egl_extension(EGL_NO_DISPLAY, "EGL_EXT_platform_base") ||
      !epoxy_has_egl_extension(EGL_NO_DISPLAY, "EGL_EXT_device_query")) {
    return "";
  }
  GdkDisplay* gdk = gdk_display_get_default();
  EGLDisplay display = EGL_NO_DISPLAY;
#ifdef GDK_WINDOWING_X11
  if (GDK_IS_X11_DISPLAY(gdk)) {
    display = eglGetPlatformDisplayEXT(
        EGL_PLATFORM_X11_KHR, gdk_x11_display_get_xdisplay(gdk), nullptr);
  }
#endif
#ifdef GDK_WINDOWING_WAYLAND
  if (GDK_IS_WAYLAND_DISPLAY(gdk)) {
    display = eglGetPlatformDisplayEXT(
        EGL_PLATFORM_WAYLAND_EXT, gdk_wayland_display_get_wl_display(gdk),
        nullptr);
  }
#endif
  if (display == EGL_NO_DISPLAY ||
      !eglInitialize(display, nullptr, nullptr)) {
    return "";
  }
  EGLAttrib attrib = 0;
  if (!eglQueryDisplayAttribEXT(display, EGL_DEVICE_EXT, &attrib) ||
      attrib == 0) {
    return "";
  }
  auto device = reinterpret_cast<EGLDeviceEXT>(attrib);
  const char* extensions = eglQueryDeviceStringEXT(device, EGL_EXTENSIONS);
  if (extensions == nullptr ||
      strstr(extensions, "EGL_EXT_device_drm_render_node") == nullptr) {
    return "";
  }
  const char* node =
      eglQueryDeviceStringEXT(device, EGL_DRM_RENDER_NODE_FILE_EXT);
  return node != nullptr ? node : "";
}

// GL objects of finalized textures, freed by the next populate: only
// there is Flutter's GL context current.
struct Dead {
  EGLDisplay display;
  EGLImageKHR image;
  GLuint name;
};
std::mutex dead_lock;
std::vector<Dead> dead;

void FreeDead() {
  std::vector<Dead> gone;
  {
    std::lock_guard<std::mutex> guard(dead_lock);
    gone.swap(dead);
  }
  for (const Dead& d : gone) {
    if (d.image != EGL_NO_IMAGE_KHR) {
      eglDestroyImageKHR(d.display, d.image);
    }
    if (d.name != 0) {
      glDeleteTextures(1, &d.name);
    }
  }
}

// What a texture shows. `shown` and `next` are set on the platform thread
// under `lock`; the rest belongs to the raster thread (populate).
struct TextureState {
  std::mutex lock;
  // The buffer Flutter composites.
  std::shared_ptr<Buffer> shown;
  // The buffer of the last resize, shown from its first frame on.
  std::shared_ptr<Buffer> next;

  std::shared_ptr<Buffer> bound;
  EGLDisplay display = EGL_NO_DISPLAY;
  EGLImageKHR image = EGL_NO_IMAGE_KHR;
  GLuint name = 0;
};

}  // namespace

G_DECLARE_FINAL_TYPE(R3dTexture, r3d_texture, R3D, TEXTURE, FlTextureGL)

struct _R3dTexture {
  FlTextureGL parent_instance;
  TextureState* state;
};

G_DEFINE_TYPE(R3dTexture, r3d_texture, fl_texture_gl_get_type())

// Called with Flutter's GL context current: (re)bind the GL texture to
// the shown buffer when it changed.
static gboolean r3d_texture_populate(FlTextureGL* texture, uint32_t* target,
                                     uint32_t* name, uint32_t* width,
                                     uint32_t* height, GError** error) {
  TextureState* s = R3D_TEXTURE(texture)->state;
  FreeDead();
  std::shared_ptr<Buffer> shown;
  {
    std::lock_guard<std::mutex> guard(s->lock);
    shown = s->shown;
  }
  if (!shown) {
    g_set_error(error, g_quark_from_static_string("r3d"), 0, "no buffer");
    return FALSE;
  }
  if (shown != s->bound) {
    const R3dDmaBuf& b = shown->dmabuf;
    const EGLint attribs[] = {
        EGL_WIDTH,
        static_cast<EGLint>(b.width),
        EGL_HEIGHT,
        static_cast<EGLint>(b.height),
        EGL_LINUX_DRM_FOURCC_EXT,
        static_cast<EGLint>(b.fourcc),
        EGL_DMA_BUF_PLANE0_FD_EXT,
        b.fd,
        EGL_DMA_BUF_PLANE0_OFFSET_EXT,
        static_cast<EGLint>(b.offset),
        EGL_DMA_BUF_PLANE0_PITCH_EXT,
        static_cast<EGLint>(b.stride),
        EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT,
        static_cast<EGLint>(b.modifier & 0xffffffff),
        EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT,
        static_cast<EGLint>(b.modifier >> 32),
        EGL_NONE,
    };
    EGLDisplay display = eglGetCurrentDisplay();
    EGLImageKHR image = eglCreateImageKHR(
        display, EGL_NO_CONTEXT, EGL_LINUX_DMA_BUF_EXT, nullptr, attribs);
    if (image == EGL_NO_IMAGE_KHR) {
      g_set_error(error, g_quark_from_static_string("r3d"), 0,
                  "cannot import the dma-buf: EGL error 0x%x", eglGetError());
      return FALSE;
    }
    if (s->name == 0) {
      glGenTextures(1, &s->name);
    }
    glBindTexture(GL_TEXTURE_2D, s->name);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glEGLImageTargetTexture2DOES(GL_TEXTURE_2D, image);
    if (s->image != EGL_NO_IMAGE_KHR) {
      eglDestroyImageKHR(s->display, s->image);
    }
    s->display = display;
    s->image = image;
    s->bound = shown;
  }
  *target = GL_TEXTURE_2D;
  *name = s->name;
  *width = shown->dmabuf.width;
  *height = shown->dmabuf.height;
  return TRUE;
}

static void r3d_texture_finalize(GObject* object) {
  TextureState* s = R3D_TEXTURE(object)->state;
  if (s->image != EGL_NO_IMAGE_KHR || s->name != 0) {
    std::lock_guard<std::mutex> guard(dead_lock);
    dead.push_back({s->display, s->image, s->name});
  }
  delete s;
  G_OBJECT_CLASS(r3d_texture_parent_class)->finalize(object);
}

static void r3d_texture_class_init(R3dTextureClass* klass) {
  FL_TEXTURE_GL_CLASS(klass)->populate = r3d_texture_populate;
  G_OBJECT_CLASS(klass)->finalize = r3d_texture_finalize;
}

static void r3d_texture_init(R3dTexture* self) {
  self->state = new TextureState();
}

namespace {

class Bridge {
 public:
  explicit Bridge(FlPluginRegistrar* registrar)
      : textures_(fl_plugin_registrar_get_texture_registrar(registrar)) {
    g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
    channel_ = fl_method_channel_new(
        fl_plugin_registrar_get_messenger(registrar), "dev.rustle3d/texture",
        FL_METHOD_CODEC(codec));
    fl_method_channel_set_method_call_handler(channel_, OnCall, this,
                                              nullptr);
  }

  ~Bridge() {
    fl_method_channel_set_method_call_handler(channel_, nullptr, nullptr,
                                              nullptr);
    g_object_unref(channel_);
    for (auto& entry : registered_) {
      fl_texture_registrar_unregister_texture(textures_,
                                              FL_TEXTURE(entry.second));
      g_object_unref(entry.second);
    }
  }

  Bridge(const Bridge&) = delete;
  Bridge& operator=(const Bridge&) = delete;

 private:
  static void OnCall(FlMethodChannel*, FlMethodCall* call, gpointer data) {
    g_autoptr(FlMethodResponse) response =
        static_cast<Bridge*>(data)->Handle(fl_method_call_get_name(call),
                                           fl_method_call_get_args(call));
    fl_method_call_respond(call, response, nullptr);
  }

  // An integer argument of a method call, or `fallback`.
  static int64_t IntArg(FlValue* args, const char* key, int64_t fallback) {
    if (args == nullptr || fl_value_get_type(args) != FL_VALUE_TYPE_MAP) {
      return fallback;
    }
    FlValue* v = fl_value_lookup_string(args, key);
    if (v == nullptr || fl_value_get_type(v) != FL_VALUE_TYPE_INT) {
      return fallback;
    }
    return fl_value_get_int(v);
  }

  static FlMethodResponse* Error(const char* message) {
    return FL_METHOD_RESPONSE(
        fl_method_error_response_new("texture", message, nullptr));
  }

  static FlMethodResponse* Reply(int64_t id, const Buffer& buffer) {
    g_autoptr(FlValue) reply = fl_value_new_map();
    fl_value_set_string_take(reply, "textureId", fl_value_new_int(id));
    fl_value_set_string_take(reply, "surface",
                             fl_value_new_int(buffer.pointer()));
    return FL_METHOD_RESPONSE(fl_method_success_response_new(reply));
  }

  // Flutter's render node, looked up once.
  const std::string& RenderNode() {
    if (!node_known_) {
      node_ = FlutterRenderNode();
      node_known_ = true;
    }
    return node_;
  }

  // The GBM device on Flutter's render node, made on first use.
  std::shared_ptr<Gbm> EnsureGbm() {
    if (gbm_ || RenderNode().empty()) {
      return gbm_;
    }
    auto gbm = std::make_shared<Gbm>();
    gbm->fd = open(RenderNode().c_str(), O_RDWR | O_CLOEXEC);
    if (gbm->fd < 0) {
      return nullptr;
    }
    gbm->device = gbm_create_device(gbm->fd);
    if (gbm->device == nullptr) {
      return nullptr;
    }
    gbm_ = gbm;
    return gbm_;
  }

  R3dTexture* Find(int64_t id) {
    auto it = registered_.find(id);
    return it != registered_.end() ? it->second : nullptr;
  }

  FlMethodResponse* Handle(const gchar* method, FlValue* args) {
    const int64_t id = IntArg(args, "textureId", -1);
    const int width = static_cast<int>(IntArg(args, "width", 0));
    const int height = static_cast<int>(IntArg(args, "height", 0));
    if (strcmp(method, "adapter") == 0) {
      struct stat st = {};
      if (RenderNode().empty() || stat(RenderNode().c_str(), &st) != 0) {
        return FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
      }
      g_autoptr(FlValue) rdev =
          fl_value_new_int(static_cast<int64_t>(st.st_rdev));
      return FL_METHOD_RESPONSE(fl_method_success_response_new(rdev));
    }
    if (strcmp(method, "create") == 0) {
      std::shared_ptr<Gbm> gbm = EnsureGbm();
      std::shared_ptr<Buffer> buffer =
          gbm ? MakeBuffer(gbm, width, height) : nullptr;
      if (!buffer) {
        return Error("cannot create surface");
      }
      auto* texture =
          R3D_TEXTURE(g_object_new(r3d_texture_get_type(), nullptr));
      texture->state->shown = buffer;
      if (!fl_texture_registrar_register_texture(textures_,
                                                 FL_TEXTURE(texture))) {
        g_object_unref(texture);
        return Error("cannot register the texture");
      }
      const int64_t new_id = fl_texture_get_id(FL_TEXTURE(texture));
      registered_[new_id] = texture;
      return Reply(new_id, *buffer);
    }
    if (strcmp(method, "resize") == 0) {
      R3dTexture* texture = Find(id);
      std::shared_ptr<Buffer> buffer =
          texture != nullptr && gbm_ ? MakeBuffer(gbm_, width, height)
                                     : nullptr;
      if (!buffer) {
        return Error("cannot create surface");
      }
      {
        std::lock_guard<std::mutex> guard(texture->state->lock);
        texture->state->next = buffer;
      }
      return Reply(id, *buffer);
    }
    if (strcmp(method, "frame") == 0) {
      R3dTexture* texture = Find(id);
      const int64_t surface = IntArg(args, "surface", 0);
      bool current = false;
      if (texture != nullptr) {
        TextureState* s = texture->state;
        std::lock_guard<std::mutex> guard(s->lock);
        if (s->next && s->next->pointer() == surface) {
          s->shown = std::move(s->next);
          s->next = nullptr;
        }
        current = s->shown && s->shown->pointer() == surface;
      }
      // A frame of a replaced buffer is dropped.
      if (current) {
        fl_texture_registrar_mark_texture_frame_available(
            textures_, FL_TEXTURE(texture));
      }
      return FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
    }
    if (strcmp(method, "dispose") == 0) {
      R3dTexture* texture = Find(id);
      if (texture != nullptr) {
        registered_.erase(id);
        fl_texture_registrar_unregister_texture(textures_,
                                                FL_TEXTURE(texture));
        g_object_unref(texture);
      }
      return FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
    }
    return FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  }

  FlTextureRegistrar* textures_;
  FlMethodChannel* channel_;
  std::string node_;
  bool node_known_ = false;
  std::shared_ptr<Gbm> gbm_;
  std::map<int64_t, R3dTexture*> registered_;
};

}  // namespace

void shared_texture_bridge_attach(FlView* view) {
  g_autoptr(FlPluginRegistrar) registrar =
      fl_plugin_registry_get_registrar_for_plugin(FL_PLUGIN_REGISTRY(view),
                                                  "SharedTextures");
  g_object_set_data_full(
      G_OBJECT(view), "r3d-shared-textures", new Bridge(registrar),
      [](gpointer bridge) { delete static_cast<Bridge*>(bridge); });
}
