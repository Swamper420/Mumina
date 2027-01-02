// File playback shares the live decoder's device selection, export and download paths.
#include "mumina_media_internal.h"
#include <utility>

#ifndef MFM_AVAILABLE

extern "C" int mfm_available(void) { return 0; }
extern "C" int mfm_load(const char *, char *err, int errlen) {
    copy_err(err, errlen, "this build has no libavformat/libswresample headers");
    return -1;
}
extern "C" void *mfm_open(const uint8_t *, int64_t, int, int, int, int, int, MfmInfo *, char *err,
                          int errlen) {
    copy_err(err, errlen, "media playback not compiled in");
    return nullptr;
}
extern "C" void *mfm_open_io(void *opaque, int64_t, MfmReadFn, MfmSeekFn, MfmCloseFn close_fn, int, int, int,
                             int, int, MfmInfo *, char *err, int errlen) {
    if (close_fn && opaque) {
        close_fn(opaque);
    }
    copy_err(err, errlen, "media playback not compiled in");
    return nullptr;
}
extern "C" int mfm_next(void *, MfmItem *, char *err, int errlen) {
    copy_err(err, errlen, "media playback not compiled in");
    return -1;
}
extern "C" int mfm_seek(void *, int64_t) { return -1; }
extern "C" void mfm_close(void *) {}

extern "C" void mfm_set_target(void *, int, int, int, int) {}
extern "C" MffDecoder *mfm_video(void *) { return nullptr; }
extern "C" int mfm_pixels(void *, MfmItem *, char *, int) { return -1; }
#else
#ifdef __ANDROID__
// The phone's own decoder, or null: old ones refuse some sizes and profiles.
static AVCodecContext *open_mediacodec(AVStream *st) {
    char name[48];
    std::snprintf(name, sizeof(name), "%s_mediacodec", p_avcodec_get_name(st->codecpar->codec_id));
    const AVCodec *codec = p_avcodec_find_decoder_by_name(name);
    AVCodecContext *ctx = codec ? p_avcodec_alloc_context3(codec) : nullptr;
    if (!ctx) {
        return nullptr;
    }
    AVDictionary *opts = nullptr;
    p_av_dict_set(&opts, "ndk_codec", "1", 0);
    int ret = p_avcodec_parameters_to_context(ctx, st->codecpar);
    if (ret >= 0) {
        ctx->pkt_timebase = st->time_base;
        ret = p_avcodec_open2(ctx, codec, &opts);
    }
    p_av_dict_free(&opts);
    if (ret < 0) {
        p_avcodec_free_context(&ctx);
    }
    return ctx;
}
#endif

AVCodecContext *open_stream_decoder(AVStream *st, MffDecoder *video, char *err, int errlen) {
#ifdef __ANDROID__
    if (video) {
        if (AVCodecContext *ctx = open_mediacodec(st)) {
            video->ctx = ctx;
            video->mediacodec = true;
            return ctx;
        }
    }
#endif
    const AVCodec *codec = p_avcodec_find_decoder(st->codecpar->codec_id);
    if (!codec) {
        char msg[96];
        std::snprintf(msg, sizeof(msg), "no decoder for %s", p_avcodec_get_name(st->codecpar->codec_id));
        copy_err(err, errlen, msg);
        return nullptr;
    }
    AVCodecContext *ctx = p_avcodec_alloc_context3(codec);
    if (!ctx) {
        copy_err(err, errlen, "avcodec_alloc_context3 failed");
        return nullptr;
    }
    int ret = p_avcodec_parameters_to_context(ctx, st->codecpar);
    if (ret >= 0) {
        ctx->pkt_timebase = st->time_base;
        if (video) {
            video->ctx = ctx;
            ctx->extra_hw_frames = 10;
            attach_decoder_device(video, codec);
        }
        // Software decoders use every core; with hardware there is nothing to share out.
        ctx->thread_count = video && video->hw_device ? 1 : 0;
        ret = p_avcodec_open2(ctx, codec, nullptr);
    }
    if (ret < 0) {
        if (video) {
            p_avcodec_free_context(&ctx);
            video->ctx = nullptr;
            video->hw_fmt = AV_PIX_FMT_NONE;
            p_av_buffer_unref(&video->hw_device);
            return open_stream_decoder(st, nullptr, err, errlen);
        }
        av_err(err, errlen, "opening media decoder failed", ret);
        p_avcodec_free_context(&ctx);
        return nullptr;
    }
    return ctx;
}

static void fit_even(int src_w, int src_h, int max_w, int max_h, int *out_w, int *out_h) {
    double sw = src_w > 2 ? src_w : 2;
    double sh = src_h > 2 ? src_h : 2;
    double mw = max_w > 2 ? max_w : 2;
    double mh = max_h > 2 ? max_h : 2;
    double scale = mw / sw < mh / sh ? mw / sw : mh / sh;
    if (scale > 1.0) {
        scale = 1.0;
    }
    int w = static_cast<int>(sw * scale + 0.5) & ~1;
    int h = static_cast<int>(sh * scale + 0.5) & ~1;
    *out_w = w < 2 ? 2 : w;
    *out_h = h < 2 ? 2 : h;
}

extern "C" void mfm_set_target(MfmPlayer *p, int w, int h, int fmt, int allow_gpu) {
    p->allow_gpu = allow_gpu != 0;
    p->out_fmt = fmt;
    fit_even(p->display_w, p->display_h, w, h, &p->out_w, &p->out_h);
}

bool setup_video(MfmPlayer *p, MfmInfo *info, int max_w, int max_h) {
    AVStream *st = p->fmt->streams[p->vidx];
    int sw = p->vctx->width;
    int sh = p->vctx->height;
    int sh_stored = sh;
    AVRational sar = st->sample_aspect_ratio.num ? st->sample_aspect_ratio : p->vctx->sample_aspect_ratio;
    int display_w = sw;
    if (sar.num > 0 && sar.den > 0 && sar.num != sar.den) {
        display_w = static_cast<int>(static_cast<int64_t>(sw) * sar.num / sar.den);
    }
    p->turn = stream_turn(st);
    if (p->turn.swap) {
        std::swap(display_w, sh);
        std::swap(sw, sh_stored);
    }
    fit_even(display_w, sh, max_w, max_h, &p->out_w, &p->out_h);
    info->has_video = 1;
    info->width = p->out_w;
    info->height = p->out_h;
    info->src_width = sw;
    info->src_height = sh_stored;

    std::snprintf(info->video_codec, sizeof(info->video_codec), "%s",
                  p_avcodec_get_name(st->codecpar->codec_id));
    p->video_done = false;
    p->display_w = display_w;
    p->display_h = sh;
    p->video.dst_frame = p_av_frame_alloc();
    p->video.sw_frame = p_av_frame_alloc();
    return p->video.dst_frame && p->video.sw_frame;
}

void free_video(MfmPlayer *p) {
    // The demuxer owns frame and vctx. Only the conversion scratch space is ours.
    p_av_frame_free(&p->video.dst_frame);
    p_av_frame_free(&p->video.sw_frame);
    p_av_buffer_unref(&p->video.hw_device);
    scaler_free(&p->video.scaler);
}

extern "C" MffDecoder *mfm_video(MfmPlayer *p) { return p->vctx ? &p->video : nullptr; }

int emit_video(MfmPlayer *p, MfmItem *item) {
    AVFrame *f = p->frame;
    p->video.frame = f;
    MfmTurn turn;
    if (frame_turn(f, &turn) && turn.swap != p->turn.swap) {
        std::swap(p->display_w, p->display_h);
        std::swap(p->out_w, p->out_h);
    }
    if (frame_turn(f, &turn)) {
        p->turn = turn;
    }

    int64_t pts = frame_ms(p, p->vidx, f->best_effort_timestamp, p->next_video_ms);
    int64_t dur = 0;
    if (f->duration > 0) {
        dur = p_av_rescale_q(f->duration, p->fmt->streams[p->vidx]->time_base, MS_TB);
    }
    p->next_video_ms = pts + (dur > 0 ? dur : 33);

    item->pts_ms = pts;
    item->width = f->width;
    item->height = f->height;
    // The Rust exporter can retain this frame without a download. Skip exotic
    // formats, non-square pixels and ranges the NV12 shader cannot represent.
    if (p->allow_gpu && !p->turn.any() && f->hw_frames_ctx && f->hw_frames_ctx->data &&
        f->width == p->display_w && f->height == p->display_h &&
        f->color_range != AVCOL_RANGE_JPEG &&
        (f->colorspace == AVCOL_SPC_BT709 || f->colorspace == AVCOL_SPC_UNSPECIFIED) &&
        reinterpret_cast<AVHWFramesContext *>(f->hw_frames_ctx->data)->sw_format == AV_PIX_FMT_NV12)
        return 3;
    return 1;
}

// A tightly packed picture of `w` x `h` as `mff_decoder_convert` makes it.
static void turn_packed(const MfmTurn &turn, int fmt, uint8_t *dst, const uint8_t *src, int w, int h) {
    const int out_w = turn.swap ? h : w;
    if (fmt == MFM_OUT_RGBA) {
        turn_plane(turn, dst, out_w * 4, src, w * 4, w, h, 4);
        return;
    }
    turn_plane(turn, dst, out_w, src, w, w, h, 1);
    dst += w * h;
    src += w * h;
    if (fmt == MFM_OUT_NV12) {
        turn_plane(turn, dst, out_w, src, w, w / 2, h / 2, 2);
        return;
    }
    const int chroma = (w / 2) * (h / 2);
    turn_plane(turn, dst, out_w / 2, src, w / 2, w / 2, h / 2, 1);
    turn_plane(turn, dst + chroma, out_w / 2, src + chroma, w / 2, w / 2, h / 2, 1);
}

extern "C" int mfm_pixels(MfmPlayer *p, MfmItem *item, char *err, int errlen) {
    const int size = p->out_w * p->out_h;
    const int len = p->out_fmt == MFM_OUT_RGBA ? size * 4 : size * 3 / 2;
    p->picture.resize(len + AV_INPUT_BUFFER_PADDING_SIZE);
    const int w = p->turn.swap ? p->out_h : p->out_w;
    const int h = p->turn.swap ? p->out_w : p->out_h;
    uint8_t *into = p->picture.data();
    if (p->turn.any()) {
        p->unturned.resize(len + AV_INPUT_BUFFER_PADDING_SIZE);
        into = p->unturned.data();
    }
    int rc = mff_decoder_convert(&p->video, into, len, w, h, p->out_fmt, err, errlen);
    if (rc < 0)
        return rc;
    if (p->turn.any()) {
        turn_packed(p->turn, p->out_fmt, p->picture.data(), into, w, h);
    }
    item->video = p->picture.data();
    item->video_len = static_cast<int32_t>(len);
    item->width = p->out_w;
    item->height = p->out_h;
    return 1;
}
#endif
