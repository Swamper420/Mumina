// Scaling and colour conversion on the GPU's video processor. Windows only.
#pragma once

#include "mumina_d3d11.h"

// Turns BGRA pictures (full-range RGB) into NV12 ones (BT.709, limited range), or back, scaling
// them to the output size.
class VideoConverter {
  public:
    enum class Kind { BGRA_TO_NV12, NV12_TO_BGRA };

    // Fails if the driver cannot do it, or gets the colours of a test picture wrong.
    HRESULT open(ID3D11Device *device, Kind kind, UINT in_width, UINT in_height, UINT out_width,
                 UINT out_height, char *err, int errlen);

    bool fits(UINT in_width, UINT in_height) const {
        return processor_ && in_width_ == in_width && in_height_ == in_height;
    }

    // Converts the top left `in_width` x `in_height` of slice `in_slice` of `in`. The output
    // needs D3D11_BIND_RENDER_TARGET.
    HRESULT run(ID3D11Texture2D *in, UINT in_slice, ID3D11Texture2D *out, UINT out_slice);

  private:
    HRESULT setup(ID3D11Device *device, Kind kind, UINT in_width, UINT in_height, UINT out_width,
                  UINT out_height);

    Com<ID3D11DeviceContext> context_;
    Com<ID3D11VideoDevice> video_device_;
    Com<ID3D11VideoContext> video_context_;
    Com<ID3D11VideoProcessorEnumerator> enumerator_;
    Com<ID3D11VideoProcessor> processor_;
    UINT in_width_ = 0;
    UINT in_height_ = 0;
};
