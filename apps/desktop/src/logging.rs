//! `tracing` setup: every line goes to stderr and to `<log_dir>/mumina.log`, with a reload handle
//! so **Settings -> Diagnostics -> Log level** applies without a restart.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt;

pub type LogReload = reload::Handle<EnvFilter, tracing_subscriber::Registry>;

#[derive(Clone)]
struct TeeLogWriter {
    file: Option<Arc<Mutex<File>>>,
}

struct TeeGuard {
    file: Option<Arc<Mutex<File>>>,
}

impl Write for TeeGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.flush();
        }
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for TeeLogWriter {
    type Writer = TeeGuard;

    fn make_writer(&'a self) -> Self::Writer {
        TeeGuard {
            file: self.file.clone(),
        }
    }
}

fn open_log_file(log_dir: &str) -> Option<Arc<Mutex<File>>> {
    let dir = PathBuf::from(log_dir);
    std::fs::create_dir_all(&dir).ok()?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("mumina.log"))
        .ok()?;
    Some(Arc::new(Mutex::new(file)))
}

/// Install the global subscriber (`RUST_LOG` wins over the saved level).
/// Write panics (message, location, backtrace) to the log before the default hook runs. Release
/// Windows builds have no console, so a crash would otherwise leave no trace.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(
            thread = thread.name().unwrap_or("unnamed"),
            "panic: {info}\n{backtrace}"
        );
        default_hook(info);
    }));
}

pub fn init(level: &str, log_dir: &str) -> LogReload {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));
    let (filter_layer, handle) = reload::Layer::new(filter);
    let writer = TeeLogWriter {
        file: open_log_file(log_dir),
    };
    tracing_subscriber::registry()
        .with(filter_layer)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .init();
    handle
}

/// Apply a new log level from saved settings.
pub fn reload(handle: &LogReload, level: &str) {
    let _ = handle.reload(EnvFilter::new(level));
}
