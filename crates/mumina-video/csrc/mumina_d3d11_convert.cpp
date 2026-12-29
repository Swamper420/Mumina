// See `mumina_d3d11_convert.h`.
#include "mumina_d3d11_convert.h"

#include <cstdlib>
#include <cstring>
#include <vector>

namespace {

// Result of the colour test, kept with the device so that it runs once for each.
// {6F0B1D52-6C0E-4E0B-9A41-0D9C7E3B52A1} and ...A2
const GUID TESTED_TO_NV12 = {
    0x6f0b1d52, 0x6c0e, 0x4e0b, {0x9a, 0x41, 0x0d, 0x9c, 0x7e, 0x3b, 0x52, 0xa1}};
const GUID TESTED_TO_BGRA = {
    0x6f0b1d52, 0x6c0e, 0x4e0b, {0x9a, 0x41, 0x0d, 0x9c, 0x7e, 0x3b, 0x52, 0xa2}};

const UINT TEST_SIZE = 128;

struct TestColour {
    uint8_t bgra[4];
    uint8_t yuv[3]; // BT.709, limited range
};
// Pure red tells BT.709 from BT.601 (Y 63 or 81), black and white tell limited from full range.
const TestColour TEST_COLOURS[] = {
    {{255, 255, 255, 255}, {235, 128, 128}},
    {{0, 0, 0, 255}, {16, 128, 128}},
    {{0, 0, 255, 255}, {63, 102, 240}},
    {{255, 0, 0, 255}, {32, 240, 118}},
};

bool near_to(int a, int b) { return std::abs(a - b) <= 6; }

HRESULT create_texture(ID3D11Device *device, DXGI_FORMAT format, bool staging, const void *pixels,
                       UINT pitch, Com<ID3D11Texture2D> &out, UINT width = TEST_SIZE,
                       UINT height = TEST_SIZE) {
    D3D11_TEXTURE2D_DESC td{};
    td.Width = width;
    td.Height = height;
    td.MipLevels = 1;
    td.ArraySize = 1;
    td.Format = format;
    td.SampleDesc.Count = 1;
    td.Usage = staging ? D3D11_USAGE_STAGING : D3D11_USAGE_DEFAULT;
    td.BindFlags = staging ? 0 : D3D11_BIND_RENDER_TARGET;
    td.CPUAccessFlags = staging ? D3D11_CPU_ACCESS_READ : 0;
    D3D11_SUBRESOURCE_DATA data{};
    data.pSysMem = pixels;
    data.SysMemPitch = pitch;
    return device->CreateTexture2D(&td, pixels ? &data : nullptr, out.put());
}

// One plain picture of `colour`.
std::vector<uint8_t> plain(DXGI_FORMAT format, const TestColour &colour) {
    std::vector<uint8_t> pixels;
    if (format == DXGI_FORMAT_B8G8R8A8_UNORM) {
        for (UINT i = 0; i < TEST_SIZE * TEST_SIZE; ++i) {
            pixels.insert(pixels.end(), colour.bgra, colour.bgra + 4);
        }
    } else {
        pixels.assign(TEST_SIZE * TEST_SIZE, colour.yuv[0]);
        for (UINT i = 0; i < TEST_SIZE * TEST_SIZE / 4; ++i) {
            pixels.insert(pixels.end(), colour.yuv + 1, colour.yuv + 3);
        }
    }
    return pixels;
}

// Whether the pixel in the middle of `texture` has `colour`.
HRESULT check_middle(ID3D11Device *device, ID3D11Texture2D *texture, DXGI_FORMAT format,
                     const TestColour &colour, bool *right) {
    Com<ID3D11Texture2D> staging;
    HRESULT hr = create_texture(device, format, true, nullptr, 0, staging);
    if (FAILED(hr)) {
        return hr;
    }
    Com<ID3D11DeviceContext> context;
    device->GetImmediateContext(context.put());
    context->CopyResource(staging.get(), texture);
    D3D11_MAPPED_SUBRESOURCE mapped{};
    hr = context->Map(staging.get(), 0, D3D11_MAP_READ, 0, &mapped);
    if (FAILED(hr)) {
        return hr;
    }
    const uint8_t *data = static_cast<const uint8_t *>(mapped.pData);
    const size_t mid = TEST_SIZE / 2;
    if (format == DXGI_FORMAT_B8G8R8A8_UNORM) {
        const uint8_t *px = data + mid * mapped.RowPitch + mid * 4;
        *right = near_to(px[0], colour.bgra[0]) && near_to(px[1], colour.bgra[1]) &&
                 near_to(px[2], colour.bgra[2]);
    } else {
        // The chroma plane follows the luma one, with the same pitch.
        const uint8_t *y = data + mid * mapped.RowPitch + mid;
        const uint8_t *uv = data + (TEST_SIZE + mid / 2) * mapped.RowPitch + mid;
        *right = near_to(y[0], colour.yuv[0]) && near_to(uv[0], colour.yuv[1]) &&
                 near_to(uv[1], colour.yuv[2]);
    }
    context->Unmap(staging.get(), 0);
    return S_OK;
}

} // namespace

HRESULT VideoConverter::setup(ID3D11Device *device, Kind kind, UINT in_width, UINT in_height,
                              UINT out_width, UINT out_height) {
    processor_.reset();
    enumerator_.reset();
    device->GetImmediateContext(context_.put());
    HRESULT hr = device->QueryInterface(__uuidof(ID3D11VideoDevice),
                                        reinterpret_cast<void **>(video_device_.put()));
    if (FAILED(hr)) {
        return hr;
    }
    hr = context_.as(video_context_);
    if (FAILED(hr)) {
        return hr;
    }
    D3D11_VIDEO_PROCESSOR_CONTENT_DESC content{};
    content.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
    content.InputFrameRate = {60, 1};
    content.InputWidth = in_width;
    content.InputHeight = in_height;
    content.OutputFrameRate = {60, 1};
    content.OutputWidth = out_width;
    content.OutputHeight = out_height;
    content.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
    hr = video_device_->CreateVideoProcessorEnumerator(&content, enumerator_.put());
    if (FAILED(hr)) {
        return hr;
    }
    const bool to_nv12 = kind == Kind::BGRA_TO_NV12;
    const DXGI_FORMAT in_format = to_nv12 ? DXGI_FORMAT_B8G8R8A8_UNORM : DXGI_FORMAT_NV12;
    const DXGI_FORMAT out_format = to_nv12 ? DXGI_FORMAT_NV12 : DXGI_FORMAT_B8G8R8A8_UNORM;
    UINT in_support = 0, out_support = 0;
    if (FAILED(enumerator_->CheckVideoProcessorFormat(in_format, &in_support)) ||
        FAILED(enumerator_->CheckVideoProcessorFormat(out_format, &out_support)) ||
        !(in_support & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT) ||
        !(out_support & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT)) {
        return DXGI_ERROR_UNSUPPORTED;
    }
    hr = video_device_->CreateVideoProcessor(enumerator_.get(), 0, processor_.put());
    if (FAILED(hr)) {
        return hr;
    }

    ID3D11VideoProcessor *vp = processor_.get();
    const RECT source{0, 0, static_cast<LONG>(in_width), static_cast<LONG>(in_height)};
    const RECT target{0, 0, static_cast<LONG>(out_width), static_cast<LONG>(out_height)};
    video_context_->VideoProcessorSetStreamFrameFormat(vp, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
    video_context_->VideoProcessorSetStreamSourceRect(vp, 0, TRUE, &source);
    video_context_->VideoProcessorSetStreamDestRect(vp, 0, TRUE, &target);
    video_context_->VideoProcessorSetOutputTargetRect(vp, TRUE, &target);
    // No "enhancements" of the driver's own.
    video_context_->VideoProcessorSetStreamAutoProcessingMode(vp, 0, FALSE);

    Com<ID3D11VideoContext1> context1;
    if (SUCCEEDED(video_context_.as(context1))) {
        const DXGI_COLOR_SPACE_TYPE rgb = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
        const DXGI_COLOR_SPACE_TYPE yuv = DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709;
        context1->VideoProcessorSetStreamColorSpace1(vp, 0, to_nv12 ? rgb : yuv);
        context1->VideoProcessorSetOutputColorSpace1(vp, to_nv12 ? yuv : rgb);
    } else {
        D3D11_VIDEO_PROCESSOR_COLOR_SPACE rgb{}, yuv{};
        rgb.RGB_Range = 0; // 0-255
        rgb.YCbCr_Matrix = 1;
        rgb.Nominal_Range = D3D11_VIDEO_PROCESSOR_NOMINAL_RANGE_0_255;
        yuv.YCbCr_Matrix = 1; // BT.709
        yuv.Nominal_Range = D3D11_VIDEO_PROCESSOR_NOMINAL_RANGE_16_235;
        video_context_->VideoProcessorSetStreamColorSpace(vp, 0, to_nv12 ? &rgb : &yuv);
        video_context_->VideoProcessorSetOutputColorSpace(vp, to_nv12 ? &yuv : &rgb);
    }
    in_width_ = in_width;
    in_height_ = in_height;
    return S_OK;
}

HRESULT VideoConverter::run(ID3D11Texture2D *in, UINT in_slice, ID3D11Texture2D *out,
                            UINT out_slice) {
    D3D11_TEXTURE2D_DESC out_desc{};
    out->GetDesc(&out_desc);

    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC iv{};
    iv.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
    iv.Texture2D.ArraySlice = in_slice;
    Com<ID3D11VideoProcessorInputView> input;
    HRESULT hr =
        video_device_->CreateVideoProcessorInputView(in, enumerator_.get(), &iv, input.put());
    if (FAILED(hr)) {
        return hr;
    }
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC ov{};
    if (out_desc.ArraySize > 1) {
        ov.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2DARRAY;
        ov.Texture2DArray.FirstArraySlice = out_slice;
        ov.Texture2DArray.ArraySize = 1;
    } else {
        ov.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
    }
    Com<ID3D11VideoProcessorOutputView> output;
    hr = video_device_->CreateVideoProcessorOutputView(out, enumerator_.get(), &ov, output.put());
    if (FAILED(hr)) {
        return hr;
    }
    D3D11_VIDEO_PROCESSOR_STREAM stream{};
    stream.Enable = TRUE;
    stream.pInputSurface = input.get();
    ContextLock lock(context_.get());
    return video_context_->VideoProcessorBlt(processor_.get(), output.get(), 0, 1, &stream);
}

HRESULT VideoConverter::open(ID3D11Device *device, Kind kind, UINT in_width, UINT in_height,
                             UINT out_width, UINT out_height, char *err, int errlen) {
    const bool to_nv12 = kind == Kind::BGRA_TO_NV12;
    const GUID &key = to_nv12 ? TESTED_TO_NV12 : TESTED_TO_BGRA;
    HRESULT tested = E_PENDING;
    UINT size = sizeof(tested);
    if (FAILED(device->GetPrivateData(key, &size, &tested)) || size != sizeof(tested)) {
        const DXGI_FORMAT in_format = to_nv12 ? DXGI_FORMAT_B8G8R8A8_UNORM : DXGI_FORMAT_NV12;
        const DXGI_FORMAT out_format = to_nv12 ? DXGI_FORMAT_NV12 : DXGI_FORMAT_B8G8R8A8_UNORM;
        tested = setup(device, kind, TEST_SIZE, TEST_SIZE, TEST_SIZE, TEST_SIZE);
        Com<ID3D11Texture2D> out;
        if (SUCCEEDED(tested)) {
            tested = create_texture(device, out_format, false, nullptr, 0, out);
        }
        for (const TestColour &colour : TEST_COLOURS) {
            if (FAILED(tested)) {
                break;
            }
            Com<ID3D11Texture2D> in;
            const std::vector<uint8_t> pixels = plain(in_format, colour);
            tested = create_texture(device, in_format, false, pixels.data(),
                                    to_nv12 ? TEST_SIZE * 4 : TEST_SIZE, in);
            if (SUCCEEDED(tested)) {
                tested = run(in.get(), 0, out.get(), 0);
            }
            bool right = false;
            if (SUCCEEDED(tested)) {
                tested = check_middle(device, out.get(), out_format, colour, &right);
            }
            if (SUCCEEDED(tested) && !right) {
                tested = DXGI_ERROR_DRIVER_INTERNAL_ERROR;
            }
        }
        device->SetPrivateData(key, sizeof(tested), &tested);
    }
    if (FAILED(tested)) {
        processor_.reset();
        md3_error(err, errlen,
                  tested == DXGI_ERROR_DRIVER_INTERNAL_ERROR
                      ? "the video processor converts colours wrongly"
                      : "no usable video processor",
                  tested);
        return tested;
    }
    HRESULT hr = setup(device, kind, in_width, in_height, out_width, out_height);
    if (FAILED(hr)) {
        processor_.reset();
        md3_error(err, errlen, "video processor setup failed", hr);
    }
    return hr;
}

extern "C" {

// For tests: scales a BGRA texture into an NV12 one of `out_width` x `out_height` and turns that
// into the BGRA texture `target` of the same size, like encoder and viewer do.
// Returns 1 on success, 0 if this device has no usable video processor, -1 on error.
int md3_there_and_back(ID3D11Device *device, ID3D11Texture2D *source, ID3D11Texture2D *target,
                       char *err, int errlen) {
    D3D11_TEXTURE2D_DESC from{}, to{};
    source->GetDesc(&from);
    target->GetDesc(&to);
    VideoConverter there, back;
    if (FAILED(there.open(device, VideoConverter::Kind::BGRA_TO_NV12, from.Width, from.Height,
                          to.Width, to.Height, err, errlen)) ||
        FAILED(back.open(device, VideoConverter::Kind::NV12_TO_BGRA, to.Width, to.Height, to.Width,
                         to.Height, err, errlen))) {
        return 0;
    }
    Com<ID3D11Texture2D> nv12;
    HRESULT hr = create_texture(device, DXGI_FORMAT_NV12, false, nullptr, 0, nv12, to.Width,
                                to.Height);
    if (SUCCEEDED(hr)) {
        hr = there.run(source, 0, nv12.get(), 0);
    }
    if (SUCCEEDED(hr)) {
        hr = back.run(nv12.get(), 0, target, 0);
    }
    if (FAILED(hr)) {
        md3_error(err, errlen, "conversion failed", hr);
        return -1;
    }
    return 1;
}

} // extern "C"
