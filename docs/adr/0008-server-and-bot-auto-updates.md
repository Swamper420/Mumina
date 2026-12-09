# ADR 0008 — Server & bot auto-updates (`mumina-update`)

- **Status:** Accepted
- **Date:** 2026-12-10

## Context

Desktop clients update themselves through the signed Tauri updater. Servers and bots did not:
an admin downloaded each tarball by hand. Protocol bumps make this painful. `v0.5.0` (protocol
v5) refuses older clients and bots, so a server updated by hand stranded every bot until someone
updated those as well. Constraints:

- **Keep the services hardened.** `mumina-server` and the bots run with `ProtectSystem=strict` and
  no capabilities. They must not be able to replace their own binaries.
- **Install updates immediately.** The admin chose immediate installs (a few seconds of dropped
  voice) over maintenance windows, with auto-update on by default.
- **Never run anything unverified as root.**
- **No new infrastructure.** No update server, package repository or container registry beyond
  GitHub Releases.

## Decision

1. **A separate root updater on a timer.** The new `crates/mumina-update` binary ships in both
   Linux bundles. `deploy/mumina-update.timer` runs it every 15 minutes, as root, from
   `mumina-update.service`. The services themselves stay as sandboxed as before.
2. **Same signing key as the desktop.** CI signs each server and bot tarball with `tauri signer
   sign`, using the existing updater key. `mumina-update` verifies the Minisign signature with
   `minisign-verify` (prehashed, streamed) against `RELEASE_PUBKEY`. That key is the desktop
   updater key, compiled in; forks override it with `MUMINA_UPDATE_PUBKEY` at build time. The
   trusted comment must name the expected asset, so a valid signature for the other bundle or
   architecture is rejected.
3. **No replays and no unsafe archive entries.** The tarball's `VERSION` file must equal the
   version taken from the release's `latest.json`, and installs only ever move forward. Only
   regular files and directories under the bundle's single top directory are unpacked: no
   symlinks, no `..`, no absolute paths, and entry-count and size caps apply.
4. **Side-by-side releases behind a symlink.** `/opt/mumina-server` (or `/opt/mumina-bot`) points
   into `<dir>-releases/<version>/`, and the switch is an atomic `rename` of a new symlink. A plain
   directory left by a manual install is moved into the releases directory on the first update.
   The current and previous releases are kept.
5. **Health-checked restarts with rollback.** Only units that were already running are restarted,
   with `systemctl try-restart`. Each must then stay active for 10 s with `NRestarts = 0`.
   Otherwise the symlink flips back, the units restart on the old release, and the version is
   recorded in `state.json` so it is not retried (`--force` overrides this).
6. **Bots follow the server's protocol.** `ServerHello` is the first message on every connection
   and keeps its shape across protocol versions. A client therefore always learns the server's
   protocol version, and `ClientError::ProtocolMismatch { server, client }` reports it. When the
   server is newer, a bot exits with status 75 (`mumina_bot::EXIT_SERVER_NEWER`). The bot units'
   `ExecStopPost=-+…` (the `+` prefix runs it outside the sandbox) then starts
   `mumina-update.service` without waiting for the timer. Runs less than 60 s apart skip the
   network check, so a bot's restart loop cannot hammer GitHub.
7. **The desktop surfaces the same condition.** When a connect or reconnect hits a newer server,
   the desktop sets `ClientSnapshot.server_requires_update`. The UI then runs an update check and
   explains that Mumina must be updated to reconnect.

## Consequences

- An admin installs once, by unpacking a release into `/opt` and enabling the timer. After that,
  the server and bots follow GitHub releases within about 15 minutes, and bots catch up with a
  protocol bump within seconds.
- The first auto-update arrives in the first release *after* the updater ships. Releases up to
  `v0.5.0` have no `VERSION` file and no signature, so moving onto the updater is a one-time
  manual step.
- Docker deployments are not covered. They keep updating by pulling a new image.
- Pre-releases are never installed automatically, because GitHub's `releases/latest` skips them.
- If the release signing key is lost or rotated, a new updater must be installed by hand. This
  is the same as for the desktop updater.
