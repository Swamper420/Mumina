#!/usr/bin/env bash
# Build the Mumina desktop AppImage.
#
# usage: build-appimage.sh <binary> <resources-dir> <version> <out-dir>
#
#   <resources-dir> holds what lands in usr/lib/Mumina (see `resource_dirs()` in
#   apps/desktop/src/main.rs): libonnxruntime.so.1, models/, ffmpeg/.
#
# Needs `patchelf` and `appimagetool` on PATH, and APPIMAGE_RUNTIME pointing to a pinned
# type2 runtime file (so appimagetool never downloads one).
set -euo pipefail

bin=$1 res=$2 version=$3 out=$4
here="$(cd "$(dirname "$0")" && pwd)"
icons="$here/../../icons"
case "$(uname -m)" in
  x86_64) arch=x86_64 suffix=amd64 ;;
  aarch64) arch=aarch64 suffix=aarch64 ;;
  *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

appdir="$(mktemp -d)/Mumina.AppDir"
trap 'rm -rf "$(dirname "$appdir")"' EXIT
mkdir -p "$appdir/usr/bin" "$appdir/usr/lib/Mumina" \
  "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/128x128/apps"

install -m 755 "$bin" "$appdir/usr/bin/mumina-desktop"
cp -r "$res"/. "$appdir/usr/lib/Mumina/"

# libopus is the one non-baseline system library the client links; ship it beside the binary.
opus=$(ldd "$bin" | awk '/libopus\.so/ {print $3}')
if [ -n "$opus" ]; then
  cp -L "$opus" "$appdir/usr/lib/"
fi
patchelf --set-rpath '$ORIGIN/../lib' "$appdir/usr/bin/mumina-desktop"

install -m 755 "$here/AppRun" "$appdir/AppRun"
install -m 644 "$here/mumina.desktop" "$appdir/mumina.desktop"
install -m 644 "$here/mumina.desktop" "$appdir/usr/share/applications/mumina.desktop"
install -m 644 "$icons/128x128.png" "$appdir/mumina.png"
install -m 644 "$icons/128x128.png" "$appdir/usr/share/icons/hicolor/128x128/apps/mumina.png"
ln -s mumina.png "$appdir/.DirIcon"

mkdir -p "$out"
ARCH=$arch appimagetool --no-appstream --runtime-file "$APPIMAGE_RUNTIME" \
  "$appdir" "$out/Mumina_${version}_${suffix}.AppImage"
