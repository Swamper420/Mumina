// Draws the mouse pointer into a desktop picture on the GPU. Windows only.
#pragma once

#include "mumina_d3d11.h"

// Where the pointer goes, in the upright picture. Its size is that of the current image.
struct MdpPlace {
    bool visible;
    int x;
    int y;
};

class PointerPainter {
  public:
    HRESULT open(ID3D11Device *device, char *err, int errlen);

    // A new pointer image: premultiplied BGRA `over` and an optional `invert` plane (BGRA, null
    // if nothing inverts), both `width` * 4 bytes a row.
    HRESULT set_image(const uint8_t *over, const uint8_t *invert, UINT width, UINT height);

    // Writes `desktop` (as the display scans it out, `rotation` as DXGI reports it) upright into
    // `target`, with the pointer on top. Both must be BGRA textures of matching size.
    HRESULT draw(ID3D11Texture2D *target, ID3D11Texture2D *desktop, DXGI_MODE_ROTATION rotation,
                 const MdpPlace &pointer);

  private:
    Com<ID3D11Device> device_;
    Com<ID3D11DeviceContext> context_;
    Com<ID3D11VertexShader> vs_;
    Com<ID3D11PixelShader> ps_;
    Com<ID3D11Buffer> constants_;
    Com<ID3D11RasterizerState> scissor_;
    Com<ID3D11ShaderResourceView> over_;
    Com<ID3D11ShaderResourceView> invert_;
    UINT width_ = 0;
    UINT height_ = 0;
};
