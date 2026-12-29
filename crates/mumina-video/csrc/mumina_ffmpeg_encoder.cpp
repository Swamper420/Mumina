// H.264 encoder sessions of the FFmpeg shim.
#include "mumina_ffmpeg_internal.h"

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

// `encoder` may carry a ":sw" / ":hw" suffix for encoders exposing a hardware toggle (h264_mf).
extern "C" MffEncoder *mff_encoder_open(const MffEncoderConfig *cfg, char *err, int errlen) {
    if (!mff_loaded()) {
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
