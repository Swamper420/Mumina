// Video encoders for files. Nobody waits for the next picture here, so they look ahead, reorder
// pictures and spend their bits where they show.
#include "mumina_convert_internal.h"

#ifdef MFM_AVAILABLE

static bool has(const char *name, const char *part) { return std::strstr(name, part) != nullptr; }

static void set_options(const char *name, bool software_mf, bool plain, AVCodecContext *ctx,
                        AVDictionary **opts) {
    auto set = [opts](const char *key, const char *value) { p_av_dict_set(opts, key, value, 0); };
    // Options an encoder does not know stay in the dictionary and change nothing.
    if (has(name, "h264")) {
        set("profile", "high");
    } else {
        set("profile", "main");
    }
    if (has(name, "_nvenc")) {
        set("rc", "vbr");
        set("tune", "hq");
        set("preset", plain ? "p4" : "p6");
        if (!plain) {
            set("multipass", "qres");
            set("rc-lookahead", "20");
            set("spatial-aq", "1");
            set("spatial_aq", "1");
            set("temporal-aq", "1");
            set("temporal_aq", "1");
            ctx->max_b_frames = 2;
        }
    } else if (has(name, "_vaapi")) {
        set("rc_mode", "VBR");
        set("async_depth", "4");
        if (!plain) {
            ctx->max_b_frames = 2; // drivers without them say so and go on
        }
    } else if (has(name, "_amf")) {
        set("usage", "transcoding");
        set("rc", "vbr_peak");
        set("quality", plain ? "balanced" : "quality");
        if (!plain) {
            set("vbaq", "1");
        }
    } else if (has(name, "_qsv")) {
        set("preset", plain ? "medium" : "slow");
        if (!plain) {
            set("extbrc", "1");
            set("look_ahead_depth", "20");
            ctx->max_b_frames = 2;
        }
    } else if (has(name, "_mf")) {
        set("rate_control", "pc_vbr");
        set("scenario", "archive");
        set("hw_encoding", software_mf ? "0" : "1");
    } else if (has(name, "_mediacodec")) {
        set("ndk_codec", "1");
        set("bitrate_mode", "vbr");
    } else if (has(name, "libx264")) {
        set("preset", "fast");
        ctx->max_b_frames = 2;
        ctx->thread_count = 0;
    } else if (has(name, "libopenh264")) {
        set("rc_mode", "bitrate");
        set("allow_skip_frames", "0");
        ctx->thread_count = 0;
    }
}

static bool attach_vaapi(MfcEncoder *e, char *err, int errlen) {
#ifdef _WIN32
    const char *node = nullptr;
#else
    const char *node = vaapi_render_node();
#endif
    if (!node || p_av_hwdevice_ctx_create(&e->device, AV_HWDEVICE_TYPE_VAAPI, node, nullptr, 0) < 0) {
        copy_err(err, errlen, "VA-API unavailable");
        return false;
    }
    e->frames = p_av_hwframe_ctx_alloc(e->device);
    e->surface = p_av_frame_alloc();
    if (!e->frames || !e->surface) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    AVHWFramesContext *fc = reinterpret_cast<AVHWFramesContext *>(e->frames->data);
    fc->format = AV_PIX_FMT_VAAPI;
    fc->sw_format = AV_PIX_FMT_NV12;
    fc->width = e->ctx->width;
    fc->height = e->ctx->height;
    fc->initial_pool_size = 20;
    if (p_av_hwframe_ctx_init(e->frames) < 0) {
        copy_err(err, errlen, "no memory on the graphics card");
        return false;
    }
    e->ctx->pix_fmt = AV_PIX_FMT_VAAPI;
    e->ctx->hw_frames_ctx = p_av_buffer_ref(e->frames);
    return true;
}

bool convert_encoder_open(MfcEncoder *e, const char *full_name, bool plain, int w, int h, int fps_milli,
                          int kbps, int matrix, char *err, int errlen) {
    char name[64];
    std::snprintf(name, sizeof(name), "%s", full_name);
    bool software_mf = false;
    if (char *colon = std::strchr(name, ':')) {
        software_mf = std::strcmp(colon, ":sw") == 0;
        *colon = '\0';
    }
#ifndef _WIN32
    if (has(name, "_qsv") && !qsv_runtime_safe()) {
        copy_err(err, errlen, "Quick Sync unavailable");
        return false;
    }
#endif
    const AVCodec *codec = p_avcodec_find_encoder_by_name(name);
    if (!codec) {
        copy_err(err, errlen, "encoder not part of this FFmpeg");
        return false;
    }
    AVCodecContext *ctx = e->ctx = p_avcodec_alloc_context3(codec);
    if (!ctx) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    if (fps_milli <= 0) {
        fps_milli = 30000;
    }
    ctx->width = w;
    ctx->height = h;
    ctx->time_base = MFC_TB;
    ctx->framerate = AVRational{fps_milli, 1000};
    ctx->bit_rate = static_cast<int64_t>(kbps) * 1000;
    ctx->rc_max_rate = ctx->bit_rate * 3 / 2;
    ctx->rc_buffer_size = static_cast<int>(ctx->bit_rate * 2 < 400000000 ? ctx->bit_rate * 2 : 400000000);
    // A keyframe every two seconds: seeking lands close enough and it costs little.
    ctx->gop_size = fps_milli / 500 > 1 ? fps_milli / 500 : 2;
    ctx->max_b_frames = 0;
    const bool sd = matrix == AVCOL_SPC_SMPTE170M || matrix == AVCOL_SPC_BT470BG;
    ctx->colorspace = sd ? AVCOL_SPC_SMPTE170M : AVCOL_SPC_BT709;
    ctx->color_primaries = sd ? AVCOL_PRI_SMPTE170M : AVCOL_PRI_BT709;
    ctx->color_trc = AVCOL_TRC_BT709;
    ctx->color_range = AVCOL_RANGE_MPEG;
    // MP4 keeps the codec's setup in its index. MediaCodec only knows it after encoding something,
    // and asking for it early can hang; `adopt_setup` finds it in the first picture.
    if (!has(name, "_mediacodec")) {
        ctx->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    }
    if (codec->id == AV_CODEC_ID_HEVC) {
        ctx->codec_tag = MKTAG('h', 'v', 'c', '1'); // Apple plays no other
    }
    e->sw_fmt = has(name, "libx264") || has(name, "libopenh264") ? AV_PIX_FMT_YUV420P : AV_PIX_FMT_NV12;
    ctx->pix_fmt = e->sw_fmt;
    if (has(name, "_vaapi") && !attach_vaapi(e, err, errlen)) {
        return false;
    }
    AVDictionary *opts = nullptr;
    set_options(name, software_mf, plain, ctx, &opts);
    const int ret = p_avcodec_open2(ctx, codec, &opts);
    p_av_dict_free(&opts);
    if (ret < 0) {
        av_err(err, errlen, "encoder did not start", ret);
        return false;
    }
    return true;
}

int convert_encoder_send(MfcEncoder *e, AVFrame *picture, char *err, int errlen) {
    AVFrame *in = picture;
    if (picture && e->frames) {
        p_av_frame_unref(e->surface);
        int ret = p_av_hwframe_get_buffer(e->frames, e->surface, 0);
        if (ret >= 0) {
            ret = p_av_hwframe_transfer_data(e->surface, picture, 0);
        }
        if (ret < 0) {
            av_err(err, errlen, "upload to the graphics card failed", ret);
            return ret;
        }
        e->surface->pts = picture->pts;
        e->surface->duration = picture->duration;
        e->surface->colorspace = picture->colorspace;
        e->surface->color_range = picture->color_range;
        in = e->surface;
    }
    const int ret = p_avcodec_send_frame(e->ctx, in);
    if (ret < 0 && ret != AVERROR(EAGAIN)) {
        av_err(err, errlen, "encoding failed", ret);
    }
    return ret;
}

void convert_encoder_free(MfcEncoder *e) {
    p_av_frame_free(&e->surface);
    p_avcodec_free_context(&e->ctx);
    p_av_buffer_unref(&e->frames);
    p_av_buffer_unref(&e->device);
}
#endif
