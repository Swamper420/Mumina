# Handoff: screen sharing v10

State on 2026-12-29. The task is to implement [SCREEN_SHARING_PLAN.md](SCREEN_SHARING_PLAN.md). Work stopped partway because usage ran out. Delete this file when the work is merged.

## Where things stand

The core, the server and the web client are written and integrated on `screen-sharing-v10`. The desktop dialog, native capture, Windows and Android are unfinished on branches of their own. Nothing is pushed, and `main` is untouched.

**On `screen-sharing-v10`, screens cannot be shared from the desktop app right now.** The old dialog still calls `start_screen_share`, which now accepts only cameras. The new dialog is on `ss10-desktop`.

| Branch | State |
|---|---|
| `screen-sharing-v10` | Integration branch. Format is clean, the desktop client builds, tests pass (below). |
| `ss10-server` | Done, fully merged. |
| `ss10-linuxvideo` | One commit not merged, `ad88c3c`: native PipeWire and X11 capture. **Not compiled.** |
| `ss10-winvideo` | Three commits not merged: Windows capture, Direct3D 11 encode/decode. The last one, `e9eef07`, is **not compiled**. |
| `ss10-desktop` | Three commits not merged: `video_gl` display, and in `159f756` the dialog and viewer. The last one is **not compiled**. |
| `ss10-android` | Five commits not merged. `ebbccf7` has the MediaCodec encoder and decoder. `7f94c68` merges desktop and starts the GL importer, **not compiled**. |

The worktrees are in `~/.cache/mumina-worktrees/ss10-*`. They hold about 28 GB of build output. The four unmerged branches were written by subagents that were stopped mid-task, and nobody has reviewed their last commits. A search of those diffs for URLs, downloads and key files found nothing.

## What works, and how it was checked

- **Upload test.** Through a simulated link of 1, 5, 10, 15, 25, 50 and 65 Mbit/s it reads 0.89, 4.3, 9.0, 13.6, 22.6, 45.1 and 58.6. That takes 4 to 7 s. The 15 Mbit/s link also had delay, jitter and rare loss. The 50 Mbit/s value is from just before the last change to the measurement.
- **Adaptation.** On a link that drops to a third, the share steps down, stays on and keeps moving. When the link recovers, it returns to 720p30 in two steps after 61 s.
- **Budget.** The busiest second stays within the budget in the loopback test.
- **Viewers.** One slow viewer is told so. The other viewer and the presenter are not affected.
- **Setup.** Cancelling a test shares nothing. The prepared share starts at the chosen quality, and the result is reused.
- **Server and sound.** Relay, generations, server limit and the separate sound stream have loopback tests.
- **Web client.** 29 of 29 JavaScript tests pass. The viewer code was run in headless Firefox with stand-ins, not as the packaged web app.

Last run: `mumina-video`, `-server`, `-session`, `-net`, `-protocol` and `-e2e-tests` gave 272 passed, 0 failed, 9 ignored. `mumina-client-core` gave 142 passed shortly before that. A full workspace Clippy and test run, `check-core` and the Android build have not been done on the integrated code.

## Next steps

1. **Desktop.** Compile and finish `ss10-desktop`, then merge it. It needs the setup dialog on `ShareSetup`, `report_presented` when a picture is drawn, and Retry / Stop watching for `VideoStreamTelemetry.problem`. Add the dialog to `apps/desktop/src/fit.rs` and look at it at the smallest window size.
2. **Linux video.** Compile and test `ad88c3c`: portal, X11 with several monitors, pointer. No Linux capturer handed out GPU pictures before it.
3. **Windows.** Compile `e9eef07`. Its author was checking whether the comparison in `tests/share_path.rs` is vacuous, because a difference of 0.01 looked too good for lossy video. Check that first.
4. **Android.** Its GL importer (`video_gl/android.rs`) is new. Its author reported that the device tests passed on the emulator. The APK build and Clippy still have to be run.
5. **Merge order:** linuxvideo, winvideo, desktop, android. `mumina-video/src/gpu.rs` is where they overlap.
6. **CI.** Add the web tests (`node --test apps/web/tests/*.mjs`); no job runs them. Check that the packaged FFmpeg on each platform both encodes and decodes H.264.
7. **Docs.** ADR 0022, ARCHITECTURE, DEPLOYMENT and README are updated, but some of it describes the finished state: the pointer drawn by every backend, and Retry / Stop watching. Add GPU paths and Android, and write the v10 release notes.
8. **Tuning.** Compare the bitrate table at ±20 % with `MUMINA_SHARE_VIDEO_KBPS`, as the plan describes.
9. **Final checks** from AGENTS.md §5, then `graphify extract . --code-only --cargo`, because dependencies changed.

## Not verified

- Anything on real Windows, a physical phone, or NVIDIA, Intel or AMD-on-Windows encoders. Only VA-API on a Radeon RX 9070 was run.
- `share/route.rs` for Windows was never compiled by this work.
- A real change of network during a share. Only the setup dialog's handling of another network has a unit test.
- Sound sync in a real client. Its logic has unit tests.
- The plan's motion and latency targets (1080p60, 1440p120, 4K60).

## Choices that differ from the plan

- If the network changes during a share and no result is stored for the new one, the share ends and asks for a new test.
- A held rate is accepted when up to a quarter of the reports are late, counted from the link's usual jitter. The plan asks for a 95th percentile below 50 ms.

## Working on it

- Build only through `~/.cache/mumina-worktrees/safe-cargo` (30 GB RAM, no swap).
- Network tests, side by side: build with `--no-run`, then `target/scratch/nettests.sh <test names>`. Logs go to `target/scratch/`. The slower ones are `#[ignore]`d in `share_network.rs`.
- The subagents' shared notes are in `~/.cache/mumina-worktrees/BRIEF.md`.
- `SCREEN_SHARING_PLAN.md`, one file in `graphify-out/memory/` and `graphify-out/manifest.json` were left uncommitted on purpose. They were there before this work, or are generated.
