# Mumina Self-Hosting & Packaging Guide

Mumina is designed to run on a single modest Linux host (even a 1-vCPU VPS or home mini-PC) with **one UDP port (`7474/udp`)** and zero external database services.

---

## 1. Building `mumina-server` (Linux `x86_64` / `aarch64`)

Ensure Rust (`>= 1.90`) and a C toolchain (`build-essential` / `pkg-config`) are installed:

```bash
cargo build --release -p mumina-server
sudo install -m 0755 target/release/mumina-server /usr/local/bin/mumina-server
```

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

Install the hardened unit from [`deploy/mumina-server.service`](../deploy/mumina-server.service):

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
- **Party file size.** Watch parties play chat attachments, so raise `max_upload_bytes` (and
  `max_media_storage_bytes`) if people or bots should share full-length films.
- **Running the party bot.** Extract `mumina-bot-linux-x86_64.tar.gz` (or
  `mumina-bot-linux-aarch64.tar.gz` on ARM64) to `/opt/mumina-bot`. Put `MUMINA_BOT_PASSWORD=...`
  in `/etc/mumina-bot.env`, set the invite URI in
  [`deploy/mumina-bot.service`](../deploy/mumina-bot.service), then enable it with systemd.
- **More.** See [BOTS.md](BOTS.md) for commands, options and the Rust SDK.

---

## 7. Building Desktop Client Installers

Install frontend dependencies once:
```bash
npm --prefix apps/desktop/ui ci
```

- **Linux (`.AppImage`, the only Linux client package):**
  Requires WebKitGTK 4.1, ALSA, and Opus build prerequisites (`libwebkit2gtk-4.1-dev`, `libasound2-dev`, `libssl-dev`, `libopus-dev`, `cmake`).
  ```bash
  cargo tauri build
  ```
  Output lands under `target/release/bundle/appimage/`.
  Use WebKit's shared-memory buffer transport if the v0.3.0 AppImage reports a
  `WebKitWebProcess` crash when closing on Wayland.
  ```bash
  WEBKIT_DMABUF_RENDERER_FORCE_SHM=1 ./Mumina_0.3.0_amd64.AppImage
  ```

- **Windows (NSIS `.exe`, per-user install, no admin rights):**
  Requires MSVC Build Tools, WebView2 (pre-installed on Windows 10/11), and CMake.
  ```powershell
  cargo tauri build
  ```
  Output lands under `target\release\bundle\nsis\`.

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
