// Windows webcam capture. Each entry point runs on one worker in the COM MTA.
#define NOMINMAX
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <string>
#include <vector>
#include <windows.h>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;

namespace {
struct Devices {
  HRESULT com = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
  HRESULT mf =
      (SUCCEEDED(com) || com == RPC_E_CHANGED_MODE) ? MFStartup(MF_VERSION)
                                                    : E_FAIL;
  IMFActivate **items = nullptr;
  UINT32 count = 0;
  Devices() {
    ComPtr<IMFAttributes> attrs;
    if (SUCCEEDED(mf) && SUCCEEDED(MFCreateAttributes(&attrs, 1)) &&
        SUCCEEDED(
            attrs->SetGUID(MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                           MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)))
      MFEnumDeviceSources(attrs.Get(), &items, &count);
  }
  ~Devices() {
    for (UINT32 i = 0; i < count; ++i)
      items[i]->Release();
    CoTaskMemFree(items);
    if (SUCCEEDED(mf))
      MFShutdown();
    if (SUCCEEDED(com))
      CoUninitialize();
  }
};
std::wstring attribute(IMFActivate *device, REFGUID key) {
  WCHAR *s = nullptr;
  UINT32 len = 0;
  if (FAILED(device->GetAllocatedString(key, &s, &len)))
    return {};
  std::wstring result(s, len);
  CoTaskMemFree(s);
  return result;
}

// One outstanding read. A timeout lets the worker notice Stop even if a driver
// stalls.
class Callback final : public IMFSourceReaderCallback {
  LONG refs = 1;

public:
  HANDLE ready = CreateEventW(nullptr, FALSE, FALSE, nullptr);
  ComPtr<IMFSample> sample;
  bool ended = false;
  ~Callback() { CloseHandle(ready); }
  ULONG STDMETHODCALLTYPE AddRef() override {
    return InterlockedIncrement(&refs);
  }
  ULONG STDMETHODCALLTYPE Release() override {
    ULONG left = InterlockedDecrement(&refs);
    if (!left)
      delete this;
    return left;
  }
  HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void **out) override {
    if (id != IID_IUnknown && id != __uuidof(IMFSourceReaderCallback)) {
      *out = nullptr;
      return E_NOINTERFACE;
    }
    *out = static_cast<IMFSourceReaderCallback *>(this);
    AddRef();
    return S_OK;
  }
  HRESULT STDMETHODCALLTYPE OnEvent(DWORD, IMFMediaEvent *) override {
    return S_OK;
  }
  HRESULT STDMETHODCALLTYPE OnFlush(DWORD) override { return S_OK; }
  HRESULT STDMETHODCALLTYPE OnReadSample(HRESULT hr, DWORD, DWORD flags,
                                         LONGLONG, IMFSample *value) override {
    ended = FAILED(hr) ||
            (flags & (MF_SOURCE_READERF_ERROR | MF_SOURCE_READERF_ENDOFSTREAM |
                      MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED));
    sample = value;
    SetEvent(ready);
    return S_OK;
  }
};

using Send = bool (*)(void *, const BYTE *, UINT32, UINT32);
void capture(IMFMediaSource *source, void *context, Send send) {
  ComPtr<Callback> cb;
  cb.Attach(new Callback);
  ComPtr<IMFAttributes> attrs;
  ComPtr<IMFSourceReader> reader;
  ComPtr<IMFMediaType> type;
  const DWORD stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM;
  if (!cb->ready || FAILED(MFCreateAttributes(&attrs, 2)) ||
      FAILED(attrs->SetUnknown(MF_SOURCE_READER_ASYNC_CALLBACK, cb.Get())) ||
      FAILED(
          attrs->SetUINT32(MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, TRUE)) ||
      FAILED(
          MFCreateSourceReaderFromMediaSource(source, attrs.Get(), &reader)) ||
      FAILED(MFCreateMediaType(&type)) ||
      FAILED(type->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video)) ||
      FAILED(type->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_RGB32)) ||
      FAILED(reader->SetCurrentMediaType(stream, nullptr, type.Get())))
    return;
  ComPtr<IMFMediaType> actual;
  UINT32 w = 0, h = 0;
  if (FAILED(reader->GetCurrentMediaType(stream, &actual)) ||
      FAILED(MFGetAttributeSize(actual.Get(), MF_MT_FRAME_SIZE, &w, &h)) ||
      !w || !h || w > 4096 || h > 4096)
    return;
  std::vector<BYTE> pixels(w * h * 4);
  while (SUCCEEDED(
      reader->ReadSample(stream, 0, nullptr, nullptr, nullptr, nullptr))) {
    DWORD status;
    while ((status = WaitForSingleObject(cb->ready, 200)) == WAIT_TIMEOUT)
      if (!send(context, nullptr, 0, 0))
        return;
    if (status != WAIT_OBJECT_0 || cb->ended)
      return;
    if (!cb->sample) {
      if (!send(context, nullptr, 0, 0))
        return;
      continue;
    }
    ComPtr<IMFMediaBuffer> buffer;
    if (FAILED(cb->sample->ConvertToContiguousBuffer(&buffer)))
      return;
    cb->sample.Reset();
    ComPtr<IMF2DBuffer> image;
    if (SUCCEEDED(buffer.As(&image))) {
      BYTE *row = nullptr;
      LONG stride = 0;
      if (FAILED(image->Lock2D(&row, &stride)))
        return;
      for (UINT32 y = 0; y < h; ++y)
        memcpy(pixels.data() + y * w * 4,
               row + static_cast<ptrdiff_t>(y) * stride, w * 4);
      image->Unlock2D();
    } else {
      // RGB32 DIBs default to bottom-up when no stride is advertised.
      LONG stride = static_cast<LONG>(
          MFGetAttributeUINT32(actual.Get(), MF_MT_DEFAULT_STRIDE, 0 - w * 4));
      DWORD length = 0;
      BYTE *data = nullptr;
      if (FAILED(buffer->Lock(&data, nullptr, &length)))
        return;
      UINT64 pitch = std::abs(static_cast<long long>(stride));
      bool valid = pitch >= w * 4 && pitch * h <= length;
      if (valid)
        for (UINT32 y = 0; y < h; ++y)
          memcpy(pixels.data() + y * w * 4,
                 data + (stride < 0 ? h - 1 - y : y) * pitch, w * 4);
      buffer->Unlock();
      if (!valid)
        return;
    }
    if (!send(context, pixels.data(), w, h))
      return;
  }
}
} // namespace
extern "C" void mum_camera_list(void *ctx,
                                void (*add)(void *, const WCHAR *, UINT32,
                                            const WCHAR *, UINT32)) {
  Devices devices;
  for (UINT32 i = 0; i < devices.count; ++i) {
    auto id =
        attribute(devices.items[i],
                  MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK);
    auto name =
        attribute(devices.items[i], MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME);
    if (!id.empty())
      add(ctx, id.data(), static_cast<UINT32>(id.size()), name.data(),
          static_cast<UINT32>(name.size()));
  }
}
extern "C" void mum_camera_run(const WCHAR *id, void *ctx, Send send) {
  Devices devices;
  for (UINT32 i = 0; i < devices.count; ++i) {
    auto device = devices.items[i];
    if (attribute(device,
                  MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK) !=
        id)
      continue;
    ComPtr<IMFMediaSource> source;
    if (SUCCEEDED(device->ActivateObject(IID_PPV_ARGS(&source)))) {
      capture(source.Get(), ctx, send);
      device->ShutdownObject();
    }
    return;
  }
}
