#!/usr/bin/env bash
# Build the mksquashfs that packs the AppImage.
#
# usage: build-mksquashfs.sh <out-file>
#
# It is the one in appimagetool 1.9.1, but with the zstd release that the client contains. Only
# then can the client reproduce an AppImage's compressed blocks from a small patch
# (crates/mumina-delta/src/layout.rs). ZSTD_VERSION and the `zstd-sys` pin in Cargo.toml go
# together; a test in mumina-delta compares them.
set -euo pipefail

SQUASHFS_VERSION=4.6.1
SQUASHFS_SHA256=9c4974e07c61547dae14af4ed1f358b7d04618ae194e54d6be72ee126f0d2f53
ZSTD_VERSION=1.5.7
ZSTD_SHA256=eb33e51f49a15e023950cd7825ca74a4a2b43db8354825ac24fc1b7ee09e6fa3

out="$(realpath -m "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"

fetch() {
  curl -sSfL --retry 5 --retry-delay 5 -o "$1.tar.gz" "$2"
  echo "$3  $1.tar.gz" | sha256sum -c -
  mkdir "$1"
  tar -xzf "$1.tar.gz" -C "$1" --strip-components=1
}
fetch zstd "https://github.com/facebook/zstd/releases/download/v$ZSTD_VERSION/zstd-$ZSTD_VERSION.tar.gz" "$ZSTD_SHA256"
fetch squashfs "https://github.com/plougher/squashfs-tools/archive/refs/tags/$SQUASHFS_VERSION.tar.gz" "$SQUASHFS_SHA256"

make -C zstd/lib -j"$(nproc)" libzstd.a > /dev/null
# Only the static library is there to link with, whatever zstd the system has.
make -C squashfs/squashfs-tools -j"$(nproc)" mksquashfs \
  GZIP_SUPPORT=0 XZ_SUPPORT=0 LZO_SUPPORT=0 LZ4_SUPPORT=0 ZSTD_SUPPORT=1 COMP_DEFAULT=zstd \
  EXTRA_CFLAGS="-I$work/zstd/lib" LDFLAGS="-L$work/zstd/lib" > /dev/null
mkdir -p "$(dirname "$out")"
install -m 755 squashfs/squashfs-tools/mksquashfs "$out"
