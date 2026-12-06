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

## 7. Building Desktop Client Installers

Install frontend dependencies once:
```bash
npm --prefix apps/desktop/ui ci
```

- **Linux (`.deb` / `.AppImage`):**
  Requires WebKitGTK 4.1, ALSA, and Opus build prerequisites (`libwebkit2gtk-4.1-dev`, `libasound2-dev`, `libssl-dev`, `libopus-dev`, `cmake`).
  ```bash
  cargo tauri build
  ```
  Outputs land under `target/release/bundle/deb/` and `target/release/bundle/appimage/`.

- **Windows (`.msi` / NSIS `.exe`):**
  Requires MSVC Build Tools, WebView2 (pre-installed on Windows 10/11), and CMake.
  ```powershell
  cargo tauri build
  ```
  Outputs land under `target\release\bundle\msi\` and `target\release\bundle\nsis\`.
