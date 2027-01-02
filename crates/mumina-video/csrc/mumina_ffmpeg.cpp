// Runtime-loaded FFmpeg shim for Mumina hardware-accelerated H.264 encode/decode.
//
// Design notes:
// * Compiled against the FFmpeg headers found at build time (system pkg-config or
//   MUMINA_FFMPEG_DIR), so every struct field access is layout-correct for that major ABI.
// * FFmpeg is NEVER linked at build time: libavutil/libavcodec/libswscale are dlopen()ed /
//   LoadLibrary()ed at runtime by exact major soname. If they are missing, the desktop app
//   still starts and Mumina says that screen sharing is unavailable.
// * Only plain C types cross the FFI boundary; all FFmpeg state is opaque to Rust.
#include "mumina_ffmpeg_internal.h"

#define MFF_DEF(name) decltype(&::name) p_##name = nullptr;
MFF_AVUTIL(MFF_DEF)
MFF_AVCODEC(MFF_DEF)
MFF_SWSCALE(MFF_DEF)
#undef MFF_DEF

static bool g_loaded = false;
static char g_versions[160] = {0};

bool mff_loaded() { return g_loaded; }

void copy_err(char *err, int errlen, const char *msg) {
    if (!err || errlen <= 0) {
        return;
    }
    std::snprintf(err, static_cast<size_t>(errlen), "%s", msg);
}

void av_err(char *err, int errlen, const char *what, int code) {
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
    HMODULE h = LoadLibraryExA(name, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!h && g_load_err[0] == 0) {
        note_load_error(name);
    }
    return h;
}
static void close_lib(LibHandle h) {
    if (h) {
        FreeLibrary(h);
    }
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
static void close_lib(LibHandle h) {
    if (h) {
        dlclose(h);
    }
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
    LibHandle swr = nullptr;
#ifdef MFF_SWRESAMPLE_MAJOR
    // Prebuilt FFmpeg bundles (no RPATH) link libavcodec against libswresample: preload it from
    // the bundle directory so the dynamic loader does not go looking on the system path.
    swr = load_one(dirs, "swresample", MFF_SWRESAMPLE_MAJOR);
#endif
    LibHandle codec = load_one(dirs, "avcodec", LIBAVCODEC_VERSION_MAJOR);
    if (!codec) {
        std::snprintf(msg, sizeof(msg), "FFmpeg libavcodec major %d not found (%s)",
                      LIBAVCODEC_VERSION_MAJOR, g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        close_lib(swr);
        close_lib(util);
        return -1;
    }
    LibHandle scale = load_one(dirs, "swscale", LIBSWSCALE_VERSION_MAJOR);
    if (!scale) {
        std::snprintf(msg, sizeof(msg), "FFmpeg libswscale major %d not found (%s)",
                      LIBSWSCALE_VERSION_MAJOR, g_load_err[0] ? g_load_err : "not on search path");
        copy_err(err, errlen, msg);
        close_lib(codec);
        close_lib(swr);
        close_lib(util);
        return -1;
    }

#define MFF_RESOLVE(lib, name)                                                           \
    p_##name = reinterpret_cast<decltype(p_##name)>(lib_sym(lib, #name));                \
    if (!p_##name) {                                                                     \
        std::snprintf(msg, sizeof(msg), "FFmpeg symbol %s missing", #name);              \
        copy_err(err, errlen, msg);                                                      \
        close_lib(scale);                                                                \
        close_lib(codec);                                                                \
        close_lib(swr);                                                                  \
        close_lib(util);                                                                 \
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
        close_lib(scale);
        close_lib(codec);
        close_lib(swr);
        close_lib(util);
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

const char *vaapi_render_node() {
    static char node[256];
    // C++11 guarantees thread-safe one-time initialisation of function-local statics.
    static const char *const result = probe_vaapi_render_node(node, sizeof(node));
    return result;
}

bool qsv_runtime_safe() {
    const char *libs[] = {"libX11.so.6", "libva-x11.so.2"};
    return vaapi_render_node() != nullptr && shared_libs_present(libs, 2);
}
#endif

// ---------------------------------------------------------------------------------------
// CPU scaling
// ---------------------------------------------------------------------------------------

static void borrowed_pixels(void *, uint8_t *) {}

int wrap_pixels(AVFrame *f, const uint8_t *data, size_t size) {
    f->buf[0] = p_av_buffer_create(const_cast<uint8_t *>(data), size, borrowed_pixels, nullptr, 0);
    return f->buf[0] ? 0 : AVERROR(ENOMEM);
}

void scaler_free(MffScaler *s) {
    if (s->sws) {
        p_sws_freeContext(s->sws);
        s->sws = nullptr;
    }
}

static bool is_rgb(int format) {
    return format == AV_PIX_FMT_RGB24 || format == AV_PIX_FMT_RGBA || format == AV_PIX_FMT_BGRA;
}

int scaler_run(MffScaler *s, AVFrame *dst, const AVFrame *src, char *err, int errlen) {
    const int src_full = is_rgb(src->format) || src->color_range == AVCOL_RANGE_JPEG ||
                         src->format == AV_PIX_FMT_YUVJ420P;
    const int bt601 =
        src->colorspace == AVCOL_SPC_BT470BG || src->colorspace == AVCOL_SPC_SMPTE170M;
    const int key[8] = {src->width,  src->height, src->format, dst->width,
                        dst->height, dst->format, src_full,    bt601};
    if (!s->sws || std::memcmp(key, s->key, sizeof(key)) != 0) {
        scaler_free(s);
        s->sws = p_sws_alloc_context();
        if (!s->sws) {
            copy_err(err, errlen, "sws_alloc_context failed");
            return AVERROR(ENOMEM);
        }
        const bool same = src->width == dst->width && src->height == dst->height;
        s->sws->src_w = src->width;
        s->sws->src_h = src->height;
        s->sws->src_format = src->format;
        s->sws->dst_w = dst->width;
        s->sws->dst_h = dst->height;
        s->sws->dst_format = dst->format;
        s->sws->flags = same                 ? SWS_POINT
                        : s->fine            ? SWS_BICUBIC
                        : is_rgb(src->format) ? SWS_FAST_BILINEAR
                                              : SWS_BILINEAR;
        s->sws->threads = s->fine ? 0 : 4; // 0: one per core
        int ret = p_sws_init_context(s->sws, nullptr, nullptr);
        if (ret < 0) {
            av_err(err, errlen, "sws_init_context failed", ret);
            scaler_free(s);
            return ret;
        }
        const int *coeffs = p_sws_getCoefficients(bt601 ? SWS_CS_ITU601 : SWS_CS_ITU709);
        p_sws_setColorspaceDetails(s->sws, coeffs, src_full, coeffs, is_rgb(dst->format), 0,
                                   1 << 16, 1 << 16);
        std::memcpy(s->key, key, sizeof(key));
    }
    int ret = p_sws_scale_frame(s->sws, dst, src);
    if (ret < 0) {
        av_err(err, errlen, "sws_scale_frame failed", ret);
        return ret;
    }
    return 0;
}
