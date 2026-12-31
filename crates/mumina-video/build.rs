//! Compiles the runtime-loaded FFmpeg shim (`csrc/mumina_ffmpeg*.cpp`) when FFmpeg headers exist.
//!
//! Header discovery order:
//! 1. `MUMINA_FFMPEG_DIR` (expects `<dir>/include/libavcodec/avcodec.h`; used by release CI for
//!    the bundled LGPL FFmpeg build).
//! 2. `pkg-config` for `libavcodec`, `libavutil`, `libswscale` (development machines).
//!
//! `csrc/mumina_pipewire.c` (screen capture on Wayland) needs the headers of `libpipewire-0.3`,
//! found with `pkg-config`. `MUMINA_REQUIRE_PIPEWIRE=1` makes them mandatory. That library is
//! opened at runtime too.
//!
//! FFmpeg is never linked: the shim `dlopen`s the libraries at runtime. When no headers are found
//! the crate still builds and reports the H.264 codec as unavailable, unless
//! `MUMINA_REQUIRE_FFMPEG=1` is set, in which case the build fails loudly.

use std::env;
use std::path::PathBuf;

/// The FFmpeg shim. `mumina_media.cpp` (chat videos) compiles to an "unavailable" stub when the
/// libavformat/libswresample headers are absent.
const FFMPEG_SOURCES: [&str; 11] = [
    "csrc/mumina_ffmpeg.cpp",
    "csrc/mumina_ffmpeg_encoder.cpp",
    "csrc/mumina_ffmpeg_decoder.cpp",
    "csrc/mumina_ffmpeg_vaapi.cpp",
    "csrc/mumina_ffmpeg_dmabuf.cpp",
    "csrc/mumina_media.cpp",
    "csrc/mumina_media_video.cpp",
    "csrc/mumina_media_turn.cpp",
    "csrc/mumina_convert.cpp",
    "csrc/mumina_convert_encode.cpp",
    "csrc/mumina_convert_try.cpp",
];

/// The Windows shims that need nothing but the Windows SDK.
const WINDOWS_SOURCES: [&str; 5] = [
    "csrc/mumina_d3d11.cpp",
    "csrc/mumina_d3d11_pointer.cpp",
    "csrc/mumina_d3d11_convert.cpp",
    "csrc/mumina_dxgi.cpp",
    "csrc/mumina_camera.cpp",
];
const WINDOWS_HEADERS: [&str; 3] = [
    "csrc/mumina_d3d11.h",
    "csrc/mumina_d3d11_pointer.h",
    "csrc/mumina_d3d11_convert.h",
];
/// Direct3D 11 pictures into and out of FFmpeg.
const FFMPEG_D3D11_SOURCE: &str = "csrc/mumina_d3d11_ffmpeg.cpp";

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rerun-if-changed=csrc/mumina_v4l2.c");
        cc::Build::new()
            .file("csrc/mumina_v4l2.c")
            .flag("-std=gnu11")
            .compile("mumina_v4l2");
    }
    println!("cargo::rustc-check-cfg=cfg(mumina_ffmpeg)");
    println!("cargo::rustc-check-cfg=cfg(mumina_dxgi)");
    println!("cargo::rustc-check-cfg=cfg(mumina_pipewire)");
    build_windows_shims();
    build_pipewire_capture();

    println!("cargo:rerun-if-changed=csrc/mumina_ffmpeg_internal.h");
    println!("cargo:rerun-if-changed=csrc/mumina_media_internal.h");
    println!("cargo:rerun-if-changed=csrc/mumina_convert_internal.h");
    for file in FFMPEG_SOURCES {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rerun-if-changed={FFMPEG_D3D11_SOURCE}");
    println!("cargo:rerun-if-env-changed=MUMINA_FFMPEG_DIR");
    println!("cargo:rerun-if-env-changed=MUMINA_REQUIRE_FFMPEG");
    println!("cargo:rerun-if-env-changed=MUMINA_DISABLE_FFMPEG");

    let require = env::var("MUMINA_REQUIRE_FFMPEG").is_ok_and(|v| v == "1");
    if env::var("MUMINA_DISABLE_FFMPEG").is_ok_and(|v| v == "1") {
        assert!(
            !require,
            "MUMINA_REQUIRE_FFMPEG and MUMINA_DISABLE_FFMPEG are mutually exclusive"
        );
        // The APK builder reports its selected codec configuration. Android
        // has a standalone MediaCodec backend even without bundled FFmpeg.
        if !env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android") {
            println!("cargo:warning=FFmpeg hardware codec disabled via MUMINA_DISABLE_FFMPEG=1");
        }
        return;
    }

    let include_dirs = match find_ffmpeg_includes() {
        Some(dirs) => dirs,
        None => {
            assert!(
                !require,
                "MUMINA_REQUIRE_FFMPEG=1 but FFmpeg headers (libavcodec, libavutil, libswscale) were not found; set MUMINA_FFMPEG_DIR or install FFmpeg development packages"
            );
            println!(
                "cargo:warning=FFmpeg development headers not found; H.264 disabled, this build cannot share or watch screens"
            );
            return;
        }
    };

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .files(FFMPEG_SOURCES)
        .define("__STDC_CONSTANT_MACROS", None)
        .warnings(false);
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        build.file(FFMPEG_D3D11_SOURCE);
    }
    for dir in &include_dirs {
        build.include(dir);
    }
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        build.flag("/std:c++17").flag("/EHsc");
    } else {
        build.flag("-std=c++17").flag("-fno-exceptions");
    }
    build.compile("mumina_ffmpeg");

    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rustc-link-lib=dl");
    }
    println!("cargo:rustc-cfg=mumina_ffmpeg");
}

fn build_pipewire_capture() {
    println!("cargo:rerun-if-changed=csrc/mumina_pipewire.c");
    println!("cargo:rerun-if-env-changed=MUMINA_REQUIRE_PIPEWIRE");
    if !env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        return;
    }
    let probed = pkg_config::Config::new()
        .cargo_metadata(false)
        .env_metadata(false)
        .probe("libpipewire-0.3");
    let headers = match probed {
        Ok(library) => library.include_paths,
        Err(err) => {
            assert!(
                !env::var("MUMINA_REQUIRE_PIPEWIRE").is_ok_and(|v| v == "1"),
                "MUMINA_REQUIRE_PIPEWIRE=1 but the PipeWire headers were not found: {err}"
            );
            println!(
                "cargo:warning=PipeWire development headers not found; this build cannot share Wayland screens"
            );
            return;
        }
    };
    cc::Build::new()
        .file("csrc/mumina_pipewire.c")
        .includes(headers)
        .flag("-std=gnu11")
        .warnings(false)
        .compile("mumina_pipewire");
    println!("cargo:rustc-link-lib=dl");
    println!("cargo:rustc-cfg=mumina_pipewire");
}

/// Screen and camera capture and Direct3D 11 pictures (Windows SDK headers only; no third-party
/// dependency).
fn build_windows_shims() {
    for file in WINDOWS_SOURCES.iter().chain(&WINDOWS_HEADERS) {
        println!("cargo:rerun-if-changed={file}");
    }
    if !env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        return;
    }
    let mut build = cc::Build::new();
    build.cpp(true).files(WINDOWS_SOURCES).warnings(false);
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        build.flag("/std:c++17").flag("/EHsc");
    } else {
        build.flag("-std=c++17");
    }
    build.compile("mumina_dxgi");
    for lib in ["mf", "mfplat", "mfreadwrite", "mfuuid", "ole32", "uuid"] {
        println!("cargo:rustc-link-lib={lib}");
    }
    println!("cargo:rustc-link-lib=d3d11");
    println!("cargo:rustc-link-lib=dxgi");
    println!("cargo:rustc-cfg=mumina_dxgi");
}

fn find_ffmpeg_includes() -> Option<Vec<PathBuf>> {
    if let Ok(dir) = env::var("MUMINA_FFMPEG_DIR") {
        let include = PathBuf::from(dir).join("include");
        if include.join("libavcodec").join("avcodec.h").is_file() {
            return Some(vec![include]);
        }
        println!(
            "cargo:warning=MUMINA_FFMPEG_DIR is set but {} has no libavcodec/avcodec.h",
            include.display()
        );
        return None;
    }

    let mut dirs: Vec<PathBuf> = Vec::new();
    for lib in ["libavcodec", "libavutil", "libswscale"] {
        let probed = pkg_config::Config::new()
            .cargo_metadata(false)
            .env_metadata(false)
            .probe(lib)
            .ok()?;
        for path in probed.include_paths {
            if !dirs.contains(&path) {
                dirs.push(path);
            }
        }
    }
    // pkg-config may report no include path when headers live in the default /usr/include.
    Some(dirs)
}
