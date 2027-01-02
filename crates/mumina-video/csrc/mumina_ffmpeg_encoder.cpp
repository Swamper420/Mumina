// H.264 encoder sessions of the FFmpeg shim.
#include "mumina_ffmpeg_internal.h"
#include <climits>

// Source pixel layouts understood by the encoder (mirrors `PixelFormat` in Rust).
// NV12 is what the GPU path reads back: both planes in one piece, rows without padding.
enum MffSrcFormat { MFF_SRC_RGB24 = 0, MFF_SRC_RGBA = 1, MFF_SRC_BGRA = 2, MFF_SRC_NV12 = 3 };

static AVPixelFormat src_pix_fmt(int fmt) {
    switch (fmt) {
    case MFF_SRC_RGB24:
        return AV_PIX_FMT_RGB24;
    case MFF_SRC_RGBA:
        return AV_PIX_FMT_RGBA;
    case MFF_SRC_BGRA:
        return AV_PIX_FMT_BGRA;
    case MFF_SRC_NV12:
        return AV_PIX_FMT_NV12;
    default:
        return AV_PIX_FMT_NONE;
    }
}

static bool starts_with(const char *s, const char *prefix) {
    return std::strncmp(s, prefix, std::strlen(prefix)) == 0;
}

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
#ifndef _WIN32
    if (e->vaapi_rate) {
        // Restore vtable hooks while `e->hw_device` still holds the VA display alive.
        vaapi_rate_detach(e->vaapi_rate);
    }
#endif
    if (e->hw_device) {
        p_av_buffer_unref(&e->hw_device);
    }
    if (e->src_frame) {
        p_av_frame_free(&e->src_frame);
    }
#ifdef _WIN32
    d3d11_encoder_free(e->d3d11);
#endif
    scaler_free(&e->scaler);
    delete e;
}

// B-frames are off through `max_b_frames`, look-ahead and frame reordering here: every picture
// comes out before the next one goes in.
static void set_encoder_options(const char *name, const MffEncoderConfig *cfg, AVDictionary **opts,
                                AVCodecContext *ctx) {
    char gop[16], level[16], max_frame[16];
    std::snprintf(gop, sizeof(gop), "%d", cfg->gop);
    std::snprintf(level, sizeof(level), "%d", cfg->level);
    std::snprintf(max_frame, sizeof(max_frame), "%d", cfg->max_frame_bytes);
    auto set = [opts](const char *key, const char *value) { p_av_dict_set(opts, key, value, 0); };
    if (starts_with(name, "libx264")) {
        set("preset", cfg->low_latency ? "superfast" : "veryfast");
        set("tune", "zerolatency");
        set("forced-idr", "1");
        set("profile", "high");
        set("x264-params", "scenecut=0"); // keyframes only when asked for
        ctx->thread_count = 0;
    } else if (starts_with(name, "h264_nvenc")) {
        set("preset", cfg->low_latency ? "p2" : "p4");
        set("tune", cfg->low_latency ? "ull" : "ll");
        set("rc", "cbr");
        set("zerolatency", "1");
        set("delay", "0");
        set("forced-idr", "1");
        set("rc-lookahead", "0");
        set("profile", "high");
        set("level", level);
    } else if (starts_with(name, "h264_vaapi")) {
        set("async_depth", "1");
        set("profile", "high");
        set("sei", "0");
    } else if (starts_with(name, "h264_amf")) {
        set("usage", cfg->low_latency ? "ultralowlatency" : "lowlatency");
        set("rc", "cbr");
        set("quality", cfg->low_latency ? "speed" : "balanced");
        set("header_spacing", gop);
        // Without this AMF turns a forced keyframe into a plain (non-IDR) I-frame, so a
        // watcher waiting for an IDR after joining mid-stream never starts decoding.
        set("forced_idr", "1");
        set("profile", "high");
        set("level", level);
        set("enforce_hrd", "1");
        set("filler_data", "0");
        set("frame_skipping", "0");
        set("preanalysis", "0");
        set("bf", "0");
    } else if (starts_with(name, "h264_qsv")) {
        set("preset", cfg->low_latency ? "veryfast" : "faster");
        set("async_depth", "1");
        set("look_ahead", "0");
        set("forced_idr", "1");
        set("profile", "high");
        set("max_frame_size", max_frame);
    } else if (starts_with(name, "h264_mf")) {
        set("rate_control", "cbr");
        set("scenario", "display_remoting");
    } else if (starts_with(name, "libopenh264")) {
        set("allow_skip_frames", "0");
        set("profile", "high");
    }
}

static MffLiveBitrate live_bitrate_of(const MffEncoder *e, const char *name) {
    // libx264 and Quick Sync compare the context's rate with their own before every picture.
    // NVENC does too, but FFmpeg asks it to restart with an IDR. AMF, Media Foundation and
    // OpenH264 only read the rate when they open.
    if (starts_with(name, "libx264")) {
        return MFF_LIVE_SEAMLESS;
    }
    if (starts_with(name, "h264_qsv") || starts_with(name, "h264_nvenc")) {
        return MFF_LIVE_KEYFRAME;
    }
    return e->vaapi_rate ? MFF_LIVE_SEAMLESS : MFF_LIVE_UNSUPPORTED;
}

// `encoder` may carry a ":sw" / ":hw" suffix for encoders exposing a hardware toggle (h264_mf).
// `d3d11_device` is null, or on Windows the device of the textures to encode.
static MffEncoder *open_encoder(const MffEncoderConfig *cfg, void *d3d11_device, char *err,
                                int errlen) {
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
    ctx->rc_max_rate = ctx->bit_rate;
    const int64_t vbv_bits = static_cast<int64_t>(cfg->vbv_kbit) * 1000;
    ctx->rc_buffer_size = vbv_bits > INT_MAX ? INT_MAX : static_cast<int>(vbv_bits < 0 ? 0 : vbv_bits);
    ctx->gop_size = cfg->gop;
    ctx->level = cfg->level;
    ctx->max_b_frames = 0;
    // Finer than anyone can see. Below it a still picture would eat the whole rate for nothing.
    ctx->qmin = 14;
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
#ifndef _WIN32
        e->vaapi_rate = vaapi_rate_attach(e->hw_device);
#endif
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
#ifdef _WIN32
    if (d3d11_device) {
        const bool software = std::strcmp(variant, "sw") == 0;
        if (software) {
            copy_err(err, errlen, "software encoders take no Direct3D 11 pictures");
        }
        if (software || d3d11_encoder_attach(e, name, d3d11_device, err, errlen) < 0) {
            encoder_free(e);
            return nullptr;
        }
    }
#else
    (void)d3d11_device;
#endif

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

    e->live = live_bitrate_of(e, name);
    e->src_frame = p_av_frame_alloc();
    e->sw_frame = p_av_frame_alloc();
    e->hw_frame = p_av_frame_alloc();
    e->pkt = p_av_packet_alloc();
    if (!e->src_frame || !e->sw_frame || !e->hw_frame || !e->pkt) {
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

extern "C" MffEncoder *mff_encoder_open(const MffEncoderConfig *cfg, char *err, int errlen) {
    return open_encoder(cfg, nullptr, err, errlen);
}

#ifdef _WIN32
extern "C" MffEncoder *mff_encoder_open_d3d11(const MffEncoderConfig *cfg, void *device, char *err,
                                              int errlen) {
    return open_encoder(cfg, device, err, errlen);
}
#endif

extern "C" void mff_encoder_close(MffEncoder *e) { encoder_free(e); }

// Switch a running encoder to a new rate from the next picture on. Returns 1 if it can.
extern "C" int mff_encoder_set_bitrate(MffEncoder *e, int kbps, int vbv_kbit) {
    if (!e || e->live == MFF_LIVE_UNSUPPORTED || kbps <= 0 || vbv_kbit <= 0) {
        return 0;
    }
    const int64_t rate = static_cast<int64_t>(kbps) * 1000;
    const int64_t vbv_bits = static_cast<int64_t>(vbv_kbit) * 1000;
    const int clamped_vbv = vbv_bits > INT_MAX ? INT_MAX : static_cast<int>(vbv_bits);
    e->ctx->bit_rate = rate;
    e->ctx->rc_max_rate = rate;
    e->ctx->rc_buffer_size = clamped_vbv;
#ifndef _WIN32
    if (e->vaapi_rate) {
        vaapi_rate_set(e->vaapi_rate, rate, vbv_bits);
    }
#endif
    return 1;
}

extern "C" int mff_encoder_live_bitrate(const MffEncoder *e) { return e->live; }

int encoder_submit(MffEncoder *e, AVFrame *picture, int force_idr, char *err, int errlen) {
    picture->pts = e->next_pts++;
    picture->pict_type = force_idr ? AV_PICTURE_TYPE_I : AV_PICTURE_TYPE_NONE;
    int ret = p_avcodec_send_frame(e->ctx, picture);
    if (ret < 0) {
        av_err(err, errlen, "avcodec_send_frame failed", ret);
        return ret;
    }
    return 0;
}

// Convert and scale one picture into `sw_frame`.
static int convert_pixels(MffEncoder *e, const uint8_t *src, int src_w, int src_h, int src_stride,
                          int src_fmt, char *err, int errlen) {
    AVPixelFormat in_fmt = src_pix_fmt(src_fmt);
    if (!src || src_w <= 0 || src_h <= 0 || src_stride <= 0 || in_fmt == AV_PIX_FMT_NONE) {
        copy_err(err, errlen, "invalid encoder input");
        return -1;
    }
    int ret = p_av_frame_make_writable(e->sw_frame);
    if (ret < 0) {
        av_err(err, errlen, "av_frame_make_writable failed", ret);
        return ret;
    }
    AVFrame *in = e->src_frame;
    in->format = in_fmt;
    in->width = src_w;
    in->height = src_h;
    in->data[0] = const_cast<uint8_t *>(src);
    in->linesize[0] = src_stride;
    size_t size = static_cast<size_t>(src_stride) * src_h;
    if (in_fmt == AV_PIX_FMT_NV12) {
        in->data[1] = in->data[0] + size;
        in->linesize[1] = src_stride;
        size += size / 2;
    }
    ret = wrap_pixels(in, src, size);
    if (ret >= 0) {
        ret = scaler_run(&e->scaler, e->sw_frame, in, err, errlen);
    } else {
        copy_err(err, errlen, "out of memory");
    }
    p_av_frame_unref(in);
    return ret;
}

// Convert + scale one frame and submit it. Returns 0 on success, negative on
// error (message in `err`).
extern "C" int mff_encoder_send(MffEncoder *e, const uint8_t *src, int src_w, int src_h,
                                int src_stride, int src_fmt, int force_idr, char *err,
                                int errlen) {
    if (!e) {
        copy_err(err, errlen, "invalid encoder input");
        return -1;
    }
    int ret = convert_pixels(e, src, src_w, src_h, src_stride, src_fmt, err, errlen);
    if (ret < 0) {
        return ret;
    }
#ifdef _WIN32
    if (e->d3d11) {
        return d3d11_encoder_upload(e, e->sw_frame, force_idr, err, errlen);
    }
#endif
    if (!e->use_hw_frames) {
        return encoder_submit(e, e->sw_frame, force_idr, err, errlen);
    }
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
    return encoder_submit(e, e->hw_frame, force_idr, err, errlen);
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
