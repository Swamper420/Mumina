// DXGI Desktop Duplication for Windows 8+ (compiled only for Windows targets).
//
// Windows hands over each changed desktop image as a GPU texture, and reports the mouse pointer
// next to it. This file copies the image into a texture of its own (the "clean" desktop, without
// pointer) and passes on what happened. Whether that makes a new frame, when to try again after a
// failure and what the pointer looks like is decided in `src/capture/windows_state.rs` and
// `windows_pointer.rs`.
//
// Used by `src/capture/windows_dxgi.rs`, from one thread at a time.
#include "mumina_d3d11_pointer.h"

#include <cstdio>
#include <cstring>
#include <cwchar>
#include <vector>

// What one `mdx_acquire` saw. Mirrored in Rust.
struct MdxEvent {
    int32_t image; // there is a new clean desktop
    int32_t width; // of the upright picture, valid with `image`
    int32_t height;
    int32_t rotation; // DXGI_MODE_ROTATION, valid with `image`
    int32_t pointer;  // the pointer moved, appeared or vanished
    int32_t pointer_visible;
    int32_t pointer_x; // top left corner of its image, relative to the display
    int32_t pointer_y;
    int32_t shape_bytes; // over 0: a new pointer image to fetch with `mdx_shape`
    uint32_t hr;         // why it failed
    int64_t image_age_us; // how long ago the image was presented
    int64_t pointer_age_us;
};

struct MdxCapture {
    Com<IDXGIOutput1> output;
    Com<ID3D11Device> device;
    Com<ID3D11DeviceContext> context;
    Com<IDXGIOutputDuplication> duplication;
    Com<ID3D11Texture2D> clean;
    Com<ID3D11Texture2D> staging;
    bool staging_current = false;
    PointerPainter painter;
    bool can_draw = false;
    DXGI_MODE_ROTATION rotation = DXGI_MODE_ROTATION_IDENTITY;
    std::vector<uint8_t> shape;
    DXGI_OUTDUPL_POINTER_SHAPE_INFO shape_info{};
};

static int64_t age_us(LARGE_INTEGER then) {
    LARGE_INTEGER now{}, per_second{};
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&per_second);
    const int64_t ticks = now.QuadPart - then.QuadPart;
    // Split, because ticks * 1000000 overflows after a few days at 10 MHz.
    return ticks / per_second.QuadPart * 1000000 +
           ticks % per_second.QuadPart * 1000000 / per_second.QuadPart;
}

static HRESULT ensure_clean(MdxCapture *c, UINT width, UINT height) {
    if (c->clean) {
        D3D11_TEXTURE2D_DESC have{};
        c->clean->GetDesc(&have);
        if (have.Width == width && have.Height == height) {
            return S_OK;
        }
    }
    c->staging.reset();
    c->staging_current = false;
    return md3_create_bgra(c->device.get(), width, height, nullptr, 0, c->clean);
}

static HRESULT keep_image(MdxCapture *c, IDXGIResource *resource, MdxEvent *event) {
    Com<ID3D11Texture2D> texture;
    HRESULT hr = resource->QueryInterface(__uuidof(ID3D11Texture2D),
                                          reinterpret_cast<void **>(texture.put()));
    if (FAILED(hr)) {
        return hr;
    }
    D3D11_TEXTURE2D_DESC td{};
    texture->GetDesc(&td);
    if (td.Format != DXGI_FORMAT_B8G8R8A8_UNORM) {
        return DXGI_ERROR_UNSUPPORTED; // CopyResource would silently do nothing
    }
    hr = ensure_clean(c, td.Width, td.Height);
    if (FAILED(hr)) {
        return hr;
    }
    c->context->CopyResource(c->clean.get(), texture.get());
    c->staging_current = false;
    const bool sideways = c->rotation == DXGI_MODE_ROTATION_ROTATE90 ||
                          c->rotation == DXGI_MODE_ROTATION_ROTATE270;
    event->image = 1;
    event->width = static_cast<int32_t>(sideways ? td.Height : td.Width);
    event->height = static_cast<int32_t>(sideways ? td.Width : td.Height);
    event->rotation = static_cast<int32_t>(c->rotation);
    return S_OK;
}

static HRESULT keep_pointer(MdxCapture *c, const DXGI_OUTDUPL_FRAME_INFO &info, MdxEvent *event) {
    if (info.LastMouseUpdateTime.QuadPart != 0) {
        event->pointer = 1;
        event->pointer_visible = info.PointerPosition.Visible ? 1 : 0;
        event->pointer_x = info.PointerPosition.Position.x;
        event->pointer_y = info.PointerPosition.Position.y;
        event->pointer_age_us = age_us(info.LastMouseUpdateTime);
    }
    if (info.PointerShapeBufferSize == 0) {
        return S_OK;
    }
    c->shape.resize(info.PointerShapeBufferSize);
    UINT needed = 0;
    HRESULT hr = c->duplication->GetFramePointerShape(
        static_cast<UINT>(c->shape.size()), c->shape.data(), &needed, &c->shape_info);
    if (FAILED(hr)) {
        c->shape.clear();
        return hr;
    }
    event->shape_bytes = static_cast<int32_t>(c->shape.size());
    return S_OK;
}

extern "C" {

// Opens `output` with a device on its graphics card. Borrows both.
MdxCapture *mdx_open_on(IDXGIOutput *output, ID3D11Device *device, char *err, int errlen) {
    MdxCapture *c = new MdxCapture();
    HRESULT hr = output->QueryInterface(__uuidof(IDXGIOutput1),
                                        reinterpret_cast<void **>(c->output.put()));
    if (FAILED(hr)) {
        md3_error(err, errlen, "IDXGIOutput1 unavailable (Windows 8+ required)", hr);
        delete c;
        return nullptr;
    }
    c->device.share(device);
    device->GetImmediateContext(c->context.put());
    c->can_draw = SUCCEEDED(c->painter.open(device, err, errlen));
    return c;
}

// Opens the display called `name` (as in MONITORINFOEXW::szDevice) on the graphics card it is
// connected to. Follow with `mdx_duplicate`.
MdxCapture *mdx_open(const wchar_t *name, char *err, int errlen) {
    Com<IDXGIFactory1> factory;
    HRESULT hr =
        CreateDXGIFactory1(__uuidof(IDXGIFactory1), reinterpret_cast<void **>(factory.put()));
    if (FAILED(hr)) {
        md3_error(err, errlen, "CreateDXGIFactory1 failed", hr);
        return nullptr;
    }
    Com<IDXGIAdapter1> adapter;
    Com<IDXGIOutput> output;
    bool found = false;
    for (UINT a = 0; !found && SUCCEEDED(factory->EnumAdapters1(a, adapter.put())); ++a) {
        for (UINT o = 0; !found && SUCCEEDED(adapter->EnumOutputs(o, output.put())); ++o) {
            DXGI_OUTPUT_DESC od{};
            found = SUCCEEDED(output->GetDesc(&od)) && od.AttachedToDesktop &&
                    std::wcsncmp(od.DeviceName, name, 32) == 0;
        }
        if (found) {
            break; // keep `adapter`
        }
    }
    if (!found) {
        md3_error(err, errlen, "no graphics output matches the selected monitor",
                  DXGI_ERROR_NOT_FOUND);
        return nullptr;
    }

    Com<ID3D11Device> device;
    Com<ID3D11DeviceContext> context;
    hr = md3_create_device(adapter.get(), device, context);
    if (FAILED(hr)) {
        md3_error(err, errlen, "D3D11CreateDevice failed", hr);
        return nullptr;
    }
    return mdx_open_on(output.get(), device.get(), err, errlen);
}

// (Re)starts duplication. Returns S_OK or the HRESULT that says why not.
int32_t mdx_duplicate(MdxCapture *c) {
    c->duplication.reset(); // an output can only be duplicated once per process
    HRESULT hr = c->output->DuplicateOutput(c->device.get(), c->duplication.put());
    if (SUCCEEDED(hr)) {
        DXGI_OUTDUPL_DESC desc{};
        c->duplication->GetDesc(&desc);
        c->rotation = desc.Rotation;
    }
    return hr;
}

// Waits up to `timeout_ms` for the desktop or the pointer to change.
// Returns 1 with `event` filled, 0 if nothing happened, -1 if duplication ended (`event->hr`).
int mdx_acquire(MdxCapture *c, int timeout_ms, MdxEvent *event) {
    *event = MdxEvent{};
    if (!c->duplication) {
        event->hr = static_cast<uint32_t>(DXGI_ERROR_ACCESS_LOST);
        return -1;
    }
    DXGI_OUTDUPL_FRAME_INFO info{};
    HRESULT hr;
    {
        Com<IDXGIResource> resource;
        hr = c->duplication->AcquireNextFrame(static_cast<UINT>(timeout_ms), &info,
                                              resource.put());
        if (hr == DXGI_ERROR_WAIT_TIMEOUT) {
            return 0;
        }
        if (SUCCEEDED(hr)) {
            // LastPresentTime is 0 when only the pointer changed.
            if (info.LastPresentTime.QuadPart != 0 && resource) {
                hr = keep_image(c, resource.get(), event);
                event->image_age_us = age_us(info.LastPresentTime);
            }
            if (SUCCEEDED(hr)) {
                hr = keep_pointer(c, info, event);
            }
            // Returned at once, so that Windows can go on composing. What was copied stays valid
            // even if this fails; the next call then reports the loss.
            resource.reset();
            c->duplication->ReleaseFrame();
        }
    }
    if (FAILED(hr)) {
        c->duplication.reset();
        *event = MdxEvent{};
        event->hr = static_cast<uint32_t>(hr);
        return -1;
    }
    return 1;
}

// The pointer image announced by the last event. Returns its size in bytes, -1 if `cap` is short.
int mdx_shape(const MdxCapture *c, int32_t *type, int32_t *width, int32_t *height, int32_t *pitch,
              uint8_t *out, int cap) {
    if (c->shape.size() > static_cast<size_t>(cap < 0 ? 0 : cap)) {
        return -1;
    }
    *type = static_cast<int32_t>(c->shape_info.Type);
    *width = static_cast<int32_t>(c->shape_info.Width);
    *height = static_cast<int32_t>(c->shape_info.Height);
    *pitch = static_cast<int32_t>(c->shape_info.Pitch);
    if (!c->shape.empty()) {
        std::memcpy(out, c->shape.data(), c->shape.size());
    }
    return static_cast<int>(c->shape.size());
}

// The device the pictures live on. Borrowed.
ID3D11Device *mdx_device(const MdxCapture *c) { return c->device.get(); }

// Whether the graphics driver restarted or the card is gone, so that this device is dead.
int mdx_device_lost(const MdxCapture *c) {
    return FAILED(c->device->GetDeviceRemovedReason()) ? 1 : 0;
}

// Whether `mdx_compose` works here.
int mdx_can_compose(const MdxCapture *c) { return c->can_draw ? 1 : 0; }

// Uploads the pointer image for `mdx_compose` (see `PointerPainter::set_image`).
int mdx_set_pointer(MdxCapture *c, const uint8_t *over, const uint8_t *invert, int width,
                    int height, char *err, int errlen) {
    HRESULT hr = c->painter.set_image(over, invert, static_cast<UINT>(width),
                                      static_cast<UINT>(height));
    if (FAILED(hr)) {
        md3_error(err, errlen, "pointer image upload failed", hr);
        return -1;
    }
    return 1;
}

// Draws the clean desktop, upright and with the pointer if `visible`, into `target`.
int mdx_compose(MdxCapture *c, ID3D11Texture2D *target, int visible, int x, int y, char *err,
                int errlen) {
    if (!c->clean || !c->can_draw) {
        md3_error(err, errlen, "no desktop image to draw", E_UNEXPECTED);
        return -1;
    }
    HRESULT hr = c->painter.draw(target, c->clean.get(), c->rotation,
                                 MdpPlace{visible != 0, x, y});
    if (FAILED(hr)) {
        md3_error(err, errlen, "drawing the desktop image failed", hr);
        return -1;
    }
    c->context->Flush();
    return 1;
}

// Makes a clean desktop of `width` x `height` (as scanned out) without content, to time readback.
int mdx_prepare(MdxCapture *c, int width, int height, char *err, int errlen) {
    HRESULT hr = ensure_clean(c, static_cast<UINT>(width), static_cast<UINT>(height));
    if (FAILED(hr)) {
        md3_error(err, errlen, "CreateTexture2D(desktop) failed", hr);
        return -1;
    }
    c->staging_current = false;
    return 1;
}

// Copies the clean desktop into `out` (BGRA, tightly packed, as the display scans it out). `cap`
// must match its size exactly. Returns 1 on success, -1 on error.
int mdx_read(MdxCapture *c, uint8_t *out, long long cap, char *err, int errlen) {
    if (!c->clean) {
        md3_error(err, errlen, "no desktop image to read", E_UNEXPECTED);
        return -1;
    }
    D3D11_TEXTURE2D_DESC td{};
    c->clean->GetDesc(&td);
    const size_t row = static_cast<size_t>(td.Width) * 4;
    if (static_cast<long long>(row) * td.Height != cap) {
        md3_error(err, errlen, "desktop image size does not match", E_INVALIDARG);
        return -1;
    }
    if (!c->staging) {
        td.Usage = D3D11_USAGE_STAGING;
        td.BindFlags = 0;
        td.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
        HRESULT hr = c->device->CreateTexture2D(&td, nullptr, c->staging.put());
        if (FAILED(hr)) {
            md3_error(err, errlen, "CreateTexture2D(staging) failed", hr);
            return -1;
        }
        c->staging_current = false;
    }
    if (!c->staging_current) {
        c->context->CopyResource(c->staging.get(), c->clean.get());
        c->staging_current = true;
    }
    D3D11_MAPPED_SUBRESOURCE mapped{};
    HRESULT hr = c->context->Map(c->staging.get(), 0, D3D11_MAP_READ, 0, &mapped);
    if (FAILED(hr)) {
        md3_error(err, errlen, "Map(staging) failed", hr);
        return -1;
    }
    const uint8_t *src = static_cast<const uint8_t *>(mapped.pData);
    for (UINT y = 0; y < td.Height; ++y) {
        std::memcpy(out + static_cast<size_t>(y) * row,
                    src + static_cast<size_t>(y) * mapped.RowPitch, row);
    }
    c->context->Unmap(c->staging.get(), 0);
    return 1;
}

void mdx_close(MdxCapture *c) { delete c; }

} // extern "C"
