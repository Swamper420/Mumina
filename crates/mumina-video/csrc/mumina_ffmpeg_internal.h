// Internals shared by the FFmpeg shim's files. Not included by Rust or by other shims.
//
// * `mumina_ffmpeg.cpp`: finding and loading the FFmpeg libraries.
// * `mumina_ffmpeg_encoder.cpp`: H.264 encoder sessions.
// * `mumina_ffmpeg_decoder.cpp`: H.264 decoder sessions.
// * `mumina_ffmpeg_vaapi.cpp`: changing the bitrate of a running VA-API encoder.
// * `mumina_ffmpeg_dmabuf.cpp`: VA-API pictures as DMA-BUFs.
#pragma once

#ifndef __STDC_CONSTANT_MACROS
#define __STDC_CONSTANT_MACROS
#endif
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavutil/avutil.h>
#include <libavutil/dict.h>
#include <libavutil/frame.h>
#include <libavutil/pixdesc.h>
#include <libavutil/mem.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_drm.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#if __has_include(<libswresample/version_major.h>)
#include <libswresample/version_major.h>
#define MFF_SWRESAMPLE_MAJOR LIBSWRESAMPLE_VERSION_MAJOR
#endif
}

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#include <unistd.h>
#endif

#define MFF_AVUTIL(X)                                                                    \
    X(av_malloc)                                                                         \
    X(av_free)                                                                           \
    X(av_rescale_q)                                                                      \
    X(av_channel_layout_default)                                                         \
    X(av_channel_layout_uninit)                                                          \
    X(av_pix_fmt_desc_get)                                                               \
    X(avutil_version)                                                                    \
    X(av_frame_alloc)                                                                    \
    X(av_frame_free)                                                                     \
    X(av_frame_get_buffer)                                                               \
    X(av_frame_unref)                                                                    \
    X(av_frame_make_writable)                                                            \
    X(av_hwdevice_ctx_create)                                                            \
    X(av_hwframe_ctx_alloc)                                                              \
    X(av_hwframe_ctx_init)                                                               \
    X(av_hwframe_get_buffer)                                                             \
    X(av_hwframe_transfer_data)                                                          \
    X(av_hwdevice_get_type_name)                                                         \
    X(av_buffer_ref)                                                                     \
    X(av_buffer_unref)                                                                   \
    X(av_dict_set)                                                                       \
    X(av_dict_free)                                                                      \
    X(av_strerror)                                                                       \
    X(av_log_set_level)                                                                  \
    X(av_buffer_create)                                                                  \
    X(av_frame_ref)                                                                      \
    X(av_hwframe_map)                                                                    \
    X(av_hwdevice_ctx_alloc)                                                             \
    X(av_hwdevice_ctx_init)                                                              \
    X(av_hwdevice_ctx_create_derived)                                                    \
    X(av_hwframe_ctx_create_derived)                                                     \
    X(av_frame_get_side_data)                                                            \
    X(av_frame_move_ref)                                                                 \
    X(av_channel_layout_copy)

#define MFF_AVCODEC(X)                                                                   \
    X(avcodec_parameters_to_context)                                                     \
    X(avcodec_get_name)                                                                  \
    X(avcodec_version)                                                                   \
    X(avcodec_find_encoder_by_name)                                                      \
    X(avcodec_find_decoder_by_name)                                                      \
    X(avcodec_find_decoder)                                                              \
    X(avcodec_alloc_context3)                                                            \
    X(avcodec_free_context)                                                              \
    X(avcodec_open2)                                                                     \
    X(avcodec_send_frame)                                                                \
    X(avcodec_receive_packet)                                                            \
    X(avcodec_send_packet)                                                               \
    X(avcodec_receive_frame)                                                             \
    X(avcodec_get_hw_config)                                                             \
    X(avcodec_flush_buffers)                                                             \
    X(av_packet_alloc)                                                                   \
    X(av_packet_free)                                                                    \
    X(av_packet_unref)                                                                   \
    X(av_new_packet)                                                                     \
    X(av_packet_rescale_ts)                                                              \
    X(av_packet_side_data_get)                                                           \
    X(avcodec_parameters_copy)                                                           \
    X(avcodec_parameters_from_context)

#define MFF_SWSCALE(X)                                                                   \
    X(swscale_version)                                                                   \
    X(sws_alloc_context)                                                                 \
    X(sws_init_context)                                                                  \
    X(sws_scale_frame)                                                                   \
    X(sws_freeContext)                                                                   \
    X(sws_setColorspaceDetails)                                                          \
    X(sws_getCoefficients)

// FFmpeg's functions, resolved by `mff_load`.
#define MFF_DECL(name) extern decltype(&::name) p_##name;
MFF_AVUTIL(MFF_DECL)
MFF_AVCODEC(MFF_DECL)
MFF_SWSCALE(MFF_DECL)
#undef MFF_DECL

// `mff_load` succeeded.
bool mff_loaded();
void copy_err(char *err, int errlen, const char *msg);
void av_err(char *err, int errlen, const char *what, int code);

#ifndef _WIN32
// DRM render node for VA-API, or nullptr when VA-API cannot be used safely on this system.
const char *vaapi_render_node();
bool qsv_runtime_safe();
#endif

// ---------------------------------------------------------------------------------------
// CPU scaling and colour conversion
// ---------------------------------------------------------------------------------------

// swscale over a few threads. RGB counts as full range, YUV as limited BT.709 unless the source
// frame says otherwise.
struct MffScaler {
    SwsContext *sws = nullptr;
    int key[8] = {0};
    bool fine = false; // sharper and slower, for files instead of live pictures
};
void scaler_free(MffScaler *s);
// `src` and `dst` must be reference-counted (see `wrap_pixels`). Returns 0 or a negative error.
int scaler_run(MffScaler *s, AVFrame *dst, const AVFrame *src, char *err, int errlen);
// Make `f` refer to `size` bytes that the caller keeps alive while it uses the frame.
int wrap_pixels(AVFrame *f, const uint8_t *data, size_t size);

// ---------------------------------------------------------------------------------------
// Encoder
// ---------------------------------------------------------------------------------------

struct MffEncoderConfig {
    const char *encoder;
    int32_t width;
    int32_t height;
    int32_t fps;
    int32_t bitrate_kbps;
    int32_t vbv_kbit;
    int32_t max_frame_bytes;
    int32_t level;
    int32_t gop;
    int32_t low_latency;
};

// What a new bitrate does to a running encoder (mirrors `LiveBitrate` in Rust).
enum MffLiveBitrate { MFF_LIVE_UNSUPPORTED = 0, MFF_LIVE_SEAMLESS = 1, MFF_LIVE_KEYFRAME = 2 };

struct MffVaapiRate;
struct MffD3d11;

struct MffEncoder {
    AVCodecContext *ctx = nullptr;
    AVBufferRef *hw_device = nullptr;
    AVBufferRef *hw_frames = nullptr;
    AVFrame *src_frame = nullptr; // borrows the caller's pixels during a send
    AVFrame *sw_frame = nullptr;
    AVFrame *hw_frame = nullptr;
    AVPacket *pkt = nullptr;
    MffScaler scaler;
    AVPixelFormat sw_fmt = AV_PIX_FMT_NV12;
    bool use_hw_frames = false;
    bool pkt_held = false;
    int64_t next_pts = 0;
    MffLiveBitrate live = MFF_LIVE_UNSUPPORTED;
    MffVaapiRate *vaapi_rate = nullptr;
    MffD3d11 *d3d11 = nullptr; // Windows: opened for textures on this device
};

// Stamp a finished picture in the encoder's own pixel format and hand it to FFmpeg.
int encoder_submit(MffEncoder *e, AVFrame *picture, int force_idr, char *err, int errlen);

// ---------------------------------------------------------------------------------------
// Decoder
// ---------------------------------------------------------------------------------------

struct MffDecoder {
    AVCodecContext *ctx = nullptr;
    AVBufferRef *hw_device = nullptr;
    AVPixelFormat hw_fmt = AV_PIX_FMT_NONE;
    AVFrame *frame = nullptr;
    AVFrame *sw_frame = nullptr;
    AVFrame *dst_frame = nullptr; // borrows the caller's output buffer
    AVPacket *pkt = nullptr;
    MffScaler scaler;
    char hw_name[32] = {0};
    bool hw_failed = false;
    bool mediacodec = false; // Android's hardware, which hands out pictures in memory
};

#ifndef _WIN32
// ---------------------------------------------------------------------------------------
// VA-API rate control (mumina_ffmpeg_vaapi.cpp)
// ---------------------------------------------------------------------------------------

// Attach to the VA display of a fresh device, before an encoder uses it. Null if this build or
// driver does not allow it. Detach after the last reference to the device is gone.
MffVaapiRate *vaapi_rate_attach(AVBufferRef *hw_device);
void vaapi_rate_set(MffVaapiRate *r, int64_t bits_per_second, int64_t vbv_bits);
void vaapi_rate_detach(MffVaapiRate *r);
#endif

#ifdef _WIN32
// ---------------------------------------------------------------------------------------
// Direct3D 11 input (mumina_d3d11_ffmpeg.cpp)
// ---------------------------------------------------------------------------------------

// Set `e->ctx` up, before it is opened, for textures on `device` (an ID3D11Device).
int d3d11_encoder_attach(MffEncoder *e, const char *name, void *device, char *err, int errlen);
// Encode an NV12 picture from CPU memory with such an encoder.
int d3d11_encoder_upload(MffEncoder *e, const AVFrame *nv12, int force_idr, char *err, int errlen);
void d3d11_encoder_free(MffD3d11 *g);
#endif

void attach_decoder_device(MffDecoder *d, const AVCodec *codec);
extern "C" int mff_decoder_convert(MffDecoder *, uint8_t *, int, int, int, int, char *, int);
extern "C" const char *mff_decoder_hw_name(MffDecoder *);
