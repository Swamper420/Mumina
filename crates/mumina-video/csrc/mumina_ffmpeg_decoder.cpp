// H.264 decoder sessions of the FFmpeg shim.
#include "mumina_ffmpeg_internal.h"

// Decoded surfaces that can be out for display at the same time.
static const int MFF_HELD_SURFACES = 6;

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
    if (d->dst_frame) {
        p_av_frame_free(&d->dst_frame);
    }
    scaler_free(&d->scaler);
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
    if (!mff_loaded()) {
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
    // Surfaces the viewer may hold on to while the decoder goes on (see `MFF_HELD_SURFACES`).
    d->ctx->extra_hw_frames = MFF_HELD_SURFACES;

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
    d->dst_frame = p_av_frame_alloc();
    d->pkt = p_av_packet_alloc();
    if (!d->frame || !d->sw_frame || !d->dst_frame || !d->pkt) {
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

// 1 when `code` means that this FFmpeg has no way to decode such a stream, as opposed to a stream
// that is broken.
extern "C" int mff_decoder_error_unsupported(int code) {
    return code == AVERROR_PATCHWELCOME || code == AVERROR(ENOSYS) ||
           code == AVERROR_DECODER_NOT_FOUND;
}

// Pull the next decoded picture. Returns 1 and fills its display size, 0 if none is ready,
// negative on error.
extern "C" int mff_decoder_receive(MffDecoder *d, int *width, int *height, char *err,
                                   int errlen) {
    if (!d) {
        return -1;
    }
    p_av_frame_unref(d->frame);
    int ret = p_avcodec_receive_frame(d->ctx, d->frame);
    if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
        return 0;
    }
    if (ret < 0) {
        av_err(err, errlen, "avcodec_receive_frame failed", ret);
        return ret;
    }
    *width = d->frame->width;
    *height = d->frame->height;
    return 1;
}

// Output layouts for `mff_decoder_convert` (mirrors `DecodedPixelFormat` in Rust).
enum MffOutFormat { MFF_OUT_I420 = 0, MFF_OUT_RGBA = 1, MFF_OUT_NV12 = 2 };

// Point `f` at the caller's tightly packed `out`. Returns the bytes needed.
static int describe_output(AVFrame *f, uint8_t *out, int w, int h, int out_fmt) {
    f->width = w;
    f->height = h;
    f->data[0] = out;
    if (out_fmt == MFF_OUT_RGBA) {
        f->format = AV_PIX_FMT_RGBA;
        f->linesize[0] = w * 4;
        return w * h * 4;
    }
    f->linesize[0] = w;
    f->data[1] = out + w * h;
    if (out_fmt == MFF_OUT_NV12) {
        f->format = AV_PIX_FMT_NV12;
        f->linesize[1] = w;
    } else {
        f->format = AV_PIX_FMT_YUV420P;
        f->data[2] = f->data[1] + (w / 2) * (h / 2);
        f->linesize[1] = f->linesize[2] = w / 2;
    }
    return w * h * 3 / 2;
}

// Copy a picture out of the GPU into `sw_frame`, reusing its buffers while the size stays.
static int download(MffDecoder *d, char *err, int errlen) {
    AVFrame *f = d->sw_frame;
    if (f->buf[0] && (f->width != d->frame->width || f->height != d->frame->height)) {
        p_av_frame_unref(f);
    }
    // Colour properties are not part of the copy when the buffers already exist.
    int ret = p_av_hwframe_transfer_data(f, d->frame, 0);
    if (ret < 0) {
        av_err(err, errlen, "GPU frame download failed", ret);
        p_av_frame_unref(f);
        return ret;
    }
    f->color_range = d->frame->color_range;
    f->colorspace = d->frame->colorspace;
    return 0;
}

// Scale/convert the last received picture into `out` (tightly packed). Returns bytes written.
extern "C" int mff_decoder_convert(MffDecoder *d, uint8_t *out, int out_cap, int dst_w, int dst_h,
                                   int out_fmt, char *err, int errlen) {
    if (!d || !d->frame->buf[0] || !out || dst_w < 2 || dst_h < 2) {
        copy_err(err, errlen, "no decoded picture to convert");
        return -1;
    }
    AVFrame *dst = d->dst_frame;
    p_av_frame_unref(dst);
    const int needed = describe_output(dst, out, dst_w & ~1, dst_h & ~1, out_fmt);
    if (out_cap < needed || wrap_pixels(dst, out, static_cast<size_t>(needed)) < 0) {
        copy_err(err, errlen, "output buffer too small");
        p_av_frame_unref(dst);
        return -1;
    }
    const bool on_gpu = d->hw_fmt != AV_PIX_FMT_NONE && d->frame->format == d->hw_fmt;
    int ret = 0;
    if (on_gpu && dst->format == AV_PIX_FMT_NV12 && dst->width == d->frame->width &&
        dst->height == d->frame->height &&
        reinterpret_cast<AVHWFramesContext *>(d->frame->hw_frames_ctx->data)->sw_format ==
            AV_PIX_FMT_NV12) {
        // What the decoder has is what the viewer wants: one copy, no conversion.
        ret = p_av_hwframe_transfer_data(dst, d->frame, 0);
        if (ret < 0) {
            av_err(err, errlen, "GPU frame download failed", ret);
        }
    } else {
        const AVFrame *src = d->frame;
        if (on_gpu) {
            ret = download(d, err, errlen);
            src = d->sw_frame;
        }
        if (ret >= 0) {
            ret = scaler_run(&d->scaler, dst, src, err, errlen);
        }
    }
    p_av_frame_unref(dst);
    return ret < 0 ? ret : needed;
}

#if !defined(_WIN32) && !defined(__ANDROID__)
// One decoded picture as a DMA-BUF (mirrors `MffDmaBuf` in Rust). The descriptors belong to
// `owner`, which also keeps the decoder from writing into the picture.
struct MffDmaBuf {
    AVFrame *owner;
    int32_t width;
    int32_t height;
    uint32_t fourcc;
    uint64_t modifier;
    int32_t fd_count;
    int32_t fds[4];
    int32_t plane_count;
    int32_t plane_fd[4];
    uint32_t plane_offset[4];
    uint32_t plane_stride[4];
};

extern "C" void mff_dmabuf_release(AVFrame *owner) { p_av_frame_free(&owner); }

// Hand out the last received picture without copying it. Returns 1 on success, 0 when it is not
// in memory that can be exported, negative on error.
extern "C" int mff_decoder_export(MffDecoder *d, MffDmaBuf *out, char *err, int errlen) {
    if (!d || !d->frame->buf[0] || d->hw_fmt != AV_PIX_FMT_VAAPI ||
        d->frame->format != AV_PIX_FMT_VAAPI) {
        return 0;
    }
    AVFrame *mapped = p_av_frame_alloc();
    if (!mapped) {
        copy_err(err, errlen, "out of memory");
        return AVERROR(ENOMEM);
    }
    mapped->format = AV_PIX_FMT_DRM_PRIME;
    int ret = p_av_hwframe_map(mapped, d->frame, AV_HWFRAME_MAP_READ);
    if (ret < 0) {
        av_err(err, errlen, "exporting the decoded picture failed", ret);
        p_av_frame_free(&mapped);
        return ret;
    }
    const AVDRMFrameDescriptor *desc =
        reinterpret_cast<const AVDRMFrameDescriptor *>(mapped->data[0]);
    std::memset(out, 0, sizeof(*out));
    out->owner = mapped;
    out->width = d->frame->width;
    out->height = d->frame->height;
    out->modifier = desc->objects[0].format_modifier;
    out->fd_count = desc->nb_objects;
    for (int i = 0; i < desc->nb_objects; ++i) {
        out->fds[i] = desc->objects[i].fd;
        if (desc->objects[i].format_modifier != out->modifier) {
            out->fd_count = 0; // one modifier per picture is all `DmaBuf` can say
            break;
        }
    }
    for (int l = 0; l < desc->nb_layers; ++l) {
        for (int p = 0; p < desc->layers[l].nb_planes && out->plane_count < 4; ++p) {
            const AVDRMPlaneDescriptor *plane = &desc->layers[l].planes[p];
            out->plane_fd[out->plane_count] = plane->object_index;
            out->plane_offset[out->plane_count] = static_cast<uint32_t>(plane->offset);
            out->plane_stride[out->plane_count] = static_cast<uint32_t>(plane->pitch);
            ++out->plane_count;
        }
    }
    // Drivers describe NV12 as one layer or as an R8 and a GR88 one; the memory is the same.
    const AVHWFramesContext *frames =
        reinterpret_cast<const AVHWFramesContext *>(d->frame->hw_frames_ctx->data);
    if (frames->sw_format != AV_PIX_FMT_NV12 || out->plane_count < 2 || out->fd_count == 0) {
        p_av_frame_free(&mapped);
        return 0;
    }
    out->fourcc = 0x3231564e; // DRM_FORMAT_NV12
    return 1;
}
#endif

extern "C" void mff_decoder_flush(MffDecoder *d) {
    if (d && d->ctx) {
        p_avcodec_flush_buffers(d->ctx);
    }
}
