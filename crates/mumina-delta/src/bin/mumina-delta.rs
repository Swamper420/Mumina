//! `mumina-delta`: creates client patches in the release workflow (`scripts/make_deltas.py`), and
//! applies one by hand for debugging.

use std::path::Path;
use std::process::ExitCode;

use mumina_delta::{Release, apply, create};

const USAGE: &str = "usage:
  mumina-delta create <platform> <from> <to> <old file> <new file> <patch>
  mumina-delta apply  <platform> <from> <to> <old file> <new file> <patch>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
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
