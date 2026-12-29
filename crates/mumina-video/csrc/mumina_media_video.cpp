// File playback shares the live decoder's device selection, export and download paths.
#include "mumina_media_internal.h"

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
AVCodecContext *open_stream_decoder(AVStream *st, MffDecoder *video, char *err, int errlen) {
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
            if (video->hw_device)
                ctx->thread_count = 1;
        }
        ret = p_avcodec_open2(ctx, codec, nullptr);
    }
    if (ret < 0) {
        if (video) {
            p_avcodec_free_context(&ctx);
            video->ctx = nullptr;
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
    AVRational sar = st->sample_aspect_ratio.num ? st->sample_aspect_ratio : p->vctx->sample_aspect_ratio;
    int display_w = sw;
    if (sar.num > 0 && sar.den > 0 && sar.num != sar.den) {
        display_w = static_cast<int>(static_cast<int64_t>(sw) * sar.num / sar.den);
    }
    fit_even(display_w, sh, max_w, max_h, &p->out_w, &p->out_h);
    info->has_video = 1;
    info->width = p->out_w;
    info->height = p->out_h;
    info->src_width = sw;
    info->src_height = sh;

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
    if (p->allow_gpu && f->hw_frames_ctx && f->width == p->display_w && f->height == p->display_h &&
        f->color_range != AVCOL_RANGE_JPEG &&
        (f->colorspace == AVCOL_SPC_BT709 || f->colorspace == AVCOL_SPC_UNSPECIFIED) &&
        reinterpret_cast<AVHWFramesContext *>(f->hw_frames_ctx->data)->sw_format == AV_PIX_FMT_NV12)
        return 3;
    return 1;
}

extern "C" int mfm_pixels(MfmPlayer *p, MfmItem *item, char *err, int errlen) {
    const int size = p->out_w * p->out_h;
    const int len = p->out_fmt == MFM_OUT_RGBA ? size * 4 : size * 3 / 2;
    p->picture.resize(len + AV_INPUT_BUFFER_PADDING_SIZE);
    int rc =
        mff_decoder_convert(&p->video, p->picture.data(), len, p->out_w, p->out_h, p->out_fmt, err, errlen);
    if (rc < 0)
        return rc;
    item->video = p->picture.data();
    item->video_len = static_cast<int32_t>(len);
    item->width = p->out_w;
    item->height = p->out_h;
    return 1;
}
#endif
