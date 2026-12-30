# 0024. Delta updates for the clients

Accepted for v10.2.0. Extends the updates of [ADR 0009](0009-slint-desktop.md) and [ADR 0013](0013-android-client.md). Servers and bots ([ADR 0008](0008-server-and-bot-auto-updates.md)) keep downloading whole bundles.

## Context

Every client update was a full download: 114 MB on Linux, 80 MB on Windows, 140 MB on Android, sometimes several in a day. Between releases only the client's own binary changes. FFmpeg, ONNX Runtime and the noise model stay the same for weeks.

Measured with published releases (patch size, full size in the first row):

| To v10.1.1 from | Linux | Windows | Android |
|---|---|---|---|
| full download | 114.4 MB | 79.8 MB | 139.7 MB |
| v10.1.0 | 3.6 MB | 2.8 MB | 1.4 MB |
| v10.0.0 | 10.9 MB | 10.6 MB | 6.3 MB |
| v9.1.0 | 33.9 MB | 32.4 MB | 17.8 MB |

## Decision

1. **One patch turns one installed file into one new file**, with bsdiff, whose patches of our binaries were 3 to 5 times smaller than zstd's. A patch names its platform, both versions, and the size and SHA-256 of both files (`crates/mumina-delta`).
2. **The full download is always the fallback.** No patch for the installed version, a file that was changed, a patch that is gone or broken: the client logs why and downloads the full file.
3. **Nothing unsigned is read.** Patches carry the same Minisign signature as other release files, checked before the patch is parsed. A patched AppImage or APK is byte for byte the released file and has to pass that file's own signature check too.
4. **File names carry the version.** Signatures cover the name, and the client now requires the name to contain the version that `latest.json` announces. Before, an old signed build could have been offered as a new release.
5. **AppImages are patched unpacked.** Their squashfs blocks are zstd frames, so a small change alters everything behind it and a direct patch is 32 MB. The patch therefore works on unpacked blocks, and the client compresses the changed ones again. This gives the same bytes only with the zstd that packed the AppImage. The one inside appimagetool is 1.5.5, whose Rust bindings have security advisories, so CI builds the same `mksquashfs` with zstd 1.5.7 (`build-mksquashfs.sh`) and `zstd-sys` is pinned to that. Blocks that cannot be reproduced are sent as they are: a mismatch makes patches larger, not wrong. A client with another zstd than the patch names downloads the full file.
6. **Windows patches `Mumina.exe`, not the installer**, which is one solid LZMA stream. The running program is renamed and the new one takes its place; if that fails, it is undone and the full installer runs. There is only a patch if everything else that the installer writes is unchanged, including `installer.nsi` itself.
7. **Android patches the installed APK** and hands the result to the system installer as before.
8. **Patches from the last 5 stable releases**, each directly to the newest, so skipping versions is fine. A patch larger than half of the full download is not published.
9. **They live in one rolling pre-release, `deltas`.** Release pages list only what people download, `releases/latest` never points there, and patches to older releases are deleted after each release. Signatures are in `latest.json`.
10. **Making patches never holds up a release.** The step may fail; the release then has no patches.

## Consequences

- v10.1.1 and older update to v10.2.0 with a full download. Patches start with the release after it.
- The client needs about 370 MB of memory for a moment to patch an AppImage. APKs are mapped and streamed instead.
- After a patch on Windows, `uninstall.exe` is the one of the last full install. It does the same, because a changed installer script means no patch.
- `ZSTD_VERSION` in `build-mksquashfs.sh` and the `zstd-sys` pin change together; `zstd_is_the_one_that_packs_the_appimage` compares them. The first release after such a change has no Linux patches, because older clients have another zstd.
