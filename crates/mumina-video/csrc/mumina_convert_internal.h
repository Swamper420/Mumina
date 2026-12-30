// Turns a video file into a smaller or shorter MP4 (the video editor).
#pragma once
#include "mumina_media_internal.h"

// Mirrors `ConfigRaw` in `src/convert/ffi.rs`.
struct MfcConfig {
    const char *encoder; // empty: keep the video as it is and only cut it
    int32_t plain;       // leave out the options that make a good encoder better
    int32_t width;       // of the result, upright
    int32_t height;
    int32_t video_kbps;
    int32_t max_fps_milli; // 0: every picture
    int32_t audio_kbps;    // < 0: no sound, 0: keep it as it is
    int32_t hardware;      // decode on the GPU if possible
    int64_t start_ms;
    int64_t end_ms; // < 0: to the end
};

// The MP4 being written. `reread` reads what `out` wrote, to move the index to the front.
struct MfcOutput {
    void *out;
    void *reread;
    int (*write)(void *, const uint8_t *, int);
    MfmSeekFn seek;
    MfmReadFn read;
    MfmCloseFn close;
};

#ifdef MFM_AVAILABLE
static const AVRational MFC_TB = {1, 90000};

// One video encoder for files: slower and better than the live one in `mumina_ffmpeg_encoder.cpp`.
struct MfcEncoder {
    AVCodecContext *ctx = nullptr;
    AVBufferRef *device = nullptr;
    AVBufferRef *frames = nullptr;
    AVFrame *surface = nullptr;
    AVPixelFormat sw_fmt = AV_PIX_FMT_NV12;
};
// `matrix` is how the pictures' colours are stored (AVCOL_SPC_*).
bool convert_encoder_open(MfcEncoder *e, const char *name, bool plain, int w, int h, int fps_milli,
                          int kbps, int matrix, char *err, int errlen);
// `picture` is null at the end.
int convert_encoder_send(MfcEncoder *e, AVFrame *picture, char *err, int errlen);
void convert_encoder_free(MfcEncoder *e);
#endif
