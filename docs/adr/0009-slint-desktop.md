# ADR 0009 — Native Slint desktop client replaces Tauri

- **Status:** Accepted
- **Date:** 2026-12-10
- **Supersedes:** the desktop-shell parts of ADR 0001 (Tauri v2 + React UI), ADR 0002 (`mumvid://`
  WebCodecs/WebGL playback), ADR 0003 (WebGL attachment renderer) and ADR 0007 (`draw.html` window,
  TypeScript rasterizer). Wire protocol, core crates and server are unchanged.

## Context

The desktop client was a Tauri v2 shell (`apps/desktop/src-tauri`, IPC commands and events) around a
React + TypeScript + Vite UI (`apps/desktop/ui`): about 21 000 lines together, without lock files. Every feature therefore crossed
three layers: a `mumina-client-core` API, a hand-written Tauri command or event with its own DTO,
and a TypeScript consumer. Pictures crossed a custom `mumvid://` URI scheme. Recurring costs:

- **WebView differences.** WebKitGTK and WebView2 disagree on codecs (no WebCodecs H.264 on Linux,
  missing GStreamer plugins inside the AppImage), clipboard and drag-and-drop. WebKitGTK also
  crashed on close under Wayland (the `WEBKIT_DMABUF_RENDERER_FORCE_SHM` workaround), and needed
  GTK-specific code for clipboard files and the portal file picker.
- **Two toolchains.** Node/npm, `tsc` and Vite on top of Cargo, in CI and for every agent.
- **Weak typing at the boundary.** DTOs were duplicated by hand in Rust and TypeScript, and drift
  showed up only at runtime.

## Decision

1. **Slint 1.19** (`backend-winit`, `renderer-femtovg` with `renderer-software` fallback) is the
   desktop UI. The `mumina-desktop` binary in `apps/desktop` compiles `ui/*.slint` with
   `slint-build`, so the UI is type-checked by Cargo, and there is no IPC layer. The Tauri crates,
   the Node toolchain and the WebView dependencies are removed from the workspace.
2. **Still a thin view layer.** `apps/desktop/src` contains no networking, audio or crypto. It maps
   `ClientController` snapshots and events onto Slint globals (`Store`, `ConnectState`,
   `SettingsState`, `MediaState`, `PartyState`, `DrawState`) and forwards user intents. Typed Slint
   structs replace the old JSON DTOs.
3. **Threading.** A multi-thread Tokio runtime is entered on the main thread, and the Slint event
   loop runs there. `App::spawn` runs a future on the runtime and delivers its result back on the
   UI thread (`slint::spawn_local`). The controller event stream is drained by a UI-thread task;
   if it lags, the task re-reads the snapshot and resyncs the Draw & Guess window. Video and media
   pictures come from per-stream Tokio pull tasks through `tokio::sync::watch` channels
   (`SharedPixelBuffer<Rgba8Pixel>`), so the UI only ever draws the newest frame.
4. **Zero animations: our own widget kit.** Slint's std-widgets animate (scrollbars, checkboxes,
   sliders, combo boxes), which AGENTS.md §4.6 forbids. `ui/widgets*.slint` therefore implements
   the Dark Aero controls, tooltips, dialogs and a virtualized `ListView`. No `.slint` file declares
   `animate`.
5. **Native playback only.** Screen shares are decoded natively to RGBA (FFmpeg hwaccel when
   available); JPEG-tile streams are composited in Rust (`pixels::JpegCompositor`). Attachments use
   the existing native `MediaPlayerHub`. The `mumvid://` scheme, WebCodecs path and WebView
   `<video>` fallback are gone.
6. **Draw & Guess rasterizer ported to Rust** (now `mumina-draw::surface`). It is the same algorithm as the
   TypeScript one (union-of-coverage capsules, anti-aliased flood fill, checkpointed undo), kept
   IEEE-exact so every client renders identical pixels. The game runs in a second Slint window,
   `DrawWindow`.
7. **Window chrome.** The frameless window, custom title bar and edge/corner resize handles use
   winit (`drag_window`, `drag_resize_window`) through `slint::winit_030`. Winit window events
   provide file drops and focus loss, which releases the in-window push-to-talk fallback.
8. **Packaging without the Tauri bundler.** `cargo build --release -p mumina-desktop`, then:
   - **Linux:** `apps/desktop/packaging/linux/build-appimage.sh` (pinned `appimagetool` and type2
     runtime). Resources go in `usr/lib/Mumina`, and `libopus` ships beside the binary via
     `RPATH=$ORIGIN/../lib`.
   - **Windows:** `apps/desktop/packaging/windows/installer.nsi`, a per-user NSIS installer. It
     uses the old install folder, shortcuts and uninstall key, so it upgrades Tauri installs in
     place. `winresource` embeds the exe icon.
9. **Self-update kept, format unchanged.** `src/updater.rs` reads the same `latest.json` and
   verifies the same Minisign signatures, using `mumina_update::Verifier::release()` and the
   same key. It then swaps the running AppImage (atomic rename) or runs the installer with
   `/S /UPDATE`, which relaunches Mumina. CI still signs with `tauri signer sign`, used only as a
   Minisign tool. Installed v0.5.0 Tauri clients can therefore update straight to the Slint build.

## Consequences

- One language and one toolchain. CI drops Node from the verify job, and Windows clippy now
  covers `mumina-desktop`. The desktop crate is about 13 000 lines of Rust and `.slint`, replacing
  about 21 000 lines of Rust, TypeScript, CSS and HTML.
- No WebView runtime dependency. WebView2, WebKitGTK and GTK are no longer needed, and the
  Wayland close-crash workaround is gone.
- **On Linux, pasting files or images needs `wl-paste` (Wayland) or `xclip` (X11).** Paste goes
  through the core `read_clipboard_attachment`, because the v0.3.0 GTK clipboard reader went away
  with GTK. Text copy and paste work through Slint itself. Drag-and-drop and the portal file
  picker (`rfd` with `xdg-portal`) need no extra tools.
  *Update (after `v0.6.1-alpha.1`):* no longer true. The desktop reads files and images over its
  own Wayland connection (`apps/desktop/src/clipboard_wayland.rs`), and core reads X11 natively
  with `x11rb`. `wl-paste`/`xclip` are only a silent last resort.
- Attachment playback and H.264 viewing require FFmpeg, which every release bundle ships. Without
  it, JPEG-tile shares still work and video attachments can be downloaded.
- `ui/draw.slint` (one window component) and `mumina-draw::surface` (one rasterizer) stay somewhat
  above the ~600-line guideline because they are single cohesive units.
- AGENTS.md §4.6's CSS rules (`tokens.css`, the root `transition: none` rule) are replaced by
  `ui/theme.slint` tokens and "no `animate` in `.slint` files".
