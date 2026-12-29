//! Compiles the WASAPI process-loopback shim (`csrc/mumina_loopback.cpp`) for Windows targets
//! (Windows SDK headers only; no third-party dependency). Linux uses the runtime-loaded PipeWire shim.

use std::env;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(mumina_loopback)");
    println!("cargo::rustc-check-cfg=cfg(mumina_pipewire)");
    if env::var_os("CARGO_FEATURE_DEVICES").is_some() {
        build_pipewire_capture();
    }
    println!("cargo:rerun-if-changed=csrc/mumina_loopback.cpp");
    if env::var_os("CARGO_FEATURE_DEVICES").is_none()
        || !env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
    {
        return;
    }
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .file("csrc/mumina_loopback.cpp")
        .warnings(false);
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        build.flag("/std:c++17").flag("/EHsc");
    } else {
        build.flag("-std=c++17");
    }
    build.compile("mumina_loopback");
    println!("cargo:rustc-link-lib=mmdevapi");
    println!("cargo:rustc-link-lib=ole32");
    println!("cargo:rustc-cfg=mumina_loopback");
}

fn build_pipewire_capture() {
    println!("cargo:rerun-if-changed=csrc/mumina_pw_audio.c");
    println!("cargo:rerun-if-changed=csrc/mumina_pw_audio_tests.h");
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
                "cargo:warning=PipeWire development headers not found; this build cannot share sound"
            );
            return;
        }
    };
    cc::Build::new()
        .file("csrc/mumina_pw_audio.c")
        .includes(headers)
        .flag("-std=gnu11")
        .warnings(false)
        .compile("mumina_pw_audio");
    println!("cargo:rustc-link-lib=dl");
    println!("cargo:rustc-cfg=mumina_pipewire");
}
