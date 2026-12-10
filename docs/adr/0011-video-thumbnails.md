# ADR 0011 — Server-generated video thumbnails

## Decision

Generate a JPEG from the first video frame when an authenticated client requests a thumbnail
for a stored attachment. Chat and Shared Files receive the same image, including for videos
uploaded before thumbnail support. The original video is downloaded when it is opened or saved.

The additive `MediaThumbnail` QUIC stream (`0x06`) accepts an attachment ID. Its response is
`Jpeg` plus the raw image bytes, or `Unavailable`. Older servers ignore the unknown stream
kind, and clients retain the attachment card in that case.

The Linux server uses a separate `ffmpeg` process with a restricted set of input formats. A
seekable anonymous memory file passes the decrypted video to FFmpeg without writing plaintext
to a named file. Source videos are limited to 32 MiB and the process handles one job at a time.
Each job produces at most one 320×240 aspect-fit JPEG bounded to 128 KiB. Cache entries live in a
bounded memory cache, with no new persistent data or backup requirements.

This keeps voice and screen-share packet relays independent from decoding and leaves FFmpeg an
optional runtime dependency for native server installs. The server package can be built without
FFmpeg development libraries. See [the deployment guide](../DEPLOYMENT.md#13-video-thumbnails).
