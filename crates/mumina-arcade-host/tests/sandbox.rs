//! Games that misbehave, as WebAssembly text.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use mumina_arcade::abi::{Reply, ServerCall};
use mumina_arcade_host::{Host, Limits, Module, Sandbox, SandboxError};

struct Recorder {
    calls: Sender<Vec<u8>>,
    log: Sender<String>,
}

impl Host for Recorder {
    fn call(&mut self, call: &[u8]) -> Reply {
        let _ = self.calls.send(call.to_vec());
        Reply::Value(Some(b"answer".to_vec().into()))
    }

    fn audio(&mut self, stereo: &[f32]) -> usize {
        assert!(stereo.iter().all(|s| (-1. ..=1.).contains(s)));
        stereo.len() / 2
    }

    fn log(&mut self, line: &str) {
        let _ = self.log.send(line.to_owned());
    }
}

const QUICK: Limits = Limits {
    memory_bytes: 4 * 1024 * 1024,
    start: Duration::from_millis(300),
    event: Duration::from_millis(300),
};

struct Trial {
    sandbox: Result<Sandbox, SandboxError>,
    calls: Receiver<Vec<u8>>,
    log: Receiver<String>,
}

/// A module that does `body` with every event.
fn trial(imports: &str, body: &str) -> Trial {
    let text = format!(
        "(module {imports}
           (memory (export \"memory\") 2)
           (func (export \"arcade_alloc\") (param i32) (result i32) (i32.const 1024))
           (func (export \"arcade_event\") (param $ptr i32) (param $len i32) (result i32)
             {body}))"
    );
    let module = Module::compile(&wat::parse_str(text).unwrap()).unwrap();
    let ((calls, called), (log, logged)) = (channel(), channel());
    Trial {
        sandbox: Sandbox::new(&module, QUICK, Recorder { calls, log }),
        calls: called,
        log: logged,
    }
}

const CALL: &str = "(import \"mumina_arcade\" \"call\" (func $call (param i32 i32) (result i32)))
    (import \"mumina_arcade\" \"reply\" (func $reply (param i32)))";

#[test]
fn events_go_in_and_calls_come_out() {
    // Sends the event back as a call, copies the reply over it and returns the reply's length.
    let body = "(local $n i32)
        (local.set $n (call $call (local.get $ptr) (local.get $len)))
        (call $reply (local.get $ptr))
        (local.get $n)";
    let trial = trial(CALL, body);
    let mut sandbox = trial.sandbox.unwrap();
    let call = mumina_arcade::encode(&ServerCall::Get { key: "x".into() });
    let reply = mumina_arcade::encode(&Reply::Value(Some(b"answer".to_vec().into())));
    assert_eq!(
        sandbox.event(&call).unwrap(),
        i32::try_from(reply.len()).unwrap()
    );
    assert_eq!(trial.calls.try_recv().unwrap(), call);
}

#[test]
fn an_endless_loop_is_stopped_and_stays_stopped() {
    let mut sandbox = trial("", "(loop $again (br $again)) (i32.const 0)")
        .sandbox
        .unwrap();
    let began = Instant::now();
    assert!(matches!(sandbox.event(b"x"), Err(SandboxError::TooSlow)));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert!(matches!(sandbox.event(b"x"), Err(SandboxError::Crashed(_))));
}

#[test]
fn memory_has_a_limit() {
    // 100 pages are 6.4 MB. A game that ignores the refusal and then crashes ran out of memory.
    let body = "(if (i32.eq (memory.grow (i32.const 100)) (i32.const -1)) (then unreachable))
        (i32.const 0)";
    let mut sandbox = trial("", body).sandbox.unwrap();
    assert!(matches!(
        sandbox.event(b"x"),
        Err(SandboxError::OutOfMemory)
    ));
}

#[test]
fn pointers_outside_the_game_reach_nothing() {
    let present = "(import \"mumina_arcade\" \"present\" (func $f (param i32 i32 i32)))";
    let audio = "(import \"mumina_arcade\" \"audio\" (func $f (param i32 i32) (result i32)))";
    let random = "(import \"wasi_snapshot_preview1\" \"random_get\"
        (func $f (param i32 i32) (result i32)))";
    for (imports, body) in [
        (CALL, "(call $call (i32.const -8) (i32.const 64))"),
        (CALL, "(call $call (i32.const 131000) (i32.const 1000))"),
        (CALL, "(call $call (i32.const 0) (i32.const -1))"),
        (
            present,
            "(call $f (i32.const 0) (i32.const 4096) (i32.const 4096)) (i32.const 0)",
        ),
        (
            present,
            "(call $f (i32.const 0) (i32.const 0) (i32.const 1)) (i32.const 0)",
        ),
        (audio, "(call $f (i32.const 131068) (i32.const 1))"),
        (random, "(call $f (i32.const 131071) (i32.const 2))"),
        ("", "(i32.load (i32.const 0x7fffffff))"),
    ] {
        let trial = trial(imports, body);
        let result = trial.sandbox.unwrap().event(b"x");
        assert!(
            matches!(result, Err(SandboxError::Crashed(_))),
            "{body}: {result:?}"
        );
        assert!(trial.calls.try_recv().is_err(), "{body}");
    }
}

#[test]
fn there_is_no_way_to_files_or_the_network() {
    for (from, name, kind) in [
        (
            "wasi_snapshot_preview1",
            "sock_open",
            "(param i32) (result i32)",
        ),
        ("env", "system", "(param i32) (result i32)"),
        ("mumina_arcade", "read_file", "(param i32) (result i32)"),
    ] {
        let import = format!("(import \"{from}\" \"{name}\" (func {kind}))");
        let sandbox = trial(&import, "(i32.const 0)").sandbox;
        assert!(matches!(sandbox, Err(SandboxError::Module(_))), "{name}");
    }
    // Compilers' libraries expect to be able to ask for a file. The answer is that there is none.
    let import = "(import \"wasi_snapshot_preview1\" \"path_open\" (func $open
        (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))";
    let body = "(call $open (i32.const 3) (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 0)
        (i64.const 0) (i64.const 0) (i32.const 0) (i32.const 0))";
    let mut sandbox = trial(import, body).sandbox.unwrap();
    assert_ne!(sandbox.event(b"x").unwrap(), 0);
}

#[test]
fn what_a_game_prints_is_logged_and_sound_is_tamed() {
    let imports = "(import \"wasi_snapshot_preview1\" \"fd_write\"
          (func $write (param i32 i32 i32 i32) (result i32)))
        (import \"mumina_arcade\" \"audio\" (func $audio (param i32 i32) (result i32)))
        (data (i32.const 0) \"\\08\\00\\00\\00\\06\\00\\00\\00hello\\n\")
        (data (i32.const 64) \"\\00\\00\\c0\\7f\\00\\00\\80\\7f\")";
    let body = "(drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 32)))
        (call $audio (i32.const 64) (i32.const 1))";
    let trial = trial(imports, body);
    assert_eq!(trial.sandbox.unwrap().event(b"x").unwrap(), 1);
    assert_eq!(trial.log.try_recv().unwrap(), "hello");
}
