//! Swapping a program while it runs, with copies of this test as the program.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use mumina_update::client::{remove_retired, swap_program};

/// Not a test: what the copied program does. It runs until its input is closed.
#[test]
#[ignore = "started by the other tests"]
fn program() {
    let _ = io::stdin().read_to_end(&mut Vec::new());
}

fn run(program: &Path) -> io::Result<Child> {
    Command::new(program)
        .args(["--ignored", "--exact", "program"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
}

fn stop(mut child: Child) {
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-swap-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A runnable program that ends in `mark`.
    fn program(&self, name: &str, mark: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        io::Write::write_all(&mut file, mark).unwrap();
        path
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ends_with(path: &Path, mark: &[u8]) -> bool {
    std::fs::read(path).unwrap().ends_with(mark)
}

#[test]
fn a_running_program_is_replaced() {
    let dir = Dir::new("replace");
    let program = dir.program("Mumina.exe", b"old");
    let new = dir.program("Mumina.exe.new", b"new");
    let before = run(&program).unwrap();
    let mut after = None;
    swap_program(&new, &program, |p| {
        after = Some(run(p)?);
        Ok(())
    })
    .expect("swap");
    assert!(ends_with(&program, b"new"));
    assert_eq!(dir.files(), ["Mumina.exe", "Mumina.exe.old"]);
    // Windows keeps the file as long as the program runs.
    assert_eq!(remove_retired(&program), !cfg!(windows));
    stop(before);
    assert!(remove_retired(&program));
    assert_eq!(dir.files(), ["Mumina.exe"]);
    stop(after.unwrap());
    assert!(remove_retired(&program), "nothing left to remove");
}

#[test]
fn a_failed_swap_changes_nothing() {
    let dir = Dir::new("failed");
    let program = dir.program("Mumina.exe", b"old");
    let running = run(&program).unwrap();

    // The new program does not start.
    let new = dir.program("Mumina.exe.new", b"new");
    let result = swap_program(&new, &program, |_| Err(io::Error::other("blocked")));
    assert_eq!(result.unwrap_err().to_string(), "blocked");
    assert!(ends_with(&program, b"old"));
    assert_eq!(dir.files(), ["Mumina.exe"]);

    // The new program is missing.
    swap_program(&new, &program, |_| unreachable!()).unwrap_err();
    assert!(ends_with(&program, b"old"));
    assert_eq!(dir.files(), ["Mumina.exe"]);
    stop(running);
}
