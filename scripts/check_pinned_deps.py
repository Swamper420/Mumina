#!/usr/bin/env python3
"""Check and optionally update SHA-256-pinned external dependencies for Mumina.

Covers the non-Cargo dependencies that Dependabot does not track:
  - ffmpeg           BtbN LGPL shared builds in .github/workflows/release.yml
  - android-ffmpeg   FFmpeg source tarball in apps/android/build-ffmpeg.sh
  - ort              ONNX Runtime (NuGet + Android AAR) in .github/workflows/release.yml
  - appimagetool     AppImage/appimagetool in .github/workflows/release.yml
  - appimage-runtime AppImage/type2-runtime in .github/workflows/release.yml
  - tauri-cli        @tauri-apps/cli signer version in .github/workflows/release.yml

Uses only the Python 3 standard library. By default runs in read-only check mode
and enforces a release cooldown (default: 7 days) so freshly published packages
bake before being adopted.

Examples:
  python3 scripts/check_pinned_deps.py
  python3 scripts/check_pinned_deps.py --cooldown-days 5
  python3 scripts/check_pinned_deps.py --apply
  python3 scripts/check_pinned_deps.py --only ffmpeg tauri-cli --apply
"""

from __future__ import annotations

import argparse
import dataclasses
import datetime as dt
import hashlib
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
RELEASE_YML = REPO_ROOT / ".github" / "workflows" / "release.yml"
ANDROID_FFMPEG_SH = REPO_ROOT / "apps" / "android" / "build-ffmpeg.sh"

ALL_TARGETS = (
    "ffmpeg",
    "android-ffmpeg",
    "ort",
    "appimagetool",
    "appimage-runtime",
    "tauri-cli",
)

USER_AGENT = "mumina-pinned-deps-checker/1.0"


@dataclasses.dataclass
class CheckResult:
    name: str
    current: str
    candidate: str | None = None
    candidate_age_days: float | None = None
    status: str = "up-to-date"  # up-to-date | update-available | in-cooldown | updated | error
    note: str = ""
    updates: dict[str, tuple[Path, dict[str, str]]] = dataclasses.field(default_factory=dict)
    # List of (file_path, env_key, url, expected_digest_or_none) to download & hash on --apply
    hash_jobs: list[tuple[Path, str, str, str | None]] = dataclasses.field(default_factory=list)


def now_utc() -> dt.datetime:
    return dt.datetime.now(dt.timezone.utc)


def parse_iso8601(value: str) -> dt.datetime:
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))


def parse_semver(version: str) -> tuple[int, ...] | None:
    m = re.fullmatch(r"v?(\d+)(?:\.(\d+))?(?:\.(\d+))?", version.strip())
    if not m:
        return None
    return tuple(int(part) for part in m.groups() if part is not None)


def http_headers(url: str) -> dict[str, str]:
    headers = {"User-Agent": USER_AGENT}
    if "api.github.com" in url:
        headers["Accept"] = "application/vnd.github+json"
        token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
        if token:
            headers["Authorization"] = f"Bearer {token}"
    return headers


def fetch_json(url: str, timeout: int = 20) -> Any:
    req = urllib.request.Request(url, headers=http_headers(url))
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))


def fetch_text(url: str, timeout: int = 20) -> str:
    req = urllib.request.Request(url, headers=http_headers(url))
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read().decode("utf-8", errors="replace")


def url_exists(url: str, timeout: int = 15) -> bool:
    req = urllib.request.Request(url, headers=http_headers(url), method="HEAD")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return 200 <= resp.status < 400
    except urllib.error.HTTPError as exc:
        if exc.code == 405:
            # Some servers reject HEAD; fall back to a 1-byte range GET.
            range_req = urllib.request.Request(
                url, headers={**http_headers(url), "Range": "bytes=0-0"}
            )
            try:
                with urllib.request.urlopen(range_req, timeout=timeout) as resp:
                    return 200 <= resp.status < 400
            except urllib.error.URLError:
                return False
        return False
    except urllib.error.URLError:
        return False


def stream_sha256(url: str, timeout: int = 120) -> str:
    req = urllib.request.Request(url, headers=http_headers(url))
    hasher = hashlib.sha256()
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        while True:
            chunk = resp.read(1024 * 1024)
            if not chunk:
                break
            hasher.update(chunk)
    return hasher.hexdigest()


def extract_github_sha256(asset: dict[str, Any]) -> str | None:
    digest = asset.get("digest")
    if isinstance(digest, str) and digest.startswith("sha256:"):
        value = digest.removeprefix("sha256:").strip().lower()
        if re.fullmatch(r"[0-9a-f]{64}", value):
            return value
    return None


def read_yaml_env(text: str, key: str) -> str:
    m = re.search(rf'^\s*{re.escape(key)}:\s*"([^"]+)"', text, flags=re.MULTILINE)
    if not m:
        raise ValueError(f"Could not find {key} in {RELEASE_YML}")
    return m.group(1)


def replace_yaml_env(text: str, key: str, value: str) -> str:
    pattern = re.compile(rf'^(\s*{re.escape(key)}:\s*)"([^"]+)"', flags=re.MULTILINE)
    new_text, count = pattern.subn(rf'\1"{value}"', text, count=1)
    if count != 1:
        raise ValueError(f"Expected 1 occurrence of {key} in {RELEASE_YML}, found {count}")
    return new_text


def read_shell_var(text: str, key: str) -> str:
    m = re.search(rf"^{re.escape(key)}=([^\s#]+)", text, flags=re.MULTILINE)
    if not m:
        raise ValueError(f"Could not find {key} in {ANDROID_FFMPEG_SH}")
    return m.group(1).strip('"').strip("'")


def replace_shell_var(text: str, key: str, value: str) -> str:
    pattern = re.compile(rf"^({re.escape(key)}=)([^\s#]+)", flags=re.MULTILINE)
    new_text, count = pattern.subn(rf"\1{value}", text, count=1)
    if count != 1:
        raise ValueError(
            f"Expected 1 occurrence of {key} in {ANDROID_FFMPEG_SH}, found {count}"
        )
    return new_text


def is_month_end_autobuild(tag: str) -> bool:
    """BtbN deletes daily builds after about two weeks and keeps the last one of each month."""
    match = re.match(r"^autobuild-(\d{4})-(\d{2})-(\d{2})-", tag)
    if not match:
        return False
    day = dt.date(*map(int, match.groups()))
    return (day + dt.timedelta(days=1)).month != day.month


def check_btbn_ffmpeg(
    release_text: str, cooldown_days: int, branch_override: str | None
) -> CheckResult:
    current_tag = read_yaml_env(release_text, "FFMPEG_RELEASE")
    current_linux = read_yaml_env(release_text, "FFMPEG_LINUX_ASSET")
    branch_match = re.search(r"-lgpl-shared-(\d+\.\d+)\.tar\.xz$", current_linux)
    branch = branch_override or (branch_match.group(1) if branch_match else "9.1")

    releases = fetch_json("https://api.github.com/repos/BtbN/FFmpeg-Builds/releases?per_page=60")
    now = now_utc()
    escaped = re.escape(branch)
    patterns = {
        "FFMPEG_LINUX_ASSET": re.compile(
            rf"^ffmpeg-n{escaped}.*-linux64-lgpl-shared-{escaped}\.tar\.xz$"
        ),
        "FFMPEG_LINUX_ARM64_ASSET": re.compile(
            rf"^ffmpeg-n{escaped}.*-linuxarm64-lgpl-shared-{escaped}\.tar\.xz$"
        ),
        "FFMPEG_WIN_ASSET": re.compile(
            rf"^ffmpeg-n{escaped}.*-win64-lgpl-shared-{escaped}\.zip$"
        ),
    }
    sha_keys = {
        "FFMPEG_LINUX_ASSET": "FFMPEG_LINUX_SHA256",
        "FFMPEG_LINUX_ARM64_ASSET": "FFMPEG_LINUX_ARM64_SHA256",
        "FFMPEG_WIN_ASSET": "FFMPEG_WIN_SHA256",
    }

    newest_in_cooldown: tuple[str, float] | None = None
    for rel in releases:
        if rel.get("draft") or rel.get("prerelease"):
            continue
        tag = rel.get("tag_name", "")
        if not is_month_end_autobuild(tag):
            continue
        published = parse_iso8601(rel["published_at"])
        age_days = (now - published).total_seconds() / 86400.0
        assets = rel.get("assets", [])
        matched: dict[str, dict[str, Any]] = {}
        for key, pat in patterns.items():
            for asset in assets:
                if pat.match(asset.get("name", "")):
                    matched[key] = asset
                    break
        if len(matched) != len(patterns):
            continue

        if tag == current_tag:
            note = ""
            status = "up-to-date"
            if newest_in_cooldown:
                cd_tag, cd_age = newest_in_cooldown
                status = "in-cooldown"
                note = f"newer {cd_tag} is {cd_age:.1f}d old (< {cooldown_days}d cooldown)"
            return CheckResult(name="ffmpeg", current=current_tag, status=status, note=note)

        if age_days < cooldown_days:
            if newest_in_cooldown is None:
                newest_in_cooldown = (tag, age_days)
            continue

        updates = {"FFMPEG_RELEASE": tag}
        hash_jobs: list[tuple[Path, str, str, str | None]] = []
        for asset_key, asset in matched.items():
            updates[asset_key] = asset["name"]
            hash_jobs.append(
                (
                    RELEASE_YML,
                    sha_keys[asset_key],
                    asset["browser_download_url"],
                    extract_github_sha256(asset),
                )
            )
        return CheckResult(
            name="ffmpeg",
            current=current_tag,
            candidate=tag,
            candidate_age_days=age_days,
            status="update-available",
            note=f"branch {branch}",
            updates={"release": (RELEASE_YML, updates)},
            hash_jobs=hash_jobs,
        )

    return CheckResult(
        name="ffmpeg",
        current=current_tag,
        status="up-to-date",
        note=f"no eligible release found on branch {branch}",
    )


def check_android_ffmpeg(
    android_text: str, cooldown_days: int, allow_major: bool
) -> CheckResult:
    current = read_shell_var(android_text, "FFMPEG_VERSION")
    cur_ver = parse_semver(current)
    if not cur_ver:
        raise ValueError(f"Unparseable FFMPEG_VERSION: {current}")

    html = fetch_text("https://ffmpeg.org/releases/")
    # Apache index lines look like:
    # <a href="ffmpeg-9.1.1.tar.xz">ffmpeg-9.1.1.tar.xz</a>   2026-12-10 15:20   11M
    entry_re = re.compile(
        r'href="(ffmpeg-(\d+\.\d+(?:\.\d+)?)\.tar\.xz)"[^>]*>[^<]+</a>\s+(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2})'
    )
    now = now_utc()
    candidates: list[tuple[tuple[int, ...], str, float]] = []
    for _filename, ver_str, date_str in entry_re.findall(html):
        parsed = parse_semver(ver_str)
        if not parsed:
            continue
        if not allow_major and parsed[0] != cur_ver[0]:
            continue
        published = dt.datetime.strptime(date_str, "%Y-%m-%d %H:%M").replace(
            tzinfo=dt.timezone.utc
        )
        age_days = (now - published).total_seconds() / 86400.0
        candidates.append((parsed, ver_str, age_days))

    candidates.sort(key=lambda item: item[0], reverse=True)
    newest_in_cooldown: tuple[str, float] | None = None
    for parsed, ver_str, age_days in candidates:
        if parsed <= cur_ver:
            break
        if age_days < cooldown_days:
            if newest_in_cooldown is None:
                newest_in_cooldown = (ver_str, age_days)
            continue
        url = f"https://ffmpeg.org/releases/ffmpeg-{ver_str}.tar.xz"
        return CheckResult(
            name="android-ffmpeg",
            current=current,
            candidate=ver_str,
            candidate_age_days=age_days,
            status="update-available",
            updates={"android": (ANDROID_FFMPEG_SH, {"FFMPEG_VERSION": ver_str})},
            hash_jobs=[(ANDROID_FFMPEG_SH, "FFMPEG_SHA256", url, None)],
        )

    if newest_in_cooldown:
        cd_ver, cd_age = newest_in_cooldown
        return CheckResult(
            name="android-ffmpeg",
            current=current,
            status="in-cooldown",
            note=f"newer {cd_ver} is {cd_age:.1f}d old (< {cooldown_days}d cooldown)",
        )
    return CheckResult(name="android-ffmpeg", current=current, status="up-to-date")


def check_ort(release_text: str, cooldown_days: int, allow_major: bool) -> CheckResult:
    current = read_yaml_env(release_text, "ORT_VERSION")
    cur_ver = parse_semver(current)
    if not cur_ver:
        raise ValueError(f"Unparseable ORT_VERSION: {current}")

    releases = fetch_json("https://api.github.com/repos/microsoft/onnxruntime/releases?per_page=20")
    now = now_utc()
    newest_in_cooldown: tuple[str, float] | None = None
    for rel in releases:
        if rel.get("draft") or rel.get("prerelease"):
            continue
        ver_str = rel.get("tag_name", "").lstrip("v")
        parsed = parse_semver(ver_str)
        if not parsed:
            continue
        if not allow_major and parsed[0] != cur_ver[0]:
            continue
        if parsed <= cur_ver:
            continue
        age_days = (now - parse_iso8601(rel["published_at"])).total_seconds() / 86400.0
        if age_days < cooldown_days:
            if newest_in_cooldown is None:
                newest_in_cooldown = (ver_str, age_days)
            continue

        nupkg_url = (
            f"https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/"
            f"{ver_str}/microsoft.ml.onnxruntime.{ver_str}.nupkg"
        )
        aar_url = (
            f"https://repo1.maven.org/maven2/com/microsoft/onnxruntime/"
            f"onnxruntime-android/{ver_str}/onnxruntime-android-{ver_str}.aar"
        )
        if not (url_exists(nupkg_url) and url_exists(aar_url)):
            continue

        note = ""
        if len(parsed) >= 2 and len(cur_ver) >= 2 and parsed[1] != cur_ver[1]:
            note = "minor bump: verify `ort` crate ABI compatibility in Cargo.toml"
        return CheckResult(
            name="ort",
            current=current,
            candidate=ver_str,
            candidate_age_days=age_days,
            status="update-available",
            note=note,
            updates={"release": (RELEASE_YML, {"ORT_VERSION": ver_str})},
            hash_jobs=[
                (RELEASE_YML, "ORT_NUPKG_SHA256", nupkg_url, None),
                (RELEASE_YML, "ORT_ANDROID_AAR_SHA256", aar_url, None),
            ],
        )

    if newest_in_cooldown:
        cd_ver, cd_age = newest_in_cooldown
        return CheckResult(
            name="ort",
            current=current,
            status="in-cooldown",
            note=f"newer {cd_ver} is {cd_age:.1f}d old (< {cooldown_days}d cooldown)",
        )
    return CheckResult(name="ort", current=current, status="up-to-date")


def check_github_single_asset(
    name: str,
    repo: str,
    version_key: str,
    sha_key: str,
    asset_name: str,
    release_text: str,
    cooldown_days: int,
) -> CheckResult:
    current = read_yaml_env(release_text, version_key)
    releases = fetch_json(f"https://api.github.com/repos/{repo}/releases?per_page=15")
    now = now_utc()
    newest_in_cooldown: tuple[str, float] | None = None

    for rel in releases:
        if rel.get("draft") or rel.get("prerelease"):
            continue
        tag = rel.get("tag_name", "")
        asset = next((a for a in rel.get("assets", []) if a.get("name") == asset_name), None)
        if not asset:
            continue
        if tag == current:
            if newest_in_cooldown:
                cd_tag, cd_age = newest_in_cooldown
                return CheckResult(
                    name=name,
                    current=current,
                    status="in-cooldown",
                    note=f"newer {cd_tag} is {cd_age:.1f}d old (< {cooldown_days}d cooldown)",
                )
            return CheckResult(name=name, current=current, status="up-to-date")

        age_days = (now - parse_iso8601(rel["published_at"])).total_seconds() / 86400.0
        if age_days < cooldown_days:
            if newest_in_cooldown is None:
                newest_in_cooldown = (tag, age_days)
            continue

        return CheckResult(
            name=name,
            current=current,
            candidate=tag,
            candidate_age_days=age_days,
            status="update-available",
            updates={"release": (RELEASE_YML, {version_key: tag})},
            hash_jobs=[
                (
                    RELEASE_YML,
                    sha_key,
                    asset["browser_download_url"],
                    extract_github_sha256(asset),
                )
            ],
        )

    return CheckResult(name=name, current=current, status="up-to-date")


def check_tauri_cli(release_text: str, cooldown_days: int, allow_major: bool) -> CheckResult:
    current = read_yaml_env(release_text, "TAURI_CLI_VERSION")
    cur_ver = parse_semver(current)
    if not cur_ver:
        raise ValueError(f"Unparseable TAURI_CLI_VERSION: {current}")

    data = fetch_json("https://registry.npmjs.org/@tauri-apps/cli")
    times: dict[str, str] = data.get("time", {})
    now = now_utc()

    candidates: list[tuple[tuple[int, ...], str, float]] = []
    for ver_str, ts in times.items():
        if not re.fullmatch(r"\d+\.\d+\.\d+", ver_str):
            continue
        parsed = parse_semver(ver_str)
        if not parsed or parsed <= cur_ver:
            continue
        if not allow_major and parsed[0] != cur_ver[0]:
            continue
        age_days = (now - parse_iso8601(ts)).total_seconds() / 86400.0
        candidates.append((parsed, ver_str, age_days))

    candidates.sort(key=lambda item: item[0], reverse=True)
    newest_in_cooldown: tuple[str, float] | None = None
    for _parsed, ver_str, age_days in candidates:
        if age_days < cooldown_days:
            if newest_in_cooldown is None:
                newest_in_cooldown = (ver_str, age_days)
            continue
        return CheckResult(
            name="tauri-cli",
            current=current,
            candidate=ver_str,
            candidate_age_days=age_days,
            status="update-available",
            updates={"release": (RELEASE_YML, {"TAURI_CLI_VERSION": ver_str})},
        )

    if newest_in_cooldown:
        cd_ver, cd_age = newest_in_cooldown
        return CheckResult(
            name="tauri-cli",
            current=current,
            status="in-cooldown",
            note=f"newer {cd_ver} is {cd_age:.1f}d old (< {cooldown_days}d cooldown)",
        )
    return CheckResult(name="tauri-cli", current=current, status="up-to-date")


def apply_updates(results: list[CheckResult]) -> None:
    file_texts: dict[Path, str] = {
        RELEASE_YML: RELEASE_YML.read_text(encoding="utf-8"),
        ANDROID_FFMPEG_SH: ANDROID_FFMPEG_SH.read_text(encoding="utf-8"),
    }
    dirty: set[Path] = set()

    for res in results:
        if res.status != "update-available":
            continue
        computed_hashes: list[tuple[Path, str, str]] = []
        for path, key, url, expected_digest in res.hash_jobs:
            print(f"  downloading & hashing {res.name} ({key})...", file=sys.stderr)
            digest = stream_sha256(url)
            if expected_digest and digest != expected_digest:
                raise RuntimeError(
                    f"SHA-256 mismatch for {url}: streamed {digest} != API {expected_digest}"
                )
            computed_hashes.append((path, key, digest))

        for _label, (path, kv) in res.updates.items():
            for key, value in kv.items():
                if path == RELEASE_YML:
                    file_texts[path] = replace_yaml_env(file_texts[path], key, value)
                else:
                    file_texts[path] = replace_shell_var(file_texts[path], key, value)
                dirty.add(path)

        for path, key, digest in computed_hashes:
            if path == RELEASE_YML:
                file_texts[path] = replace_yaml_env(file_texts[path], key, digest)
            else:
                file_texts[path] = replace_shell_var(file_texts[path], key, digest)
            dirty.add(path)

        res.status = "updated"

    for path in dirty:
        path.write_text(file_texts[path], encoding="utf-8")


def print_table(results: list[CheckResult]) -> None:
    headers = ("DEPENDENCY", "CURRENT", "CANDIDATE", "AGE", "STATUS", "NOTES")
    rows = [
        (
            r.name,
            r.current,
            r.candidate or "-",
            f"{r.candidate_age_days:.1f}d" if r.candidate_age_days is not None else "-",
            r.status,
            r.note,
        )
        for r in results
    ]
    widths = [max(len(h), *(len(row[i]) for row in rows)) for i, h in enumerate(headers)]
    fmt = "  ".join(f"{{:<{w}}}" for w in widths)
    print(fmt.format(*headers))
    print(fmt.format(*("-" * w for w in widths)))
    for row in rows:
        print(fmt.format(*row))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Check and optionally update SHA-256-pinned external dependencies."
    )
    parser.add_argument(
        "--cooldown-days",
        type=int,
        default=7,
        help="Minimum age in days before adopting a new release (default: 7).",
    )
    parser.add_argument(
        "--apply",
        action="store_true",
        help="Download updated assets, compute SHA-256 digests, and update files in place.",
    )
    parser.add_argument(
        "--only",
        nargs="+",
        choices=ALL_TARGETS,
        default=list(ALL_TARGETS),
        help="Limit checks/updates to specific dependencies.",
    )
    parser.add_argument(
        "--ffmpeg-branch",
        help="Override BtbN FFmpeg major.minor branch (default: keep current branch).",
    )
    parser.add_argument(
        "--allow-major",
        action="store_true",
        help="Allow major version bumps for android-ffmpeg, ort, and tauri-cli.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit machine-readable JSON output.",
    )
    parser.add_argument(
        "--show-current",
        action="store_true",
        help="Print currently pinned versions without making any network requests.",
    )
    args = parser.parse_args(argv)

    release_text = RELEASE_YML.read_text(encoding="utf-8")
    android_text = ANDROID_FFMPEG_SH.read_text(encoding="utf-8")

    if args.show_current:
        current_map = {
            "ffmpeg": read_yaml_env(release_text, "FFMPEG_RELEASE"),
            "android-ffmpeg": read_shell_var(android_text, "FFMPEG_VERSION"),
            "ort": read_yaml_env(release_text, "ORT_VERSION"),
            "appimagetool": read_yaml_env(release_text, "APPIMAGETOOL_VERSION"),
            "appimage-runtime": read_yaml_env(release_text, "APPIMAGE_RUNTIME_VERSION"),
            "tauri-cli": read_yaml_env(release_text, "TAURI_CLI_VERSION"),
        }
        results = [
            CheckResult(name=k, current=current_map[k], status="pinned")
            for k in args.only
        ]
        if args.json:
            print(json.dumps([dataclasses.asdict(r) for r in results], indent=2, default=str))
        else:
            print_table(results)
        return 0

    results: list[CheckResult] = []
    had_error = False
    for target in args.only:
        try:
            if target == "ffmpeg":
                res = check_btbn_ffmpeg(release_text, args.cooldown_days, args.ffmpeg_branch)
            elif target == "android-ffmpeg":
                res = check_android_ffmpeg(android_text, args.cooldown_days, args.allow_major)
            elif target == "ort":
                res = check_ort(release_text, args.cooldown_days, args.allow_major)
            elif target == "appimagetool":
                res = check_github_single_asset(
                    "appimagetool",
                    "AppImage/appimagetool",
                    "APPIMAGETOOL_VERSION",
                    "APPIMAGETOOL_SHA256",
                    "appimagetool-x86_64.AppImage",
                    release_text,
                    args.cooldown_days,
                )
            elif target == "appimage-runtime":
                res = check_github_single_asset(
                    "appimage-runtime",
                    "AppImage/type2-runtime",
                    "APPIMAGE_RUNTIME_VERSION",
                    "APPIMAGE_RUNTIME_SHA256",
                    "runtime-x86_64",
                    release_text,
                    args.cooldown_days,
                )
            elif target == "tauri-cli":
                res = check_tauri_cli(release_text, args.cooldown_days, args.allow_major)
            else:
                raise ValueError(f"Unknown target: {target}")
        except Exception as exc:  # noqa: BLE001
            had_error = True
            res = CheckResult(name=target, current="?", status="error", note=str(exc))
        results.append(res)

    if args.apply and not had_error:
        apply_updates(results)

    if args.json:
        payload = [
            {
                "name": r.name,
                "current": r.current,
                "candidate": r.candidate,
                "candidate_age_days": (
                    round(r.candidate_age_days, 2) if r.candidate_age_days is not None else None
                ),
                "status": r.status,
                "note": r.note,
            }
            for r in results
        ]
        print(json.dumps(payload, indent=2))
    else:
        print_table(results)

    return 1 if had_error else 0


if __name__ == "__main__":
    raise SystemExit(main())
