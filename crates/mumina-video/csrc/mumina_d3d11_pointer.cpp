// GPU half of the pointer compositor. `capture/cursor.rs` does the same on the CPU, and a test
// compares the two pixel for pixel.
#include "mumina_d3d11_pointer.h"

#include <d3dcompiler.h>

#include <algorithm>
#include <cstdio>

namespace {

// Works on whole 8-bit values, like the CPU version. `source` maps an upright pixel to where the
// display scans it out.
const char SHADER[] = R"(
Texture2D<float4> desktop : register(t0);
Texture2D<float4> over_image : register(t1);
Texture2D<float4> invert_image : register(t2);
cbuffer Constants : register(b0) {
    int4 pointer;  // x, y, width, height
    int4 screen;   // upright width and height, rotation, unused
};

float4 vs_main(uint id : SV_VertexID) : SV_Position {
    return float4(id == 1 ? 3.0 : -1.0, id == 2 ? -3.0 : 1.0, 0.0, 1.0);
}

int2 source(int2 p) {
    if (screen.z == 2) return int2(p.y, screen.x - 1 - p.x);
    if (screen.z == 3) return screen.xy - 1 - p;
    if (screen.z == 4) return int2(screen.y - 1 - p.y, p.x);
    return p;
}

uint4 bytes(float4 v) { return uint4(round(v * 255.0)); }

float4 ps_main(float4 pos : SV_Position) : SV_Target {
    int2 p = int2(pos.xy);
    uint3 colour = bytes(desktop.Load(int3(source(p), 0))).rgb;
    int2 at = p - pointer.xy;
    if (all(at >= 0) && all(at < pointer.zw)) {
        uint4 over = bytes(over_image.Load(int3(at, 0)));
        uint3 invert = bytes(invert_image.Load(int3(at, 0))).rgb;
        colour = min(over.rgb + (colour * (255 - over.a) + 127) / 255, 255) ^ invert;
    }
    return float4(float3(colour) / 255.0, 1.0);
}
)";

struct Constants {
    INT pointer[4];
    INT screen[4];
};

// `d3dcompiler_47.dll` is part of Windows since 8.1.
pD3DCompile load_compiler() {
    static const pD3DCompile compile = [] {
        HMODULE dll =
            LoadLibraryExW(L"d3dcompiler_47.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        return dll ? reinterpret_cast<pD3DCompile>(GetProcAddress(dll, "D3DCompile")) : nullptr;
    }();
    return compile;
}

HRESULT compile(const char *entry, const char *profile, Com<ID3DBlob> &code, char *err,
                int errlen) {
    pD3DCompile d3d_compile = load_compiler();
    if (!d3d_compile) {
        md3_error(err, errlen, "d3dcompiler_47.dll not available", E_NOINTERFACE);
        return E_NOINTERFACE;
    }
    Com<ID3DBlob> log;
    HRESULT hr = d3d_compile(SHADER, sizeof(SHADER) - 1, nullptr, nullptr, nullptr, entry, profile,
                             0, 0, code.put(), log.put());
    if (FAILED(hr) && err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "pointer shader %s: %.*s", entry,
                      log ? static_cast<int>(log->GetBufferSize()) : 0,
                      log ? static_cast<const char *>(log->GetBufferPointer()) : "");
    }
    return hr;
}

HRESULT view_of(ID3D11Device *device, const uint8_t *pixels, UINT width, UINT height,
                Com<ID3D11ShaderResourceView> &view) {
    Com<ID3D11Texture2D> texture;
    HRESULT hr = md3_create_bgra(device, width, height, pixels, width * 4, texture);
    if (FAILED(hr)) {
        return hr;
    }
    return device->CreateShaderResourceView(texture.get(), nullptr, view.put());
}

} // namespace

HRESULT PointerPainter::open(ID3D11Device *device, char *err, int errlen) {
    device_.share(device);
    device->GetImmediateContext(context_.put());
    Com<ID3DBlob> code;
    HRESULT hr = compile("vs_main", "vs_4_0", code, err, errlen);
    if (FAILED(hr)) {
        return hr;
    }
    hr = device->CreateVertexShader(code->GetBufferPointer(), code->GetBufferSize(), nullptr,
                                    vs_.put());
    if (SUCCEEDED(hr)) {
        hr = compile("ps_main", "ps_4_0", code, err, errlen);
        if (FAILED(hr)) {
            return hr;
        }
        hr = device->CreatePixelShader(code->GetBufferPointer(), code->GetBufferSize(), nullptr,
                                       ps_.put());
    }
    if (SUCCEEDED(hr)) {
        D3D11_BUFFER_DESC bd{};
        bd.ByteWidth = sizeof(Constants);
        bd.Usage = D3D11_USAGE_DEFAULT;
        bd.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
        hr = device->CreateBuffer(&bd, nullptr, constants_.put());
    }
    if (SUCCEEDED(hr)) {
        D3D11_RASTERIZER_DESC rd{};
        rd.FillMode = D3D11_FILL_SOLID;
        rd.CullMode = D3D11_CULL_NONE;
        rd.DepthClipEnable = TRUE;
        rd.ScissorEnable = TRUE;
        hr = device->CreateRasterizerState(&rd, scissor_.put());
    }
    if (FAILED(hr)) {
        md3_error(err, errlen, "pointer drawing setup failed", hr);
    }
    return hr;
}

HRESULT PointerPainter::set_image(const uint8_t *over, const uint8_t *invert, UINT width,
                                  UINT height) {
    over_.reset();
    invert_.reset();
    width_ = height_ = 0;
    HRESULT hr = view_of(device_.get(), over, width, height, over_);
    // An unbound texture reads as zero, which inverts nothing.
    if (SUCCEEDED(hr) && invert) {
        hr = view_of(device_.get(), invert, width, height, invert_);
    }
    if (FAILED(hr)) {
        over_.reset();
        return hr;
    }
    width_ = width;
    height_ = height;
    return S_OK;
}

HRESULT PointerPainter::draw(ID3D11Texture2D *target, ID3D11Texture2D *desktop,
                             DXGI_MODE_ROTATION rotation, const MdpPlace &pointer) {
    D3D11_TEXTURE2D_DESC td{};
    target->GetDesc(&td);
    const LONG w = static_cast<LONG>(td.Width);
    const LONG h = static_cast<LONG>(td.Height);

    D3D11_RECT area{0, 0, w, h};
    const bool turned = rotation == DXGI_MODE_ROTATION_ROTATE90 ||
                        rotation == DXGI_MODE_ROTATION_ROTATE180 ||
                        rotation == DXGI_MODE_ROTATION_ROTATE270;
    const bool draw_pointer = pointer.visible && over_;
    ContextLock lock(context_.get());
    if (!turned) {
        context_->CopyResource(target, desktop);
        if (!draw_pointer) {
            return S_OK;
        }
        area.left = std::max<LONG>(pointer.x, 0);
        area.top = std::max<LONG>(pointer.y, 0);
        area.right = std::min<LONG>(pointer.x + static_cast<LONG>(width_), w);
        area.bottom = std::min<LONG>(pointer.y + static_cast<LONG>(height_), h);
        if (area.left >= area.right || area.top >= area.bottom) {
            return S_OK;
        }
    }

    Com<ID3D11RenderTargetView> rtv;
    HRESULT hr = device_->CreateRenderTargetView(target, nullptr, rtv.put());
    if (FAILED(hr)) {
        return hr;
    }
    Com<ID3D11ShaderResourceView> srv;
    hr = device_->CreateShaderResourceView(desktop, nullptr, srv.put());
    if (FAILED(hr)) {
        return hr;
    }
    Constants c{};
    if (draw_pointer) {
        c.pointer[0] = pointer.x;
        c.pointer[1] = pointer.y;
        c.pointer[2] = static_cast<INT>(width_);
        c.pointer[3] = static_cast<INT>(height_);
    }
    c.screen[0] = w;
    c.screen[1] = h;
    c.screen[2] = static_cast<INT>(rotation);
    context_->UpdateSubresource(constants_.get(), 0, nullptr, &c, 0, 0);

    const D3D11_VIEWPORT viewport{0.0f, 0.0f, static_cast<float>(w), static_cast<float>(h),
                                  0.0f, 1.0f};
    ID3D11ShaderResourceView *views[3] = {srv.get(), over_.get(), invert_.get()};
    ID3D11RenderTargetView *targets[1] = {rtv.get()};
    ID3D11Buffer *buffers[1] = {constants_.get()};
    context_->OMSetRenderTargets(1, targets, nullptr);
    context_->OMSetBlendState(nullptr, nullptr, 0xFFFFFFFF);
    context_->OMSetDepthStencilState(nullptr, 0);
    context_->RSSetState(scissor_.get());
    context_->RSSetViewports(1, &viewport);
    context_->RSSetScissorRects(1, &area);
    context_->IASetInputLayout(nullptr);
    context_->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    context_->VSSetShader(vs_.get(), nullptr, 0);
    context_->PSSetShader(ps_.get(), nullptr, 0);
    context_->PSSetConstantBuffers(0, 1, buffers);
    context_->PSSetShaderResources(0, 3, views);
    context_->Draw(3, 0);
    // The context keeps references to whatever is bound, which would pin pool textures.
    ID3D11ShaderResourceView *none[3] = {nullptr, nullptr, nullptr};
    ID3D11RenderTargetView *no_target[1] = {nullptr};
    context_->PSSetShaderResources(0, 3, none);
    context_->OMSetRenderTargets(1, no_target, nullptr);
    return S_OK;
}
