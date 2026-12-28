//! Embeds pre-built PWA assets from `apps/web/dist/` when `mumina-server` is compiled with
//! `--features web`. Never runs WASM builds itself; use `scripts/build-web.sh` to refresh `dist/`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_WEB");
    if env::var_os("CARGO_FEATURE_WEB").is_none() {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let dist_dir = manifest_dir
        .join("..")
        .join("..")
        .join("apps")
        .join("web")
        .join("dist");
    println!("cargo:rerun-if-changed={}", dist_dir.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let mut entries = Vec::new();
    if dist_dir.is_dir() {
        collect_files(&dist_dir, &dist_dir, &mut entries);
        entries.sort();
    }

    let mut code = String::from("pub const EMBEDDED_ASSETS: &[(&str, &[u8])] = &[\n");
    for (rel, abs) in &entries {
        println!("cargo:rerun-if-changed={}", abs.display());
        let abs_str = abs.to_string_lossy().replace('\\', "/");
        code.push_str(&format!("    ({rel:?}, include_bytes!({abs_str:?})),\n"));
    }
    code.push_str("];\n");

    fs::write(out_dir.join("web_assets.rs"), code).expect("write web_assets.rs");
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let key = rel.to_string_lossy().replace('\\', "/");
            out.push((key, path));
        }
    }
}
