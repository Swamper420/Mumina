// Internals shared by the FFmpeg shim's files. Not included by Rust or by other shims.
//
// * `mumina_ffmpeg.cpp`: finding and loading the FFmpeg libraries.
// * `mumina_ffmpeg_encoder.cpp`: H.264 encoder sessions.
// * `mumina_ffmpeg_decoder.cpp`: H.264 decoder sessions.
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
#include <libavutil/hwcontext.h>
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
    X(av_log_set_level)

#define MFF_AVCODEC(X)                                                                   \
    X(avcodec_version)                                                                   \
    X(avcodec_find_encoder_by_name)                                                      \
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
    X(av_new_packet)

#define MFF_SWSCALE(X)                                                                   \
    X(swscale_version)                                                                   \
    X(sws_getContext)                                                                    \
    X(sws_scale)                                                                         \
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
