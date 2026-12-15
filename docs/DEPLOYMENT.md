# Mumina Self-Hosting & Packaging Guide

Mumina is designed to run on a single modest Linux host (even a 1-vCPU VPS or home mini-PC) with **one UDP port (`7474/udp`)** and zero external database services.

---

## 1. Installing `mumina-server` (Linux `x86_64` / `aarch64`)

### 1.1 From a release (recommended, updates itself)

Download `mumina-server-linux-x86_64.tar.gz` (or `-aarch64` on ARM64; check `uname -m`) from the
[latest release](https://github.com/Swamper420/Mumina/releases/latest) and unpack it to `/opt`:

```bash
sudo tar -C /opt -xzf mumina-server-linux-x86_64.tar.gz     # creates /opt/mumina-server/
sudo ln -sf /opt/mumina-server/mumina-server /usr/local/bin/mumina-server
```

The bundle also contains `mumina-update`, which keeps the server current (§4.1).

### 1.2 From source

Ensure Rust (`>= 1.90`) and a C toolchain (`build-essential` / `pkg-config`) are installed:

```bash
cargo build --release -p mumina-server
sudo install -D -m 0755 target/release/mumina-server /opt/mumina-server/mumina-server
sudo ln -sf /opt/mumina-server/mumina-server /usr/local/bin/mumina-server
```

A source build has no `VERSION` file. If you also enable automatic updates (§4.1), the next
release replaces it.

### 1.3 Video thumbnails

Install the `ffmpeg` package on the server to enable video previews in chat and Shared Files.
The server runs the `ffmpeg` executable from its `PATH`. On Debian or Ubuntu, install it with
`sudo apt install ffmpeg`. Restart `mumina-server` after installation. The Docker image built
from this repository already includes FFmpeg.

Previews are generated when requested for supported video attachments up to 32 MiB, including
videos uploaded before this feature. When a preview is unavailable, the attachment card still
offers playback and download.

---

## 2. First-Run Initialization & Invite URI

Create a dedicated system user and initialize `/var/lib/mumina`:

```bash
sudo useradd --system --home-dir /var/lib/mumina --create-home --shell /usr/sbin/nologin mumina
sudo -u mumina mumina-server init \
  --data-dir /var/lib/mumina \
  --password "your-shared-group-password" \
  --san your.domain.or.ip
```

This creates:
- `/var/lib/mumina/mumina-server.toml` (server config with Argon2id password hash)
- `/var/lib/mumina/storage.key` (256-bit AEAD master key, `0600`)
- `/var/lib/mumina/server.crt.der` & `/var/lib/mumina/server.key.der` (self-signed TLS 1.3 cert/key, `0600`)
- `/var/lib/mumina/media/` (encrypted media blob directory)

`init` prints the server's **TOFU SHA-256 fingerprint**, e.g.:
```text
Server TOFU fingerprint: sha256:<64-hex-chars>
```

Share the invite URI with your trusted group:
```text
mumina://<your-host-or-ip>:7474#sha256:<64-hex-chars>
```
Clients pasting this URI into **Connect... → Paste Invite URI** automatically verify and pin the server certificate on first connect.

See [`deploy/mumina-server.toml.example`](../deploy/mumina-server.toml.example) for all configuration options (`max_users`, `max_upload_bytes`, `max_media_storage_bytes`, `admin_pubkeys`, and optional `tls_cert_path` / `tls_key_path`).

---

## 3. Firewall Configuration (Single Port: `7474/udp`)

Mumina uses QUIC over UDP exclusively on a single port (`7474/udp` by default).

- **UFW (Ubuntu/Debian):**
  ```bash
  sudo ufw allow 7474/udp
  ```
- **firewalld (Fedora/RHEL):**
  ```bash
  sudo firewall-cmd --permanent --add-port=7474/udp
  sudo firewall-cmd --reload
  ```
- **nftables:**
  ```nft
  udp dport 7474 accept
  ```

---

## 4. Running with systemd

Install the hardened unit from [`deploy/mumina-server.service`](../deploy/mumina-server.service)
(it runs `/opt/mumina-server/mumina-server`):

```bash
sudo cp deploy/mumina-server.service /etc/systemd/system/mumina-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now mumina-server
sudo systemctl status mumina-server
```

View logs:
```bash
sudo journalctl -u mumina-server -f
```

### 4.1 Automatic updates (on by default)

`mumina-update` installs new releases of the server and the bots on its own. Enable it as part of
every install:

```bash
sudo ln -sf /opt/mumina-server/mumina-update /usr/local/bin/mumina-update   # bot-only host: /opt/mumina-bot/mumina-update
sudo cp /opt/mumina-server/deploy/mumina-update.service /opt/mumina-server/deploy/mumina-update.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now mumina-update.timer
```

- **What it does.** Every 15 minutes it checks the latest GitHub release (pre-releases are
  skipped). For each bundle installed in `/opt/mumina-server` or `/opt/mumina-bot`, it:
  1. downloads the tarball for this machine's architecture;
  2. verifies its Minisign signature against the release key built into `mumina-update`;
  3. unpacks it next to the old one (`/opt/mumina-server-releases/<version>/`);
  4. switches `/opt/mumina-server` to the new release and restarts the services that were running.
- **Updates install right away.** People in voice are dropped for a few seconds while the server
  restarts. Desktop clients reconnect on their own. After a protocol change, they show an
  **Update & Restart** banner instead.
- **Rollback.** If a restarted service stops or restarts within 10 seconds, the previous release
  is switched back in and restarted, and that version is skipped from then on. The previous
  release is always kept on disk.
- **Bots follow the server.** When a bot finds that the server speaks a newer protocol, it exits
  with status 75. Its unit then starts `mumina-update.service` immediately.
- **Manual use.** `sudo mumina-update --check` reports what would change, `sudo systemctl start
  mumina-update.service` updates now, and `journalctl -u mumina-update` shows what happened.
  `--force` retries a version that was rolled back.
- **Turning it off.** `sudo systemctl disable --now mumina-update.timer`. Bots can still start
  `mumina-update.service` after a protocol change; delete or mask the service to stop that too.
- **Other layouts.** `--server-dir`, `--bot-dir`, `--server-units` and `--bot-units` (add them to
  `ExecStart=` in the service) point it at other paths and units.

Bundles from before auto-updates (up to `v0.5.0`) and source builds have no `VERSION` file. They
count as out of date and are replaced by the latest release on the first run. Docker deployments are not covered: pull a new
image instead.

---

## 5. Backups & Restores

All persistent state lives inside `/var/lib/mumina`. Stop the service (or snapshot cleanly with `sqlite3 /var/lib/mumina/mumina.db ".backup ..."`) before copying:
- `mumina-server.toml`
- `storage.key` (**critical:** required to decrypt messages and media blobs)
- `server.crt.der` & `server.key.der` (**critical:** preserves client TOFU pins)
- `mumina.db` (plus `-wal`/`-shm` if live)
- `media/`

Keep `storage.key` and `server.key.der` mode `0600` owned by `mumina:mumina`.

---

## 6. Optional Docker Deployment

Build and initialize using [`deploy/Dockerfile`](../deploy/Dockerfile):

```bash
docker build -f deploy/Dockerfile -t mumina-server:latest .
docker volume create mumina-data
docker run --rm -v mumina-data:/var/lib/mumina mumina-server:latest \
  init --data-dir /var/lib/mumina --password "your-shared-group-password"
docker run -d --name mumina-server --restart unless-stopped \
  -p 7474:7474/udp -v mumina-data:/var/lib/mumina mumina-server:latest
```

---

## 6.1 Bots & Watch Parties (optional)

- **Allowed by default.** The server accepts bots unless `allow_bots = false` is set in
  `mumina-server.toml`. Bots count towards `max_users`.
- **Party file size.** Watch parties play stored attachments and library files (default limits:
  `max_upload_bytes = 5 GiB`, `max_media_storage_bytes = 100 GiB` deduplicated by SHA-256). Raise
  these in `mumina-server.toml` if your group needs even larger files or storage.
- **Running the party bot.** Extract `mumina-bot-linux-x86_64.tar.gz` (or
  `mumina-bot-linux-aarch64.tar.gz` on ARM64) to `/opt` (it creates `/opt/mumina-bot/`). Put
  `MUMINA_BOT_PASSWORD=...` in `/etc/mumina-bot.env`, set the invite URI in
  [`deploy/mumina-bot.service`](../deploy/mumina-bot.service), then enable it with systemd.
- **Bot updates.** The `mumina-update` timer from §4.1 also updates `/opt/mumina-bot` (on a
  bot-only host, link `/usr/local/bin/mumina-update` to `/opt/mumina-bot/mumina-update`).
- **More.** See [BOTS.md](BOTS.md) for commands, options and the Rust SDK.

---

## 7. Building Desktop Client Installers

The desktop client is a native [Slint](https://slint.dev) application (`apps/desktop`), built with
plain Cargo. No Node.js or WebView is involved.

```bash
cargo build --release -p mumina-desktop
```

The client looks for bundled resources (`libonnxruntime.so.1` / `onnxruntime.dll`, `models/`,
`ffmpeg/`) next to the executable and, on Linux, in `<exe>/../lib/Mumina`. Without them it still
runs: it downloads the DPDFNet model on demand and uses a system FFmpeg if one is installed.

- **Linux (`.AppImage`, the only Linux client package):**
  Requires ALSA, Opus, D-Bus, fontconfig and xkbcommon build prerequisites (`libasound2-dev`,
  `libopus-dev`, `libdbus-1-dev`, `libfontconfig1-dev`, `libfreetype-dev`, `libxkbcommon-dev`,
  `cmake`). Package with `patchelf` and [`appimagetool`](https://github.com/AppImage/appimagetool):
  ```bash
  APPIMAGE_RUNTIME=/path/to/runtime-x86_64 \
    apps/desktop/packaging/linux/build-appimage.sh \
    target/release/mumina-desktop <resources-dir> 0.5.0 dist
  ```
  `<resources-dir>` becomes `usr/lib/Mumina` inside the AppImage. The script ships `libopus`
  beside the binary and points its RPATH at it.

- **Windows (NSIS `.exe`, per-user install, no admin rights):**
  Requires MSVC Build Tools, CMake and [NSIS](https://nsis.sourceforge.io). Copy
  `target\release\mumina-desktop.exe` to `<staging>\Mumina.exe`, add the resources, then:
  ```powershell
  makensis /DVERSION=0.5.0 /DVERSION_NUM=0.5.0 /DSRCDIR=<staging> `
    /DOUTFILE=Mumina_0.5.0_x64-setup.exe apps\desktop\packaging\windows\installer.nsi
  ```
  The installer uses the same folder, shortcuts and uninstall entry as the earlier Tauri-based
  builds, so it upgrades them in place. `/S /UPDATE` installs silently and restarts Mumina; this
  is how the in-app updater runs it.

`.github/workflows/release.yml` does all of this on tags, signs the AppImage and installer, and
publishes `latest.json` for the in-app updater (**Settings → General**).

### 7.0 Android (`.apk`)

The Android app (`apps/android`, arm64 phones with Android 8 or newer) is the same Slint client
in a `NativeActivity`. It is built without Gradle; see `docs/adr/0013-android-client.md`.

Requirements: the Rust target (`rustup target add aarch64-linux-android`), a JDK (17 or newer),
and from the Android SDK (`ANDROID_HOME`): `platforms;android-35`, `build-tools;35.0.0` and
**NDK r30** (`ndk;30.0.16248370`; older NDKs lack a libc++ symbol Slint's prebuilt Skia needs),
plus `cmake` for the bundled static Opus.

```bash
# Optional extras, each in a folder per ABI:
apps/android/build-ffmpeg.sh arm64-v8a ffmpeg-android   # LGPL FFmpeg 9.1: H.264 shares, playback
export MUMINA_ANDROID_FFMPEG=$PWD/ffmpeg-android
export MUMINA_ANDROID_LIBS=/path/to/libs          # <abi>/libonnxruntime.so (onnxruntime-android AAR)
export MUMINA_ANDROID_ASSETS=/path/to/assets      # models/dpdfnet2_48khz_hr.onnx
# Release signing (without these a debug key in ~/.android is used):
export ANDROID_KEYSTORE=~/.android/mumina-release.jks ANDROID_KEYSTORE_PASS=...
apps/android/build-apk.sh --abi arm64-v8a --out dist
```

Install with `adb install -r dist/Mumina_<version>_android.apk`, or open the file on the phone.
Every release must be signed with **the same keystore**: Android installs an update only when the
signing key matches, so a lost keystore means users have to uninstall first. Keep a backup of it
outside the repository. Release CI publishes an APK only when the keystore is in its secrets
(`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`); it then also signs it for the in-app
updater. Without them, attach a locally built and signed APK to the GitHub release.

On the phone, Mumina asks for the microphone and notification permissions. While connected it
shows an ongoing notification: that foreground service keeps voice working with the screen off.
Swiping Mumina away from the recent apps disconnects it.

### 7.1 H.264 Screen Sharing (FFmpeg)

Gameplay screen sharing uses hardware H.264 through FFmpeg. FFmpeg is **loaded at runtime, never
linked**, and the build needs only its headers:

- **Development:** install FFmpeg development headers (`libavcodec-dev libavutil-dev libswscale-dev`
  on Debian/Ubuntu, `ffmpeg` on Arch). `build.rs` finds them via `pkg-config`. Without them the
  client builds with JPEG-only screen sharing (it prints a cargo warning).
- **Release builds:** set `MUMINA_FFMPEG_DIR` to an extracted FFmpeg shared build (with `include/`,
  `lib/` or `bin/`) and set `MUMINA_REQUIRE_FFMPEG=1` so a missing FFmpeg fails the build. CI uses a
  SHA-256-pinned **LGPL** BtbN build (see `.github/workflows/release.yml`). It bundles
  `avcodec`/`avutil`/`swscale`/`swresample` into the installer's `ffmpeg/` resource directory.
- **Runtime override:** `MUMINA_FFMPEG_LIB_DIR=/path/to/libs` makes the client load a different
  FFmpeg build. It must have the same major version as the headers it was built against.
  **Settings → Screen Share → Probe H.264 Encoders** (Advanced Mode) shows which encoders work on a
  machine.
- **Multi-GPU Linux:** `MUMINA_VAAPI_DEVICE=/dev/dri/renderD129` selects the VA-API render node.
  VA-API is used only when `libva2`, `libva-drm2` and `libdrm2` are installed; without them the
  client uses NVENC/NVDEC or the CPU.
- **Linux GPU encode/decode** needs the VA-API driver for your GPU (`intel-media-driver` or
  `mesa-va-drivers`) or the NVIDIA driver (NVENC/NVDEC). Windows needs only the normal GPU driver.

- **Screen-share sound:** Windows 10 2004+ needs nothing extra. On Linux, sharing an app's sound
  needs the PipeWire command-line tools `pw-record`, `pw-dump` and `pw-link` (package
  `pipewire` on Arch, `pipewire-bin` on Debian/Ubuntu).

> **Protocol v4 (screen-share sound):** upgrade `mumina-server` and all clients together.

> **Protocol v2 (alpha.4):** the screen-sharing wire protocol changed. Upgrade `mumina-server` and
> all clients together; a client and server with different protocol versions refuse to connect
> with an "unsupported protocol version" error.
