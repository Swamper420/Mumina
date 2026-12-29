// H.264 decoder sessions of the FFmpeg shim.
#include "mumina_ffmpeg_internal.h"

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
