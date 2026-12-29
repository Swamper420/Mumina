---
type: "query"
date: "2026-12-29T13:30:47.334907+00:00"
question: "What would break if live JPEG screen sharing were removed?"
contributor: "graphify"
outcome: "useful"
---

# Q: What would break if live JPEG screen sharing were removed?

## Answer

Android CameraPreview uses the shared screen-share encoder via phone_camera. apps/android/build-ffmpeg.sh disables encoders, so Android camera publishing needs a real AVC encoder before the live JPEG fallback is removed. Separately, portal_pipewire.rs and x11.rs clamp capture to 60 fps and apps/desktop/src/video.rs requests at most 1920x1080 regardless of presenter preset.

## Outcome

- Signal: useful