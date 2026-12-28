//! Compiles the WASAPI process-loopback shim (`csrc/mumina_loopback.cpp`) for Windows targets
//! (Windows SDK headers only; no third-party dependency). Other targets build nothing here.

use std::env;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(mumina_loopback)");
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
