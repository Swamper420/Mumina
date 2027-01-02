#!/usr/bin/env python3
"""Create the client patches of a release (docs/adr/0024-delta-updates.md).

For each of the last few stable releases, diffs its AppImage, APK and Mumina.exe with those of the
new release, signs the patches, uploads them to the rolling `deltas` pre-release, and writes their
URLs, sizes and signatures to a JSON file that the release workflow merges into `latest.json`:

    {"linux-x86_64": [{"from": "10.2.0", "url": "...", "size": 123, "signature": "..."}], ...}

A patch that cannot be made is left out with a warning: clients then download the full file.
Needs `gh` (GH_TOKEN), `7z` and, for signing, `npx` with TAURI_SIGNING_PRIVATE_KEY.

    scripts/make_deltas.py create --version 10.3.0 --assets release --out deltas --json deltas.json
    scripts/make_deltas.py prune --version 10.3.0
"""

from __future__ import annotations

import argparse
import concurrent.futures as futures
import dataclasses
import filecmp
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
INSTALLER = "apps/desktop/packaging/windows/installer.nsi"

# Patches are kept in one pre-release, so that the page of each release only lists what people
# download, and `releases/latest` never points to it.
DELTAS_TAG = "deltas"
DELTAS_NOTES = (
    "Small updates that Mumina's in-app updater downloads by itself. "
    "**There is nothing to download here.** "
    "Get Mumina from the [latest release]({url}/releases/latest)."
)

# v10.1.1 and older clients always download the full file.
LAST_WITHOUT_DELTAS = (10, 1, 1)

# Written by the installer on the user's machine, or different in every build without a change.
INSTALLER_NOISE = {"uninstall.exe", "$PLUGINSDIR"}

# `latest.json` platform key -> end of the asset's name.
PLATFORMS = {
    "linux-x86_64": "_amd64.AppImage",
    "windows-x86_64": "_x64-setup.exe",
    "android-aarch64": "_android.apk",
}


class Skip(Exception):
    """This patch is not made; the reason is shown."""


@dataclasses.dataclass
class Patch:
    platform: str
    source: str
    path: Path
    size: int
    signature: str = ""


def run(*args: str | Path, **kwargs) -> str:
    done = subprocess.run(
        [str(a) for a in args], check=False, text=True, capture_output=True, **kwargs
    )
    if done.returncode != 0:
        raise Skip(f"{Path(str(args[0])).name} failed: {(done.stderr or done.stdout).strip()}")
    return done.stdout


def warn(message: str) -> None:
    prefix = "::warning::" if os.environ.get("GITHUB_ACTIONS") else "warning: "
    print(f"{prefix}{message}", flush=True)


def parse_stable(tag: str) -> tuple[int, int, int] | None:
    match = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)", tag)
    return tuple(int(n) for n in match.groups()) if match else None  # type: ignore[return-value]


def pick_sources(tags: list[str], version: str, count: int, after: tuple[int, ...]) -> list[str]:
    """The `count` newest stable versions before `version` whose clients know patches."""
    new = parse_stable(version)
    if new is None:
        return []
    old = {v for v in map(parse_stable, tags) if v is not None and after < v < new}
    return [".".join(map(str, v)) for v in sorted(old, reverse=True)[:count]]


def published_versions(repo: str) -> list[str]:
    out = run("gh", "release", "list", "-R", repo, "--exclude-drafts", "--exclude-pre-releases",
              "--limit", "50", "--json", "tagName")
    return [release["tagName"] for release in json.loads(out)]


def installed_files(root: Path) -> dict[str, Path]:
    return {
        str(p.relative_to(root)): p
        for p in root.rglob("*")
        if not p.is_symlink()
        and p.is_file()
        and p.relative_to(root).parts[0] not in INSTALLER_NOISE
    }


def unpack_installer(setup: Path, into: Path) -> dict[str, Path]:
    run("7z", "x", "-y", "-bso0", "-bsp0", f"-o{into}", setup)
    files = installed_files(into)
    if "Mumina.exe" not in files:
        raise Skip(f"no Mumina.exe in {setup.name}")
    return files


def same_installer_script(repo: str, old: str) -> bool:
    """Whether the installer would do the same things as the one that installed `old`."""
    before = run("gh", "api", "-H", "Accept: application/vnd.github.raw",
                 f"repos/{repo}/contents/{INSTALLER}?ref=v{old}")
    return before == (REPO_ROOT / INSTALLER).read_text(encoding="utf-8")


def windows_programs(repo: str, old: str, before: Path, after: Path, work: Path) -> tuple[Path, Path]:
    """The two Mumina.exe files, if nothing else that the installer writes has changed."""
    if not same_installer_script(repo, old):
        raise Skip("the installer itself changed")
    old_files = unpack_installer(before, work / "old")
    new_files = unpack_installer(after, work / "new")
    changed = sorted(
        name
        for name in old_files.keys() | new_files.keys()
        if name != "Mumina.exe"
        and not (
            name in old_files
            and name in new_files
            and filecmp.cmp(old_files[name], new_files[name], shallow=False)
        )
    )
    if changed:
        raise Skip(f"the installer also changes {', '.join(changed)}")
    return old_files["Mumina.exe"], new_files["Mumina.exe"]


def verify_downloaded_asset(asset: Path, sums_file: Path) -> None:
    expected = None
    for line in sums_file.read_text(encoding="utf-8").splitlines():
        parts = line.strip().split(None, 1)
        if len(parts) != 2:
            continue
        digest, fname = parts[0].lower(), parts[1].lstrip("*").strip()
        if fname == asset.name:
            expected = digest
            break
    if not expected:
        raise Skip(f"no checksum entry for {asset.name} in {sums_file.name}")
    hasher = hashlib.sha256()
    with asset.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            hasher.update(chunk)
    actual = hasher.hexdigest()
    if actual != expected:
        raise Skip(f"SHA-256 mismatch for {asset.name}: {actual} != {expected}")


def make_patch(args: argparse.Namespace, platform: str, old: str, new_asset: Path) -> Patch:
    with tempfile.TemporaryDirectory(dir=args.work) as tmp:
        work = Path(tmp)
        name = f"Mumina_{old}{PLATFORMS[platform]}"
        run(
            "gh",
            "release",
            "download",
            f"v{old}",
            "-R",
            args.repo,
            "-p",
            name,
            "-p",
            "SHA256SUMS.txt",
            "-D",
            work,
        )
        before, after = work / name, new_asset
        sums = work / "SHA256SUMS.txt"
        if not sums.is_file():
            raise Skip(f"missing SHA256SUMS.txt for v{old}")
        verify_downloaded_asset(before, sums)
        if platform.startswith("windows"):
            before, after = windows_programs(args.repo, old, before, after, work)
        # The name the client expects (`patch_file_name` in crates/mumina-delta/src/lib.rs).
        patch = args.out / f"Mumina_{old}_to_{args.version}_{platform}.mupatch"
        size = int(run(args.tool, "create", platform, old, args.version, before, after, patch))
        if size * 2 > new_asset.stat().st_size:
            patch.unlink()
            raise Skip(f"{size / 1e6:.1f} MB is more than half of the full download")
        return Patch(platform, old, patch, size)


def sign(args: argparse.Namespace, patch: Patch) -> None:
    run(args.tool, "sign", patch.path)
    signature = Path(f"{patch.path}.sig")
    patch.signature = signature.read_text(encoding="utf-8").strip()
    signature.unlink()
    if not patch.signature:
        raise Skip("empty signature")


def upload(repo: str, patches: list[Patch]) -> None:
    exists = subprocess.run(
        ["gh", "release", "view", DELTAS_TAG, "-R", repo], capture_output=True, check=False
    )
    if exists.returncode != 0:
        run("gh", "release", "create", DELTAS_TAG, "-R", repo, "--prerelease", "--latest=false",
            "--title", "In-app updates (nothing to download here)",
            "--notes", DELTAS_NOTES.format(url=f"https://github.com/{repo}"))
    run("gh", "release", "upload", DELTAS_TAG, "-R", repo, "--clobber", *(p.path for p in patches))


def create(args: argparse.Namespace) -> None:
    if parse_stable(args.version) is None:
        raise Skip(f"invalid release version: {args.version}")
    args.json.unlink(missing_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    after = (0, 0, 0) if args.any_source else LAST_WITHOUT_DELTAS
    sources = args.sources or pick_sources(
        published_versions(args.repo), args.version, args.count, after
    )
    jobs = []
    for platform, end in PLATFORMS.items():
        asset = args.assets / f"Mumina_{args.version}{end}"
        if asset.is_file():
            jobs += [(platform, old, asset) for old in sources]
        else:
            warn(f"no {asset.name}: no patches for {platform}")
    print(f"Patches to {args.version} from: {', '.join(sources) or 'none yet'}", flush=True)

    patches: list[Patch] = []
    # Each job takes up to about 1.2 GB of memory.
    with futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        running = {pool.submit(make_patch, args, *job): job for job in jobs}
        for done in futures.as_completed(running):
            platform, old, _ = running[done]
            try:
                patch = done.result()
                if not args.dry_run:
                    sign(args, patch)
                patches.append(patch)
                print(f"  {platform} {old}: {patch.size / 1e6:.1f} MB", flush=True)
            except (Skip, OSError, ValueError) as e:
                warn(f"no {platform} patch from {old}: {e}")

    if patches and not args.dry_run:
        upload(args.repo, patches)
    manifest: dict[str, list[dict[str, object]]] = {}
    for p in sorted(patches, key=lambda p: parse_stable(p.source) or (), reverse=True):
        base = f"https://github.com/{args.repo}/releases/download/{DELTAS_TAG}"
        manifest.setdefault(p.platform, []).append(
            {"from": p.source, "url": f"{base}/{p.path.name}", "size": p.size,
             "signature": p.signature}
        )
    # Last, so that it only names patches that clients can download.
    args.json.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


def outdated(names: list[str], version: str) -> list[str]:
    return [n for n in names if n.endswith(".mupatch") and f"_to_{version}_" not in n]


def prune(args: argparse.Namespace) -> None:
    """Delete patches to older releases: nobody is offered those any more."""
    if parse_stable(args.version) is None:
        return
    view = subprocess.run(
        ["gh", "release", "view", DELTAS_TAG, "-R", args.repo, "--json", "assets"],
        capture_output=True, text=True, check=False,
    )
    if view.returncode != 0:
        return
    names = [asset["name"] for asset in json.loads(view.stdout)["assets"]]
    for name in outdated(names, args.version):
        run("gh", "release", "delete-asset", DELTAS_TAG, name, "-R", args.repo, "--yes")
        print(f"Deleted {name}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=["create", "prune"])
    parser.add_argument("--version", required=True)
    parser.add_argument("--repo", default=os.environ.get("REPO", "Swamper420/Mumina"))
    parser.add_argument("--assets", type=Path, default=Path("release"), help="the new release")
    parser.add_argument("--out", type=Path, default=Path("deltas"))
    parser.add_argument("--json", type=Path, default=Path("deltas.json"))
    parser.add_argument("--tool", type=Path, default=REPO_ROOT / "target/release/mumina-delta")
    parser.add_argument("--work", type=Path, default=None, help="folder for temporary files")
    parser.add_argument("--count", type=int, default=5, help="releases to patch from")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--sources", nargs="*", help="patch from these versions only")
    parser.add_argument("--any-source", action="store_true",
                        help="also patch from releases whose clients cannot use patches")
    parser.add_argument("--dry-run", action="store_true", help="do not sign or upload")
    args = parser.parse_args()
    args.version = args.version.removeprefix("v")
    needed = ["gh"] if args.command == "prune" else ["gh", "7z"]
    if missing := [tool for tool in needed if not shutil.which(tool)]:
        print(f"missing: {', '.join(missing)}", file=sys.stderr)
        return 1
    try:
        (create if args.command == "create" else prune)(args)
    except Skip as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
