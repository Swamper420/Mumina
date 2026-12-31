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

Ensure Rust (`>= 1.98`) and a C toolchain (`build-essential` / `pkg-config`) are installed:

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

Previews are generated when requested for supported video attachments up to 32 MiB. When a
preview is unavailable, the attachment card still offers playback and download.

---

## 2. First Run & Invites

Create a dedicated system user and initialize `/var/lib/mumina`:

```bash
sudo useradd --system --home-dir /var/lib/mumina --create-home --shell /usr/sbin/nologin mumina
sudo -u mumina mumina-server init --data-dir /var/lib/mumina --san your.domain.or.ip
```

This creates:
- `/var/lib/mumina/mumina-server.toml` (server config)
- `/var/lib/mumina/mumina.db` (accounts, channels and messages)
- `/var/lib/mumina/storage.key` (256-bit AEAD master key, `0600`)
- `/var/lib/mumina/server.crt.der` & `/var/lib/mumina/server.key.der` (self-signed TLS 1.3 cert/key, `0600`)
- `/var/lib/mumina/media/` (encrypted media blob directory)

`init` prints the invite for the first admin. It works once, within 7 days:
```text
mumina://<your-host-or-ip>:7474?invite=<token>#sha256:<64-hex-chars>
```
Start the server (§4), put your host name or address into the link, and open or paste it in Mumina under **Connect**. You are now an admin and the server's **SuperUser**, and the link has pinned the server's certificate.

There is no server password. Invite everyone else under **Settings → Members & Invites**. Each invite works once unless you allow more uses. To use your account on a second device, choose **Settings → Account & Devices → Link New Device** and type the code there.

The same is possible on the command line, also while the server runs:

```bash
sudo -u mumina mumina-server invite create --config /var/lib/mumina/mumina-server.toml --host your.domain
sudo -u mumina mumina-server invite create --config /var/lib/mumina/mumina-server.toml --recover <username>
sudo -u mumina mumina-server account list --config /var/lib/mumina/mumina-server.toml
sudo -u mumina mumina-server account set-role --config /var/lib/mumina/mumina-server.toml <username> admin
sudo -u mumina mumina-server account set-superuser --config /var/lib/mumina/mumina-server.toml <username>
sudo -u mumina mumina-server account ban --config /var/lib/mumina/mumina-server.toml <username>
sudo -u mumina mumina-server account unban --config /var/lib/mumina/mumina-server.toml <username>
sudo -u mumina mumina-server account sign-out --config /var/lib/mumina/mumina-server.toml <username>
```

`ban` keeps somebody out until `unban`. `sign-out` removes all their devices and the invites they made, for example after a phone was stolen; let them back in with `invite create --recover`. A running server applies both within about two seconds.

`--recover` lets somebody who lost all their devices back into their account. `--role admin` or `--role bot` makes other kinds of accounts, and `--max-uses` and `--expires` change the limits. Set `public_host` in the config to leave out `--host`.

### 2.0 Running the server from the app

A SuperUser finds **Settings → Server** in the desktop and Android app. It has the server's settings, memory, storage, statistics, backups, updates, restarts, the music bot's settings and a list of current problems. Every change is written to the change log there.

- **Existing servers:** updating makes nobody a SuperUser. Give it to yourself once with `account set-superuser`, as above. `--remove` takes it away.
- Admins still do the moderation. They cannot see the Server pages or change a SuperUser's account.
- Settings are saved in `mumina-server.toml`, with your comments kept. You can still edit the file; restart the server afterwards. `listen_addr`, `data_dir` and the certificate paths can only be changed there.
- **Memory.** `[memory] total_mb` is how much RAM the server may use for things people open often: messages, files, previews and the database. The default is 128 MB. If the machine has RAM to spare, raise it under **Server → Memory**, which also shows how well each cache works. It fills up only as things are used.

To inspect storage while the server runs, use the read-only command below.

```bash
sudo -u mumina mumina-server storage --config /var/lib/mumina/mumina-server.toml
```

Available quota subtracts unique stored content and the full declared sizes of active and resumable uploads. Staging shows the encrypted bytes written so far, including authentication tags. Linux also reports free space on the media filesystem. These are separate measurements and can change during a transfer. Cancelled uploads release their reservations. Interrupted uploads remain resumable for 30 minutes and expire on the next upload attempt or restart.

Unlisted attachments have no visible chat or library link. The unlisted byte count includes only content with no listed copy. Bots and pending posts can still need those files. The command leaves them in place.

See [`deploy/mumina-server.toml.example`](../deploy/mumina-server.toml.example) for all configuration options (`max_users`, `max_upload_bytes`, `max_media_storage_bytes`, `max_screen_share_bitrate_kbps`, `allow_member_invites`, and optional `tls_cert_path` / `tls_key_path`).

### 2.1 Upgrading from v8

v8 and v9 cannot talk to each other, so update the server, all clients and all bots together. Back up `/var/lib/mumina` first (§5): a v8 server cannot be started on the data again after the upgrade.

- Everyone who used the server keeps their messages, files and chickens. The device they used is already linked, so they just connect. Usernames are made from the old nicknames, with a number where two are the same.
- A device the server has never seen needs an invite, or a code from a linked device.
- Keys in `admin_pubkeys` become admins. If that list was empty, everyone may still manage channels, but nobody can invite people in the app. Make yourself an admin with `account set-role`.
- `server_password_hash` and `admin_pubkeys` are no longer used. You can delete them from the config.

### 2.2 Games (optional)

Games are files that you add to the server yourself, in the app under **Settings → Server → Arcade**, with `mumina-server arcade add <file>`, or by putting them into the `arcade` folder of the data directory. See [the arcade](ARCADE.md). `[arcade] enabled = false` turns them all off. An older config with a `[games]` section keeps working.

Race, Draw & Guess and Pet Chickens came with Mumina up to version 10.5. After the update the arcade is empty until you add them. What they had saved is still in the database, and the games take it over.

`cargo build --release -p mumina-server --no-default-features` builds a server without the arcade.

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

**Installed with 10.6.0 or older?** Updates don't touch your copy of the unit, and the older one forbids what
the arcade needs: games fail with "failed to make memory executable: Permission denied". Allow it
once, which restarts the server:

```bash
sudo mkdir -p /etc/systemd/system/mumina-server.service.d
printf '[Service]\nMemoryDenyWriteExecute=no\n' | sudo tee /etc/systemd/system/mumina-server.service.d/arcade.conf
sudo systemctl daemon-reload
sudo systemctl restart mumina-server
```

A server without games is better off with `MemoryDenyWriteExecute=yes`.

### 4.1 Automatic updates (on by default)

`mumina-update` installs new releases of the server and the bots on its own. Enable it as part of
every install:

```bash
sudo ln -sf /opt/mumina-server/mumina-update /usr/local/bin/mumina-update   # bot-only host: /opt/mumina-bot/mumina-update
sudo cp /opt/mumina-server/deploy/mumina-update.{service,timer,path} /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now mumina-update.timer mumina-update.path   # bot-only host: only the timer
```

`mumina-update.path` starts an update as soon as the server asks for it. Servers installed before it
existed work without it, but then **Update now** in the app can take up to 15 minutes to start.

- **What it does.** Every 15 minutes it checks the latest GitHub release (pre-releases are
  skipped). For each bundle installed in `/opt/mumina-server` or `/opt/mumina-bot`, it:
  1. downloads the tarball for this machine's architecture;
  2. verifies its Minisign signature against the release key built into `mumina-update`;
  3. unpacks it next to the old one (`/opt/mumina-server-releases/<version>/`);
  4. switches `/opt/mumina-server` to the new release and restarts the services that were running.
- **When updates install.** Under **Settings → Server → Updates** (or `[updates] mode`), choose
  - *When nobody is in voice* (`when_idle`, the default): once no one has been in a voice channel for
    two minutes;
  - *Only when a SuperUser does it* (`manual`): with the **Update now** button.

  This needs a running server that has these settings. An older or stopped server, and a machine
  with only bots, is updated as soon as a release is found.
- **During an update** people are dropped for a few seconds while the server restarts. Desktop clients reconnect on their own. After a protocol change, they show an
  **Update & Restart** banner instead.
- **Rollback.** If a restarted service stops or restarts within 10 seconds, the previous release
  is switched back in and restarted, and that version is skipped from then on. The previous
  release is always kept on disk.
- **Bots follow the server.** When a bot finds that the server speaks a newer protocol, it exits
  with status 75. Its unit then starts `mumina-update.service` immediately.
- **Manual use.** `sudo mumina-update --check` reports what would change, `sudo systemctl start
  mumina-update.service` looks for updates now (a running server still decides when they install), and `journalctl -u mumina-update` shows what happened.
  `--force` retries a version that was rolled back.
- **Turning it off.** `sudo systemctl disable --now mumina-update.timer`. Bots can still start
  `mumina-update.service` after a protocol change; delete or mask the service to stop that too.
- **Another data directory.** If it is not `/var/lib/mumina`, add `--control-file
  <data_dir>/update/request` to `ExecStart=` and change `PathChanged=` in `mumina-update.path`.
- **Other layouts.** `--server-dir`, `--bot-dir`, `--server-units` and `--bot-units` (add them to
  `ExecStart=` in the service) point it at other paths and units.

Source builds have no `VERSION` file; they count as out of date and are replaced by the latest
release on the first run. Docker deployments are not covered: pull a new image instead.

---

## 5. Backups & Restores

### 5.1 Backups the server makes

The server backs up its database, keys and configuration every day while it runs, and keeps the newest 5. Before it installs an update it makes another one. Change this under **Settings → Server → Backups** or in `[backups]`. Each backup is a folder in `/var/lib/mumina/backups`, readable only by the server's user.

```bash
sudo -u mumina mumina-server backup create --config /var/lib/mumina/mumina-server.toml
sudo -u mumina mumina-server backup list --config /var/lib/mumina/mumina-server.toml

# Go back to one. The database you have now is kept next to it.
sudo systemctl stop mumina-server
sudo -u mumina mumina-server backup restore --config /var/lib/mumina/mumina-server.toml <name>
sudo systemctl start mumina-server
```

- **Uploaded files are not included.** Files deleted since the backup stay gone after a restore.
- **They are on the same disk.** Against a broken disk, copy `backups/` and `media/` to another machine, for example with `rsync`. Both can be copied while the server runs. A backup contains the keys, so keep the copy private.

### 5.2 Copying everything yourself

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
  init --data-dir /var/lib/mumina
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
  a bot invite (`invite create --role bot`) as `MUMINA_BOT_INVITE=...` in `/etc/mumina-bot.env` (the
  music bot reads `/etc/mumina-music-bot.env` and needs an invite of its own), check the options in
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
  Requires ALSA, Opus, D-Bus, PipeWire headers (loaded at runtime via `libpipewire-0.3.so.0`),
  fontconfig and xkbcommon build prerequisites (`libasound2-dev`, `libopus-dev`, `libdbus-1-dev`,
  `libpipewire-0.3-dev`, `libfontconfig1-dev`, `libfreetype-dev`, `libxkbcommon-dev`, `cmake`).
  Set `MUMINA_REQUIRE_PIPEWIRE=1` for release builds so missing PipeWire headers fail loudly.
  Package with `patchelf` and [`appimagetool`](https://github.com/AppImage/appimagetool):
  ```bash
  APPIMAGE_RUNTIME=/path/to/runtime-x86_64 \
    apps/desktop/packaging/linux/build-appimage.sh \
    target/release/mumina-desktop <resources-dir> <version> dist
  ```
  `<resources-dir>` becomes `usr/lib/Mumina` inside the AppImage. The script ships `libopus`
  beside the binary and points its RPATH at it. Release CI swaps the `mksquashfs` in appimagetool
  for one from `build-mksquashfs.sh`, which keeps in-app updates small (`docs/adr/0024-delta-updates.md`).

- **Windows (NSIS `.exe`, per-user install, no admin rights):**
  Requires MSVC Build Tools, CMake and [NSIS](https://nsis.sourceforge.io). Copy
  `target\release\mumina-desktop.exe` to `<staging>\Mumina.exe`, add the resources, then:
  ```powershell
  makensis /DVERSION=<version> /DVERSION_NUM=<version> /DSRCDIR=<staging> `
    /DOUTFILE=Mumina_<version>_x64-setup.exe apps\desktop\packaging\windows\installer.nsi
  ```
  `/S /UPDATE` installs silently and restarts Mumina; this is how the in-app updater runs it.

`.github/workflows/release.yml` does all of this on tags, signs the AppImage and installer, and
publishes `latest.json` for the in-app updater (**Settings → General**).

It also makes small patches from the last 5 stable releases, so that most client updates are a few
MB instead of 80 to 140 MB. They are in the [`deltas`](https://github.com/Swamper420/Mumina/releases/tag/deltas)
pre-release, which is reused by every release: do not delete it, and do not mark it as a normal
release. Without patches, clients download the full file. To try it on published releases, without
signing or uploading anything:

```bash
cargo build --release -p mumina-delta
gh release download v10.1.1 -p '*.AppImage' -p '*.apk' -p '*-setup.exe' -D release
scripts/make_deltas.py create --version 10.1.1 --any-source --dry-run
```

### 7.0 Android (`.apk`)

The Android app (`apps/android`, arm64 phones with Android 8 or newer) is the same Slint client
in a `NativeActivity`. It is built without Gradle; see `docs/adr/0013-android-client.md`.

Requirements: the Rust target (`rustup target add aarch64-linux-android`), a JDK (17 or newer),
and from the Android SDK (`ANDROID_HOME`): `platforms;android-35`, `build-tools;35.0.0` and
**NDK r30** (`ndk;30.0.16248370`; older NDKs lack a libc++ symbol Slint's prebuilt Skia needs),
plus `cmake` for the bundled static Opus.

```bash
# Optional extras, each in a folder per ABI:
apps/android/build-ffmpeg.sh arm64-v8a ffmpeg-android   # LGPL FFmpeg 9.1: playback & SW H.264 fallback
export MUMINA_ANDROID_FFMPEG=$PWD/ffmpeg-android
export MUMINA_ANDROID_LIBS=/path/to/libs          # <abi>/libonnxruntime.so (onnxruntime-android AAR)
export MUMINA_ANDROID_ASSETS=/path/to/assets      # models/dpdfnet_baseline.onnx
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

Choose **Phone Screen** and approve Android’s capture request. A separate notification
lets you stop capture. No picture or sound is sent until you tap **Start Sharing**.
Android 10 or later can also share device sound with microphone permission. Mumina
excludes its own audio. Apps that disallow playback capture will be silent.
The screen uses an RGBA ImageReader and hardware MediaCodec H.264 encoding.
Cameras can start directly without the connection test.

### 7.1 H.264 Screen Sharing (FFmpeg)

**Bandwidth.** Before the first share, the client measures the upload to the server for a few seconds
(40 MiB at most). A share uses up to 60 % of the result. The server sends every share once to each viewer, so its own
upload is what usually runs out first: five viewers of a 20 Mbit/s share need 100 Mbit/s. To limit
that, set `max_screen_share_bitrate_kbps` in `mumina-server.toml`. The clients then offer only the
qualities that fit.

**No fallback.** Shares are always H.264. A computer without a working H.264 encoder cannot share its
screen, and says so.

Gameplay screen sharing uses hardware H.264 through FFmpeg. FFmpeg is **loaded at runtime, never
linked**, and the build needs only its headers:

- **Development:** install FFmpeg development headers (`libavcodec-dev libavutil-dev libswscale-dev`
  on Debian/Ubuntu, `ffmpeg` on Arch). `build.rs` finds them via `pkg-config`. Without them the
  client builds, but can neither share nor watch screens (it prints a cargo warning).
- **Release builds:** set `MUMINA_FFMPEG_DIR` to an extracted FFmpeg shared build (with `include/`,
  `lib/` or `bin/`) and set `MUMINA_REQUIRE_FFMPEG=1` so a missing FFmpeg fails the build. CI uses a
  SHA-256-pinned **LGPL** BtbN build (see `.github/workflows/release.yml`). It bundles
  `avcodec`/`avutil`/`swscale`/`swresample` into the installer's `ffmpeg/` resource directory.
- **Runtime override:** `MUMINA_FFMPEG_LIB_DIR=/path/to/libs` makes the client load a different
  FFmpeg build. It must have the same major version as the headers it was built against.
  **Settings → Screen Share** and **Diagnostics** show the loaded codec runtime status.
- **Direct GPU paths:** Linux uses PipeWire DMA-BUFs into VA-API/GL and EGL DMA-BUF display;
  Windows uses DXGI D3D11 textures with GPU cursor compositing and `WGL_NV_DX_interop2` display;
  Android uses NDK `MediaCodec` hardware decoding (`HardwareBuffer` → GLES) and `MediaCodec`
  screen and camera encoding, falling back to bundled FFmpeg software decoding when needed.
- Chat videos, watch parties and Files use the desktop hardware decoding preference.
  Compatible VA-API and D3D11 frames can stay on the GPU. Other frames use a shader
  upload or software rendering. Android file playback needs the optional FFmpeg bundle.
- **Multi-GPU Linux:** `MUMINA_VAAPI_DEVICE=/dev/dri/renderD129` selects the VA-API render node.
  VA-API is used only when `libva2`, `libva-drm2` and `libdrm2` are installed; without them the
  client uses NVENC/NVDEC or the CPU.
- **Linux GPU encode/decode** needs the VA-API driver for your GPU (`intel-media-driver` or
  `mesa-va-drivers`) or the NVIDIA driver (NVENC/NVDEC). Windows needs only the normal GPU driver.

- Linux webcams need read/write access to the appropriate `/dev/videoN` node.
  Mumina uses V4L2 streaming directly for YUYV, NV12, RGB, BGR and MJPEG cameras.
  Metadata-only nodes are skipped.
- **Screen-share sound** works on Windows 10 2004+ and on Linux with a running PipeWire
  server and `libpipewire-0.3.so.0`. Linux can also isolate one playing app. Both platforms
  exclude Mumina’s own playback by default.

> **Protocol upgrades:** when a release bumps the wire protocol version, upgrade `mumina-server`,
> bots, and clients together; mismatched versions are rejected on connect.
