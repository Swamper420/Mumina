// WASAPI process-loopback capture for screen-share sound (Windows 10 2004+; compiled only for
// Windows targets).
//
// Captures everything the system plays EXCEPT the given process tree (Mumina itself), so
// watchers never hear other people's voices echoed back. Uses the documented
// ActivateAudioInterfaceAsync + VAD\Process_Loopback virtual device.
//
// Exposed as a tiny C ABI consumed by `src/share_audio/windows.rs`. All calls for one capture
// happen on a single OS thread after `mlb_open` (any MTA thread; the audio client is agile).

#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <audioclient.h>
#include <mmdeviceapi.h>

#include <cstdint>
#include <cstdio>
#include <cstring>

namespace {

// Mirrors of audioclientactivationparams.h (not shipped by every SDK / MinGW). Layout is part of
// the stable Windows ABI: an enum followed by a union holding {DWORD, enum}.
enum MlbActivationType : int { MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK = 1 };
enum MlbLoopbackMode : int { MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE = 1 };
struct MlbProcessLoopbackParams {
    DWORD TargetProcessId;
    MlbLoopbackMode ProcessLoopbackMode;
};
struct MlbActivationParams {
    MlbActivationType ActivationType;
    MlbProcessLoopbackParams ProcessLoopbackParams;
};
const wchar_t *const kProcessLoopbackDevice = L"VAD\\Process_Loopback";

constexpr REFERENCE_TIME kBufferHns = 2000000; // 200 ms device buffer
constexpr DWORD kActivateTimeoutMs = 5000;

void set_err(char *err, int errlen, const char *what, HRESULT hr) {
    if (err && errlen > 0) {
        std::snprintf(err, static_cast<size_t>(errlen), "%s (hr=0x%08lX)", what,
                      static_cast<unsigned long>(hr));
    }
}

template <typename T> void safe_release(T *&p) {
    if (p) {
        p->Release();
        p = nullptr;
    }
}

// Completion handler for ActivateAudioInterfaceAsync. Must be agile (free-threaded): the
// callback arrives on a system worker thread.
class ActivateHandler final : public IActivateAudioInterfaceCompletionHandler {
  public:
    ActivateHandler() : done_(CreateEventW(nullptr, TRUE, FALSE, nullptr)) {}
    ~ActivateHandler() {
        if (done_) {
            CloseHandle(done_);
        }
    }

    HANDLE done() const { return done_; }

    STDMETHODIMP QueryInterface(REFIID riid, void **ppv) override {
        if (!ppv) {
            return E_POINTER;
        }
        // IAgileObject has no methods of its own, so the IUnknown vtable serves it.
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IAgileObject) ||
            riid == __uuidof(IActivateAudioInterfaceCompletionHandler)) {
            *ppv = static_cast<IActivateAudioInterfaceCompletionHandler *>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&refs_); }
    STDMETHODIMP_(ULONG) Release() override {
        ULONG n = InterlockedDecrement(&refs_);
        if (n == 0) {
            delete this;
        }
        return n;
    }
    STDMETHODIMP ActivateCompleted(IActivateAudioInterfaceAsyncOperation *) override {
        SetEvent(done_);
        return S_OK;
    }

  private:
    LONG refs_ = 1;
    HANDLE done_;
};

} // namespace

struct MlbCapture {
    IAudioClient *client = nullptr;
    IAudioCaptureClient *capture = nullptr;
    HANDLE ready = nullptr;
    bool float_samples = true;
};

static void mlb_free(MlbCapture *c) {
    if (!c) {
        return;
    }
    if (c->client) {
        c->client->Stop();
    }
    safe_release(c->capture);
    safe_release(c->client);
    if (c->ready) {
        CloseHandle(c->ready);
    }
    delete c;
}

static HRESULT init_client(IAudioClient *client, bool use_float) {
    WAVEFORMATEX fmt{};
    fmt.wFormatTag = use_float ? WAVE_FORMAT_IEEE_FLOAT : WAVE_FORMAT_PCM;
    fmt.nChannels = 2;
    fmt.nSamplesPerSec = 48000;
    fmt.wBitsPerSample = use_float ? 32 : 16;
    fmt.nBlockAlign = static_cast<WORD>(fmt.nChannels * fmt.wBitsPerSample / 8);
    fmt.nAvgBytesPerSec = fmt.nSamplesPerSec * fmt.nBlockAlign;
    fmt.cbSize = 0;
    const DWORD flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK |
                        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM |
                        AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    return client->Initialize(AUDCLNT_SHAREMODE_SHARED, flags, kBufferHns, 0, &fmt, nullptr);
}

extern "C" {

// Start capturing all system audio except `exclude_pid`'s process tree as 48 kHz stereo.
MlbCapture *mlb_open(uint32_t exclude_pid, char *err, int errlen) {
    HRESULT hr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    if (FAILED(hr) && hr != RPC_E_CHANGED_MODE) {
        set_err(err, errlen, "CoInitializeEx failed", hr);
        return nullptr;
    }

    MlbActivationParams params{};
    params.ActivationType = MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK;
    params.ProcessLoopbackParams.TargetProcessId = exclude_pid;
    params.ProcessLoopbackParams.ProcessLoopbackMode =
        MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE;
    PROPVARIANT activate{};
    activate.vt = VT_BLOB;
    activate.blob.cbSize = sizeof(params);
    activate.blob.pBlobData = reinterpret_cast<BYTE *>(&params);

    ActivateHandler *handler = new ActivateHandler();
    if (!handler->done()) {
        handler->Release();
        set_err(err, errlen, "CreateEvent failed", HRESULT_FROM_WIN32(GetLastError()));
        return nullptr;
    }
    IActivateAudioInterfaceAsyncOperation *op = nullptr;
    hr = ActivateAudioInterfaceAsync(kProcessLoopbackDevice, __uuidof(IAudioClient), &activate,
                                     handler, &op);
    if (FAILED(hr)) {
        handler->Release();
        set_err(err, errlen,
                "process loopback unavailable (needs Windows 10 version 2004 or newer)", hr);
        return nullptr;
    }
    const DWORD waited = WaitForSingleObject(handler->done(), kActivateTimeoutMs);
    handler->Release();
    if (waited != WAIT_OBJECT_0) {
        safe_release(op);
        set_err(err, errlen, "audio loopback activation timed out", E_FAIL);
        return nullptr;
    }
    HRESULT activate_hr = E_FAIL;
    IUnknown *unk = nullptr;
    hr = op->GetActivateResult(&activate_hr, &unk);
    safe_release(op);
    if (FAILED(hr) || FAILED(activate_hr) || !unk) {
        safe_release(unk);
        set_err(err, errlen,
                "process loopback activation failed (needs Windows 10 version 2004 or newer)",
                FAILED(hr) ? hr : activate_hr);
        return nullptr;
    }

    MlbCapture *c = new MlbCapture();
    hr = unk->QueryInterface(__uuidof(IAudioClient), reinterpret_cast<void **>(&c->client));
    safe_release(unk);
    if (FAILED(hr)) {
        set_err(err, errlen, "IAudioClient unavailable", hr);
        mlb_free(c);
        return nullptr;
    }
    hr = init_client(c->client, true);
    if (FAILED(hr)) {
        // Older builds only accept integer PCM for process loopback.
        hr = init_client(c->client, false);
        c->float_samples = false;
    }
    if (FAILED(hr)) {
        set_err(err, errlen, "IAudioClient::Initialize failed", hr);
        mlb_free(c);
        return nullptr;
    }
    c->ready = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!c->ready || FAILED(hr = c->client->SetEventHandle(c->ready))) {
        set_err(err, errlen, "SetEventHandle failed", hr);
        mlb_free(c);
        return nullptr;
    }
    hr = c->client->GetService(__uuidof(IAudioCaptureClient),
                               reinterpret_cast<void **>(&c->capture));
    if (FAILED(hr)) {
        set_err(err, errlen, "IAudioCaptureClient unavailable", hr);
        mlb_free(c);
        return nullptr;
    }
    hr = c->client->Start();
    if (FAILED(hr)) {
        set_err(err, errlen, "IAudioClient::Start failed", hr);
        mlb_free(c);
        return nullptr;
    }
    return c;
}

// Wait up to `timeout_ms` for audio, then copy every available packet that fits into `out` as
// interleaved stereo f32. Returns frames written (0 on timeout), or -1 on error.
int mlb_read(MlbCapture *c, float *out, int max_frames, int timeout_ms, char *err, int errlen) {
    static thread_local bool com_ready = false;
    if (!com_ready) {
        // Reads may come from a different MTA thread than mlb_open.
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        com_ready = true;
    }
    if (!c || !out || max_frames <= 0) {
        set_err(err, errlen, "invalid loopback read", E_INVALIDARG);
        return -1;
    }
    const DWORD waited = WaitForSingleObject(c->ready, static_cast<DWORD>(timeout_ms));
    if (waited == WAIT_TIMEOUT) {
        return 0;
    }
    if (waited != WAIT_OBJECT_0) {
        set_err(err, errlen, "waiting for loopback audio failed", E_FAIL);
        return -1;
    }

    int written = 0;
    for (;;) {
        UINT32 packet = 0;
        HRESULT hr = c->capture->GetNextPacketSize(&packet);
        if (FAILED(hr)) {
            set_err(err, errlen, "GetNextPacketSize failed", hr);
            return -1;
        }
        if (packet == 0) {
            break;
        }
        BYTE *data = nullptr;
        UINT32 frames = 0;
        DWORD flags = 0;
        hr = c->capture->GetBuffer(&data, &frames, &flags, nullptr, nullptr);
        if (FAILED(hr)) {
            set_err(err, errlen, "GetBuffer failed", hr);
            return -1;
        }
        if (static_cast<int>(frames) > max_frames - written) {
            // Leave this packet for the next call rather than dropping half of it.
            c->capture->ReleaseBuffer(0);
            break;
        }
        float *dst = out + static_cast<size_t>(written) * 2;
        const size_t samples = static_cast<size_t>(frames) * 2;
        if (flags & AUDCLNT_BUFFERFLAGS_SILENT) {
            std::memset(dst, 0, samples * sizeof(float));
        } else if (c->float_samples) {
            std::memcpy(dst, data, samples * sizeof(float));
        } else {
            const int16_t *src = reinterpret_cast<const int16_t *>(data);
            for (size_t i = 0; i < samples; ++i) {
                dst[i] = static_cast<float>(src[i]) / 32768.0f;
            }
        }
        c->capture->ReleaseBuffer(frames);
        written += static_cast<int>(frames);
    }
    return written;
}

void mlb_close(MlbCapture *c) { mlb_free(c); }

} // extern "C"
