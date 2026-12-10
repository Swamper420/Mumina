// Runtime-loaded FFmpeg media-file player shim (chat video attachments).
//
// Design notes:
// * Same rules as `mumina_ffmpeg.cpp`: compiled against build-time headers, FFmpeg is only
//   dlopen()ed / LoadLibrary()ed at runtime (via `mff_open_library`). libavformat and
//   libswresample are optional: when absent, H.264 screen sharing still works and file playback
//   reports itself unavailable.
// * Demuxing reads from a caller-owned memory buffer through a custom AVIOContext, so decrypted
//   attachments never touch the disk.
// * Decoding is pull-based and single-threaded from the caller's point of view: `mfm_next`
//   returns the next converted video picture (I420/RGBA) or audio chunk (interleaved f32 stereo
//   at the requested rate). Returned pointers stay valid until the next call.
#define __STDC_CONSTANT_MACROS
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavutil/avutil.h>
#include <libavutil/channel_layout.h>
#include <libavutil/dict.h>
#include <libavutil/frame.h>
#include <libavutil/mem.h>
#include <libswscale/swscale.h>
#if __has_include(<libavformat/avformat.h>) && __has_include(<libswresample/swresample.h>)
#include <libavformat/avformat.h>
#include <libavformat/avio.h>
#include <libswresample/swresample.h>
#define MFM_AVAILABLE 1
#endif
}

extern "C" void *mff_open_library(const char *dirs, const char *base, int major, char *err,
                                  int errlen);
extern "C" void *mff_library_symbol(void *lib, const char *name);

static void mfm_copy_err(char *err, int errlen, const char *msg) {
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s", msg);
    }
}

// Mirrors `MediaInfoRaw` in `src/media/ffmpeg.rs`.
struct MfmInfo {
    int64_t duration_ms; // -1 when unknown
    int32_t has_video;
    int32_t has_audio;
    int32_t width; // output picture size (even, aspect-fit to the requested maximum)
    int32_t height;
    int32_t src_width;
    int32_t src_height;
    char video_codec[32];
    char audio_codec[32];
};

// Mirrors `MediaItemRaw` in `src/media/ffmpeg.rs`.
struct MfmItem {
    int64_t pts_ms;
    const uint8_t *video;
    int32_t video_len;
    int32_t width;
    int32_t height;
    const float *audio;
    int32_t audio_frames; // stereo frames (2 floats each)
};

using MfmReadFn = int (*)(void *opaque, uint8_t *buf, int buf_size);
using MfmSeekFn = int64_t (*)(void *opaque, int64_t offset, int whence);
using MfmCloseFn = void (*)(void *opaque);

#ifndef MFM_AVAILABLE

extern "C" int mfm_available(void) { return 0; }
extern "C" int mfm_load(const char *, char *err, int errlen) {
    mfm_copy_err(err, errlen, "this build has no libavformat/libswresample headers");
    return -1;
}
extern "C" void *mfm_open(const uint8_t *, int64_t, int, int, int, int, MfmInfo *, char *err,
                          int errlen) {
    mfm_copy_err(err, errlen, "media playback not compiled in");
    return nullptr;
}
extern "C" void *mfm_open_io(void *opaque, int64_t, MfmReadFn, MfmSeekFn, MfmCloseFn close_fn,
                             int, int, int, int, MfmInfo *, char *err, int errlen) {
    if (close_fn && opaque) {
        close_fn(opaque);
    }
    mfm_copy_err(err, errlen, "media playback not compiled in");
    return nullptr;
}
extern "C" int mfm_next(void *, MfmItem *, char *err, int errlen) {
    mfm_copy_err(err, errlen, "media playback not compiled in");
    return -1;
}
extern "C" int mfm_seek(void *, int64_t) { return -1; }
extern "C" void mfm_close(void *) {}

#else

#define MFM_AVUTIL(X)                                                                    \
    X(av_frame_alloc)                                                                    \
    X(av_frame_free)                                                                     \
    X(av_frame_unref)                                                                    \
    X(av_malloc)                                                                         \
    X(av_free)                                                                           \
    X(av_strerror)                                                                       \
    X(av_dict_set)                                                                       \
    X(av_dict_free)                                                                      \
    X(av_rescale_q)                                                                      \
    X(av_channel_layout_default)                                                         \
    X(av_channel_layout_uninit)

#define MFM_AVCODEC(X)                                                                   \
    X(avcodec_find_decoder)                                                              \
    X(avcodec_alloc_context3)                                                            \
    X(avcodec_free_context)                                                              \
    X(avcodec_parameters_to_context)                                                     \
    X(avcodec_open2)                                                                     \
    X(avcodec_send_packet)                                                               \
    X(avcodec_receive_frame)                                                             \
    X(avcodec_flush_buffers)                                                             \
    X(avcodec_get_name)                                                                  \
    X(av_packet_alloc)                                                                   \
    X(av_packet_free)                                                                    \
    X(av_packet_unref)

#define MFM_AVFORMAT(X)                                                                  \
    X(avformat_version)                                                                  \
    X(avformat_alloc_context)                                                            \
    X(avformat_open_input)                                                               \
    X(avformat_find_stream_info)                                                         \
    X(avformat_close_input)                                                              \
    X(av_find_best_stream)                                                               \
    X(av_read_frame)                                                                     \
    X(av_seek_frame)                                                                     \
    X(avio_alloc_context)                                                                \
    X(avio_context_free)

#define MFM_SWSCALE(X)                                                                   \
    X(sws_getContext)                                                                    \
    X(sws_scale)                                                                         \
    X(sws_freeContext)                                                                   \
    X(sws_setColorspaceDetails)                                                          \
    X(sws_getCoefficients)

#define MFM_SWRESAMPLE(X)                                                                \
    X(swresample_version)                                                                \
    X(swr_alloc_set_opts2)                                                               \
    X(swr_init)                                                                          \
    X(swr_convert)                                                                       \
    X(swr_free)

#define MFM_DECL(name) static decltype(&::name) m_##name = nullptr;
MFM_AVUTIL(MFM_DECL)
MFM_AVCODEC(MFM_DECL)
MFM_AVFORMAT(MFM_DECL)
MFM_SWSCALE(MFM_DECL)
MFM_SWRESAMPLE(MFM_DECL)
#undef MFM_DECL

static bool g_media_loaded = false;

extern "C" int mfm_available(void) { return 1; }

// Requires `mff_load` to have succeeded first (libavutil/libavcodec/libswscale resident).
extern "C" int mfm_load(const char *dirs, char *err, int errlen) {
    if (g_media_loaded) {
        return 0;
    }
    void *util = mff_open_library(dirs, "avutil", LIBAVUTIL_VERSION_MAJOR, err, errlen);
    void *codec = util ? mff_open_library(dirs, "avcodec", LIBAVCODEC_VERSION_MAJOR, err, errlen)
                       : nullptr;
    void *scale = codec ? mff_open_library(dirs, "swscale", LIBSWSCALE_VERSION_MAJOR, err, errlen)
                        : nullptr;
    void *resample =
        scale ? mff_open_library(dirs, "swresample", LIBSWRESAMPLE_VERSION_MAJOR, err, errlen)
              : nullptr;
    void *format =
        resample ? mff_open_library(dirs, "avformat", LIBAVFORMAT_VERSION_MAJOR, err, errlen)
                 : nullptr;
    if (!format) {
        return -1;
    }
    char msg[160];
#define MFM_RESOLVE(lib, name)                                                           \
    m_##name = reinterpret_cast<decltype(m_##name)>(mff_library_symbol(lib, #name));     \
    if (!m_##name) {                                                                     \
        std::snprintf(msg, sizeof(msg), "FFmpeg symbol %s missing", #name);              \
        mfm_copy_err(err, errlen, msg);                                                  \
        return -2;                                                                       \
    }
#define MFM_R_UTIL(name) MFM_RESOLVE(util, name)
#define MFM_R_CODEC(name) MFM_RESOLVE(codec, name)
#define MFM_R_FORMAT(name) MFM_RESOLVE(format, name)
#define MFM_R_SCALE(name) MFM_RESOLVE(scale, name)
#define MFM_R_RESAMPLE(name) MFM_RESOLVE(resample, name)
    MFM_AVUTIL(MFM_R_UTIL)
    MFM_AVCODEC(MFM_R_CODEC)
    MFM_AVFORMAT(MFM_R_FORMAT)
    MFM_SWSCALE(MFM_R_SCALE)
    MFM_SWRESAMPLE(MFM_R_RESAMPLE)
#undef MFM_R_UTIL
#undef MFM_R_CODEC
#undef MFM_R_FORMAT
#undef MFM_R_SCALE
#undef MFM_R_RESAMPLE
#undef MFM_RESOLVE
    if (AV_VERSION_MAJOR(m_avformat_version()) != LIBAVFORMAT_VERSION_MAJOR ||
        AV_VERSION_MAJOR(m_swresample_version()) != LIBSWRESAMPLE_VERSION_MAJOR) {
        mfm_copy_err(err, errlen, "FFmpeg avformat/swresample major version mismatch");
        return -3;
    }
    g_media_loaded = true;
    return 0;
}

static void mfm_av_err(char *err, int errlen, const char *what, int code) {
    char buf[128] = {0};
    m_av_strerror(code, buf, sizeof(buf));
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s: %s", what, buf);
    }
}

enum { MFM_OUT_I420 = 0, MFM_OUT_RGBA = 1 };
static const int AVIO_BUF_LEN = 64 * 1024;
static const AVRational MS_TB = {1, 1000};

struct MfmPlayer {
    const uint8_t *data = nullptr;
    int64_t size = 0;
    int64_t pos = 0;
    void *io_opaque = nullptr;
    MfmReadFn io_read = nullptr;
    MfmSeekFn io_seek = nullptr;
    MfmCloseFn io_close = nullptr;
    AVIOContext *avio = nullptr;
    AVFormatContext *fmt = nullptr;
    int vidx = -1;
    int aidx = -1;
    AVCodecContext *vctx = nullptr;
    AVCodecContext *actx = nullptr;
    AVFrame *frame = nullptr;
    AVPacket *pkt = nullptr;
    int64_t start_ms = 0;
    // Video output.
    int out_fmt = MFM_OUT_I420;
    int out_w = 0;
    int out_h = 0;
    SwsContext *sws = nullptr;
    int sws_key[3] = {0, 0, -1};
    std::vector<uint8_t> picture;
    int64_t next_video_ms = 0;
    // Audio output.
    int out_rate = 0;
    SwrContext *swr = nullptr;
    int swr_key[3] = {0, 0, 0};
    std::vector<float> samples;
    int64_t next_audio_ms = 0;
    // Drain state.
    bool eof_sent = false;
    bool video_done = true;
    bool audio_done = true;
};

static int mfm_read(void *opaque, uint8_t *buf, int buf_size) {
    MfmPlayer *p = static_cast<MfmPlayer *>(opaque);
    if (p->io_read) {
        int n = p->io_read(p->io_opaque, buf, buf_size);
        if (n == 0) {
            return AVERROR_EOF;
        }
        if (n < 0) {
            return AVERROR(EIO);
        }
        p->pos += n;
        return n;
    }
    const int64_t remaining = p->size - p->pos;
    if (remaining <= 0) {
        return AVERROR_EOF;
    }
    const int n = remaining < buf_size ? static_cast<int>(remaining) : buf_size;
    std::memcpy(buf, p->data + p->pos, static_cast<size_t>(n));
    p->pos += n;
    return n;
}

static int64_t mfm_avio_seek(void *opaque, int64_t offset, int whence) {
    MfmPlayer *p = static_cast<MfmPlayer *>(opaque);
    if (whence & AVSEEK_SIZE) {
        return p->size;
    }
    whence &= ~AVSEEK_FORCE;
    if (p->io_seek) {
        int origin = -1;
        switch (whence) {
        case SEEK_SET:
            origin = 0;
            break;
        case SEEK_CUR:
            origin = 1;
            break;
        case SEEK_END:
            origin = 2;
            break;
        default:
            return AVERROR(EINVAL);
        }
        int64_t pos = p->io_seek(p->io_opaque, offset, origin);
        if (pos < 0) {
            return AVERROR(EINVAL);
        }
        p->pos = pos;
        return pos;
    }
    int64_t target;
    switch (whence) {
    case SEEK_SET:
        target = offset;
        break;
    case SEEK_CUR:
        target = p->pos + offset;
        break;
    case SEEK_END:
        target = p->size + offset;
        break;
    default:
        return AVERROR(EINVAL);
    }
    if (target < 0 || target > p->size) {
        return AVERROR(EINVAL);
    }
    p->pos = target;
    return target;
}

static void player_free(MfmPlayer *p) {
    if (!p) {
        return;
    }
    if (p->sws) {
        m_sws_freeContext(p->sws);
    }
    if (p->swr) {
        m_swr_free(&p->swr);
    }
    if (p->pkt) {
        m_av_packet_free(&p->pkt);
    }
    if (p->frame) {
        m_av_frame_free(&p->frame);
    }
    if (p->vctx) {
        m_avcodec_free_context(&p->vctx);
    }
    if (p->actx) {
        m_avcodec_free_context(&p->actx);
    }
    if (p->fmt) {
        m_avformat_close_input(&p->fmt);
    }
    if (p->avio) {
        m_av_free(p->avio->buffer);
        p->avio->buffer = nullptr;
        m_avio_context_free(&p->avio);
    }
    if (p->io_close && p->io_opaque) {
        p->io_close(p->io_opaque);
        p->io_opaque = nullptr;
    }
    delete p;
}

static AVCodecContext *open_stream_decoder(AVStream *st, bool video, char *err, int errlen) {
    const AVCodec *codec = m_avcodec_find_decoder(st->codecpar->codec_id);
    if (!codec) {
        char msg[96];
        std::snprintf(msg, sizeof(msg), "no decoder for %s",
                      m_avcodec_get_name(st->codecpar->codec_id));
        mfm_copy_err(err, errlen, msg);
        return nullptr;
    }
    AVCodecContext *ctx = m_avcodec_alloc_context3(codec);
    if (!ctx) {
        mfm_copy_err(err, errlen, "avcodec_alloc_context3 failed");
        return nullptr;
    }
    int ret = m_avcodec_parameters_to_context(ctx, st->codecpar);
    if (ret >= 0) {
        ctx->pkt_timebase = st->time_base;
        if (video) {
            ctx->thread_count = 0; // auto: playback tolerates frame-threading latency
        }
        ret = m_avcodec_open2(ctx, codec, nullptr);
    }
    if (ret < 0) {
        mfm_av_err(err, errlen, "opening media decoder failed", ret);
        m_avcodec_free_context(&ctx);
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

// Demuxers accepted for chat attachments, bot audio playback, and single-image thumbnail scaling
// (MP4/MOV/M4A, Matroska/WebM, Ogg, MP3, FLAC, AAC, AIFF, AVI, FLV, MPEG-TS/PS, WAV audio, raw
// Y4M, plus safe in-memory single-image pipe demuxers). Never whitelist playlist/network demuxers.
static const char *FORMAT_WHITELIST =
    "mov,matroska,webm,ogg,mp3,flac,aac,aiff,avi,flv,mpegts,mpeg,wav,yuv4mpegpipe,"
    "jpeg_pipe,png_pipe,webp_pipe,bmp_pipe,mjpeg";

static MfmPlayer *mfm_open_player(MfmPlayer *p, int max_w, int max_h, int out_fmt, int audio_rate,
                                  MfmInfo *info, char *err, int errlen) {
    p->out_fmt = out_fmt == MFM_OUT_RGBA ? MFM_OUT_RGBA : MFM_OUT_I420;
    p->out_rate = audio_rate;

    uint8_t *avio_buf = static_cast<uint8_t *>(m_av_malloc(AVIO_BUF_LEN));
    p->avio = avio_buf ? m_avio_alloc_context(avio_buf, AVIO_BUF_LEN, 0, p, mfm_read, nullptr,
                                              mfm_avio_seek)
                       : nullptr;
    p->fmt = m_avformat_alloc_context();
    if (!p->avio || !p->fmt) {
        if (!p->avio && avio_buf) {
            m_av_free(avio_buf);
        }
        mfm_copy_err(err, errlen, "FFmpeg I/O allocation failed");
        player_free(p);
        return nullptr;
    }
    p->fmt->pb = p->avio;
    p->fmt->flags |= AVFMT_FLAG_CUSTOM_IO;
    AVDictionary *opts = nullptr;
    m_av_dict_set(&opts, "format_whitelist", FORMAT_WHITELIST, 0);
    int ret = m_avformat_open_input(&p->fmt, nullptr, nullptr, &opts);
    m_av_dict_free(&opts);
    if (ret < 0) {
        // avformat_open_input frees the context on failure.
        p->fmt = nullptr;
        mfm_av_err(err, errlen, "unsupported or corrupt video container", ret);
        player_free(p);
        return nullptr;
    }
    ret = m_avformat_find_stream_info(p->fmt, nullptr);
    if (ret < 0) {
        mfm_av_err(err, errlen, "reading stream info failed", ret);
        player_free(p);
        return nullptr;
    }

    std::memset(info, 0, sizeof(*info));
    info->duration_ms = -1;
    if (p->fmt->duration != AV_NOPTS_VALUE && p->fmt->duration > 0) {
        info->duration_ms = p->fmt->duration / 1000;
    }
    if (p->fmt->start_time != AV_NOPTS_VALUE && p->fmt->start_time > 0) {
        p->start_ms = p->fmt->start_time / 1000;
    }

    char stream_err[160] = {0};
    p->vidx = m_av_find_best_stream(p->fmt, AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0);
    if (p->vidx >= 0) {
        AVStream *st = p->fmt->streams[p->vidx];
        if (st->disposition & AV_DISPOSITION_ATTACHED_PIC) {
            p->vidx = -1; // cover art, not a video track
        } else {
            p->vctx = open_stream_decoder(st, true, stream_err, sizeof(stream_err));
            if (!p->vctx) {
                p->vidx = -1;
            }
        }
    }
    if (audio_rate > 0) {
        p->aidx = m_av_find_best_stream(p->fmt, AVMEDIA_TYPE_AUDIO, -1, p->vidx, nullptr, 0);
        if (p->aidx >= 0) {
            p->actx = open_stream_decoder(p->fmt->streams[p->aidx], false,
                                          stream_err[0] ? nullptr : stream_err,
                                          static_cast<int>(sizeof(stream_err)));
            if (!p->actx) {
                p->aidx = -1;
            }
        }
    }
    if (p->vidx < 0 && p->aidx < 0) {
        mfm_copy_err(err, errlen, stream_err[0] ? stream_err : "no playable audio or video track");
        player_free(p);
        return nullptr;
    }

    if (p->vctx) {
        AVStream *st = p->fmt->streams[p->vidx];
        int sw = p->vctx->width;
        int sh = p->vctx->height;
        AVRational sar = st->sample_aspect_ratio.num ? st->sample_aspect_ratio
                                                     : p->vctx->sample_aspect_ratio;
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
                      m_avcodec_get_name(st->codecpar->codec_id));
        p->video_done = false;
    }
    if (p->actx) {
        info->has_audio = 1;
        std::snprintf(info->audio_codec, sizeof(info->audio_codec), "%s",
                      m_avcodec_get_name(p->fmt->streams[p->aidx]->codecpar->codec_id));
        p->audio_done = false;
    }

    p->frame = m_av_frame_alloc();
    p->pkt = m_av_packet_alloc();
    if (!p->frame || !p->pkt) {
        mfm_copy_err(err, errlen, "FFmpeg frame/packet allocation failed");
        player_free(p);
        return nullptr;
    }
    return p;
}

// `audio_rate` 0 disables audio decoding. `max_w`/`max_h` bound the converted picture size.
extern "C" MfmPlayer *mfm_open(const uint8_t *data, int64_t size, int max_w, int max_h,
                               int out_fmt, int audio_rate, MfmInfo *info, char *err,
                               int errlen) {
    if (!g_media_loaded) {
        mfm_copy_err(err, errlen, "FFmpeg media libraries not loaded");
        return nullptr;
    }
    if (!data || size <= 0 || !info) {
        mfm_copy_err(err, errlen, "empty media buffer");
        return nullptr;
    }
    MfmPlayer *p = new MfmPlayer();
    p->data = data;
    p->size = size;
    return mfm_open_player(p, max_w, max_h, out_fmt, audio_rate, info, err, errlen);
}

// Open media from caller-supplied read/seek callbacks (e.g. chunked network stream or disk file).
extern "C" MfmPlayer *mfm_open_io(void *io_opaque, int64_t size, MfmReadFn io_read,
                                  MfmSeekFn io_seek, MfmCloseFn io_close, int max_w, int max_h,
                                  int out_fmt, int audio_rate, MfmInfo *info, char *err,
                                  int errlen) {
    if (!g_media_loaded) {
        if (io_close && io_opaque) {
            io_close(io_opaque);
        }
        mfm_copy_err(err, errlen, "FFmpeg media libraries not loaded");
        return nullptr;
    }
    if (!io_opaque || !io_read || !io_seek || size <= 0 || !info) {
        if (io_close && io_opaque) {
            io_close(io_opaque);
        }
        mfm_copy_err(err, errlen, "invalid media reader");
        return nullptr;
    }
    MfmPlayer *p = new MfmPlayer();
    p->size = size;
    p->io_opaque = io_opaque;
    p->io_read = io_read;
    p->io_seek = io_seek;
    p->io_close = io_close;
    return mfm_open_player(p, max_w, max_h, out_fmt, audio_rate, info, err, errlen);
}

static int64_t frame_ms(MfmPlayer *p, int stream_idx, int64_t ts, int64_t fallback) {
    if (ts == AV_NOPTS_VALUE) {
        return fallback;
    }
    return m_av_rescale_q(ts, p->fmt->streams[stream_idx]->time_base, MS_TB) - p->start_ms;
}

static int emit_video(MfmPlayer *p, MfmItem *item, char *err, int errlen) {
    AVFrame *f = p->frame;
    const AVPixelFormat dst_fmt = p->out_fmt == MFM_OUT_RGBA ? AV_PIX_FMT_RGBA : AV_PIX_FMT_YUV420P;
    int key[3] = {f->width, f->height, f->format};
    if (!p->sws || std::memcmp(key, p->sws_key, sizeof(key)) != 0) {
        if (p->sws) {
            m_sws_freeContext(p->sws);
        }
        p->sws = m_sws_getContext(f->width, f->height, static_cast<AVPixelFormat>(f->format),
                                  p->out_w, p->out_h, dst_fmt, SWS_BILINEAR, nullptr, nullptr,
                                  nullptr);
        if (!p->sws) {
            mfm_copy_err(err, errlen, "unsupported video pixel format");
            return -1;
        }
        // Output is BT.709 limited range (what the UI's I420 shader expects) / full-range RGB.
        const int src_full = f->color_range == AVCOL_RANGE_JPEG ||
                             f->format == AV_PIX_FMT_YUVJ420P || f->format == AV_PIX_FMT_YUVJ422P ||
                             f->format == AV_PIX_FMT_YUVJ444P;
        const int src_cs = f->colorspace == AVCOL_SPC_BT470BG ||
                                   f->colorspace == AVCOL_SPC_SMPTE170M ||
                                   (f->colorspace == AVCOL_SPC_UNSPECIFIED && f->height < 720)
                               ? SWS_CS_ITU601
                               : SWS_CS_ITU709;
        const int dst_full = p->out_fmt == MFM_OUT_RGBA ? 1 : 0;
        m_sws_setColorspaceDetails(p->sws, m_sws_getCoefficients(src_cs), src_full,
                                   m_sws_getCoefficients(SWS_CS_ITU709), dst_full, 0, 1 << 16,
                                   1 << 16);
        std::memcpy(p->sws_key, key, sizeof(key));
    }
    const size_t len = p->out_fmt == MFM_OUT_RGBA
                           ? static_cast<size_t>(p->out_w) * p->out_h * 4
                           : static_cast<size_t>(p->out_w) * p->out_h * 3 / 2;
    p->picture.resize(len);
    uint8_t *planes[4] = {p->picture.data(), nullptr, nullptr, nullptr};
    int strides[4] = {0, 0, 0, 0};
    if (p->out_fmt == MFM_OUT_RGBA) {
        strides[0] = p->out_w * 4;
    } else {
        planes[1] = planes[0] + p->out_w * p->out_h;
        planes[2] = planes[1] + (p->out_w / 2) * (p->out_h / 2);
        strides[0] = p->out_w;
        strides[1] = p->out_w / 2;
        strides[2] = p->out_w / 2;
    }
    m_sws_scale(p->sws, f->data, f->linesize, 0, f->height, planes, strides);

    int64_t pts = frame_ms(p, p->vidx, f->best_effort_timestamp, p->next_video_ms);
    int64_t dur = 0;
    if (f->duration > 0) {
        dur = m_av_rescale_q(f->duration, p->fmt->streams[p->vidx]->time_base, MS_TB);
    }
    p->next_video_ms = pts + (dur > 0 ? dur : 33);
    item->pts_ms = pts;
    item->video = p->picture.data();
    item->video_len = static_cast<int32_t>(len);
    item->width = p->out_w;
    item->height = p->out_h;
    return 1;
}

// Returns 2 with samples, 0 when the frame produced no output yet, negative on error.
static int emit_audio(MfmPlayer *p, MfmItem *item, char *err, int errlen) {
    AVFrame *f = p->frame;
    int key[3] = {f->sample_rate, f->format, f->ch_layout.nb_channels};
    if (!p->swr || std::memcmp(key, p->swr_key, sizeof(key)) != 0) {
        if (p->swr) {
            m_swr_free(&p->swr);
        }
        AVChannelLayout stereo;
        m_av_channel_layout_default(&stereo, 2);
        int ret = m_swr_alloc_set_opts2(&p->swr, &stereo, AV_SAMPLE_FMT_FLT, p->out_rate,
                                        &f->ch_layout, static_cast<AVSampleFormat>(f->format),
                                        f->sample_rate, 0, nullptr);
        m_av_channel_layout_uninit(&stereo);
        if (ret >= 0) {
            ret = m_swr_init(p->swr);
        }
        if (ret < 0) {
            mfm_av_err(err, errlen, "audio resampler init failed", ret);
            return ret;
        }
        std::memcpy(p->swr_key, key, sizeof(key));
    }
    const int64_t in_rate = f->sample_rate > 0 ? f->sample_rate : p->out_rate;
    const int cap = static_cast<int>(static_cast<int64_t>(f->nb_samples) * p->out_rate / in_rate) +
                    256;
    p->samples.resize(static_cast<size_t>(cap) * 2);
    uint8_t *out[1] = {reinterpret_cast<uint8_t *>(p->samples.data())};
    int got = m_swr_convert(p->swr, out, cap, const_cast<const uint8_t **>(f->extended_data),
                            f->nb_samples);
    if (got < 0) {
        mfm_av_err(err, errlen, "audio resample failed", got);
        return got;
    }
    int64_t pts = frame_ms(p, p->aidx, f->best_effort_timestamp, p->next_audio_ms);
    p->next_audio_ms = pts + static_cast<int64_t>(got) * 1000 / p->out_rate;
    if (got == 0) {
        return 0;
    }
    item->pts_ms = pts;
    item->audio = p->samples.data();
    item->audio_frames = got;
    return 2;
}

// Returns 1 = video picture, 2 = audio chunk, 0 = end of media, negative = error.
extern "C" int mfm_next(MfmPlayer *p, MfmItem *item, char *err, int errlen) {
    if (!p || !item) {
        return -1;
    }
    std::memset(item, 0, sizeof(*item));
    for (int guard = 0; guard < 1000000; ++guard) {
        if (p->vctx && !p->video_done) {
            m_av_frame_unref(p->frame);
            int ret = m_avcodec_receive_frame(p->vctx, p->frame);
            if (ret == 0) {
                return emit_video(p, item, err, errlen);
            }
            if (ret == AVERROR_EOF) {
                p->video_done = true;
            } else if (ret != AVERROR(EAGAIN)) {
                mfm_av_err(err, errlen, "video decode failed", ret);
                return ret;
            }
        }
        if (p->actx && !p->audio_done) {
            m_av_frame_unref(p->frame);
            int ret = m_avcodec_receive_frame(p->actx, p->frame);
            if (ret == 0) {
                int r = emit_audio(p, item, err, errlen);
                if (r != 0) {
                    return r;
                }
                continue;
            }
            if (ret == AVERROR_EOF) {
                p->audio_done = true;
            } else if (ret != AVERROR(EAGAIN)) {
                mfm_av_err(err, errlen, "audio decode failed", ret);
                return ret;
            }
        }
        if (p->eof_sent) {
            if (p->video_done && p->audio_done) {
                return 0;
            }
            continue;
        }
        int ret = m_av_read_frame(p->fmt, p->pkt);
        if (ret < 0) {
            // End of data (or an unrecoverable read error): drain both decoders.
            p->eof_sent = true;
            if (p->vctx) {
                m_avcodec_send_packet(p->vctx, nullptr);
            }
            if (p->actx) {
                m_avcodec_send_packet(p->actx, nullptr);
            }
            continue;
        }
        if (p->pkt->stream_index == p->vidx && p->vctx) {
            (void)m_avcodec_send_packet(p->vctx, p->pkt); // corrupt packets are skipped
        } else if (p->pkt->stream_index == p->aidx && p->actx) {
            (void)m_avcodec_send_packet(p->actx, p->pkt);
        }
        m_av_packet_unref(p->pkt);
    }
    mfm_copy_err(err, errlen, "decoder made no progress");
    return -1;
}

// Seek to the keyframe at or before `ms`; the caller drops output earlier than `ms`.
extern "C" int mfm_seek(MfmPlayer *p, int64_t ms) {
    if (!p) {
        return -1;
    }
    const int64_t target = (ms < 0 ? 0 : ms) + p->start_ms;
    int ret = m_av_seek_frame(p->fmt, -1, target * 1000, AVSEEK_FLAG_BACKWARD);
    if (ret < 0) {
        return ret;
    }
    if (p->vctx) {
        m_avcodec_flush_buffers(p->vctx);
        p->video_done = false;
    }
    if (p->actx) {
        m_avcodec_flush_buffers(p->actx);
        p->audio_done = false;
    }
    if (p->swr) {
        m_swr_free(&p->swr);
        std::memset(p->swr_key, 0, sizeof(p->swr_key));
    }
    p->eof_sent = false;
    p->next_video_ms = ms;
    p->next_audio_ms = ms;
    return 0;
}

extern "C" void mfm_close(MfmPlayer *p) { player_free(p); }

#endif
