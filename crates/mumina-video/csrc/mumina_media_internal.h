#pragma once
#include "mumina_ffmpeg_internal.h"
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
// Mirrors `MediaInfoRaw` in `src/media/ffi.rs`.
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
    // What a conversion can expect to work with; 0 when unknown.
    int32_t fps_milli;
    int32_t video_kbps;
    int32_t audio_kbps;
    int32_t hdr;
};

// Mirrors `MediaItemRaw` in `src/media/ffi.rs`.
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

#define MFM_AVFORMAT(X)                                                                                      \
    X(avformat_version)                                                                                      \
    X(avformat_alloc_context)                                                                                \
    X(avformat_open_input)                                                                                   \
    X(avformat_find_stream_info)                                                                             \
    X(avformat_close_input)                                                                                  \
    X(av_find_best_stream)                                                                                   \
    X(av_read_frame)                                                                                         \
    X(av_seek_frame)                                                                                         \
    X(avio_alloc_context)                                                                                    \
    X(avio_context_free)                                                                                     \
    X(avformat_alloc_output_context2)                                                                        \
    X(avformat_new_stream)                                                                                   \
    X(avformat_write_header)                                                                                 \
    X(av_interleaved_write_frame)                                                                            \
    X(av_write_trailer)                                                                                      \
    X(avformat_free_context)

#define MFM_SWRESAMPLE(X)                                                                                    \
    X(swresample_version)                                                                                    \
    X(swr_alloc_set_opts2)                                                                                   \
    X(swr_init)                                                                                              \
    X(swr_convert)                                                                                           \
    X(swr_free)

// Resolved by `mfm_load`.
#define MFM_EXTERN(name) extern decltype(&::name) m_##name;
#ifdef MFM_AVAILABLE
MFM_AVFORMAT(MFM_EXTERN)
MFM_SWRESAMPLE(MFM_EXTERN)
#undef MFM_EXTERN
bool media_loaded();
// Demuxers that may open a file someone sent or picked.
extern const char *const MFM_FORMAT_WHITELIST;

// How stored pictures have to be turned to be upright: phones store portrait videos sideways.
// Sides are exchanged first, then the result is mirrored.
struct MfmTurn {
    bool swap = false;
    bool flip_x = false;
    bool flip_y = false;
    bool any() const { return swap || flip_x || flip_y; }
};
MfmTurn stream_turn(const AVStream *st);
// The same for a single picture (JPEGs carry it per frame).
bool frame_turn(const AVFrame *f, MfmTurn *turn);
// `src_w` x `src_h` elements of `size` bytes, turned into `dst`.
void turn_plane(const MfmTurn &turn, uint8_t *dst, int dst_stride, const uint8_t *src, int src_stride,
                int src_w, int src_h, int size);
bool is_hdr(int transfer);

enum { MFM_OUT_I420 = 0, MFM_OUT_RGBA = 1, MFM_OUT_NV12 = 2 };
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
    MffDecoder video;
    bool allow_gpu = false;
    int display_w = 0;
    int display_h = 0;
    MfmTurn turn;
    std::vector<uint8_t> picture;
    std::vector<uint8_t> unturned;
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

int64_t frame_ms(MfmPlayer *, int, int64_t, int64_t);
AVCodecContext *open_stream_decoder(AVStream *, MffDecoder *, char *, int);
void describe_tracks(MfmPlayer *, MfmInfo *);
bool setup_video(MfmPlayer *, MfmInfo *, int, int);
int emit_video(MfmPlayer *, MfmItem *);
void free_video(MfmPlayer *);
#endif
