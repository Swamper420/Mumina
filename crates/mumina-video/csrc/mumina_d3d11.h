// Direct3D 11 helpers shared by the Windows capture, conversion and codec shims.
// Windows only. Not included by Rust.
#pragma once

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
// First, and not d3d10.h: the SDK refuses them in the other order.
#include <d3d10_1.h>
#include <d3d11.h>
#include <d3d11_1.h>
#include <dxgi1_2.h>

#include <cstddef>
#include <cstdint>

// Owns one COM reference.
template <typename T> class Com {
  public:
    Com() = default;
    Com(const Com &) = delete;
    Com &operator=(const Com &) = delete;
    ~Com() { reset(); }

    T *get() const { return p_; }
    T *operator->() const { return p_; }
    explicit operator bool() const { return p_ != nullptr; }

    void reset() {
        T *old = p_;
        p_ = nullptr;
        if (old) {
            old->Release();
        }
    }
    // Takes over a reference the caller owns.
    void attach(T *owned) {
        reset();
        p_ = owned;
    }
    // Adds a reference of its own to a borrowed pointer.
    void share(T *borrowed) {
        if (borrowed) {
            borrowed->AddRef();
        }
        attach(borrowed);
    }
    // Gives the reference away.
    T *detach() {
        T *old = p_;
        p_ = nullptr;
        return old;
    }
    // For out parameters: drops the old reference first.
    T **put() {
        reset();
        return &p_;
    }
    template <typename U> HRESULT as(Com<U> &out) const {
        return p_->QueryInterface(__uuidof(U), reinterpret_cast<void **>(out.put()));
    }

  private:
    T *p_ = nullptr;
};

// Holds the device's immediate context for a sequence of calls that must not be interleaved with
// another thread's (capture, encoder and viewer share one device).
class ContextLock {
  public:
    explicit ContextLock(ID3D11DeviceContext *context) {
        Com<ID3D11Device> device;
        context->GetDevice(device.put());
        if (SUCCEEDED(device.as(lock_))) {
            lock_->Enter();
        }
    }
    ~ContextLock() {
        if (lock_) {
            lock_->Leave();
        }
    }
    ContextLock(const ContextLock &) = delete;
    ContextLock &operator=(const ContextLock &) = delete;

  private:
    Com<ID3D10Multithread> lock_;
};

// "<what> (hr=0x........)". Always NUL-terminated.
void md3_error(char *err, int errlen, const char *what, HRESULT hr);

// A device on `adapter`, usable from several threads, with video support where the driver has it.
// A null `adapter` gives the software rasteriser (WARP), for tests.
HRESULT md3_create_device(IDXGIAdapter *adapter, Com<ID3D11Device> &device,
                          Com<ID3D11DeviceContext> &context);

// A BGRA texture shaders can read and draw to. `pixels` may be null.
HRESULT md3_create_bgra(ID3D11Device *device, UINT width, UINT height, const void *pixels,
                        UINT pitch, Com<ID3D11Texture2D> &out);
