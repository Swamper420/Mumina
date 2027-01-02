#!/usr/bin/env bash
# Build a signed Mumina APK without Gradle: cargo (NDK clang) -> libmumina_android.so,
# aapt2 -> resources/manifest + R.java, javac + d8 -> classes.dex, zipalign + apksigner.
#
# Usage: apps/android/build-apk.sh [--debug|--release] [--clippy] [--abi arm64-v8a|x86_64]... [--out DIR]
#   --clippy  Only lint the Android build (mumina-android + mumina-desktop, -D warnings).
#             Uses the debug profile unless --release is given.
#
# Environment:
#   ANDROID_HOME          Android SDK (build-tools 35, platforms;android-35, NDK).
#   ANDROID_NDK_HOME      NDK (default: newest under $ANDROID_HOME/ndk).
#   ANDROID_KEYSTORE      Keystore used to sign (default: debug key, generated on first use).
#   ANDROID_KEY_ALIAS     Key alias (default: mumina).
#   ANDROID_KEYSTORE_PASS Keystore & key password (default: "android" for the debug key).
#   MUMINA_ANDROID_ASSETS Optional directory copied into the APK's assets/ (e.g. models/).
#   MUMINA_ANDROID_LIBS   Optional directory with extra native libs per ABI
#                         (<dir>/<abi>/libonnxruntime.so) for DPDFNet noise cancellation.
#   MUMINA_ANDROID_FFMPEG Optional output directory of build-ffmpeg.sh (<dir>/<abi>/): compiles
#                         the FFmpeg shim against it and bundles its libraries (H.264 screen
#                         share decoding, chat video playback, watch parties).
#   CARGO_BUILD_JOBS      Parallel cargo jobs (default: from the CPU cores and free memory).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/apps/android"
PROFILE=""
CLIPPY=0
ABIS=()
OUT="$ROOT/target/android"
while [ $# -gt 0 ]; do
    case "$1" in
        --debug) PROFILE=debug ;;
        --release) PROFILE=release ;;
        --clippy) CLIPPY=1 ;;
        --abi) [ $# -ge 2 ] || { echo "missing value for --abi" >&2; exit 2; }; ABIS+=("$2"); shift ;;
        --out) [ $# -ge 2 ] || { echo "missing value for --out" >&2; exit 2; }; OUT="$2"; shift ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
    shift
done
[ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64-v8a)
if [ -z "$PROFILE" ]; then
    # Linting needs no optimized dependencies.
    [ "$CLIPPY" = 1 ] && PROFILE=debug || PROFILE=release
fi

# The generated UI crate alone can take about 10 GB, so keep that free and allow one more job
# per 2 GB beyond it.
default_jobs() {
    local cores available_gb jobs
    cores="$(nproc)"
    available_gb="$(awk '/^MemAvailable:/ { print int($2 / 1048576) }' /proc/meminfo)"
    jobs=$(((available_gb - 10) / 2))
    [ "$jobs" -le "$cores" ] || jobs="$cores"
    [ "$jobs" -ge 1 ] || jobs=1
    echo "$jobs"
}
JOBS="${CARGO_BUILD_JOBS:-$(default_jobs)}"
# Absolute: LIBOPUS_LIB_DIR and other paths under $OUT are read by build scripts that run in
# their own crate directory (CI passes `--out dist`).
mkdir -p "$OUT"
OUT="$(realpath "$OUT")"

: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)"
fi
export ANDROID_NDK_HOME ANDROID_NDK_ROOT="$ANDROID_NDK_HOME" ANDROID_NDK="$ANDROID_NDK_HOME"
BUILD_TOOLS="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
if [ -f "$ANDROID_HOME/platforms/android-35/android.jar" ]; then
    PLATFORM="$ANDROID_HOME/platforms/android-35"
else
    PLATFORM="$(ls -d "$ANDROID_HOME"/platforms/android-* 2>/dev/null | sort -V | tail -1 || true)"
fi
ANDROID_JAR="${PLATFORM:+$PLATFORM/android.jar}"
if [ "$CLIPPY" != 1 ]; then
    [ -n "$ANDROID_JAR" ] && [ -f "$ANDROID_JAR" ] \
        || { echo "missing android.jar under $ANDROID_HOME/platforms (sdkmanager 'platforms;android-35')" >&2; exit 1; }
fi
TC="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64"
MIN_API=26

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
NUM="${VERSION%%-*}"
IFS=. read -r MAJ MIN PAT <<< "$NUM"
VERSION_CODE=$((MAJ * 1000000 + MIN * 1000 + PAT))

WORK="$OUT/work"
rm -rf "$WORK"
mkdir -p "$WORK"/{apk/lib,classes,dex,res,generated}

# libopus (static) for libopus_sys: its own build would find the host's libopus through
# pkg-config or cannot cross-compile, so build the pinned release with the NDK's CMake toolchain.
OPUS_VERSION=1.5.2
OPUS_SHA256=65c1d2f78b9f2fb20082c38cbe47c951ad5839345876e46941612ee87f9a7ce1
build_opus() {
    local abi="$1" prefix="$OUT/opus/$1"
    if [ -f "$prefix/lib/libopus.a" ]; then
        return
    fi
    local tarball="$OUT/opus-$OPUS_VERSION.tar.gz"
    if [ ! -f "$tarball" ]; then
        curl -sSfL --retry 3 --connect-timeout 20 --speed-limit 1024 --speed-time 60 -o "$tarball.part" \
            "https://downloads.xiph.org/releases/opus/opus-$OPUS_VERSION.tar.gz"
        mv "$tarball.part" "$tarball"
    fi
    echo "$OPUS_SHA256  $tarball" | sha256sum -c -
    local src="$OUT/opus-src-$abi"
    rm -rf "$src"
    mkdir -p "$src"
    tar -xzf "$tarball" -C "$src" --strip-components=1
    cmake -S "$src" -B "$src/build" \
        -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
        -DANDROID_ABI="$abi" -DANDROID_PLATFORM="android-$MIN_API" \
        -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib \
        -DBUILD_SHARED_LIBS=OFF -DOPUS_BUILD_PROGRAMS=OFF -DOPUS_BUILD_TESTING=OFF \
        -DBUILD_TESTING=OFF > /dev/null
    cmake --build "$src/build" --target install -j "$JOBS" > /dev/null
    rm -rf "$src"
}

# ---- Native library ------------------------------------------------------------------------
for ABI in "${ABIS[@]}"; do
    case "$ABI" in
        arm64-v8a)
            TRIPLE=aarch64-linux-android
            TARGET_CPU_FLAGS="-C target-feature=+lse,+crc,+rdm,+dotprod"
            ;;
        x86_64)
            TRIPLE=x86_64-linux-android
            TARGET_CPU_FLAGS="-C target-cpu=x86-64-v3"
            ;;
        *) echo "unsupported ABI $ABI" >&2; exit 2 ;;
    esac
    ENV_TRIPLE="${TRIPLE//-/_}"
    UPPER="$(echo "$ENV_TRIPLE" | tr '[:lower:]' '[:upper:]')"
    export "CC_$ENV_TRIPLE=$TC/bin/$TRIPLE$MIN_API-clang"
    export "CXX_$ENV_TRIPLE=$TC/bin/$TRIPLE$MIN_API-clang++"
    export "AR_$ENV_TRIPLE=$TC/bin/llvm-ar"
    export "CARGO_TARGET_${UPPER}_LINKER=$TC/bin/$TRIPLE$MIN_API-clang"
    # 16 KiB page alignment (required on Android 15+ devices with 16 KiB pages). The C++ in
    # oboe (cpal's AAudio/OpenSL backend) needs the NDK's static libc++ linked in explicitly.
    export "CARGO_TARGET_${UPPER}_RUSTFLAGS=$TARGET_CPU_FLAGS -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-lc++_static -C link-arg=-lc++abi"
    # The cc crate defaults to libc++_shared for Android C++ (the FFmpeg shim): keep a single,
    # static C++ runtime in the library instead.
    export "CXXSTDLIB_$ENV_TRIPLE=c++_static"

    FFMPEG_ABI_DIR=""
    if [ -n "${MUMINA_ANDROID_FFMPEG:-}" ]; then
        # Absolute: build scripts run in their own crate directory.
        FFMPEG_ABI_DIR="$(realpath "$MUMINA_ANDROID_FFMPEG")/$ABI"
        [ -f "$FFMPEG_ABI_DIR/include/libavcodec/avcodec.h" ] \
            || { echo "no FFmpeg build for $ABI in $MUMINA_ANDROID_FFMPEG (build-ffmpeg.sh)" >&2; exit 1; }
    fi

    build_opus "$ABI"
    export LIBOPUS_LIB_DIR="$OUT/opus/$ABI" LIBOPUS_STATIC=1 LIBOPUS_NO_PKG=1

    CARGO_ARGS=(-j "$JOBS" --target "$TRIPLE" -p mumina-android --locked)
    [ "$PROFILE" = release ] && CARGO_ARGS+=(--release)
    CARGO_CMD=(build "${CARGO_ARGS[@]}")
    # Selecting the desktop package explicitly would otherwise re-enable Arcade on Android.
    [ "$CLIPPY" = 1 ] && CARGO_CMD=(clippy "${CARGO_ARGS[@]}" -p mumina-desktop --no-default-features -- -D warnings)
    if [ -n "$FFMPEG_ABI_DIR" ]; then
        (cd "$ROOT" && MUMINA_FFMPEG_DIR="$FFMPEG_ABI_DIR" MUMINA_REQUIRE_FFMPEG=1 \
            cargo "${CARGO_CMD[@]}")
    else
        echo "Android video: MediaCodec only. File playback and FFmpeg software fallback are disabled."
        (cd "$ROOT" && MUMINA_DISABLE_FFMPEG=1 cargo "${CARGO_CMD[@]}")
    fi
    [ "$CLIPPY" = 1 ] && continue

    LIBDIR="$WORK/apk/lib/$ABI"
    mkdir -p "$LIBDIR"
    SO="$ROOT/target/$TRIPLE/$PROFILE/libmumina_android.so"
    if [ "$PROFILE" = release ]; then
        "$TC/bin/llvm-strip" --strip-unneeded -o "$LIBDIR/libmumina_android.so" "$SO"
    else
        cp "$SO" "$LIBDIR/"
    fi
    if "$TC/bin/llvm-readelf" -d "$LIBDIR/libmumina_android.so" | grep -q 'libc++_shared.so'; then
        cp "$TC/sysroot/usr/lib/$TRIPLE/libc++_shared.so" "$LIBDIR/"
    fi
    if [ -n "${MUMINA_ANDROID_LIBS:-}" ] && [ -d "$MUMINA_ANDROID_LIBS/$ABI" ]; then
        cp "$MUMINA_ANDROID_LIBS/$ABI"/*.so "$LIBDIR/"
    fi
    if [ -n "$FFMPEG_ABI_DIR" ]; then
        cp "$FFMPEG_ABI_DIR"/lib*.so "$LIBDIR/"
    fi
done

if [ "$CLIPPY" = 1 ]; then
    rm -rf "$WORK"
    echo "Android clippy passed for ${ABIS[*]}"
    exit 0
fi

# ---- Resources, manifest and assets ------------------------------------------------------------
"$BUILD_TOOLS/aapt2" compile --dir "$HERE/res" -o "$WORK/res/res.zip"
LINK_ARGS=(link --java "$WORK/generated" -I "$ANDROID_JAR" --manifest "$HERE/AndroidManifest.xml"
    --min-sdk-version "$MIN_API" --target-sdk-version 35
    --version-code "$VERSION_CODE" --version-name "$VERSION"
    -o "$WORK/base.apk" "$WORK/res/res.zip")
if [ -n "${MUMINA_ANDROID_ASSETS:-}" ] && [ -d "$MUMINA_ANDROID_ASSETS" ]; then
    LINK_ARGS+=(-A "$MUMINA_ANDROID_ASSETS")
fi
"$BUILD_TOOLS/aapt2" "${LINK_ARGS[@]}"

# ---- Java -> dex -----------------------------------------------------------------------------
javac -encoding UTF-8 --release 11 -classpath "$ANDROID_JAR" -d "$WORK/classes" \
    $(find "$HERE/java" "$WORK/generated" -name '*.java')
"$BUILD_TOOLS/d8" --min-api "$MIN_API" --lib "$ANDROID_JAR" --output "$WORK/dex" \
    $( [ "$PROFILE" = release ] && echo --release ) $(find "$WORK/classes" -name '*.class')

cp "$WORK/base.apk" "$WORK/unaligned.apk"
cp "$WORK/dex/classes.dex" "$WORK/apk/"
# Native libraries stay uncompressed (extractNativeLibs=false) and are page-aligned below.
python3 - "$WORK/unaligned.apk" "$WORK/apk" <<'PY'
import os, sys, zipfile
apk, root = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(apk, "a") as z:
    for dirpath, _, files in os.walk(os.path.join(root, "lib")):
        for f in sorted(files):
            path = os.path.join(dirpath, f)
            z.write(path, os.path.relpath(path, root), compress_type=zipfile.ZIP_STORED)
    z.write(os.path.join(root, "classes.dex"), "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
PY
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$WORK/unaligned.apk" "$WORK/aligned.apk"

# ---- Sign --------------------------------------------------------------------------------------
KEYSTORE="${ANDROID_KEYSTORE:-}"
ALIAS="${ANDROID_KEY_ALIAS:-mumina}"
PASS="${ANDROID_KEYSTORE_PASS:-}"
if [ -z "$KEYSTORE" ]; then
    KEYSTORE="$HOME/.android/mumina-debug.keystore"
    PASS=android
    if [ ! -f "$KEYSTORE" ]; then
        mkdir -p "$(dirname "$KEYSTORE")"
        keytool -genkeypair -keystore "$KEYSTORE" -storepass "$PASS" -keypass "$PASS" \
            -alias "$ALIAS" -keyalg RSA -keysize 3072 -validity 10000 \
            -dname "CN=Mumina Debug" > /dev/null
    fi
    echo "Signing with the debug key $KEYSTORE (set ANDROID_KEYSTORE for releases)."
fi
[ -n "$PASS" ] || { echo "ANDROID_KEYSTORE_PASS is required with ANDROID_KEYSTORE" >&2; exit 1; }

SUFFIX=""
[ "$PROFILE" = debug ] && SUFFIX="-debug"
APK="$OUT/Mumina_${VERSION}_android${SUFFIX}.apk"
export ANDROID_KEYSTORE_PASS="$PASS"
"$BUILD_TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$ALIAS" \
    --ks-pass env:ANDROID_KEYSTORE_PASS --key-pass env:ANDROID_KEYSTORE_PASS \
    --out "$APK" "$WORK/aligned.apk"
"$BUILD_TOOLS/apksigner" verify "$APK"
rm -f "$APK.idsig"
echo "$APK"
