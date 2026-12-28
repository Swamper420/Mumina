# 0019. Share a device-independent native session

Accepted for v9.

## Context

The bot SDK and the human client use the same authentication and QUIC streams. Building the SDK through the full client controller also pulled in audio devices, inference, hotkeys and native playback.

## Decision

`mumina-session` owns the authenticated connection, invite parsing, stream clients, transfers, party synchronization and `ClientError`. It accepts transport options and an optional function for probing attachment metadata on a blocking worker. Compressed voice frames live alongside the voice codec in `mumina-protocol`. Neither wire encoding nor the protocol version changes.

The controller and bot SDK both provide the probe from `mumina-video`. Bots also use that crate for music decoding. The SDK selects `mumina-audio` without its default `devices` feature to keep Opus available without microphone, speaker or noise suppression dependencies.

## Consequences

The controller re-exports the session APIs and accepts the existing settings-based connection calls. Audio and video errors retain their source as boxed errors. Callers that converted a device error directly into `ClientError` must wrap it at the device boundary.

Bot integration tests still use a human client for real playback. Check production dependencies with `cargo tree -p mumina-bot -e normal,build` because workspace builds can unify the device feature across packages. Check the smaller audio build with `cargo test -p mumina-audio --no-default-features`.
