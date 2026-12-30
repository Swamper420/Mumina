# 0025. SuperUsers run the server from the app

Accepted for v10.3.0. Extends the accounts of [ADR 0016](0016-accounts-and-devices.md), the updates of [ADR 0008](0008-server-and-bot-auto-updates.md) and the bot panels of [ADR 0012](0012-bot-panels-and-music-player.md).

## Context

The person who runs a server had to log in to the machine for everything that is not moderation: change a limit, look at the disk, make a backup, update `yt-dlp`. Admins are often friends who help with moderation. They should not be able to restart the server or shrink its storage.

## Decision

1. **SuperUser is a flag on an account, not a fourth role.** A SuperUser is an admin with `accounts.superuser` set, so every check for admins keeps working, and an older client simply sees an admin. The first admin of a new server gets the flag. On an existing server the operator gives it with `mumina-server account set-superuser <username>`: nobody becomes SuperUser by updating.
2. **SuperUsers are protected from admins.** Only a SuperUser may make or remove one, change a SuperUser's account, or make a recovery invite for it. The last one cannot be demoted or disabled.
3. **The protocol stays v10.** New fields have defaults, and administration has its own stream (`ServerAdmin`, `0x15`): one `AdminRequest`, one `AdminReply`. `ServerCapabilities.server_admin` tells clients that the server has it. The server checks the flag for every request.
4. **`mumina-server.toml` remains the one place for settings.** The app edits that file and keeps its comments. Most settings apply at once; for the others the app says that a restart is needed. Settings carry a revision, so two people cannot undo each other's changes unnoticed. The address, the data folder and the certificate paths can only be changed in the file, because a mistake there locks everybody out.
5. **One memory limit for all caches** (`[memory]`, 128 MB unless set). It covers decrypted messages, files, previews and SQLite's page cache. Each can have its own limit, and the others share the rest. Caches hold copies only, so any limit is safe.
6. **A restart replaces the process with itself** (`exec`) after telling everyone and counting down. It works the same with systemd, in a container and in a terminal, and clients reconnect.
7. **The server decides when to update, `mumina-update` decides what.** The server must not get root rights or choose what runs as root. It writes a number and one of three words (`none`, `check`, `install`) to a file in its data folder. `mumina-update` still picks the release, verifies its signature and rolls back. There are two modes: when nobody has been in voice for two minutes (the default), or only when a SuperUser asks.
8. **Backups hold the database, the keys and the configuration, not the uploads.** Uploads can be hundreds of GB and never change once written. Backups are made while the server runs. Restoring is a command, because the server has to be stopped for it.
9. **Usage is counted per hour for the whole server** (traffic, voice hours, most people at once) and kept for 400 days. There is no voice time per person. Storage and messages per person come from what is stored anyway.
10. **The music bot checks the flag itself.** Its settings are ordinary bot panel requests that the server passes on without reading them. The bot looks up whether the sender is a SuperUser. Cookies can be set but never read back.
11. **The bot keeps its own copy of `yt-dlp`.** It cannot replace the system's. It downloads the official program into its data folder, compares it with the checksums of that release, and uses it only if it starts. The copy before it is kept. The checksums come from the same place as the program, so they protect against broken downloads, not against a hijacked `yt-dlp` project. The bot runs `yt-dlp` with its own limited rights, as before.

## Consequences

- A SuperUser's device key now controls the server's settings and backups, but not the machine: no request takes a path, an address or a command.
- Backups contain `storage.key` in the clear, in a folder only the server's user can read. They protect against mistakes and a damaged database, not against losing the disk. The app says so.
- `mumina-update.path` makes updates start at once. Without it they start within 15 minutes, with the timer.
- While a server with these settings runs, its bundle is no longer updated the moment a release is out. If the server is not running, or is older, `mumina-update` behaves as before.
- The web client shows the role but has no controls.
