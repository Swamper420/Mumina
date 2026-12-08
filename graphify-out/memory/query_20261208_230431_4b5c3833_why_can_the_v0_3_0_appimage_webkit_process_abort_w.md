---
type: "query"
date: "2026-12-08T23:04:31.373967+00:00"
question: "Why can the v0.3.0 AppImage WebKit process abort when closing on Wayland?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["apps/desktop/src-tauri/src/main.rs", "docs/DEPLOYMENT.md"]
---

# Q: Why can the v0.3.0 AppImage WebKit process abort when closing on Wayland?

## Answer

On Arch KDE Wayland with Mesa 26.3.1, the bundled `WebKitWebProcess` reports `free(): corrupted unsorted chunks` while glibc deallocates thread-local state during Mesa teardown. The v0.3.0 AppImage reproduced the abort on all three default closes with a fresh profile. With `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1`, two closes were clean and the bundled WebKit still rendered and read back a WebGL2 pixel. XWayland also reproduced the abort and closed cleanly in both tests with the same setting. The stack shows where corruption was detected. Apply the default to AppImages in a Wayland session and honor explicit values for `WEBKIT_DMABUF_RENDERER_FORCE_SHM`.

## Outcome

- Signal: useful

## Source Nodes

- apps/desktop/src-tauri/src/main.rs
- docs/DEPLOYMENT.md
