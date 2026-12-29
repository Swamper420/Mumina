// Direct3D 11 pictures into and out of FFmpeg's codecs (compiled only for Windows targets).
//
// Encoding: a captured BGRA texture is scaled and converted to NV12 by the GPU, into a texture
// of a small pool that the encoder (NVENC, AMF, Quick Sync or Media Foundation) reads directly.
// All of that needs the device that owns the captured texture, so the encoder is opened on it.
//
// Decoding: the decoder's NV12 array slice is converted into a BGRA texture that can be shared
// with OpenGL.
#include "mumina_ffmpeg_internal.h"

// Before FFmpeg's header, which includes <d3d11.h> itself: its C++ operators can't be declared
// inside `extern "C"`.
#include "mumina_d3d11_convert.h"

extern "C" {
#include <libavutil/hwcontext_d3d11va.h>
}

// Textures the encoder can work on at the same time. It returns each picture before the next goes
// in, so two or three are in use.
static const int ENCODER_POOL = 8;

struct MffD3d11 {
    Com<ID3D11Device> device;
    AVBufferRef *frames = nullptr;     // NV12 textures
    AVBufferRef *qsv_device = nullptr; // Quick Sync only: the same device and textures in its terms
    AVBufferRef *qsv_frames = nullptr;
    AVFrame *picture = nullptr;
    AVFrame *mapped = nullptr;
    VideoConverter converter;
};

void d3d11_encoder_free(MffD3d11 *g) {
    if (!g) {
        return;
    }
    if (g->mapped) {
        p_av_frame_free(&g->mapped);
    }
    if (g->picture) {
        p_av_frame_free(&g->picture);
    }
    if (g->qsv_frames) {
        p_av_buffer_unref(&g->qsv_frames);
    }
    if (g->qsv_device) {
        p_av_buffer_unref(&g->qsv_device);
    }
    if (g->frames) {
        p_av_buffer_unref(&g->frames);
    }
    delete g;
}

int d3d11_encoder_attach(MffEncoder *e, const char *name, void *device, char *err, int errlen) {
    const bool qsv = std::strncmp(name, "h264_qsv", 8) == 0;
    if (!qsv && std::strncmp(name, "h264_nvenc", 10) != 0 && std::strncmp(name, "h264_amf", 8) != 0 &&
        std::strncmp(name, "h264_mf", 7) != 0) {
        copy_err(err, errlen, "this encoder takes no Direct3D 11 pictures");
        return AVERROR(ENOSYS);
    }
    AVCodecContext *ctx = e->ctx;
    MffD3d11 *g = new MffD3d11();
    e->d3d11 = g; // freed with the encoder, also after an error
    g->device.share(static_cast<ID3D11Device *>(device));

    // `hw_device` owns a reference to the device from here on.
    e->hw_device = p_av_hwdevice_ctx_alloc(AV_HWDEVICE_TYPE_D3D11VA);
    if (!e->hw_device) {
        copy_err(err, errlen, "this FFmpeg has no Direct3D 11 support");
        return AVERROR(ENOSYS);
    }
    AVHWDeviceContext *dc = reinterpret_cast<AVHWDeviceContext *>(e->hw_device->data);
    g->device->AddRef();
    static_cast<AVD3D11VADeviceContext *>(dc->hwctx)->device = g->device.get();
    int ret = p_av_hwdevice_ctx_init(e->hw_device);
    if (ret < 0) {
        av_err(err, errlen, "Direct3D 11 device not usable for encoding", ret);
        return ret;
    }

    g->frames = p_av_hwframe_ctx_alloc(e->hw_device);
    g->picture = p_av_frame_alloc();
    g->mapped = p_av_frame_alloc();
    if (!g->frames || !g->picture || !g->mapped) {
        copy_err(err, errlen, "out of memory");
        return AVERROR(ENOMEM);
    }
    AVHWFramesContext *fc = reinterpret_cast<AVHWFramesContext *>(g->frames->data);
    fc->format = AV_PIX_FMT_D3D11;
    fc->sw_format = AV_PIX_FMT_NV12;
    // Quick Sync works on whole macroblocks and reads the texture that far.
    fc->width = qsv ? (ctx->width + 15) & ~15 : ctx->width;
    fc->height = qsv ? (ctx->height + 15) & ~15 : ctx->height;
    fc->initial_pool_size = ENCODER_POOL;
    // The video processor draws into them. FFmpeg then makes single textures, not one array.
    static_cast<AVD3D11VAFramesContext *>(fc->hwctx)->BindFlags = D3D11_BIND_RENDER_TARGET;
    ret = p_av_hwframe_ctx_init(g->frames);
    if (ret < 0) {
        av_err(err, errlen, "Direct3D 11 frame pool failed", ret);
        return ret;
    }

    AVBufferRef *input = g->frames;
    ctx->pix_fmt = AV_PIX_FMT_D3D11;
    if (qsv) {
        ret = p_av_hwdevice_ctx_create_derived(&g->qsv_device, AV_HWDEVICE_TYPE_QSV, e->hw_device,
                                               0);
        if (ret >= 0) {
            ret = p_av_hwframe_ctx_create_derived(&g->qsv_frames, AV_PIX_FMT_QSV, g->qsv_device,
                                                  g->frames, AV_HWFRAME_MAP_DIRECT);
        }
        if (ret < 0) {
            av_err(err, errlen, "Quick Sync does not work on this graphics card", ret);
            return ret;
        }
        input = g->qsv_frames;
        ctx->pix_fmt = AV_PIX_FMT_QSV;
    }
    ctx->sw_pix_fmt = AV_PIX_FMT_NV12;
    ctx->hw_frames_ctx = p_av_buffer_ref(input);
    if (!ctx->hw_frames_ctx) {
        copy_err(err, errlen, "out of memory");
        return AVERROR(ENOMEM);
    }
    // Find out now whether this driver can convert, not at the first picture.
    HRESULT hr = g->converter.open(g->device.get(), VideoConverter::Kind::BGRA_TO_NV12,
                                   static_cast<UINT>(ctx->width), static_cast<UINT>(ctx->height),
                                   static_cast<UINT>(ctx->width), static_cast<UINT>(ctx->height),
                                   err, errlen);
    return FAILED(hr) ? AVERROR_EXTERNAL : 0;
}

// A free texture of the pool in `picture`.
static int next_picture(MffEncoder *e, char *err, int errlen) {
    MffD3d11 *g = e->d3d11;
    p_av_frame_unref(g->mapped);
    p_av_frame_unref(g->picture);
    int ret = p_av_hwframe_get_buffer(g->frames, g->picture, 0);
    if (ret < 0) {
        av_err(err, errlen, "no free texture for the encoder", ret);
        return ret;
    }
    // The texture may be larger, see `d3d11_encoder_attach`.
    g->picture->width = e->ctx->width;
    g->picture->height = e->ctx->height;
    return 0;
}

static int submit_picture(MffEncoder *e, int force_idr, char *err, int errlen) {
    MffD3d11 *g = e->d3d11;
    AVFrame *submit = g->picture;
    if (g->qsv_frames) {
        g->mapped->format = AV_PIX_FMT_QSV;
        g->mapped->width = g->picture->width;
        g->mapped->height = g->picture->height;
        g->mapped->hw_frames_ctx = p_av_buffer_ref(g->qsv_frames);
        int ret = g->mapped->hw_frames_ctx
                      ? p_av_hwframe_map(g->mapped, g->picture, AV_HWFRAME_MAP_READ)
                      : AVERROR(ENOMEM);
        if (ret < 0) {
            av_err(err, errlen, "handing the texture to Quick Sync failed", ret);
            return ret;
        }
        submit = g->mapped;
    }
    submit->colorspace = AVCOL_SPC_BT709;
    submit->color_primaries = AVCOL_PRI_BT709;
    submit->color_trc = AVCOL_TRC_BT709;
    submit->color_range = AVCOL_RANGE_MPEG;
    int ret = encoder_submit(e, submit, force_idr, err, errlen);
    // The encoder holds its own references for as long as it needs them.
    p_av_frame_unref(g->mapped);
    p_av_frame_unref(g->picture);
    return ret;
}

int d3d11_encoder_upload(MffEncoder *e, const AVFrame *nv12, int force_idr, char *err,
                         int errlen) {
    int ret = next_picture(e, err, errlen);
    if (ret < 0) {
        return ret;
    }
    ret = p_av_hwframe_transfer_data(e->d3d11->picture, nv12, 0);
    if (ret < 0) {
        av_err(err, errlen, "GPU texture upload failed", ret);
        return ret;
    }
    return submit_picture(e, force_idr, err, errlen);
}

extern "C" {

// Scale, convert and encode the top left `width` x `height` of a BGRA texture on the device that
// the encoder was opened with. Returns 0 on success, negative on error.
int mff_encoder_send_d3d11(MffEncoder *e, ID3D11Texture2D *texture, int width, int height,
                           int force_idr, char *err, int errlen) {
    if (!e || !e->d3d11 || !texture || width <= 0 || height <= 0) {
        copy_err(err, errlen, "invalid encoder input");
        return -1;
    }
    MffD3d11 *g = e->d3d11;
    const UINT w = static_cast<UINT>(width);
    const UINT h = static_cast<UINT>(height);
    if (!g->converter.fits(w, h) &&
        FAILED(g->converter.open(g->device.get(), VideoConverter::Kind::BGRA_TO_NV12, w, h,
                                 static_cast<UINT>(e->ctx->width),
                                 static_cast<UINT>(e->ctx->height), err, errlen))) {
        return AVERROR_EXTERNAL;
    }
    int ret = next_picture(e, err, errlen);
    if (ret < 0) {
        return ret;
    }
    // FFmpeg keeps the texture in data[0] and its array slice in data[1].
    HRESULT hr = g->converter.run(
        texture, 0, reinterpret_cast<ID3D11Texture2D *>(g->picture->data[0]),
        static_cast<UINT>(reinterpret_cast<intptr_t>(g->picture->data[1])));
    if (FAILED(hr)) {
        md3_error(err, errlen, "GPU colour conversion failed", hr);
        return AVERROR_EXTERNAL;
    }
    return submit_picture(e, force_idr, err, errlen);
}

// The device the decoder's last picture is on (borrowed), if `mff_decoder_export_d3d11` can convert
// it. Null for pictures in CPU memory or in other colours than Mumina sends.
ID3D11Device *mff_decoder_d3d11_device(MffDecoder *d) {
    if (!d || !d->hw_device || !d->frame->buf[0] || !d->frame->hw_frames_ctx ||
        d->frame->format != AV_PIX_FMT_D3D11) {
        return nullptr;
    }
    const AVHWFramesContext *fc =
        reinterpret_cast<const AVHWFramesContext *>(d->frame->hw_frames_ctx->data);
    if (fc->sw_format != AV_PIX_FMT_NV12 || d->frame->color_range == AVCOL_RANGE_JPEG ||
        d->frame->colorspace == AVCOL_SPC_BT470BG || d->frame->colorspace == AVCOL_SPC_SMPTE170M) {
        return nullptr;
    }
    const AVHWDeviceContext *dc = reinterpret_cast<const AVHWDeviceContext *>(d->hw_device->data);
    return static_cast<const AVD3D11VADeviceContext *>(dc->hwctx)->device;
}

// Converts the decoder's last picture into `target`, a BGRA texture of its size on its device.
// `*converter` starts out null, is kept for the next picture and freed with
// `mff_d3d11_converter_free`. Returns 1 on success, -1 on error.
int mff_decoder_export_d3d11(MffDecoder *d, VideoConverter **converter, ID3D11Texture2D *target,
                             char *err, int errlen) {
    ID3D11Device *device = mff_decoder_d3d11_device(d);
    if (!device || !target) {
        copy_err(err, errlen, "no decoded picture on the GPU");
        return -1;
    }
    const UINT w = static_cast<UINT>(d->frame->width);
    const UINT h = static_cast<UINT>(d->frame->height);
    if (!*converter) {
        *converter = new VideoConverter();
    }
    if (!(*converter)->fits(w, h) &&
        FAILED((*converter)->open(device, VideoConverter::Kind::NV12_TO_BGRA, w, h, w, h, err,
                                  errlen))) {
        return -1;
    }
    HRESULT hr = (*converter)->run(reinterpret_cast<ID3D11Texture2D *>(d->frame->data[0]),
                                   static_cast<UINT>(reinterpret_cast<intptr_t>(d->frame->data[1])),
                                   target, 0);
    if (FAILED(hr)) {
        md3_error(err, errlen, "GPU colour conversion failed", hr);
        return -1;
    }
    Com<ID3D11DeviceContext> context;
    device->GetImmediateContext(context.put());
    context->Flush();
    return 1;
}

void mff_d3d11_converter_free(VideoConverter *converter) { delete converter; }

} // extern "C"
