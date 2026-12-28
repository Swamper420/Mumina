# 0020. Cancel echo with AEC3 in the client

Accepted after v9.1.

## Context

When someone listens through speakers, their microphone picks up everyone else and sends it back. Noise cancellation doesn't help, because the echo is speech. The web client gets echo cancellation from the browser. The desktop and Android clients had none.

`cpal` can't ask Android or Windows for the system's own canceller. The C++ `webrtc-audio-processing` library would have to be cross-compiled for Windows and Android.

## Decision

Use `sonora`, a pure-Rust port of WebRTC's audio processing under BSD-3-Clause, and only its AEC3 canceller. It needs Rust 1.91.

- It runs on the capture thread, before gain, noise cancellation and the voice gate, so echo opens no gate.
- The reference is copied in the output callbacks of every stream in the process, not taken from the voice mixer. Streams queue different amounts of audio, and only at the callback do they share one echo path.
- It is on by default on Android, where people use the loudspeaker, and off by default elsewhere.

## Consequences

- The canceller delays the microphone by about 9 ms even when there is no echo. That is why it isn't on for everyone.
- It costs about 1.2 % of one desktop CPU core.
- In simulation the echo drops by more than 30 dB at speaker-to-microphone delays from 10 to 300 ms. When both sides talk at once, your voice loses 1 to 3 dB, or up to 7 dB for the first seconds if the echo is as loud as you are.
- Sound from other programs isn't cancelled.
- Dev builds compile the `sonora` crates with optimization. Without it they can't keep up with live audio.
