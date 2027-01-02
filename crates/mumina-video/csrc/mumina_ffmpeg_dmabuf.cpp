// VA-API pictures as DMA-BUFs: decoded ones to display, the encoder's empty ones to draw into.
#include "mumina_ffmpeg_internal.h"

#if !defined(_WIN32) && !defined(__ANDROID__)

// One picture (mirrors `MffDmaBuf` in Rust). The descriptors belong to `owner`, which also keeps
// FFmpeg from using the picture for something else.
struct MffDmaBuf {
    AVFrame *owner;
    int32_t width;
    int32_t height;
    uint64_t modifier;
    int32_t fd_count;
    int32_t fds[4];
    int32_t plane_count;
    int32_t plane_fd[4];
    uint32_t plane_offset[4];
    uint32_t plane_stride[4];
};

extern "C" void mff_dmabuf_release(AVFrame *owner) { p_av_frame_free(&owner); }

// Returns 1 on success, 0 when `picture` is no NV12 memory that can be shared, negative on error.
static int share_picture(const AVFrame *picture, int access, MffDmaBuf *out, char *err,
                         int errlen) {
    if (!picture->buf[0] || picture->format != AV_PIX_FMT_VAAPI || !picture->hw_frames_ctx ||
        !picture->hw_frames_ctx->data ||
        reinterpret_cast<const AVHWFramesContext *>(picture->hw_frames_ctx->data)->sw_format !=
            AV_PIX_FMT_NV12) {
        return 0;
    }
    AVFrame *mapped = p_av_frame_alloc();
    if (!mapped) {
        copy_err(err, errlen, "out of memory");
        return AVERROR(ENOMEM);
    }
    mapped->format = AV_PIX_FMT_DRM_PRIME;
    int ret = p_av_hwframe_map(mapped, picture, access);
    if (ret < 0) {
        av_err(err, errlen, "sharing a VA-API picture failed", ret);
        p_av_frame_free(&mapped);
        return ret;
    }
    const AVDRMFrameDescriptor *desc =
        reinterpret_cast<const AVDRMFrameDescriptor *>(mapped->data[0]);
    if (!desc || desc->nb_objects < 1 || desc->nb_objects > 4) {
        p_av_frame_free(&mapped);
        return 0;
    }
    std::memset(out, 0, sizeof(*out));
    out->owner = mapped;
    out->width = picture->width;
    out->height = picture->height;
    out->modifier = desc->objects[0].format_modifier;
    bool usable = true;
    for (int i = 0; usable && i < desc->nb_objects; ++i) {
        out->fds[i] = desc->objects[i].fd;
        out->fd_count = i + 1;
        // One modifier per picture is all `DmaBuf` can say.
        usable = desc->objects[i].format_modifier == out->modifier;
    }
    // Drivers describe NV12 as one layer or as an R8 and a GR88 one; the memory is the same.
    for (int l = 0; usable && l < desc->nb_layers; ++l) {
        for (int p = 0; p < desc->layers[l].nb_planes && out->plane_count < 4; ++p) {
            const AVDRMPlaneDescriptor *plane = &desc->layers[l].planes[p];
            if (plane->object_index < 0 || plane->object_index >= desc->nb_objects) {
                usable = false;
                break;
            }
            out->plane_fd[out->plane_count] = plane->object_index;
            out->plane_offset[out->plane_count] = static_cast<uint32_t>(plane->offset);
            out->plane_stride[out->plane_count] = static_cast<uint32_t>(plane->pitch);
            ++out->plane_count;
        }
    }
    if (!usable || out->plane_count != 2) {
        p_av_frame_free(&mapped);
        return 0;
    }
    return 1;
}

// Hand out the last received picture without copying it.
extern "C" int mff_decoder_export(MffDecoder *d, MffDmaBuf *out, char *err, int errlen) {
    return share_picture(d->frame, AV_HWFRAME_MAP_READ, out, err, errlen);
}

// Take an empty picture from the encoder's pool. `id` is the same whenever the same memory comes
// around again. Returns 1 on success, 0 if this encoder has no such pool, negative on error.
extern "C" int mff_encoder_gpu_begin(MffEncoder *e, uint64_t *id, char *err, int errlen) {
    if (!e->use_hw_frames) {
        return 0;
    }
    p_av_frame_unref(e->hw_frame);
    int ret = p_av_hwframe_get_buffer(e->hw_frames, e->hw_frame, 0);
    if (ret < 0) {
        av_err(err, errlen, "av_hwframe_get_buffer failed", ret);
        return ret;
    }
    *id = static_cast<uint64_t>(reinterpret_cast<uintptr_t>(e->hw_frame->data[3]));
    return 1;
}

extern "C" int mff_encoder_gpu_describe(MffEncoder *e, MffDmaBuf *out, char *err, int errlen) {
    return share_picture(e->hw_frame, AV_HWFRAME_MAP_WRITE | AV_HWFRAME_MAP_OVERWRITE, out, err,
                         errlen);
}

// Encode the picture from `mff_encoder_gpu_begin`, which is drawn by now.
extern "C" int mff_encoder_gpu_submit(MffEncoder *e, int force_idr, char *err, int errlen) {
    return encoder_submit(e, e->hw_frame, force_idr, err, errlen);
}

// The GPU that VA-API runs on, or null.
extern "C" const char *mff_render_node(void) { return vaapi_render_node(); }

#endif
