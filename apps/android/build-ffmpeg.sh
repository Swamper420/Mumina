#!/usr/bin/env bash
# Cross-compile the LGPL FFmpeg shared libraries Mumina's shims load at runtime (H.264 screen
# share decoding, chat attachment & watch party playback, the video editor) for one Android ABI.
#
# Usage: apps/android/build-ffmpeg.sh <arm64-v8a|x86_64> <out-dir>
#   -> <out-dir>/<abi>/lib{avutil,avcodec,avformat,swscale,swresample}.so
#      <out-dir>/<abi>/include  (headers for the mumina-video shim: MUMINA_FFMPEG_DIR)
#
# The source tarball is pinned by SHA-256 (verified against the FFmpeg release signing key,
# FCF9 86EA 15E6 E293 A564 4F10 B432 2F04 D676 58D8, when it was pinned). Only the LGPL parts
# are built: no GPL or nonfree components. `patches/ffmpeg-*.patch` are applied to it.
set -euo pipefail

FFMPEG_VERSION=9.1
FFMPEG_SHA256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
MIN_API=26
PATCHES="$(cd "$(dirname "$0")/patches" && pwd)"

ABI="${1:?ABI (arm64-v8a or x86_64)}"
OUT="$(mkdir -p "${2:?output directory}" && cd "$2" && pwd)"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)"
fi
TC="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64"

case "$ABI" in
    arm64-v8a) ARCH=aarch64; TRIPLE=aarch64-linux-android; CPU=armv8-a; EXTRA=() ;;
    # The emulator ABI: no nasm needed (x86 asm off), it is only for testing.
    x86_64) ARCH=x86_64; TRIPLE=x86_64-linux-android; CPU=x86-64; EXTRA=(--disable-x86asm) ;;
    *) echo "unsupported ABI $ABI" >&2; exit 2 ;;
esac

PREFIX="$OUT/$ABI"
# What was built with other options is built again.
BUILT_BY="$(cat "$0" "$PATCHES"/ffmpeg-*.patch | sha256sum | cut -d' ' -f1)"
if [ "$(cat "$PREFIX/built-by" 2>/dev/null)" = "$BUILT_BY" ]; then
    echo "FFmpeg $FFMPEG_VERSION for $ABI already built in $PREFIX"
    exit 0
fi

WORK="$OUT/work-$ABI"
rm -rf "$WORK"
mkdir -p "$WORK"
TARBALL="$OUT/ffmpeg-$FFMPEG_VERSION.tar.xz"
if [ ! -f "$TARBALL" ]; then
    curl -sSfL --retry 3 --connect-timeout 20 --speed-limit 1024 --speed-time 60 -o "$TARBALL.part" "https://ffmpeg.org/releases/ffmpeg-$FFMPEG_VERSION.tar.xz"
    mv "$TARBALL.part" "$TARBALL"
fi
echo "$FFMPEG_SHA256  $TARBALL" | sha256sum -c -
tar -xf "$TARBALL" -C "$WORK" --strip-components=1

cd "$WORK"
for patch in "$PATCHES"/ffmpeg-*.patch; do
    patch -p1 --fuzz=0 < "$patch"
done
./configure \
    --prefix="$WORK/install" \
    --target-os=android \
    --arch="$ARCH" \
    --cpu="$CPU" \
    --enable-cross-compile \
    --cc="$TC/bin/$TRIPLE$MIN_API-clang" \
    --cxx="$TC/bin/$TRIPLE$MIN_API-clang++" \
    --ar="$TC/bin/llvm-ar" \
    --nm="$TC/bin/llvm-nm" \
    --ranlib="$TC/bin/llvm-ranlib" \
    --strip="$TC/bin/llvm-strip" \
    --extra-ldflags="-Wl,-z,max-page-size=16384" \
    --enable-shared --disable-static --enable-pic \
    --disable-programs --disable-doc --disable-debug \
    --disable-avdevice --disable-avfilter --disable-network \
    --disable-encoders --disable-muxers --disable-devices --disable-filters \
    --enable-jni --enable-mediacodec \
    --enable-encoder=aac,h264_mediacodec,hevc_mediacodec --enable-muxer=mp4 \
    --disable-protocols --enable-protocol=file --enable-protocol=pipe \
    --disable-bsfs --enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,aac_adtstoasc,extract_extradata \
    --enable-bsf=h264_metadata,hevc_metadata,vp9_superframe,vp9_superframe_split,av1_frame_split \
    "${EXTRA[@]}"
make -j"${FFMPEG_JOBS:-4}"
make install

mkdir -p "$PREFIX"
for lib in avutil avcodec avformat swscale swresample; do
    "$TC/bin/llvm-strip" --strip-unneeded -o "$PREFIX/lib$lib.so" "$WORK/install/lib/lib$lib.so"
done
rm -rf "$PREFIX/include"
cp -r "$WORK/install/include" "$PREFIX/include"
cp "$WORK/COPYING.LGPLv2.1" "$PREFIX/FFMPEG-LICENSE.txt"
echo "$BUILT_BY" > "$PREFIX/built-by"
cd "$OUT"
rm -rf "$WORK"
echo "FFmpeg $FFMPEG_VERSION for $ABI: $PREFIX"
