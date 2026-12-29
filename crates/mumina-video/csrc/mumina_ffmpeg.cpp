// Runtime-loaded FFmpeg shim for Mumina hardware-accelerated H.264 encode/decode.
//
// Design notes:
// * Compiled against the FFmpeg headers found at build time (system pkg-config or
//   MUMINA_FFMPEG_DIR), so every struct field access is layout-correct for that major ABI.
// * FFmpeg is NEVER linked at build time: libavutil/libavcodec/libswscale are dlopen()ed /
//   LoadLibrary()ed at runtime by exact major soname. If they are missing, the desktop app
//   still starts and Mumina says that screen sharing is unavailable.
// * Only plain C types cross the FFI boundary; all FFmpeg state is opaque to Rust.
#define __STDC_CONSTANT_MACROS
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavutil/avutil.h>
#include <libavutil/dict.h>
#include <libavutil/frame.h>
#include <libavutil/hwcontext.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#if __has_include(<libswresample/version_major.h>)
#include <libswresample/version_major.h>
#define MFF_SWRESAMPLE_MAJOR LIBSWRESAMPLE_VERSION_MAJOR
#endif
}

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#include <unistd.h>
#endif

#define MFF_AVUTIL(X)                                                                    \
    X(avutil_version)                                                                    \
    X(av_frame_alloc)                                                                    \
    X(av_frame_free)                                                                     \
    X(av_frame_get_buffer)                                                               \
    X(av_frame_unref)                                                                    \
    X(av_frame_make_writable)                                                            \
    X(av_hwdevice_ctx_create)                                                            \
    X(av_hwframe_ctx_alloc)                                                              \
    X(av_hwframe_ctx_init)                                                               \
    X(av_hwframe_get_buffer)                                                             \
    X(av_hwframe_transfer_data)                                                          \
    X(av_hwdevice_get_type_name)                                                         \
    X(av_buffer_ref)                                                                     \
    X(av_buffer_unref)                                                                   \
    X(av_dict_set)                                                                       \
    X(av_dict_free)                                                                      \
    X(av_strerror)                                                                       \
    X(av_log_set_level)

#define MFF_AVCODEC(X)                                                                   \
    X(avcodec_version)                                                                   \
    X(avcodec_find_encoder_by_name)                                                      \
    X(avcodec_find_decoder)                                                              \
    X(avcodec_alloc_context3)                                                            \
    X(avcodec_free_context)                                                              \
    X(avcodec_open2)                                                                     \
    X(avcodec_send_frame)                                                                \
    X(avcodec_receive_packet)                                                            \
    X(avcodec_send_packet)                                                               \
    X(avcodec_receive_frame)                                                             \
    X(avcodec_get_hw_config)                                                             \
    X(avcodec_flush_buffers)                                                             \
    X(av_packet_alloc)                                                                   \
    X(av_packet_free)                                                                    \
    X(av_packet_unref)                                                                   \
    X(av_new_packet)

#define MFF_SWSCALE(X)                                                                   \
    X(swscale_version)                                                                   \
    X(sws_getContext)                                                                    \
    X(sws_scale)                                                                         \
    X(sws_freeContext)                                                                   \
    X(sws_setColorspaceDetails)                                                          \
    X(sws_getCoefficients)

#define MFF_DECL(name) static decltype(&::name) p_##name = nullptr;
MFF_AVUTIL(MFF_DECL)
MFF_AVCODEC(MFF_DECL)
MFF_SWSCALE(MFF_DECL)
#undef MFF_DECL

static bool g_loaded = false;
static char g_versions[160] = {0};

static void copy_err(char *err, int errlen, const char *msg) {
    if (!err || errlen <= 0) {
        return;
    }
    std::snprintf(err, static_cast<size_t>(errlen), "%s", msg);
}

static void av_err(char *err, int errlen, const char *what, int code) {
    char buf[128] = {0};
    if (p_av_strerror) {
        p_av_strerror(code, buf, sizeof(buf));
    } else {
        std::snprintf(buf, sizeof(buf), "error %d", code);
    }
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s: %s", what, buf);
    }
}

// ---------------------------------------------------------------------------------------
// Dynamic library loading
// ---------------------------------------------------------------------------------------

// Loader error from the most recent failed open attempt (dlerror / GetLastError), so
// "library not found" reports name a concrete cause such as a missing dependency.
static char g_load_err[512] = {0};

#ifdef _WIN32
typedef HMODULE LibHandle;
static void note_load_error(const char *what) {
    std::snprintf(g_load_err, sizeof(g_load_err), "%s: Win32 error %lu", what,
                  static_cast<unsigned long>(GetLastError()));
}
static LibHandle open_lib(const char *raw_path) {
    // LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR requires a fully qualified path with backslashes.
    char path[1024];
    std::snprintf(path, sizeof(path), "%s", raw_path);
    for (char *p = path; *p; ++p) {
        if (*p == '/') {
            *p = '\\';
        }
    }
    HMODULE h = LoadLibraryExA(path, nullptr,
                               LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    if (!h) {
        // 126 here means the file or one of its dependencies is missing; keep the first error.
        if (g_load_err[0] == 0 || GetLastError() != ERROR_MOD_NOT_FOUND) {
            note_load_error(path);
        }
    }
    return h;
}
static LibHandle open_lib_plain(const char *name) {
    HMODULE h = LoadLibraryA(name);
    if (!h && g_load_err[0] == 0) {
        note_load_error(name);
    }
    return h;
}
static void *lib_sym(LibHandle h, const char *name) {
    return reinterpret_cast<void *>(GetProcAddress(h, name));
}
static const char PATH_SEP = '\\';
#else
typedef void *LibHandle;
static void note_dl_error() {
    const char *e = dlerror();
    if (e) {
        std::snprintf(g_load_err, sizeof(g_load_err), "%s", e);
    }
}
static LibHandle open_lib(const char *path) {
    void *h = dlopen(path, RTLD_NOW | RTLD_GLOBAL);
    if (!h) {
        // Keep the first concrete failure (e.g. an unresolved dependency of a bundled file)
        // rather than a later plain "cannot open shared object file".
        const char *e = dlerror();
        if (e && (g_load_err[0] == 0 || std::strstr(e, "No such file") == nullptr)) {
            std::snprintf(g_load_err, sizeof(g_load_err), "%s", e);
        }
    }
    return h;
}
static LibHandle open_lib_plain(const char *name) {
    void *h = dlopen(name, RTLD_NOW | RTLD_GLOBAL);
    if (!h && g_load_err[0] == 0) {
        note_dl_error();
    }
    return h;
}
static void *lib_sym(LibHandle h, const char *name) { return dlsym(h, name); }
static const char PATH_SEP = '/';
#endif

static void lib_file_name(char *out, size_t cap, const char *base, int major) {
#ifdef _WIN32
    std::snprintf(out, cap, "%s-%d.dll", base, major);
#elif defined(__ANDROID__)
    // APKs only carry unversioned `lib*.so` (FFmpeg's android target builds them that way);
    // the runtime major-version check after loading still guards against a mismatched build.
    (void)major;
    std::snprintf(out, cap, "lib%s.so", base);
#else
    std::snprintf(out, cap, "lib%s.so.%d", base, major);
#endif
}

// `dirs` is a '\n'-separated list of directories searched before the OS default search path.
static LibHandle load_one(const char *dirs, const char *base, int major) {
    g_load_err[0] = 0;
    char file[64];
    lib_file_name(file, sizeof(file), base, major);
    if (dirs && *dirs) {
        const char *cursor = dirs;
        while (*cursor) {
            const char *end = std::strchr(cursor, '\n');
            size_t len = end ? static_cast<size_t>(end - cursor) : std::strlen(cursor);
            if (len > 0 && len < 900) {
                char full[1024];
                std::memcpy(full, cursor, len);
                size_t pos = len;
                if (full[pos - 1] != '/' && full[pos - 1] != '\\') {
                    full[pos++] = PATH_SEP;
                }
                std::snprintf(full + pos, sizeof(full) - pos, "%s", file);
                LibHandle h = open_lib(full);
                if (h) {
                    return h;
                }
            }
            if (!end) {
                break;
            }
            cursor = end + 1;
        }
    }
    return open_lib_plain(file);
}

// Shared with `mumina_media.cpp` (file playback), which loads libavformat/libswresample with the
// same search rules. Returns an opaque library handle or null with `err` filled.
extern "C" void *mff_open_library(const char *dirs, const char *base, int major, char *err,
                                  int errlen) {
    LibHandle h = load_one(dirs, base, major);
    if (!h) {
        char msg[768];
        std::snprintf(msg, sizeof(msg), "FFmpeg lib%s major %d not found (%s)", base, major,
                      g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        return nullptr;
    }
    return reinterpret_cast<void *>(h);
}

extern "C" void *mff_library_symbol(void *lib, const char *name) {
    if (!lib) {
        return nullptr;
    }
    return lib_sym(reinterpret_cast<LibHandle>(lib), name);
}

extern "C" int mff_load(const char *dirs, int log_level, char *err, int errlen) {
    if (g_loaded) {
        return 0;
    }
    char msg[768];
    LibHandle util = load_one(dirs, "avutil", LIBAVUTIL_VERSION_MAJOR);
    if (!util) {
        std::snprintf(msg, sizeof(msg), "FFmpeg libavutil major %d not found (%s)",
                      LIBAVUTIL_VERSION_MAJOR, g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        return -1;
    }
#ifdef MFF_SWRESAMPLE_MAJOR
    // Prebuilt FFmpeg bundles (no RPATH) link libavcodec against libswresample: preload it from
    // the bundle directory so the dynamic loader does not go looking on the system path.
    (void)load_one(dirs, "swresample", MFF_SWRESAMPLE_MAJOR);
#endif
    LibHandle codec = load_one(dirs, "avcodec", LIBAVCODEC_VERSION_MAJOR);
    if (!codec) {
        std::snprintf(msg, sizeof(msg), "FFmpeg libavcodec major %d not found (%s)",
                      LIBAVCODEC_VERSION_MAJOR, g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        return -1;
    }
    LibHandle scale = load_one(dirs, "swscale", LIBSWSCALE_VERSION_MAJOR);
    if (!scale) {
        std::snprintf(msg, sizeof(msg), "FFmpeg libswscale major %d not found (%s)",
                      LIBSWSCALE_VERSION_MAJOR, g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        return -1;
    }

#define MFF_RESOLVE(lib, name)                                                           \
    p_##name = reinterpret_cast<decltype(p_##name)>(lib_sym(lib, #name));                \
    if (!p_##name) {                                                                     \
        std::snprintf(msg, sizeof(msg), "FFmpeg symbol %s missing", #name);              \
        copy_err(err, errlen, msg);                                                      \
        return -2;                                                                       \
    }
#define MFF_RESOLVE_UTIL(name) MFF_RESOLVE(util, name)
#define MFF_RESOLVE_CODEC(name) MFF_RESOLVE(codec, name)
#define MFF_RESOLVE_SCALE(name) MFF_RESOLVE(scale, name)
    MFF_AVUTIL(MFF_RESOLVE_UTIL)
    MFF_AVCODEC(MFF_RESOLVE_CODEC)
    MFF_SWSCALE(MFF_RESOLVE_SCALE)
#undef MFF_RESOLVE_UTIL
#undef MFF_RESOLVE_CODEC
#undef MFF_RESOLVE_SCALE
#undef MFF_RESOLVE

    unsigned cv = p_avcodec_version();
    unsigned uv = p_avutil_version();
    unsigned sv = p_swscale_version();
    if (AV_VERSION_MAJOR(cv) != LIBAVCODEC_VERSION_MAJOR ||
        AV_VERSION_MAJOR(uv) != LIBAVUTIL_VERSION_MAJOR ||
        AV_VERSION_MAJOR(sv) != LIBSWSCALE_VERSION_MAJOR) {
        copy_err(err, errlen, "FFmpeg runtime major version does not match build headers");
        return -3;
    }
    std::snprintf(g_versions, sizeof(g_versions), "avcodec %u.%u.%u, avutil %u.%u.%u, swscale %u.%u.%u",
                  AV_VERSION_MAJOR(cv), AV_VERSION_MINOR(cv), AV_VERSION_MICRO(cv),
                  AV_VERSION_MAJOR(uv), AV_VERSION_MINOR(uv), AV_VERSION_MICRO(uv),
                  AV_VERSION_MAJOR(sv), AV_VERSION_MINOR(sv), AV_VERSION_MICRO(sv));
    p_av_log_set_level(log_level);
    g_loaded = true;
    return 0;
}

extern "C" const char *mff_versions(void) { return g_versions; }

extern "C" int mff_build_majors(int *avcodec, int *avutil, int *swscale) {
    *avcodec = LIBAVCODEC_VERSION_MAJOR;
    *avutil = LIBAVUTIL_VERSION_MAJOR;
    *swscale = LIBSWSCALE_VERSION_MAJOR;
    return 0;
}

// ---------------------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------------------

// Source pixel layouts understood by the encoder (mirrors `PixelFormat` in Rust).
enum MffSrcFormat { MFF_SRC_RGB24 = 0, MFF_SRC_RGBA = 1, MFF_SRC_BGRA = 2 };

static AVPixelFormat src_pix_fmt(int fmt) {
    switch (fmt) {
    case MFF_SRC_RGB24:
        return AV_PIX_FMT_RGB24;
    case MFF_SRC_RGBA:
        return AV_PIX_FMT_RGBA;
    case MFF_SRC_BGRA:
        return AV_PIX_FMT_BGRA;
    default:
        return AV_PIX_FMT_NONE;
    }
}

static bool starts_with(const char *s, const char *prefix) {
    return std::strncmp(s, prefix, std::strlen(prefix)) == 0;
}

// ---------------------------------------------------------------------------------------
// Encoder
// ---------------------------------------------------------------------------------------

struct MffEncoderConfig {
    const char *encoder;
    int32_t width;
    int32_t height;
    int32_t fps;
    int32_t bitrate_kbps;
    int32_t max_bitrate_kbps;
    int32_t gop;
    int32_t low_latency;
};

struct MffEncoder {
    AVCodecContext *ctx = nullptr;
    AVBufferRef *hw_device = nullptr;
    AVBufferRef *hw_frames = nullptr;
    AVFrame *sw_frame = nullptr;
    AVFrame *hw_frame = nullptr;
    AVPacket *pkt = nullptr;
    SwsContext *sws = nullptr;
    int sws_w = 0;
    int sws_h = 0;
    int sws_fmt = -1;
    AVPixelFormat sw_fmt = AV_PIX_FMT_NV12;
    bool use_hw_frames = false;
    bool pkt_held = false;
    int64_t next_pts = 0;
};

static void encoder_free(MffEncoder *e) {
    if (!e) {
        return;
    }
    if (e->pkt) {
        p_av_packet_free(&e->pkt);
    }
    if (e->sw_frame) {
        p_av_frame_free(&e->sw_frame);
    }
    if (e->hw_frame) {
        p_av_frame_free(&e->hw_frame);
    }
    if (e->ctx) {
        p_avcodec_free_context(&e->ctx);
    }
    if (e->hw_frames) {
        p_av_buffer_unref(&e->hw_frames);
    }
    if (e->hw_device) {
        p_av_buffer_unref(&e->hw_device);
    }
    if (e->sws) {
        p_sws_freeContext(e->sws);
    }
    delete e;
}

static void set_encoder_options(const char *name, const MffEncoderConfig *cfg, AVDictionary **opts,
                                AVCodecContext *ctx) {
    char gop_buf[32];
    std::snprintf(gop_buf, sizeof(gop_buf), "%d", cfg->gop);
    if (starts_with(name, "libx264")) {
        p_av_dict_set(opts, "preset", cfg->low_latency ? "superfast" : "veryfast", 0);
        p_av_dict_set(opts, "tune", "zerolatency", 0);
        p_av_dict_set(opts, "forced-idr", "1", 0);
        p_av_dict_set(opts, "profile", "high", 0);
        ctx->thread_count = 0;
    } else if (starts_with(name, "h264_nvenc")) {
        p_av_dict_set(opts, "preset", cfg->low_latency ? "p2" : "p4", 0);
        p_av_dict_set(opts, "tune", cfg->low_latency ? "ull" : "ll", 0);
        p_av_dict_set(opts, "rc", "cbr", 0);
        p_av_dict_set(opts, "zerolatency", "1", 0);
        p_av_dict_set(opts, "delay", "0", 0);
        p_av_dict_set(opts, "forced-idr", "1", 0);
        p_av_dict_set(opts, "rc-lookahead", "0", 0);
        p_av_dict_set(opts, "profile", "high", 0);
    } else if (starts_with(name, "h264_vaapi")) {
        p_av_dict_set(opts, "async_depth", "1", 0);
        p_av_dict_set(opts, "profile", "high", 0);
    } else if (starts_with(name, "h264_amf")) {
        p_av_dict_set(opts, "usage", cfg->low_latency ? "ultralowlatency" : "lowlatency", 0);
        p_av_dict_set(opts, "rc", "cbr", 0);
        p_av_dict_set(opts, "quality", cfg->low_latency ? "speed" : "balanced", 0);
        p_av_dict_set(opts, "header_spacing", gop_buf, 0);
        // Without this AMF turns a forced keyframe into a plain (non-IDR) I-frame, so a
        // watcher waiting for an IDR after joining mid-stream never starts decoding.
        p_av_dict_set(opts, "forced_idr", "1", 0);
        p_av_dict_set(opts, "profile", "high", 0);
    } else if (starts_with(name, "h264_qsv")) {
        p_av_dict_set(opts, "preset", cfg->low_latency ? "veryfast" : "faster", 0);
        p_av_dict_set(opts, "async_depth", "1", 0);
        p_av_dict_set(opts, "look_ahead", "0", 0);
        p_av_dict_set(opts, "forced_idr", "1", 0);
        p_av_dict_set(opts, "profile", "high", 0);
    } else if (starts_with(name, "h264_mf")) {
        p_av_dict_set(opts, "rate_control", "cbr", 0);
        p_av_dict_set(opts, "scenario", "display_remoting", 0);
    } else if (starts_with(name, "libopenh264")) {
        p_av_dict_set(opts, "allow_skip_frames", "0", 0);
        p_av_dict_set(opts, "profile", "high", 0);
    }
}

#ifndef _WIN32
// Prebuilt FFmpeg builds (e.g. BtbN) bind libva / libva-drm / libva-x11 / libdrm / libX11 through
// implib-gen lazy stubs that abort() the whole process on first use if the library is missing.
// Probe them with a real dlopen before touching any VA-API / QSV code path.
static bool shared_libs_present(const char *const *libs, int count) {
    for (int i = 0; i < count; ++i) {
        if (!dlopen(libs[i], RTLD_NOW | RTLD_GLOBAL)) {
            return false;
        }
    }
    return true;
}

// DRM render node for VA-API, or nullptr when VA-API cannot be used safely on this system.
// An explicit node keeps FFmpeg on the DRM path (never the X11 display path).
// `MUMINA_VAAPI_DEVICE` overrides the node (e.g. /dev/dri/renderD129 for a second GPU).
static const char *probe_vaapi_render_node(char *node, size_t cap) {
    const char *libs[] = {"libva.so.2", "libva-drm.so.2", "libdrm.so.2"};
    if (!shared_libs_present(libs, 3)) {
        return nullptr;
    }
    const char *forced = std::getenv("MUMINA_VAAPI_DEVICE");
    if (forced && *forced) {
        std::snprintf(node, cap, "%s", forced);
        return access(node, R_OK | W_OK) == 0 ? node : nullptr;
    }
    for (int i = 128; i < 136; ++i) {
        std::snprintf(node, cap, "/dev/dri/renderD%d", i);
        if (access(node, R_OK | W_OK) == 0) {
            return node;
        }
    }
    return nullptr;
}

static const char *vaapi_render_node() {
    static char node[256];
    // C++11 guarantees thread-safe one-time initialisation of function-local statics.
    static const char *const result = probe_vaapi_render_node(node, sizeof(node));
    return result;
}

static bool qsv_runtime_safe() {
    const char *libs[] = {"libX11.so.6", "libva-x11.so.2"};
    return vaapi_render_node() != nullptr && shared_libs_present(libs, 2);
}
#endif

// `encoder` may carry a ":sw" / ":hw" suffix for encoders exposing a hardware toggle (h264_mf).
extern "C" MffEncoder *mff_encoder_open(const MffEncoderConfig *cfg, char *err, int errlen) {
    if (!g_loaded) {
        copy_err(err, errlen, "FFmpeg not loaded");
        return nullptr;
    }
    if (!cfg || !cfg->encoder || cfg->width < 16 || cfg->height < 16 || cfg->fps <= 0 ||
        cfg->bitrate_kbps <= 0) {
        copy_err(err, errlen, "invalid encoder config");
        return nullptr;
    }

    char name[64];
    std::snprintf(name, sizeof(name), "%s", cfg->encoder);
    const char *variant = "";
    char *colon = std::strchr(name, ':');
    if (colon) {
        *colon = '\0';
        variant = colon + 1;
    }

#ifndef _WIN32
    if (starts_with(name, "h264_vaapi") && !vaapi_render_node()) {
        copy_err(err, errlen,
                 "VA-API unavailable (needs libva2, libva-drm2, libdrm2 and a /dev/dri render node)");
        return nullptr;
    }
    if (starts_with(name, "h264_qsv") && !qsv_runtime_safe()) {
        copy_err(err, errlen, "Quick Sync unavailable (needs VA-API, libva-x11 and libX11)");
        return nullptr;
    }
#endif

    const AVCodec *codec = p_avcodec_find_encoder_by_name(name);
    if (!codec) {
        copy_err(err, errlen, "encoder not compiled into this FFmpeg build");
        return nullptr;
    }

    MffEncoder *e = new MffEncoder();
    e->ctx = p_avcodec_alloc_context3(codec);
    if (!e->ctx) {
        copy_err(err, errlen, "avcodec_alloc_context3 failed");
        encoder_free(e);
        return nullptr;
    }

    const bool is_vaapi = starts_with(name, "h264_vaapi");
    const bool yuv420p = starts_with(name, "libx264") || starts_with(name, "libopenh264");
    e->sw_fmt = yuv420p ? AV_PIX_FMT_YUV420P : AV_PIX_FMT_NV12;

    AVCodecContext *ctx = e->ctx;
    ctx->width = cfg->width & ~1;
    ctx->height = cfg->height & ~1;
    ctx->time_base = AVRational{1, cfg->fps};
    ctx->framerate = AVRational{cfg->fps, 1};
    ctx->bit_rate = static_cast<int64_t>(cfg->bitrate_kbps) * 1000;
    int max_kbps = cfg->max_bitrate_kbps > cfg->bitrate_kbps ? cfg->max_bitrate_kbps : cfg->bitrate_kbps;
    ctx->rc_max_rate = static_cast<int64_t>(max_kbps) * 1000;
    // ~0.5 s VBV keeps per-frame size bounded for low queueing latency while leaving room
    // for IDR frames.
    ctx->rc_buffer_size = static_cast<int>(ctx->rc_max_rate / 2);
    ctx->gop_size = cfg->gop > 0 ? cfg->gop : cfg->fps * 4;
    ctx->max_b_frames = 0;
    ctx->colorspace = AVCOL_SPC_BT709;
    ctx->color_primaries = AVCOL_PRI_BT709;
    ctx->color_trc = AVCOL_TRC_BT709;
    ctx->color_range = AVCOL_RANGE_MPEG;
    ctx->flags |= AV_CODEC_FLAG_LOW_DELAY;

    if (is_vaapi) {
#ifndef _WIN32
        const char *vaapi_node = vaapi_render_node();
#else
        const char *vaapi_node = nullptr;
#endif
        int ret = p_av_hwdevice_ctx_create(&e->hw_device, AV_HWDEVICE_TYPE_VAAPI, vaapi_node,
                                           nullptr, 0);
        if (ret < 0) {
            av_err(err, errlen, "VAAPI device unavailable", ret);
            encoder_free(e);
            return nullptr;
        }
        e->hw_frames = p_av_hwframe_ctx_alloc(e->hw_device);
        if (!e->hw_frames) {
            copy_err(err, errlen, "av_hwframe_ctx_alloc failed");
            encoder_free(e);
            return nullptr;
        }
        AVHWFramesContext *fc = reinterpret_cast<AVHWFramesContext *>(e->hw_frames->data);
        fc->format = AV_PIX_FMT_VAAPI;
        fc->sw_format = AV_PIX_FMT_NV12;
        fc->width = ctx->width;
        fc->height = ctx->height;
        fc->initial_pool_size = 8;
        ret = p_av_hwframe_ctx_init(e->hw_frames);
        if (ret < 0) {
            av_err(err, errlen, "VAAPI frame pool init failed", ret);
            encoder_free(e);
            return nullptr;
        }
        ctx->pix_fmt = AV_PIX_FMT_VAAPI;
        ctx->sw_pix_fmt = AV_PIX_FMT_NV12;
        ctx->hw_frames_ctx = p_av_buffer_ref(e->hw_frames);
        e->use_hw_frames = true;
    } else {
        ctx->pix_fmt = e->sw_fmt;
    }

    AVDictionary *opts = nullptr;
    set_encoder_options(name, cfg, &opts, ctx);
    if (starts_with(name, "h264_mf")) {
        p_av_dict_set(&opts, "hw_encoding", std::strcmp(variant, "sw") == 0 ? "0" : "1", 0);
    }
    int ret = p_avcodec_open2(ctx, codec, &opts);
    p_av_dict_free(&opts);
    if (ret < 0) {
        av_err(err, errlen, "avcodec_open2 failed", ret);
        encoder_free(e);
        return nullptr;
    }

    e->sw_frame = p_av_frame_alloc();
    e->hw_frame = p_av_frame_alloc();
    e->pkt = p_av_packet_alloc();
    if (!e->sw_frame || !e->hw_frame || !e->pkt) {
        copy_err(err, errlen, "FFmpeg frame/packet allocation failed");
        encoder_free(e);
        return nullptr;
    }
    e->sw_frame->format = e->sw_fmt;
    e->sw_frame->width = ctx->width;
    e->sw_frame->height = ctx->height;
    ret = p_av_frame_get_buffer(e->sw_frame, 0);
    if (ret < 0) {
        av_err(err, errlen, "av_frame_get_buffer failed", ret);
        encoder_free(e);
        return nullptr;
    }
    return e;
}

extern "C" void mff_encoder_close(MffEncoder *e) { encoder_free(e); }

// Convert + scale one packed RGB(A) frame and submit it. Returns 0 on success, negative on
// error (message in `err`).
extern "C" int mff_encoder_send(MffEncoder *e, const uint8_t *src, int src_w, int src_h,
                                int src_stride, int src_fmt, int force_idr, char *err,
                                int errlen) {
    if (!e || !src || src_w <= 0 || src_h <= 0) {
        copy_err(err, errlen, "invalid encoder input");
        return -1;
    }
    AVPixelFormat in_fmt = src_pix_fmt(src_fmt);
    if (in_fmt == AV_PIX_FMT_NONE) {
        copy_err(err, errlen, "unsupported source pixel format");
        return -1;
    }
    AVCodecContext *ctx = e->ctx;
    if (!e->sws || e->sws_w != src_w || e->sws_h != src_h || e->sws_fmt != src_fmt) {
        if (e->sws) {
            p_sws_freeContext(e->sws);
        }
        const bool same = src_w == ctx->width && src_h == ctx->height;
        e->sws = p_sws_getContext(src_w, src_h, in_fmt, ctx->width, ctx->height, e->sw_fmt,
                                  same ? SWS_POINT : SWS_FAST_BILINEAR, nullptr, nullptr, nullptr);
        if (!e->sws) {
            copy_err(err, errlen, "sws_getContext failed");
            return -1;
        }
        const int *coeffs = p_sws_getCoefficients(SWS_CS_ITU709);
        p_sws_setColorspaceDetails(e->sws, coeffs, 1, coeffs, 0, 0, 1 << 16, 1 << 16);
        e->sws_w = src_w;
        e->sws_h = src_h;
        e->sws_fmt = src_fmt;
    }

    int ret = p_av_frame_make_writable(e->sw_frame);
    if (ret < 0) {
        av_err(err, errlen, "av_frame_make_writable failed", ret);
        return ret;
    }
    const uint8_t *src_planes[4] = {src, nullptr, nullptr, nullptr};
    const int src_strides[4] = {src_stride, 0, 0, 0};
    p_sws_scale(e->sws, src_planes, src_strides, 0, src_h, e->sw_frame->data,
                e->sw_frame->linesize);

    AVFrame *submit = e->sw_frame;
    if (e->use_hw_frames) {
        p_av_frame_unref(e->hw_frame);
        ret = p_av_hwframe_get_buffer(e->hw_frames, e->hw_frame, 0);
        if (ret < 0) {
            av_err(err, errlen, "av_hwframe_get_buffer failed", ret);
            return ret;
        }
        ret = p_av_hwframe_transfer_data(e->hw_frame, e->sw_frame, 0);
        if (ret < 0) {
            av_err(err, errlen, "GPU surface upload failed", ret);
            return ret;
        }
        submit = e->hw_frame;
    }
    submit->pts = e->next_pts++;
    submit->pict_type = force_idr ? AV_PICTURE_TYPE_I : AV_PICTURE_TYPE_NONE;

    ret = p_avcodec_send_frame(ctx, submit);
    if (ret < 0) {
        av_err(err, errlen, "avcodec_send_frame failed", ret);
        return ret;
    }
    return 0;
}

// Fetch one encoded packet. Returns 1 when `*data`/`*size` are valid until the next call,
// 0 when the encoder needs more input, negative on error.
extern "C" int mff_encoder_receive(MffEncoder *e, const uint8_t **data, int *size, int *is_key,
                                   char *err, int errlen) {
    if (!e) {
        return -1;
    }
    if (e->pkt_held) {
        p_av_packet_unref(e->pkt);
        e->pkt_held = false;
    }
    int ret = p_avcodec_receive_packet(e->ctx, e->pkt);
    if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
        return 0;
    }
    if (ret < 0) {
        av_err(err, errlen, "avcodec_receive_packet failed", ret);
        return ret;
    }
    e->pkt_held = true;
    *data = e->pkt->data;
    *size = e->pkt->size;
    *is_key = (e->pkt->flags & AV_PKT_FLAG_KEY) ? 1 : 0;
    return 1;
}

// ---------------------------------------------------------------------------------------
// Decoder
// ---------------------------------------------------------------------------------------

struct MffDecoder {
    AVCodecContext *ctx = nullptr;
    AVBufferRef *hw_device = nullptr;
    AVPixelFormat hw_fmt = AV_PIX_FMT_NONE;
    AVFrame *frame = nullptr;
    AVFrame *sw_frame = nullptr;
    AVFrame *ready = nullptr; // points at frame or sw_frame after receive
    AVPacket *pkt = nullptr;
    SwsContext *sws = nullptr;
    int sws_key[5] = {0, 0, -1, 0, -1};
    char hw_name[32] = {0};
    bool hw_failed = false;
};

static enum AVPixelFormat pick_hw_format(AVCodecContext *ctx, const enum AVPixelFormat *fmts) {
    MffDecoder *d = static_cast<MffDecoder *>(ctx->opaque);
    for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; ++p) {
        if (d && *p == d->hw_fmt) {
            return *p;
        }
    }
    if (d) {
        d->hw_failed = true;
    }
    // Software fallback: first non-hwaccel format offered by the decoder.
    for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; ++p) {
        if (*p == AV_PIX_FMT_YUV420P || *p == AV_PIX_FMT_YUVJ420P || *p == AV_PIX_FMT_NV12) {
            return *p;
        }
    }
    return fmts[0];
}

static void decoder_free(MffDecoder *d) {
    if (!d) {
        return;
    }
    if (d->pkt) {
        p_av_packet_free(&d->pkt);
    }
    if (d->frame) {
        p_av_frame_free(&d->frame);
    }
    if (d->sw_frame) {
        p_av_frame_free(&d->sw_frame);
    }
    if (d->ctx) {
        p_avcodec_free_context(&d->ctx);
    }
    if (d->hw_device) {
        p_av_buffer_unref(&d->hw_device);
    }
    if (d->sws) {
        p_sws_freeContext(d->sws);
    }
    delete d;
}

static bool try_attach_hw(MffDecoder *d, const AVCodec *codec, AVHWDeviceType type) {
    for (int i = 0;; ++i) {
        const AVCodecHWConfig *cfg = p_avcodec_get_hw_config(codec, i);
        if (!cfg) {
            return false;
        }
        if ((cfg->methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX) && cfg->device_type == type) {
            const char *device = nullptr;
#ifndef _WIN32
            if (type == AV_HWDEVICE_TYPE_VAAPI) {
                device = vaapi_render_node();
                if (!device) {
                    return false;
                }
            }
#endif
            AVBufferRef *dev = nullptr;
            if (p_av_hwdevice_ctx_create(&dev, type, device, nullptr, 0) < 0) {
                return false;
            }
            d->hw_device = dev;
            d->hw_fmt = cfg->pix_fmt;
            d->ctx->hw_device_ctx = p_av_buffer_ref(dev);
            const char *n = p_av_hwdevice_get_type_name(type);
            std::snprintf(d->hw_name, sizeof(d->hw_name), "%s", n ? n : "hw");
            return true;
        }
    }
}

// `hw_mode`: 0 = software only, 1 = try platform hardware decoders first.
extern "C" MffDecoder *mff_decoder_open(int hw_mode, char *err, int errlen) {
    if (!g_loaded) {
        copy_err(err, errlen, "FFmpeg not loaded");
        return nullptr;
    }
    const AVCodec *codec = p_avcodec_find_decoder(AV_CODEC_ID_H264);
    if (!codec) {
        copy_err(err, errlen, "H.264 decoder not compiled into this FFmpeg build");
        return nullptr;
    }
    MffDecoder *d = new MffDecoder();
    d->ctx = p_avcodec_alloc_context3(codec);
    if (!d->ctx) {
        copy_err(err, errlen, "avcodec_alloc_context3 failed");
        decoder_free(d);
        return nullptr;
    }
    d->ctx->opaque = d;
    d->ctx->flags |= AV_CODEC_FLAG_LOW_DELAY;
    // Slice threading only: frame threading would add one frame of latency per thread.
    d->ctx->thread_type = FF_THREAD_SLICE;
    d->ctx->thread_count = 4;

    if (hw_mode != 0) {
#ifdef _WIN32
        const AVHWDeviceType order[] = {AV_HWDEVICE_TYPE_D3D11VA, AV_HWDEVICE_TYPE_DXVA2,
                                        AV_HWDEVICE_TYPE_CUDA};
#else
        const AVHWDeviceType order[] = {AV_HWDEVICE_TYPE_VAAPI, AV_HWDEVICE_TYPE_CUDA};
#endif
        for (AVHWDeviceType t : order) {
            if (try_attach_hw(d, codec, t)) {
                d->ctx->get_format = pick_hw_format;
                break;
            }
        }
    }

    int ret = p_avcodec_open2(d->ctx, codec, nullptr);
    if (ret < 0) {
        av_err(err, errlen, "avcodec_open2 (decoder) failed", ret);
        decoder_free(d);
        return nullptr;
    }
    d->frame = p_av_frame_alloc();
    d->sw_frame = p_av_frame_alloc();
    d->pkt = p_av_packet_alloc();
    if (!d->frame || !d->sw_frame || !d->pkt) {
        copy_err(err, errlen, "FFmpeg frame/packet allocation failed");
        decoder_free(d);
        return nullptr;
    }
    return d;
}

extern "C" void mff_decoder_close(MffDecoder *d) { decoder_free(d); }

// Name of the active hardware device type ("vaapi", "d3d11va", "cuda", ...) or "" when the
// decoder runs in software (including after a runtime hwaccel fallback).
extern "C" const char *mff_decoder_hw_name(MffDecoder *d) {
    if (!d || !d->hw_device || d->hw_failed) {
        return "";
    }
    return d->hw_name;
}

extern "C" int mff_decoder_send(MffDecoder *d, const uint8_t *data, int size, char *err,
                                int errlen) {
    if (!d || !data || size <= 0) {
        copy_err(err, errlen, "invalid decoder input");
        return -1;
    }
    p_av_packet_unref(d->pkt);
    int ret = p_av_new_packet(d->pkt, size);
    if (ret < 0) {
        av_err(err, errlen, "av_new_packet failed", ret);
        return ret;
    }
    std::memcpy(d->pkt->data, data, static_cast<size_t>(size));
    ret = p_avcodec_send_packet(d->ctx, d->pkt);
    p_av_packet_unref(d->pkt);
    if (ret < 0 && ret != AVERROR(EAGAIN)) {
        av_err(err, errlen, "avcodec_send_packet failed", ret);
        return ret;
    }
    return 0;
}

// Pull the next decoded picture. Returns 1 and fills its display size, 0 if none is ready,
// negative on error.
extern "C" int mff_decoder_receive(MffDecoder *d, int *width, int *height, char *err,
                                   int errlen) {
    if (!d) {
        return -1;
    }
    p_av_frame_unref(d->frame);
    p_av_frame_unref(d->sw_frame);
    d->ready = nullptr;
    int ret = p_avcodec_receive_frame(d->ctx, d->frame);
    if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
        return 0;
    }
    if (ret < 0) {
        av_err(err, errlen, "avcodec_receive_frame failed", ret);
        return ret;
    }
    if (d->hw_fmt != AV_PIX_FMT_NONE && d->frame->format == d->hw_fmt) {
        ret = p_av_hwframe_transfer_data(d->sw_frame, d->frame, 0);
        if (ret < 0) {
            av_err(err, errlen, "GPU frame download failed", ret);
            return ret;
        }
        d->ready = d->sw_frame;
    } else {
        d->ready = d->frame;
    }
    *width = d->ready->width;
    *height = d->ready->height;
    return 1;
}

// Output layouts for `mff_decoder_convert` (mirrors `DecodedPixelFormat` in Rust).
enum MffOutFormat { MFF_OUT_I420 = 0, MFF_OUT_RGBA = 1, MFF_OUT_NV12 = 2 };

// Scale/convert the last received picture into `out` (tightly packed). Returns bytes written.
extern "C" int mff_decoder_convert(MffDecoder *d, uint8_t *out, int out_cap, int dst_w, int dst_h,
                                   int out_fmt, char *err, int errlen) {
    if (!d || !d->ready || !out || dst_w < 2 || dst_h < 2) {
        copy_err(err, errlen, "no decoded picture to convert");
        return -1;
    }
    dst_w &= ~1;
    dst_h &= ~1;
    const int needed = out_fmt == MFF_OUT_RGBA ? dst_w * dst_h * 4 : dst_w * dst_h * 3 / 2;
    if (out_cap < needed) {
        copy_err(err, errlen, "output buffer too small");
        return -1;
    }
    AVFrame *f = d->ready;
    AVPixelFormat dst_fmt = out_fmt == MFF_OUT_RGBA   ? AV_PIX_FMT_RGBA
                            : out_fmt == MFF_OUT_NV12 ? AV_PIX_FMT_NV12
                                                      : AV_PIX_FMT_YUV420P;
    int key[5] = {f->width, f->height, f->format, dst_w * 65536 + dst_h, dst_fmt};
    if (!d->sws || std::memcmp(key, d->sws_key, sizeof(key)) != 0) {
        if (d->sws) {
            p_sws_freeContext(d->sws);
        }
        const bool same = f->width == dst_w && f->height == dst_h;
        d->sws = p_sws_getContext(f->width, f->height, static_cast<AVPixelFormat>(f->format), dst_w,
                                  dst_h, dst_fmt, same ? SWS_POINT : SWS_BILINEAR, nullptr, nullptr,
                                  nullptr);
        if (!d->sws) {
            copy_err(err, errlen, "sws_getContext (decoder) failed");
            return -1;
        }
        if (out_fmt == MFF_OUT_RGBA) {
            const int src_full = f->color_range == AVCOL_RANGE_JPEG ||
                                 f->format == AV_PIX_FMT_YUVJ420P;
            const int cs = f->colorspace == AVCOL_SPC_BT470BG || f->colorspace == AVCOL_SPC_SMPTE170M
                               ? SWS_CS_ITU601
                               : SWS_CS_ITU709;
            const int *coeffs = p_sws_getCoefficients(cs);
            p_sws_setColorspaceDetails(d->sws, coeffs, src_full, coeffs, 1, 0, 1 << 16, 1 << 16);
        }
        std::memcpy(d->sws_key, key, sizeof(key));
    }
    uint8_t *planes[4] = {nullptr, nullptr, nullptr, nullptr};
    int strides[4] = {0, 0, 0, 0};
    if (out_fmt == MFF_OUT_RGBA) {
        planes[0] = out;
        strides[0] = dst_w * 4;
    } else if (out_fmt == MFF_OUT_NV12) {
        planes[0] = out;
        planes[1] = out + dst_w * dst_h;
        strides[0] = dst_w;
        strides[1] = dst_w;
    } else {
        planes[0] = out;
        planes[1] = out + dst_w * dst_h;
        planes[2] = planes[1] + (dst_w / 2) * (dst_h / 2);
        strides[0] = dst_w;
        strides[1] = dst_w / 2;
        strides[2] = dst_w / 2;
    }
    p_sws_scale(d->sws, f->data, f->linesize, 0, f->height, planes, strides);
    return needed;
}

extern "C" void mff_decoder_flush(MffDecoder *d) {
    if (d && d->ctx) {
        p_avcodec_flush_buffers(d->ctx);
    }
}
