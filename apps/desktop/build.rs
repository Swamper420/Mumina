use std::fmt::Write as _;

/// Views that move between the main window (as a page) and their own window: (`.slint` file,
/// global, generated copy function).
const MOVABLE_STATES: [(&str, &str, &str); 2] = [
    ("ui/music_state.slint", "MusicState", "copy_music_state"),
    ("ui/files_state.slint", "FilesState", "copy_files_state"),
];

/// Per-window chrome that is not carried over.
const WINDOW_ONLY: [&str; 2] = ["focused", "maximized"];

fn main() {
    generate_state_copies();
    // The same versioned source as latest.json, available offline even when
    // another installer replaced the executable or the app skipped a release.
    let notes = format!("../../docs/release-notes/v{}.md", env!("CARGO_PKG_VERSION"));
    println!("cargo:rerun-if-changed={notes}");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(
        out.join("release-notes.md"),
        std::fs::read(notes).unwrap_or_default(),
    )
    .expect("bundle release notes");

    // Embed the app icon and version info into the Windows executable (Explorer, taskbar,
    // installer shortcuts). The window icon itself is set in `ui/app.slint`.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("ProductName", "Mumina");
        res.set("FileDescription", "Mumina");
        res.compile().expect("embed Windows resources");
    }
}

/// Each window holds its own copy of a Slint global. When a view moves between the main window
/// and its own window, `src/pages.rs` copies every `in` / `in-out` property of the view's global
/// across with these generated functions, so new properties are never forgotten.
fn generate_state_copies() {
    let mut out = String::new();
    for (file, global, function) in MOVABLE_STATES {
        println!("cargo:rerun-if-changed={file}");
        let source = std::fs::read_to_string(file).expect("read a state .slint file");
        let properties = global_properties(&source, global);
        assert!(!properties.is_empty(), "no properties found in {global}");
        let _ = writeln!(
            out,
            "/// Copy every `in`/`in-out` property of `{global}` except window chrome.\n\
             pub fn {function}(from: &crate::{global}<'_>, to: &crate::{global}<'_>) {{"
        );
        for name in properties {
            let rust = name.replace('-', "_");
            let _ = writeln!(out, "    to.set_{rust}(from.get_{rust}());");
        }
        out.push_str("}\n\n");
    }
    let dest =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("state_copy.rs");
    std::fs::write(dest, out).expect("write state_copy.rs");
}

/// Names of the `in` / `in-out` properties declared in `export global <global> { ... }`.
fn global_properties(source: &str, global: &str) -> Vec<String> {
    let header = format!("export global {global} {{");
    let Some(start) = source.find(&header) else {
        panic!("{global} not found");
    };
    let mut names = Vec::new();
    for line in source[start + header.len()..].lines() {
        if line.starts_with('}') {
            break;
        }
        let line = line.trim();
        let rest = line
            .strip_prefix("in-out property")
            .or_else(|| line.strip_prefix("in property"));
        let Some(rest) = rest else {
            continue;
        };
        // `<type> name[: default];`: skip the type by matching its angle brackets.
        let mut depth = 0usize;
        let Some(close) = rest.char_indices().find_map(|(i, c)| {
            match c {
                '<' => depth += 1,
                '>' if depth == 1 => return Some(i),
                '>' => depth = depth.saturating_sub(1),
                _ => {}
            }
            None
        }) else {
            continue;
        };
        let name: String = rest[close + 1..]
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if !name.is_empty() && !WINDOW_ONLY.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names
}
