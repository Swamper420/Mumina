// Receives one PipeWire video stream (a screen shared through the desktop portal).
//
// libpipewire is opened at runtime, never linked. Pictures come as DMA-BUFs in a layout that both
// sides know, or in shared memory. Only the newest one is kept: PipeWire's own thread takes them
// as they arrive, the capture thread picks them up with mpw_wait().
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include <pipewire/pipewire.h>
#include <spa/param/buffers.h>
#include <spa/param/video/format-utils.h>
#include <spa/pod/builder.h>

#define MAX_FORMATS 4
#define MAX_PLANES 4
#define MAX_CURSOR 256
#define CURSOR_META_SIZE(side)                                                                   \
    (sizeof(struct spa_meta_cursor) + sizeof(struct spa_meta_bitmap) + (side) * (side) * 4)
#define MODIFIER_INVALID 0x00ffffffffffffffull

#define PW_FUNCTIONS(X)                                                                          \
    X(pw_init)                                                                                   \
    X(pw_thread_loop_new)                                                                        \
    X(pw_thread_loop_destroy)                                                                    \
    X(pw_thread_loop_start)                                                                      \
    X(pw_thread_loop_stop)                                                                       \
    X(pw_thread_loop_lock)                                                                       \
    X(pw_thread_loop_unlock)                                                                     \
    X(pw_thread_loop_signal)                                                                     \
    X(pw_thread_loop_get_time)                                                                   \
    X(pw_thread_loop_timed_wait_full)                                                            \
    X(pw_thread_loop_get_loop)                                                                   \
    X(pw_context_new)                                                                            \
    X(pw_context_connect_fd)                                                                     \
    X(pw_context_destroy)                                                                        \
    X(pw_core_disconnect)                                                                        \
    X(pw_properties_new_string)                                                                  \
    X(pw_stream_new)                                                                             \
    X(pw_stream_add_listener)                                                                    \
    X(pw_stream_connect)                                                                         \
    X(pw_stream_destroy)                                                                         \
    X(pw_stream_dequeue_buffer)                                                                  \
    X(pw_stream_queue_buffer)                                                                    \
    X(pw_stream_update_params)

#define DECLARE(name) static __typeof__(&name) p_##name;
PW_FUNCTIONS(DECLARE)
#undef DECLARE

static bool g_loaded;
static pthread_once_t g_once = PTHREAD_ONCE_INIT;

static void load(void) {
    void *lib = dlopen("libpipewire-0.3.so.0", RTLD_NOW | RTLD_LOCAL);
    if (!lib)
        return;
#define LOAD(name)                                                                               \
    p_##name = (__typeof__(p_##name))dlsym(lib, #name);                                          \
    if (!p_##name) {                                                                             \
        dlclose(lib);                                                                            \
        return;                                                                                  \
    }
    PW_FUNCTIONS(LOAD)
#undef LOAD
    p_pw_init(NULL, NULL);
    g_loaded = true;
}

// What the GPU can read of one pixel format.
typedef struct {
    uint32_t fourcc;
    uint32_t n_modifiers;
    const uint64_t *modifiers;
} MpwLayouts;

typedef struct {
    // To be given back with mpw_release().
    void *handle;
    uint32_t width, height;
    uint32_t fourcc;
    // Shared memory if zero.
    uint32_t n_planes;
    // To be closed by the caller.
    int32_t fds[MAX_PLANES];
    uint32_t offsets[MAX_PLANES];
    uint32_t strides[MAX_PLANES];
    uint64_t modifier;
    // The part that is the picture, in pixels.
    uint32_t crop_x, crop_y, crop_w, crop_h;
    // How long ago the picture was made.
    uint64_t age_ns;
    // Pictures the other side can have in use at once.
    uint32_t pool;
} MpwPicture;

typedef struct {
    int32_t visible;
    // Top left corner in pixels of the whole buffer.
    int32_t x, y;
    int32_t hot_x, hot_y;
    // Goes up with every new image.
    uint32_t serial;
    uint32_t width, height;
} MpwCursor;

// Belongs to a pw_buffer. The capture side may hold it for longer than the buffer lives.
typedef struct {
    struct pw_buffer *buffer;
    bool held;
    int64_t made_ns;
} Slot;

typedef struct {
    struct pw_thread_loop *loop;
    struct pw_context *context;
    struct pw_core *core;
    struct pw_stream *stream;
    struct spa_hook core_listener;
    struct spa_hook stream_listener;
    uint32_t fps;
    uint32_t n_layouts;
    MpwLayouts layouts[MAX_FORMATS];
    bool allow_dmabuf;
    // What was agreed on.
    struct spa_video_info_raw format;
    bool have_format;
    bool dmabuf;
    uint32_t pool;
    struct pw_buffer *latest;
    MpwCursor cursor;
    uint8_t *cursor_pixels;
    bool cursor_moved;
    bool failed;
    char error[200];
} Mpw;

static const struct {
    uint32_t spa;
    char fourcc[5];
} FORMATS[MAX_FORMATS] = {
    {SPA_VIDEO_FORMAT_BGRx, "XR24"},
    {SPA_VIDEO_FORMAT_BGRA, "AR24"},
    {SPA_VIDEO_FORMAT_RGBx, "XB24"},
    {SPA_VIDEO_FORMAT_RGBA, "AB24"},
};

static uint32_t fourcc_of(uint32_t spa) {
    for (int i = 0; i < MAX_FORMATS; i++)
        if (FORMATS[i].spa == spa) {
            uint32_t v;
            memcpy(&v, FORMATS[i].fourcc, 4);
            return v;
        }
    return 0;
}

static int64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return SPA_TIMESPEC_TO_NSEC(&ts);
}

static void fail(Mpw *s, const char *message) {
    if (!s->failed) {
        s->failed = true;
        snprintf(s->error, sizeof(s->error), "%s", message ? message : "unknown error");
    }
    p_pw_thread_loop_signal(s->loop, false);
}

// ---- What we accept ----

// `layouts` NULL: shared memory in any of the formats.
static const struct spa_pod *offer(struct spa_pod_builder *b, const MpwLayouts *layouts,
                                   uint32_t max_fps) {
    struct spa_pod_frame object, choice;
    spa_pod_builder_push_object(b, &object, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat);
    spa_pod_builder_add(b, SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video),
                        SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw), 0);
    if (layouts) {
        uint32_t format = SPA_VIDEO_FORMAT_BGRx;
        for (int i = 0; i < MAX_FORMATS; i++)
            if (memcmp(FORMATS[i].fourcc, &layouts->fourcc, 4) == 0)
                format = FORMATS[i].spa;
        spa_pod_builder_add(b, SPA_FORMAT_VIDEO_format, SPA_POD_Id(format), 0);
        spa_pod_builder_prop(b, SPA_FORMAT_VIDEO_modifier,
                             SPA_POD_PROP_FLAG_MANDATORY | SPA_POD_PROP_FLAG_DONT_FIXATE);
        spa_pod_builder_push_choice(b, &choice, SPA_CHOICE_Enum, 0);
        // The first value is the default, the alternatives follow.
        spa_pod_builder_long(b, (int64_t)layouts->modifiers[0]);
        for (uint32_t i = 0; i < layouts->n_modifiers; i++)
            spa_pod_builder_long(b, (int64_t)layouts->modifiers[i]);
        spa_pod_builder_pop(b, &choice);
    } else {
        spa_pod_builder_add(b, SPA_FORMAT_VIDEO_format,
                            SPA_POD_CHOICE_ENUM_Id(5, SPA_VIDEO_FORMAT_BGRx, SPA_VIDEO_FORMAT_BGRx,
                                                   SPA_VIDEO_FORMAT_BGRA, SPA_VIDEO_FORMAT_RGBx,
                                                   SPA_VIDEO_FORMAT_RGBA),
                            0);
    }
    spa_pod_builder_add(
        b, SPA_FORMAT_VIDEO_size,
        SPA_POD_CHOICE_RANGE_Rectangle(&SPA_RECTANGLE(1920, 1080), &SPA_RECTANGLE(1, 1),
                                       &SPA_RECTANGLE(16384, 16384)),
        SPA_FORMAT_VIDEO_framerate,
        SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(0, 1), &SPA_FRACTION(0, 1),
                                      &SPA_FRACTION(1000, 1)),
        0);
    // Compositors send pictures when something changes, and not more often than this.
    if (max_fps)
        spa_pod_builder_add(b, SPA_FORMAT_VIDEO_maxFramerate,
                            SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(max_fps, 1),
                                                          &SPA_FRACTION(1, 1),
                                                          &SPA_FRACTION(max_fps, 1)),
                            0);
    return spa_pod_builder_pop(b, &object);
}

static uint32_t offers(Mpw *s, struct spa_pod_builder *b, const struct spa_pod **out) {
    uint32_t n = 0;
    for (uint32_t i = 0; s->allow_dmabuf && i < s->n_layouts; i++)
        out[n++] = offer(b, &s->layouts[i], s->fps);
    out[n++] = offer(b, NULL, s->fps);
    // For producers with a fixed rate above ours.
    out[n++] = offer(b, NULL, 0);
    return n;
}

// ---- Stream events, called on PipeWire's thread with the loop locked ----

static void on_core_error(void *data, uint32_t id, int seq, int res, const char *message) {
    (void)seq;
    (void)res;
    if (id == PW_ID_CORE)
        fail(data, message);
}

static const struct pw_core_events CORE_EVENTS = {
    PW_VERSION_CORE_EVENTS,
    .error = on_core_error,
};

static void on_state(void *data, enum pw_stream_state old, enum pw_stream_state state,
                     const char *error) {
    Mpw *s = data;
    if (state == PW_STREAM_STATE_ERROR)
        fail(s, error);
    else if (state == PW_STREAM_STATE_UNCONNECTED && old != PW_STREAM_STATE_UNCONNECTED)
        fail(s, "the desktop ended the stream");
}

static void on_param(void *data, uint32_t id, const struct spa_pod *param) {
    Mpw *s = data;
    if (id != SPA_PARAM_Format || !param)
        return;
    struct spa_video_info_raw raw;
    memset(&raw, 0, sizeof(raw));
    if (spa_format_video_raw_parse(param, &raw) < 0 || !fourcc_of(raw.format) ||
        !raw.size.width || !raw.size.height) {
        fail(s, "the desktop chose a picture format that was not offered");
        return;
    }
    s->format = raw;
    s->have_format = true;
    s->dmabuf = spa_pod_find_prop(param, NULL, SPA_FORMAT_VIDEO_modifier) != NULL;

    uint8_t buffer[2048];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));
    const struct spa_pod *params[4];
    int types = s->dmabuf ? 1 << SPA_DATA_DmaBuf : (1 << SPA_DATA_MemFd) | (1 << SPA_DATA_MemPtr);
    params[0] = spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers, SPA_PARAM_BUFFERS_buffers,
        SPA_POD_CHOICE_RANGE_Int(8, 2, 16), SPA_PARAM_BUFFERS_dataType,
        SPA_POD_CHOICE_FLAGS_Int(types));
    params[1] = spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type,
        SPA_POD_Id(SPA_META_Header), SPA_PARAM_META_size,
        SPA_POD_Int(sizeof(struct spa_meta_header)));
    params[2] = spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type,
        SPA_POD_Id(SPA_META_VideoCrop), SPA_PARAM_META_size,
        SPA_POD_Int(sizeof(struct spa_meta_region)));
    params[3] = spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type,
        SPA_POD_Id(SPA_META_Cursor), SPA_PARAM_META_size,
        SPA_POD_CHOICE_RANGE_Int(CURSOR_META_SIZE(64), CURSOR_META_SIZE(1),
                                 CURSOR_META_SIZE(MAX_CURSOR)));
    p_pw_stream_update_params(s->stream, params, 4);
    p_pw_thread_loop_signal(s->loop, false);
}

static void on_add_buffer(void *data, struct pw_buffer *buffer) {
    Mpw *s = data;
    Slot *slot = calloc(1, sizeof(*slot));
    if (slot)
        slot->buffer = buffer;
    buffer->user_data = slot;
    s->pool++;
}

static void on_remove_buffer(void *data, struct pw_buffer *buffer) {
    Mpw *s = data;
    Slot *slot = buffer->user_data;
    if (s->latest == buffer)
        s->latest = NULL;
    if (slot && slot->held)
        slot->buffer = NULL; // mpw_release() frees it.
    else
        free(slot);
    buffer->user_data = NULL;
    s->pool--;
}

// Bytes at `offset` as premultiplied BGRA, whatever order the desktop uses.
static bool copy_cursor(uint8_t *dst, const uint8_t *src, const struct spa_meta_bitmap *bitmap) {
    int r, g, b, a;
    switch (bitmap->format) {
    case SPA_VIDEO_FORMAT_RGBA: r = 0, g = 1, b = 2, a = 3; break;
    case SPA_VIDEO_FORMAT_BGRA: r = 2, g = 1, b = 0, a = 3; break;
    case SPA_VIDEO_FORMAT_ARGB: r = 1, g = 2, b = 3, a = 0; break;
    case SPA_VIDEO_FORMAT_ABGR: r = 3, g = 2, b = 1, a = 0; break;
    default: return false;
    }
    for (uint32_t y = 0; y < bitmap->size.height; y++) {
        const uint8_t *in = src + (size_t)y * (size_t)bitmap->stride;
        for (uint32_t x = 0; x < bitmap->size.width; x++, in += 4, dst += 4) {
            dst[0] = in[b];
            dst[1] = in[g];
            dst[2] = in[r];
            dst[3] = in[a];
        }
    }
    return true;
}

static void read_cursor(Mpw *s, struct spa_buffer *buffer) {
    struct spa_meta *meta = spa_buffer_find_meta(buffer, SPA_META_Cursor);
    if (!meta || meta->size < sizeof(struct spa_meta_cursor))
        return;
    const struct spa_meta_cursor *c = meta->data;
    MpwCursor next = s->cursor;
    next.visible = spa_meta_cursor_is_valid(c);
    if (next.visible) {
        if (c->bitmap_offset >= sizeof(*c) &&
            (size_t)c->bitmap_offset + sizeof(struct spa_meta_bitmap) <= meta->size) {
            const struct spa_meta_bitmap *bitmap = SPA_PTROFF(c, c->bitmap_offset, void);
            uint32_t w = bitmap->size.width, h = bitmap->size.height;
            size_t start = (size_t)c->bitmap_offset + bitmap->offset;
            bool fits = w && h && w <= MAX_CURSOR && h <= MAX_CURSOR &&
                        bitmap->stride >= (int32_t)(w * 4) &&
                        bitmap->offset >= sizeof(struct spa_meta_bitmap) &&
                        start + (size_t)bitmap->stride * (h - 1) + w * 4 <= meta->size;
            if (fits && copy_cursor(s->cursor_pixels, SPA_PTROFF(c, start, uint8_t), bitmap)) {
                next.width = w;
                next.height = h;
                next.serial++;
            } else if (spa_meta_bitmap_is_valid(bitmap)) {
                next.width = next.height = 0; // Applications hide the pointer like this.
                next.serial++;
            }
        }
        // Only meaningful with an image, but every desktop repeats it with every position.
        if (next.serial != s->cursor.serial) {
            next.hot_x = c->hotspot.x;
            next.hot_y = c->hotspot.y;
        }
        next.x = c->position.x - next.hot_x;
        next.y = c->position.y - next.hot_y;
    }
    if (memcmp(&next, &s->cursor, sizeof(next)) != 0) {
        s->cursor_moved |= next.visible || s->cursor.visible;
        s->cursor = next;
    }
}

static void on_process(void *data) {
    Mpw *s = data;
    struct pw_buffer *buffer;
    bool news = false;
    while ((buffer = p_pw_stream_dequeue_buffer(s->stream))) {
        struct spa_buffer *spa = buffer->buffer;
        Slot *slot = buffer->user_data;
        read_cursor(s, spa);
        news |= s->cursor_moved;
        const struct spa_meta_header *header =
            spa_buffer_find_meta_data(spa, SPA_META_Header, sizeof(*header));
        // Updates that only move the pointer come with an empty picture.
        bool picture = slot && spa->n_datas > 0 && spa->datas[0].chunk->size != 0 &&
                       !(spa->datas[0].chunk->flags & SPA_CHUNK_FLAG_CORRUPTED) &&
                       !(header && header->flags & SPA_META_HEADER_FLAG_CORRUPTED);
        if (!picture) {
            p_pw_stream_queue_buffer(s->stream, buffer);
            continue;
        }
        slot->made_ns = now_ns();
        // The desktop's own time, if it uses the same clock.
        if (header && header->pts <= slot->made_ns &&
            header->pts > slot->made_ns - (int64_t)SPA_NSEC_PER_SEC)
            slot->made_ns = header->pts;
        if (s->latest)
            p_pw_stream_queue_buffer(s->stream, s->latest);
        s->latest = buffer;
        news = true;
    }
    if (news)
        p_pw_thread_loop_signal(s->loop, false);
}

static const struct pw_stream_events STREAM_EVENTS = {
    PW_VERSION_STREAM_EVENTS,
    .state_changed = on_state,
    .param_changed = on_param,
    .add_buffer = on_add_buffer,
    .remove_buffer = on_remove_buffer,
    .process = on_process,
};

// ---- For Rust ----

int mpw_available(void) {
    pthread_once(&g_once, load);
    return g_loaded;
}

// End the stream. Pictures that are still held stay readable: their owner has its own file
// descriptors.
void mpw_stop(Mpw *s) {
    if (!s->loop)
        return;
    p_pw_thread_loop_lock(s->loop);
    fail(s, "stopped");
    if (s->stream)
        p_pw_stream_destroy(s->stream);
    s->stream = NULL;
    if (s->core)
        p_pw_core_disconnect(s->core);
    s->core = NULL;
    p_pw_thread_loop_unlock(s->loop);
}

void mpw_free(Mpw *s) {
    if (!s)
        return;
    mpw_stop(s);
    if (s->loop)
        p_pw_thread_loop_stop(s->loop);
    if (s->context)
        p_pw_context_destroy(s->context);
    if (s->loop)
        p_pw_thread_loop_destroy(s->loop);
    for (uint32_t i = 0; i < s->n_layouts; i++)
        free((void *)s->layouts[i].modifiers);
    free(s->cursor_pixels);
    free(s);
}

// Receive `node` from the PipeWire server behind `fd`, which is taken over in any case.
Mpw *mpw_open(int fd, uint32_t node, uint32_t fps, const MpwLayouts *layouts, uint32_t n_layouts,
              char *err, size_t errlen) {
    if (!mpw_available()) {
        snprintf(err, errlen, "libpipewire-0.3.so.0 is not installed");
        close(fd);
        return NULL;
    }
    Mpw *s = calloc(1, sizeof(*s));
    if (!s || !(s->cursor_pixels = calloc(MAX_CURSOR * MAX_CURSOR, 4))) {
        snprintf(err, errlen, "out of memory");
        close(fd);
        free(s);
        return NULL;
    }
    s->fps = SPA_CLAMP(fps, 1u, 240u);
    for (uint32_t i = 0; i < n_layouts && s->n_layouts < MAX_FORMATS; i++) {
        size_t size = layouts[i].n_modifiers * sizeof(uint64_t);
        uint64_t *copy = size ? malloc(size) : NULL;
        if (!copy)
            continue;
        memcpy(copy, layouts[i].modifiers, size);
        s->layouts[s->n_layouts] = layouts[i];
        s->layouts[s->n_layouts++].modifiers = copy;
    }
    s->allow_dmabuf = s->n_layouts > 0;

    const char *stage = "creating the thread";
    s->loop = p_pw_thread_loop_new("mumina-pipewire", NULL);
    if (s->loop)
        s->context = p_pw_context_new(p_pw_thread_loop_get_loop(s->loop), NULL, 0);
    if (!s->context || p_pw_thread_loop_start(s->loop) < 0) {
        close(fd);
        goto failed;
    }
    p_pw_thread_loop_lock(s->loop);
    stage = "connecting";
    s->core = p_pw_context_connect_fd(s->context, fd, NULL, 0); // Takes over the descriptor.
    if (!s->core)
        goto unlock;
    pw_core_add_listener(s->core, &s->core_listener, &CORE_EVENTS, s);
    stage = "creating the stream";
    s->stream = p_pw_stream_new(s->core, "Mumina screen sharing",
                                p_pw_properties_new_string("media.type=Video "
                                                           "media.category=Capture "
                                                           "media.role=Screen "
                                                           "node.dont-reconnect=true"));
    if (!s->stream)
        goto unlock;
    p_pw_stream_add_listener(s->stream, &s->stream_listener, &STREAM_EVENTS, s);

    uint8_t *buffer = malloc(65536);
    if (!buffer)
        goto unlock;
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, 65536);
    const struct spa_pod *params[MAX_FORMATS + 2];
    uint32_t n = offers(s, &b, params);
    int rc = p_pw_stream_connect(s->stream, PW_DIRECTION_INPUT, node,
                                 PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS, params,
                                 n);
    free(buffer);
    if (rc < 0)
        goto unlock;
    p_pw_thread_loop_unlock(s->loop);
    return s;

unlock:
    p_pw_thread_loop_unlock(s->loop);
failed:
    snprintf(err, errlen, "PipeWire: %s failed (%m)", stage);
    mpw_free(s);
    return NULL;
}

// The size agreed on, and whether pictures come as DMA-BUFs. 0 if there is no agreement yet.
int mpw_format(Mpw *s, uint32_t *width, uint32_t *height, int32_t *dmabuf) {
    p_pw_thread_loop_lock(s->loop);
    int have = s->have_format;
    *width = s->format.size.width;
    *height = s->format.size.height;
    *dmabuf = s->dmabuf;
    p_pw_thread_loop_unlock(s->loop);
    return have;
}

static bool describe(Mpw *s, struct pw_buffer *buffer, MpwPicture *out) {
    struct spa_buffer *spa = buffer->buffer;
    Slot *slot = buffer->user_data;
    if (!slot || s->format.size.width == 0 || s->format.size.height == 0)
        return false;
    memset(out, 0, sizeof(*out));
    slot->held = true;
    out->handle = slot;
    out->width = s->format.size.width;
    out->height = s->format.size.height;
    out->fourcc = fourcc_of(s->format.format);
    out->modifier = s->dmabuf ? s->format.modifier : 0;
    out->pool = s->pool;
    int64_t age = now_ns() - slot->made_ns;
    out->age_ns = age > 0 ? (uint64_t)age : 0;
    if (spa->datas[0].type == SPA_DATA_DmaBuf) {
        out->n_planes = SPA_MIN(spa->n_datas, (uint32_t)MAX_PLANES);
        for (uint32_t i = 0; i < out->n_planes; i++) {
            // Of the caller's own: the desktop may take the buffer away at any time.
            out->fds[i] = fcntl((int)spa->datas[i].fd, F_DUPFD_CLOEXEC, 3);
            if (out->fds[i] < 0) { // Out of descriptors: a picture that can't be read.
                while (i > 0)
                    close(out->fds[--i]);
                out->n_planes = 0;
                break;
            }
            out->offsets[i] = spa->datas[i].chunk->offset;
            out->strides[i] = (uint32_t)spa->datas[i].chunk->stride;
        }
    }
    out->crop_w = out->width;
    out->crop_h = out->height;
    const struct spa_meta_region *crop =
        spa_buffer_find_meta_data(spa, SPA_META_VideoCrop, sizeof(*crop));
    if (crop && spa_meta_region_is_valid(crop)) {
        const struct spa_region *r = &crop->region;
        if (r->position.x >= 0 && r->position.y >= 0 &&
            (uint64_t)r->position.x + r->size.width <= out->width &&
            (uint64_t)r->position.y + r->size.height <= out->height) {
            out->crop_x = (uint32_t)r->position.x;
            out->crop_y = (uint32_t)r->position.y;
            out->crop_w = r->size.width;
            out->crop_h = r->size.height;
        }
    }
    return true;
}

// The newest picture not seen yet: 1. Only the pointer changed: 2. Nothing in time: 0. The stream
// is over: -1, with the reason in `err`.
int mpw_wait(Mpw *s, uint64_t timeout_ns, MpwPicture *out, MpwCursor *cursor, char *err,
             size_t errlen) {
    int result = 0;
    p_pw_thread_loop_lock(s->loop);
    struct timespec until;
    p_pw_thread_loop_get_time(s->loop, &until, (int64_t)timeout_ns);
    while (!s->failed && !s->latest && !s->cursor_moved)
        if (p_pw_thread_loop_timed_wait_full(s->loop, &until) < 0)
            break;
    if (s->failed) {
        snprintf(err, errlen, "%s", s->error);
        result = -1;
    } else if (s->latest) {
        struct pw_buffer *buf = s->latest;
        s->latest = NULL;
        if (describe(s, buf, out)) {
            result = 1;
        } else {
            p_pw_stream_queue_buffer(s->stream, buf);
            result = 0;
        }
    } else if (s->cursor_moved) {
        result = 2;
    }
    if (result > 0)
        s->cursor_moved = false;
    *cursor = s->cursor;
    p_pw_thread_loop_unlock(s->loop);
    return result;
}

// The pointer image number `serial` as `width * height` BGRA pixels, multiplied with alpha.
int mpw_cursor_image(Mpw *s, uint32_t serial, uint8_t *dst, size_t len) {
    p_pw_thread_loop_lock(s->loop);
    bool same = serial == s->cursor.serial &&
                len == (size_t)s->cursor.width * s->cursor.height * 4;
    if (same)
        memcpy(dst, s->cursor_pixels, len);
    p_pw_thread_loop_unlock(s->loop);
    return same;
}

// Copy the picture (its cropped part) out of shared memory as tightly packed BGRA.
// 0 if the buffer went away in the meantime or is too small for what it claims to be.
int mpw_copy(Mpw *s, const MpwPicture *picture, uint8_t *dst, size_t len) {
    int ok = 0;
    p_pw_thread_loop_lock(s->loop);
    const Slot *slot = picture->handle;
    const struct spa_data *data = slot->buffer ? &slot->buffer->buffer->datas[0] : NULL;
    if (data && data->data && data->chunk->stride > 0 && picture->crop_w > 0 &&
        picture->crop_h > 0) {
        size_t stride = (size_t)data->chunk->stride, row = (size_t)picture->crop_w * 4;
        size_t start = data->chunk->offset + picture->crop_y * stride +
                       (size_t)picture->crop_x * 4;
        size_t end = start + (picture->crop_h - 1) * stride + row;
        if (len == row * picture->crop_h && row <= stride && end <= data->maxsize) {
            const uint8_t *src = SPA_PTROFF(data->data, start, uint8_t);
            bool swap = s->format.format == SPA_VIDEO_FORMAT_RGBx ||
                        s->format.format == SPA_VIDEO_FORMAT_RGBA;
            for (uint32_t y = 0; y < picture->crop_h; y++, dst += row, src += stride) {
                if (!swap) {
                    memcpy(dst, src, row);
                    continue;
                }
                for (size_t x = 0; x < row; x += 4) {
                    dst[x] = src[x + 2];
                    dst[x + 1] = src[x + 1];
                    dst[x + 2] = src[x];
                    dst[x + 3] = src[x + 3];
                }
            }
            ok = 1;
        }
    }
    p_pw_thread_loop_unlock(s->loop);
    return ok;
}

void mpw_release(Mpw *s, void *handle) {
    Slot *slot = handle;
    p_pw_thread_loop_lock(s->loop);
    slot->held = false;
    if (!slot->buffer)
        free(slot);
    else if (s->stream)
        p_pw_stream_queue_buffer(s->stream, slot->buffer);
    p_pw_thread_loop_unlock(s->loop);
}

// Agree on DMA-BUFs or shared memory again.
void mpw_allow_dmabuf(Mpw *s, int allow) {
    p_pw_thread_loop_lock(s->loop);
    bool wanted = allow && s->n_layouts > 0;
    uint8_t *buffer = wanted != s->allow_dmabuf && s->stream ? malloc(65536) : NULL;
    if (buffer) {
        s->allow_dmabuf = wanted;
        struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, 65536);
        const struct spa_pod *params[MAX_FORMATS + 2];
        uint32_t n = offers(s, &b, params);
        p_pw_stream_update_params(s->stream, params, n);
        free(buffer);
    }
    p_pw_thread_loop_unlock(s->loop);
}
