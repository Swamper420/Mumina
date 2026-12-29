// Direct3D 11 devices, textures and readback (compiled only for Windows targets).
//
// The C functions are used by `src/d3d11.rs`, which owns every pointer they hand out.
#include "mumina_d3d11.h"

#include <cstdio>
#include <cstring>

void md3_error(char *err, int errlen, const char *what, HRESULT hr) {
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s (hr=0x%08lX)", what,
                      static_cast<unsigned long>(hr));
    }
}

HRESULT md3_create_device(IDXGIAdapter *adapter, Com<ID3D11Device> &device,
                          Com<ID3D11DeviceContext> &context) {
    const D3D_FEATURE_LEVEL levels[] = {D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0,
                                        D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0};
    const UINT count = static_cast<UINT>(sizeof(levels) / sizeof(levels[0]));
    const D3D_DRIVER_TYPE type = adapter ? D3D_DRIVER_TYPE_UNKNOWN : D3D_DRIVER_TYPE_WARP;
    // Drivers without video support refuse the first set of flags, runtimes before 11.1 refuse
    // the first feature level.
    const UINT flag_sets[] = {D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                              D3D11_CREATE_DEVICE_BGRA_SUPPORT};
    HRESULT hr = E_FAIL;
    for (UINT flags : flag_sets) {
        for (UINT skip = 0; skip < 2; ++skip) {
            hr = D3D11CreateDevice(adapter, type, nullptr, flags, levels + skip, count - skip,
                                   D3D11_SDK_VERSION, device.put(), nullptr, context.put());
            if (SUCCEEDED(hr)) {
                Com<ID3D10Multithread> threads;
                hr = context.as(threads);
                if (FAILED(hr)) {
                    // Without this the encoder thread could corrupt the capture thread's calls.
                    context.reset();
                    device.reset();
                    return hr;
                }
                threads->SetMultithreadProtected(TRUE);
                return S_OK;
            }
            if (hr != E_INVALIDARG) {
                break;
            }
        }
    }
    return hr;
}

HRESULT md3_create_bgra(ID3D11Device *device, UINT width, UINT height, const void *pixels,
                        UINT pitch, Com<ID3D11Texture2D> &out) {
    D3D11_TEXTURE2D_DESC td{};
    td.Width = width;
    td.Height = height;
    td.MipLevels = 1;
    td.ArraySize = 1;
    td.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    td.SampleDesc.Count = 1;
    td.Usage = D3D11_USAGE_DEFAULT;
    td.BindFlags = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
    D3D11_SUBRESOURCE_DATA data{};
    data.pSysMem = pixels;
    data.SysMemPitch = pitch;
    return device->CreateTexture2D(&td, pixels ? &data : nullptr, out.put());
}

extern "C" {

void md3_addref(IUnknown *object) { object->AddRef(); }

void md3_release(IUnknown *object) { object->Release(); }

// A software device for tests. The caller owns the reference.
ID3D11Device *md3_open_software(char *err, int errlen) {
    Com<ID3D11Device> device;
    Com<ID3D11DeviceContext> context;
    HRESULT hr = md3_create_device(nullptr, device, context);
    if (FAILED(hr)) {
        md3_error(err, errlen, "D3D11CreateDevice(WARP) failed", hr);
        return nullptr;
    }
    return device.detach();
}

// A BGRA texture, filled from tightly packed `pixels` unless null. The caller owns the reference.
ID3D11Texture2D *md3_texture(ID3D11Device *device, int width, int height, const uint8_t *pixels,
                             char *err, int errlen) {
    Com<ID3D11Texture2D> texture;
    HRESULT hr = md3_create_bgra(device, static_cast<UINT>(width), static_cast<UINT>(height),
                                 pixels, static_cast<UINT>(width) * 4, texture);
    if (FAILED(hr)) {
        md3_error(err, errlen, "CreateTexture2D(BGRA) failed", hr);
        return nullptr;
    }
    return texture.detach();
}

// Copies the top left `width` x `height` of a BGRA texture into `out`, tightly packed.
// Returns 1 on success, -1 on error.
int md3_read_bgra(ID3D11Device *device, ID3D11Texture2D *texture, int width, int height,
                  uint8_t *out, long long out_cap, char *err, int errlen) {
    const size_t row = static_cast<size_t>(width) * 4;
    D3D11_TEXTURE2D_DESC td{};
    texture->GetDesc(&td);
    if (td.Format != DXGI_FORMAT_B8G8R8A8_UNORM || width <= 0 || height <= 0 ||
        static_cast<UINT>(width) > td.Width || static_cast<UINT>(height) > td.Height ||
        static_cast<long long>(row) * height > out_cap) {
        md3_error(err, errlen, "texture does not match the requested readback", E_INVALIDARG);
        return -1;
    }
    td.MipLevels = 1;
    td.ArraySize = 1;
    td.Usage = D3D11_USAGE_STAGING;
    td.BindFlags = 0;
    td.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    td.MiscFlags = 0;
    Com<ID3D11Texture2D> staging;
    HRESULT hr = device->CreateTexture2D(&td, nullptr, staging.put());
    if (FAILED(hr)) {
        md3_error(err, errlen, "CreateTexture2D(staging) failed", hr);
        return -1;
    }
    Com<ID3D11DeviceContext> context;
    device->GetImmediateContext(context.put());
    context->CopySubresourceRegion(staging.get(), 0, 0, 0, 0, texture, 0, nullptr);
    D3D11_MAPPED_SUBRESOURCE mapped{};
    hr = context->Map(staging.get(), 0, D3D11_MAP_READ, 0, &mapped);
    if (FAILED(hr)) {
        md3_error(err, errlen, "Map(staging) failed", hr);
        return -1;
    }
    const uint8_t *src = static_cast<const uint8_t *>(mapped.pData);
    for (int y = 0; y < height; ++y) {
        std::memcpy(out + static_cast<size_t>(y) * row,
                    src + static_cast<size_t>(y) * mapped.RowPitch, row);
    }
    context->Unmap(staging.get(), 0);
    return 1;
}

} // extern "C"
