//! `mumina-delta`: creates client patches in the release workflow (`scripts/make_deltas.py`),
//! signs release artifacts (with `--features sign`), and applies a patch by hand for debugging.

use std::path::Path;
use std::process::ExitCode;

use mumina_delta::{Release, apply, create};

const USAGE: &str = "usage:
  mumina-delta create <platform> <from> <to> <old file> <new file> <patch>
  mumina-delta apply  <platform> <from> <to> <old file> <new file> <patch>
  mumina-delta sign   <file>...";

#[cfg(feature = "sign")]
fn run_sign(files: &[&str]) -> ExitCode {
    if files.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let key = match std::env::var("TAURI_SIGNING_PRIVATE_KEY") {
        Ok(k) if !k.trim().is_empty() => k,
        _ => {
            eprintln!("mumina-delta: TAURI_SIGNING_PRIVATE_KEY is not set");
            return ExitCode::FAILURE;
        }
    };
    let password = std::env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    for file in files {
        if let Err(e) = mumina_delta::sign::sign_file(Path::new(file), &key, &password) {
            eprintln!("mumina-delta: sign {file}: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(not(feature = "sign"))]
fn run_sign(_files: &[&str]) -> ExitCode {
    eprintln!("mumina-delta: rebuilt without `--features sign`");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some((&"sign", rest)) = args.split_first() {
        return run_sign(rest);
    }
    let [command, platform, from, to, old, new, patch] = args[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let release = Release {
        platform: platform.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
    };
    let (old, new, patch) = (Path::new(old), Path::new(new), Path::new(patch));
    let result = match command {
        "create" => create(old, new, patch, &release).map(|size| println!("{size}")),
        "apply" => apply(patch, old, new, &release),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mumina-delta: {release}: {e}");
            ExitCode::FAILURE
        }
    }
}
