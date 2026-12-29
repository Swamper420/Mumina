// New bitrates for a running VA-API encoder.
//
// VA-API takes new rate control parameters with any picture, but FFmpeg only sends the ones it
// was opened with, at every IDR. FFmpeg calls the driver through the function table of the VA
// display, and each encoder has a display of its own here, so this replaces two entries of that
// one table: FFmpeg's own parameters are remembered and rewritten on their way, and a change in
// the middle of a GOP goes out with the next picture. Nothing outside the encoder is affected.
#include "mumina_ffmpeg_internal.h"

#if !defined(_WIN32) && __has_include(<va/va_backend.h>)
#include <mutex>

#include <va/va.h>
#include <va/va_backend.h>
extern "C" {
#include <libavutil/hwcontext_vaapi.h>
}

struct MffVaapiRate {
    VADriverContextP driver = nullptr;
    decltype(VADriverVTable::vaCreateBuffer) create_buffer = nullptr;
    decltype(VADriverVTable::vaEndPicture) end_picture = nullptr;
    // Parameters as last sent; `have_*` once seen.
    VAEncMiscParameterRateControl rc = {};
    VAEncMiscParameterHRD hrd = {};
    bool have_rc = false;
    bool have_hrd = false;
    // Wanted instead of FFmpeg's; 0 = leave alone.
    uint32_t bits_per_second = 0;
    uint32_t vbv_bits = 0;
    bool dirty = false;
    MffVaapiRate *next = nullptr;
};

static std::mutex g_rates_lock;
static MffVaapiRate *g_rates = nullptr;

static MffVaapiRate *find_rate(VADriverContextP driver) {
    std::lock_guard<std::mutex> guard(g_rates_lock);
    for (MffVaapiRate *r = g_rates; r; r = r->next) {
        if (r->driver == driver) {
            return r;
        }
    }
    return nullptr;
}

static void rewrite(const MffVaapiRate *r, VAEncMiscParameterRateControl *rc) {
    if (r->bits_per_second) {
        rc->bits_per_second = r->bits_per_second;
        rc->window_size = static_cast<uint32_t>(static_cast<uint64_t>(r->vbv_bits) * 1000 /
                                                r->bits_per_second);
    }
}

static void rewrite(const MffVaapiRate *r, VAEncMiscParameterHRD *hrd) {
    if (r->vbv_bits) {
        hrd->buffer_size = r->vbv_bits;
        hrd->initial_buffer_fullness = r->vbv_bits / 4 * 3;
    }
}

static VAStatus hooked_create_buffer(VADriverContextP ctx, VAContextID context, VABufferType type,
                                     unsigned int size, unsigned int count, void *data,
                                     VABufferID *id) {
    MffVaapiRate *r = find_rate(ctx);
    if (!r) {
        return VA_STATUS_ERROR_INVALID_CONTEXT;
    }
    if (type == VAEncMiscParameterBufferType && data && count == 1 &&
        size >= sizeof(VAEncMiscParameterBuffer)) {
        VAEncMiscParameterBuffer *misc = static_cast<VAEncMiscParameterBuffer *>(data);
        const size_t body = size - sizeof(VAEncMiscParameterBuffer);
        if (misc->type == VAEncMiscParameterTypeRateControl && body >= sizeof(r->rc)) {
            VAEncMiscParameterRateControl *rc =
                reinterpret_cast<VAEncMiscParameterRateControl *>(misc->data);
            rewrite(r, rc);
            r->rc = *rc;
            r->have_rc = true;
        } else if (misc->type == VAEncMiscParameterTypeHRD && body >= sizeof(r->hrd)) {
            VAEncMiscParameterHRD *hrd = reinterpret_cast<VAEncMiscParameterHRD *>(misc->data);
            rewrite(r, hrd);
            r->hrd = *hrd;
            r->have_hrd = true;
        }
    }
    return r->create_buffer(ctx, context, type, size, count, data, id);
}

template <typename T>
static void send_misc(MffVaapiRate *r, VAContextID context, VAEncMiscParameterType type,
                      const T &params) {
    alignas(8) uint8_t raw[sizeof(VAEncMiscParameterBuffer) + sizeof(T)] = {0};
    VAEncMiscParameterBuffer *misc = reinterpret_cast<VAEncMiscParameterBuffer *>(raw);
    misc->type = type;
    std::memcpy(misc->data, &params, sizeof(T));
    VABufferID id = VA_INVALID_ID;
    if (r->create_buffer(r->driver, context, VAEncMiscParameterBufferType, sizeof(raw), 1, raw,
                         &id) != VA_STATUS_SUCCESS) {
        return;
    }
    r->driver->vtable->vaRenderPicture(r->driver, context, &id, 1);
    r->driver->vtable->vaDestroyBuffer(r->driver, id);
}

static VAStatus hooked_end_picture(VADriverContextP ctx, VAContextID context) {
    MffVaapiRate *r = find_rate(ctx);
    if (!r) {
        return VA_STATUS_ERROR_INVALID_CONTEXT;
    }
    if (r->dirty && r->have_rc) {
        rewrite(r, &r->rc);
        send_misc(r, context, VAEncMiscParameterTypeRateControl, r->rc);
        if (r->have_hrd) {
            rewrite(r, &r->hrd);
            send_misc(r, context, VAEncMiscParameterTypeHRD, r->hrd);
        }
        r->dirty = false;
    }
    return r->end_picture(ctx, context);
}

MffVaapiRate *vaapi_rate_attach(AVBufferRef *hw_device) {
    AVHWDeviceContext *dev = reinterpret_cast<AVHWDeviceContext *>(hw_device->data);
    if (dev->type != AV_HWDEVICE_TYPE_VAAPI) {
        return nullptr;
    }
    VADisplayContextP display = static_cast<VADisplayContextP>(
        static_cast<AVVAAPIDeviceContext *>(dev->hwctx)->display);
    if (!display || display->vadpy_magic != VA_DISPLAY_MAGIC || !display->pDriverContext ||
        !display->pDriverContext->vtable) {
        return nullptr;
    }
    VADriverVTable *table = display->pDriverContext->vtable;
    if (!table->vaCreateBuffer || !table->vaEndPicture || !table->vaRenderPicture ||
        !table->vaDestroyBuffer) {
        return nullptr;
    }
    MffVaapiRate *r = new MffVaapiRate();
    r->driver = display->pDriverContext;
    r->create_buffer = table->vaCreateBuffer;
    r->end_picture = table->vaEndPicture;
    {
        std::lock_guard<std::mutex> guard(g_rates_lock);
        r->next = g_rates;
        g_rates = r;
    }
    table->vaCreateBuffer = hooked_create_buffer;
    table->vaEndPicture = hooked_end_picture;
    return r;
}

void vaapi_rate_set(MffVaapiRate *r, int64_t bits_per_second, int64_t vbv_bits) {
    r->bits_per_second = static_cast<uint32_t>(bits_per_second);
    r->vbv_bits = static_cast<uint32_t>(vbv_bits);
    r->dirty = true;
}

void vaapi_rate_detach(MffVaapiRate *r) {
    {
        std::lock_guard<std::mutex> guard(g_rates_lock);
        for (MffVaapiRate **at = &g_rates; *at; at = &(*at)->next) {
            if (*at == r) {
                *at = r->next;
                break;
            }
        }
    }
    delete r;
}

#elif !defined(_WIN32)
// Built without libva's headers: VA-API encoders report that they cannot change their bitrate.
struct MffVaapiRate {};
MffVaapiRate *vaapi_rate_attach(AVBufferRef *) { return nullptr; }
void vaapi_rate_set(MffVaapiRate *, int64_t, int64_t) {}
void vaapi_rate_detach(MffVaapiRate *) {}
#endif
