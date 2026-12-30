# ADR 0013 — Android client

## Context

Mumina had native clients for Linux and Windows only. People wanted to stay in voice and read
chat from a phone. The client is already split into a headless core (`mumina-client-core`) and a
thin Slint view layer (`apps/desktop`), and Slint, `cpal` (AAudio/Oboe), `quinn`, `audiopus`,
`ort` and the FFmpeg shim all build for Android. A second UI stack (Kotlin, Flutter, a WebView)
would duplicate every view and break the "one view layer" rule in `AGENTS.md`.

## Decision

Ship the same Slint client as an Android app.

- **One view layer.** `mumina-desktop` is now a library (`mumina_desktop::run`, plus
  `run_android` on Android) with a thin `main.rs`. The new `apps/android` crate is only a
  `cdylib` exporting `android_main`; on other targets it is empty.
- **Per-target Slint backends.** The workspace `slint` dependency no longer picks a backend:
  `apps/desktop` adds `backend-winit` + `unstable-winit-030` on desktop targets and
  `backend-android-activity-06` on Android. Winit-only code (frameless window moves/resizes,
  user attention, Wayland clipboard) is behind `cfg(not(target_os = "android"))`; the Android
  equivalents live in `apps/desktop/src/android/`.
- **No Gradle.** `apps/android/build-apk.sh` builds the `.so` with the NDK clang (r30 or newer:
  Slint's prebuilt Skia needs a libc++ symbol older NDKs lack; libc++ is linked statically), a
  static Opus 1.5.2 (so `audiopus_sys` never picks up the host's libopus), compiles a
  small Java `NativeActivity` subclass (`MuminaActivity`) with `javac` + `d8`, links the manifest
  and icons with `aapt2`, page-aligns uncompressed native libraries (16 KiB, for Android 15
  devices), and signs with `apksigner`. The Java side only does what needs the Android framework:
  runtime permissions, the Storage Access Framework picker (picked documents are copied into the
  app cache, so core still sees plain paths), opening links/files (through a read-only
  `MuminaFileProvider`), notifications, `mumina://` invite links and *Share to Mumina*, the
  update installer, and `MuminaVoiceService`.
- **Back and the activity lifecycle.** Slint finishes the activity when no focused element takes
  the Back key, which happens whenever nothing has focus. `MuminaActivity` therefore registers its
  own back callback (above Slint's) and forwards Back to `AppWindow.handle-back()`, which closes
  the top-most menu, dialog, viewer or page, then goes from chat to the channel list, then sends
  the app to the background. When the activity is destroyed anyway (swiped away from the recent
  apps), Slint's event loop ends, the client disconnects cleanly and the process exits: the voice
  service would otherwise keep a process in which a new activity cannot start a second UI.
- **Staying connected in the background.** While connected, `MuminaVoiceService` runs as a
  foreground service (`microphone|mediaPlayback`) with an ongoing notification naming the server
  and voice channel, plus a partial wake lock and a low-latency Wi-Fi lock. Android would
  otherwise cut the microphone and let the QUIC keepalives stall when the screen turns off.
- **Storage.** `android::init` points `HOME`/`XDG_*` at the app's private storage before any
  thread starts, so `directories` (core's config, identity, cache) works unchanged. Downloads and
  Draw & Guess pictures go to the public `Download/Mumina` and `Pictures/Mumina` folders through
  `user-dirs.dirs`.
- **Touch layout.** A `Theme.touch` flag (Android, or `MUMINA_TOUCH_UI=1` on the desktop for
  previewing) removes the window chrome and hover tooltips, enables interactive `Flickable` touch
  scrolling with overlay scroll indicators (disabling drag-selection on chat text so drags scroll),
  scales typography and controls modestly (~30–36 px targets), pads the window by the safe-area and
  on-screen keyboard insets, stacks `FieldRow` and `NumberRow` vertically, turns a half-second press
  on any `TipArea` into a right-click (context menus) while single-tapping peers opens peer options
  directly, and provides tap-to-toggle screen-share controls and actions on tapped messages.
  The disconnected home offers one-tap saved servers. Once connected, the bottom bar scrolls
  horizontally between Channels, Chat, Draw, Files, Music (when available) and Settings.
  Channels and Chat share a header and use one pane at a time. Music, Files and Draw & Guess
  stay in the same activity. Voice controls remain above the bar across views, with *Hold to talk*
  in push-to-talk mode. An explicit touch can transmit while Settings is open. Keyboard hotkeys
  retain the dialog guard. Back closes the current overlay or page before returning from Chat
  to Channels and finally sending the app to the background without disconnecting.
- **Fullscreen video.** Screen shares and the chat, Files and watch party players can fill the
  phone (`FullVideo` in `full_video.slint`). The dock, the other shares and the system bars are
  hidden and the screen stays on. A tap brings up the playback controls with mute, deafen or
  *Hold to talk* for a few seconds, and Back returns to the player. A picture wider than tall turns
  the activity to `SCREEN_ORIENTATION_SENSOR_LANDSCAPE`, which also works while the rotation is
  locked. Any other picture follows the phone. Java does this in `MuminaActivity.setFullView()`.
  Slint's own fullscreen flag stays off on Android because it would drop the camera cut-out from
  the safe area.
- **TLS roots.** `reqwest` would use `rustls-platform-verifier`, which needs Java glue on
  Android. The updater and model downloads instead trust the system CA store
  (`/apex/com.android.conscrypt/cacerts`, else `/system/etc/security/cacerts`).
- **Native libraries.** ONNX Runtime comes from the official `onnxruntime-android` AAR (same
  version as desktop, SHA-256 pinned) and the lightweight 16 kHz `dpdfnet_baseline` weights (the
  Android fresh-install default) ship as APK assets, copied to private storage on first launch.
  Across all platforms, `CaptureProcessor` skips DPDFNet inference and resets its state whenever
  muted, deafened, or Push-to-Talk idle. FFmpeg 9.1 is built from the signed source tarball
  for Android (`apps/android/build-ffmpeg.sh`, LGPL only; since [ADR 0026](0026-photo-and-video-editor.md) with MediaCodec encoders); on
  Android the shim loads unversioned `lib*.so` names, still checking the major versions.
- **Updates.** `latest.json` gains `android-aarch64`. The in-app updater downloads the APK,
  verifies its Minisign signature with the release key, and hands it to the system installer
  (the user confirms; Android checks the APK signing key matches).

## Consequences

- One codebase and one set of `.slint` files serve Linux, Windows and Android. Layout changes
  for touch are gated on `Theme.touch` so the desktop look is unchanged.
- Sharing the phone's own screen or audio is not supported yet (no MediaProjection capture);
  phones watch and hear shares. They can publish a camera feed on the same video track.
  The picker lists Camera2 devices offering YUV preview and physical lenses exposed by
  logical cameras. Each selection uses its device ID and optional physical ID. Camera2
  delivers frames to an ImageReader, which packs NV21 for the video capture worker. The
  worker rotates every frame for the current display rotation, so a share stays upright when
  the phone turns. Where `CameraManager.getConcurrentCameraIds()` (Android 11+) reports a rear
  and a front camera that can stream together, the picker also offers *Rear + front cameras*:
  both feeds are composited into one picture, stacked while the phone is upright and side by
  side when it is turned, so viewers and the server see an ordinary camera share.
  Camera permission is requested on demand. The activity releases the camera on pause
  and returning to the app requires an explicit restart. Global push-to-talk hotkeys do not exist on Android; the
  on-screen button covers push-to-talk.
- The APK is signed with a release keystore held outside Git. Release CI always builds the APK
  (so Android build breakage shows up), but publishes it, Minisign-signed for the in-app updater,
  only when the keystore is in its secrets (`ANDROID_KEYSTORE_BASE64` /
  `ANDROID_KEYSTORE_PASSWORD`). Otherwise a locally signed APK is attached to the release by hand,
  and phones update by installing it (no `android-aarch64` entry in `latest.json`). Losing the
  keystore means users must uninstall to upgrade.
- Settings offers no audio device choice on Android (only *System Default*): Android routes
  voice to the headset, Bluetooth or speaker itself, cpal's Oboe host names every built-in
  device after the phone model, and probing devices through it made one JNI call per sample
  rate, channel count and format of every device.
- H.264 decoding on phones is FFmpeg's software decoder (no MediaCodec yet), fine for typical
  1080p shares on current arm64 phones.
