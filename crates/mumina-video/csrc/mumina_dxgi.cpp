// DXGI Desktop Duplication screen capture for Windows 8+ (compiled only for Windows targets).
//
// The GPU copies each changed desktop image into a CPU-readable staging texture; we copy it out
// tightly packed as BGRA. Compared to GDI BitBlt this is change-driven (no work on static
// screens), runs at the display refresh rate and does not stall the compositor.
//
// Exposed as a tiny C ABI consumed by `src/capture/windows_dxgi.rs`.

#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <dxgi1_2.h>

#include <cstdint>
#include <cstdio>
#include <cstring>

namespace {

template <typename T> void safe_release(T *&p) {
    if (p) {
        p->Release();
        p = nullptr;
    }
}

void set_err(char *err, int errlen, const char *what, HRESULT hr) {
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s (hr=0x%08lX)", what,
                      static_cast<unsigned long>(hr));
    }
}

} // namespace

struct MdxCapture {
    LONG left = 0;
    LONG top = 0;
    ID3D11Device *device = nullptr;
    ID3D11DeviceContext *context = nullptr;
    IDXGIOutput1 *output = nullptr;
    IDXGIOutputDuplication *dup = nullptr;
    ID3D11Texture2D *staging = nullptr;
    UINT width = 0;
    UINT height = 0;
    bool holding_frame = false;
};

static void mdx_release_duplication(MdxCapture *c) {
    if (c->dup && c->holding_frame) {
        c->dup->ReleaseFrame();
    }
    c->holding_frame = false;
    safe_release(c->dup);
    safe_release(c->staging);
}

static HRESULT mdx_create_duplication(MdxCapture *c, char *err, int errlen) {
    mdx_release_duplication(c);
    HRESULT hr = c->output->DuplicateOutput(c->device, &c->dup);
    if (FAILED(hr)) {
        set_err(err, errlen, "IDXGIOutput1::DuplicateOutput failed", hr);
        return hr;
    }
    DXGI_OUTDUPL_DESC desc{};
    c->dup->GetDesc(&desc);
    c->width = desc.ModeDesc.Width;
    c->height = desc.ModeDesc.Height;

    D3D11_TEXTURE2D_DESC td{};
    td.Width = c->width;
    td.Height = c->height;
    td.MipLevels = 1;
    td.ArraySize = 1;
    td.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    td.SampleDesc.Count = 1;
    td.Usage = D3D11_USAGE_STAGING;
    td.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    hr = c->device->CreateTexture2D(&td, nullptr, &c->staging);
    if (FAILED(hr)) {
        set_err(err, errlen, "CreateTexture2D(staging) failed", hr);
        mdx_release_duplication(c);
        return hr;
    }
    return S_OK;
}

extern "C" {

// Opens a duplication of the output whose desktop origin is (`left`, `top`).
MdxCapture *mdx_open(int left, int top, char *err, int errlen) {
    IDXGIFactory1 *factory = nullptr;
    HRESULT hr = CreateDXGIFactory1(__uuidof(IDXGIFactory1), reinterpret_cast<void **>(&factory));
    if (FAILED(hr)) {
        set_err(err, errlen, "CreateDXGIFactory1 failed", hr);
        return nullptr;
    }

    IDXGIAdapter1 *found_adapter = nullptr;
    IDXGIOutput *found_output = nullptr;
    IDXGIAdapter1 *adapter = nullptr;
    for (UINT ai = 0; !found_output && factory->EnumAdapters1(ai, &adapter) != DXGI_ERROR_NOT_FOUND;
         ++ai) {
        IDXGIOutput *output = nullptr;
        for (UINT oi = 0; adapter->EnumOutputs(oi, &output) != DXGI_ERROR_NOT_FOUND; ++oi) {
            DXGI_OUTPUT_DESC od{};
            output->GetDesc(&od);
            if (od.AttachedToDesktop && od.DesktopCoordinates.left == left &&
                od.DesktopCoordinates.top == top) {
                found_output = output;
                found_adapter = adapter;
                adapter->AddRef();
                break;
            }
            output->Release();
            output = nullptr;
        }
        adapter->Release();
        adapter = nullptr;
    }
    factory->Release();

    if (!found_output) {
        set_err(err, errlen, "no DXGI output matches the selected monitor", E_INVALIDARG);
        safe_release(found_adapter);
        return nullptr;
    }

    MdxCapture *c = new MdxCapture();
    c->left = left;
    c->top = top;

    D3D_FEATURE_LEVEL levels[] = {D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0,
                                  D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0};
    D3D_FEATURE_LEVEL got{};
    hr = D3D11CreateDevice(found_adapter, D3D_DRIVER_TYPE_UNKNOWN, nullptr,
                           D3D11_CREATE_DEVICE_BGRA_SUPPORT, levels,
                           static_cast<UINT>(sizeof(levels) / sizeof(levels[0])),
                           D3D11_SDK_VERSION, &c->device, &got, &c->context);
    if (hr == E_INVALIDARG) {
        // Pre-11.1 runtimes reject D3D_FEATURE_LEVEL_11_1 in the list.
        hr = D3D11CreateDevice(found_adapter, D3D_DRIVER_TYPE_UNKNOWN, nullptr,
                               D3D11_CREATE_DEVICE_BGRA_SUPPORT, levels + 1,
                               static_cast<UINT>(sizeof(levels) / sizeof(levels[0])) - 1,
                               D3D11_SDK_VERSION, &c->device, &got, &c->context);
    }
    safe_release(found_adapter);
    if (FAILED(hr)) {
        set_err(err, errlen, "D3D11CreateDevice failed", hr);
        found_output->Release();
        delete c;
        return nullptr;
    }

    hr = found_output->QueryInterface(__uuidof(IDXGIOutput1), reinterpret_cast<void **>(&c->output));
    found_output->Release();
    if (FAILED(hr)) {
        set_err(err, errlen, "IDXGIOutput1 unavailable (Windows 8+ required)", hr);
        safe_release(c->context);
        safe_release(c->device);
        delete c;
        return nullptr;
    }

    if (FAILED(mdx_create_duplication(c, err, errlen))) {
        safe_release(c->output);
        safe_release(c->context);
        safe_release(c->device);
        delete c;
        return nullptr;
    }
    return c;
}

void mdx_size(const MdxCapture *c, int *width, int *height) {
    *width = static_cast<int>(c->width);
    *height = static_cast<int>(c->height);
}

// Waits up to `timeout_ms` for a new desktop image and stages it for `mdx_read`.
// Returns 1 = new image staged, 0 = no new image (timeout / pointer-only update / transient
// access loss, e.g. a display mode change or the UAC secure desktop), -1 = fatal error.
int mdx_next(MdxCapture *c, int timeout_ms, char *err, int errlen) {
    if (!c->dup) {
        if (FAILED(mdx_create_duplication(c, err, errlen))) {
            Sleep(static_cast<DWORD>(timeout_ms > 0 ? (timeout_ms < 100 ? timeout_ms : 100) : 0));
            return 0;
        }
    }
    if (c->holding_frame) {
        c->dup->ReleaseFrame();
        c->holding_frame = false;
    }

    DXGI_OUTDUPL_FRAME_INFO info{};
    IDXGIResource *resource = nullptr;
    HRESULT hr = c->dup->AcquireNextFrame(static_cast<UINT>(timeout_ms), &info, &resource);
    if (hr == DXGI_ERROR_WAIT_TIMEOUT) {
        return 0;
    }
    if (hr == DXGI_ERROR_ACCESS_LOST || hr == DXGI_ERROR_INVALID_CALL) {
        mdx_release_duplication(c);
        return 0;
    }
    if (FAILED(hr)) {
        set_err(err, errlen, "AcquireNextFrame failed", hr);
        mdx_release_duplication(c);
        return -1;
    }
    c->holding_frame = true;

    if (info.LastPresentTime.QuadPart == 0) {
        // Only the mouse pointer moved: the desktop image is unchanged.
        safe_release(resource);
        c->dup->ReleaseFrame();
        c->holding_frame = false;
        return 0;
    }

    ID3D11Texture2D *tex = nullptr;
    hr = resource->QueryInterface(__uuidof(ID3D11Texture2D), reinterpret_cast<void **>(&tex));
    safe_release(resource);
    if (FAILED(hr)) {
        set_err(err, errlen, "desktop resource is not a texture", hr);
        c->dup->ReleaseFrame();
        c->holding_frame = false;
        return -1;
    }
    c->context->CopyResource(c->staging, tex);
    safe_release(tex);
    // Release the desktop image early so DWM can keep composing while we read back.
    c->dup->ReleaseFrame();
    c->holding_frame = false;

    return 1;
}

// Copies the staged image tightly packed (BGRA, stride = width * 4) into `out`.
// Returns 1 on success, 2 if `out_cap` is too small (query mdx_size), -1 on error.
int mdx_read(MdxCapture *c, uint8_t *out, long long out_cap, char *err, int errlen) {
    if (!c->staging) {
        set_err(err, errlen, "no staged desktop image", E_FAIL);
        return -1;
    }
    const size_t row = static_cast<size_t>(c->width) * 4;
    const long long needed = static_cast<long long>(row) * static_cast<long long>(c->height);
    if (needed > out_cap) {
        return 2;
    }
    D3D11_MAPPED_SUBRESOURCE mapped{};
    HRESULT hr = c->context->Map(c->staging, 0, D3D11_MAP_READ, 0, &mapped);
    if (FAILED(hr)) {
        set_err(err, errlen, "Map(staging) failed", hr);
        return -1;
    }
    const uint8_t *src = static_cast<const uint8_t *>(mapped.pData);
    for (UINT y = 0; y < c->height; ++y) {
        std::memcpy(out + static_cast<size_t>(y) * row,
                    src + static_cast<size_t>(y) * mapped.RowPitch, row);
    }
    c->context->Unmap(c->staging, 0);
    return 1;
}

void mdx_close(MdxCapture *c) {
    if (!c) {
        return;
    }
    mdx_release_duplication(c);
    safe_release(c->output);
    safe_release(c->context);
    safe_release(c->device);
    delete c;
}

} // extern "C"
