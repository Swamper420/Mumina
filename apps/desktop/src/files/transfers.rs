//! One queue per direction. Each attempt owns its control and progress stream.
use super::{FilesUi, actions::error};
use crate::{FileTransfer, app::App, chat::format_bytes};
use mumina_client_core::{
    SharedFileView, TransferControl, TransferObserver, TransferPhase, TransferProgress,
};
use slint::{ModelRc, VecModel};
use std::{path::PathBuf, rc::Rc, sync::Arc};
use tokio::sync::watch;

#[derive(Clone)]
enum Job {
    Upload(PathBuf, u16),
    Download(String),
}
struct Item {
    id: i32,
    job: Job,
    label: String,
    state: State,
    progress: f32,
    detail: String,
}
enum State {
    Waiting,
    Running(Arc<TransferControl>),
    Failed,
    Cancelled,
    Done(Option<PathBuf>),
}
#[derive(Default)]
pub(super) struct Queue {
    items: Vec<Item>,
    serial: i32,
}

impl Queue {
    fn add(&mut self, job: Job, label: String) {
        self.serial += 1;
        self.items.push(Item {
            id: self.serial,
            job,
            label,
            state: State::Waiting,
            progress: 0.,
            detail: String::new(),
        });
    }
    fn start(&mut self, upload: bool) -> Option<(i32, Job, Arc<TransferControl>)> {
        let direction = |item: &Item| matches!(item.job, Job::Upload(..)) == upload;
        if self
            .items
            .iter()
            .any(|i| direction(i) && matches!(i.state, State::Running(_)))
        {
            return None;
        }
        let item = self
            .items
            .iter_mut()
            .find(|i| direction(i) && matches!(i.state, State::Waiting))?;
        let control = TransferControl::new();
        item.state = State::Running(control.clone());
        item.detail = "Preparing…".into();
        Some((item.id, item.job.clone(), control))
    }
    pub fn reset(&mut self) {
        for i in self.items.drain(..) {
            if let State::Running(c) = i.state {
                c.cancel();
            }
        }
    }
}

// Never pass executable, shortcut or arbitrary upload types to the OS.
fn openable(path: &std::path::Path) -> bool {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "mp4"
            | "mkv"
            | "webm"
            | "mp3"
            | "flac"
            | "wav"
            | "ogg"
            | "txt"
            | "pdf"
    )
}

fn display(ui: &FilesUi) {
    let l = ui.local.borrow();
    let mut rows = Vec::new();
    let mut pending = 0;
    for i in &l.queue.items {
        let mut row = FileTransfer {
            key: i.id,
            label: i.label.clone().into(),
            detail: i.detail.clone().into(),
            progress: i.progress,
            ..Default::default()
        };
        match &i.state {
            State::Waiting => {
                row.waiting = true;
                row.detail = "Queued".into();
                pending += 1;
            }
            State::Running(c) => {
                row.active = true;
                row.paused = c.is_paused();
                pending += 1;
                if c.is_cancelled() {
                    row.detail = "Cancelling…".into()
                } else if row.paused {
                    row.detail = "Paused".into()
                }
            }
            State::Failed => row.failed = true,
            State::Cancelled => {
                row.failed = true;
                row.detail = "Cancelled".into();
            }
            State::Done(path) => {
                row.saved = path.is_some();
                row.openable = path.as_deref().is_some_and(openable);
            }
        }
        rows.push(row);
    }
    rows.sort_by_key(|r| {
        if r.active {
            0
        } else if r.waiting {
            1
        } else if r.failed {
            2
        } else {
            3
        }
    });
    let fs = ui.state();
    fs.set_transfer_text(
        if rows.is_empty() {
            String::new()
        } else {
            format!("Transfers ({pending} pending · {} total)", rows.len())
        }
        .into(),
    );
    fs.set_transfers(ModelRc::new(VecModel::from(rows)));
}
pub fn reset(ui: &FilesUi) {
    ui.local.borrow_mut().queue.reset();
    display(ui);
    ui.state().set_transfers_open(false);
}

pub fn pick_uploads(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let Some(target) = ui.upload_target(app) else {
        return;
    };
    let generation = ui.local.borrow().generation;
    let me = ui.clone();
    app.spawn(
        async move {
            tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("Upload files to the library")
                    .pick_files()
            })
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
        },
        move |app, paths| {
            if generation == me.local.borrow().generation {
                enqueue(app, &me, target, paths);
            }
        },
    );
}
pub fn queue_uploads(app: &Rc<App>, ui: &Rc<FilesUi>, paths: Vec<PathBuf>) {
    let Some(target) = ui.upload_target(app) else {
        return error(ui, "Choose an upload folder first.");
    };
    enqueue(app, ui, target, paths);
}
fn enqueue(app: &Rc<App>, ui: &Rc<FilesUi>, (channel, name): (u16, String), paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    if ui.state().get_status() != 1 {
        return error(ui, "The library is unavailable.");
    }
    for path in paths {
        let label = format!(
            "↑ {} → #{name}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        ui.local
            .borrow_mut()
            .queue
            .add(Job::Upload(path, channel), label);
    }
    ui.state().set_transfers_open(true);
    pump(app, ui);
}
pub fn download(app: &Rc<App>, ui: &Rc<FilesUi>, files: &[SharedFileView]) {
    for file in files {
        let mut l = ui.local.borrow_mut();
        if !l.queue.items.iter().any(|i| {
            matches!(&i.job,Job::Download(id) if *id==file.media_id)
                && matches!(i.state, State::Waiting | State::Running(_))
        }) {
            l.queue.add(
                Job::Download(file.media_id.clone()),
                format!("↓ {}", file.filename),
            );
        }
    }
    ui.state().set_transfers_open(true);
    pump(app, ui);
}

pub fn command(app: &Rc<App>, ui: &Rc<FilesUi>, id: i32, action: &str) {
    let mut l = ui.local.borrow_mut();
    if action == "clear" {
        l.queue
            .items
            .retain(|i| matches!(i.state, State::Running(_) | State::Waiting));
    } else if let Some(i) = l.queue.items.iter_mut().find(|i| i.id == id) {
        match (&i.state, action) {
            (State::Running(c), "pause") => {
                c.toggle_pause();
            }
            (State::Running(c), "cancel") => c.cancel(),
            (State::Waiting, "cancel") => i.state = State::Cancelled,
            (State::Failed | State::Cancelled, "retry") => {
                i.state = State::Waiting;
                i.progress = 0.;
            }
            (State::Done(Some(path)), "open" | "folder") => {
                let path = path.clone();
                let folder = action == "folder" || !openable(&path);
                app.spawn_try(async move {
                    tokio::task::spawn_blocking(move || {
                        let target = if folder {
                            path.parent().unwrap_or(&path)
                        } else {
                            &path
                        };
                        let command = if cfg!(windows) {
                            "explorer"
                        } else {
                            "xdg-open"
                        };
                        std::process::Command::new(command)
                            .arg(target)
                            .spawn()
                            .map(|_| ())
                    })
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())
                });
            }
            _ => {}
        }
    }
    drop(l);
    pump(app, ui);
}
fn pump(app: &Rc<App>, ui: &Rc<FilesUi>) {
    for upload in [true, false] {
        let next = ui.local.borrow_mut().queue.start(upload);
        let Some((id, job, control)) = next else {
            continue;
        };
        let (tx, mut rx) = watch::channel::<Option<TransferProgress>>(None);
        let weak = Rc::downgrade(ui);
        let token = control.clone();
        let _ = slint::spawn_local(async move {
            while rx.changed().await.is_ok() {
                let Some(ui) = weak.upgrade() else { break };
                let Some(p) = *rx.borrow_and_update() else {
                    continue;
                };
                let mut l = ui.local.borrow_mut();
                let Some(i) = l.queue.items.iter_mut().find(|i| {
                    i.id == id && matches!(&i.state,State::Running(c) if Arc::ptr_eq(c,&token))
                }) else {
                    break;
                };
                #[allow(clippy::cast_precision_loss)]
                {
                    i.progress = (p.bytes_done as f32 / p.total_bytes.max(1) as f32).min(1.);
                }
                let phase = match p.phase {
                    TransferPhase::Hashing => "Hashing",
                    TransferPhase::Uploading => "Uploading",
                    TransferPhase::Downloading => "Downloading",
                    TransferPhase::Deduplicated => "Deduplicated",
                };
                let mut detail = format!(
                    "{phase} · {} / {}",
                    format_bytes(p.bytes_done),
                    format_bytes(p.total_bytes)
                );
                if p.bytes_per_sec > 0 {
                    let eta = p
                        .total_bytes
                        .saturating_sub(p.bytes_done)
                        .div_ceil(p.bytes_per_sec);
                    detail.push_str(&format!(
                        " · {}/s · {}:{:02} left",
                        format_bytes(p.bytes_per_sec),
                        eta / 60,
                        eta % 60
                    ));
                }
                i.detail = detail;
                drop(l);
                display(&ui);
            }
        });
        let observer = TransferObserver {
            control: Some(control.clone()),
            speed_limit_bps: None,
            on_progress: Some(Arc::new(move |p| {
                let _ = tx.send(Some(p));
            })),
        };
        let limit = app.snapshot().and_then(|s| s.max_upload_bytes);
        let ctrl = app.ctrl();
        let me = ui.clone();
        app.spawn(
            async move {
                match job {
                    Job::Upload(path, channel) => {
                        let meta = tokio::fs::metadata(&path)
                            .await
                            .map_err(|e| e.to_string())?;
                        if !meta.is_file() {
                            return Err("Not a file".to_string());
                        }
                        if let Some(max) = limit
                            && meta.len() > max
                        {
                            return Err(format!("Exceeds server limit of {}", format_bytes(max)));
                        }
                        ctrl.upload_to_library_with_progress(channel, &path, &observer)
                            .await
                            .map(|out| {
                                (
                                    None,
                                    if out.deduplicated {
                                        "Uploaded · deduplicated"
                                    } else {
                                        "Uploaded"
                                    }
                                    .to_owned(),
                                )
                            })
                            .map_err(|e| e.to_string())
                    }
                    Job::Download(key) => ctrl
                        .save_media_to_downloads_with_progress(&key, &observer)
                        .await
                        .map(|info| {
                            (
                                Some(PathBuf::from(&info.path)),
                                format!("Saved to {}", info.path),
                            )
                        })
                        .map_err(|e| e.to_string()),
                }
            },
            move |app, result| {
                let mut l = me.local.borrow_mut();
                let Some(i) = l.queue.items.iter_mut().find(|i| i.id == id) else {
                    return;
                };
                match result {
                    Ok((path, text)) => {
                        i.progress = 1.;
                        i.detail = text;
                        i.state = State::Done(path);
                    }
                    Err(_) if control.is_cancelled() => i.state = State::Cancelled,
                    Err(e) => {
                        i.detail = e;
                        i.state = State::Failed;
                    }
                }
                let accessed = match (&i.state, &i.job) {
                    (State::Done(_), Job::Download(id)) => Some(id.clone()),
                    _ => None,
                };
                drop(l);
                if let Some(id) = accessed {
                    me.record(&id);
                }
                pump(app, &me);
            },
        );
    }
    display(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channels_are_bound_and_controls_independent() {
        let mut q = Queue::default();
        for channel in [3, 5] {
            q.add(Job::Upload("a".into(), channel), String::new());
        }
        q.add(Job::Download("id".into()), String::new());
        let (_, Job::Upload(_, 3), up) = q.start(true).unwrap() else {
            panic!()
        };
        assert!(q.start(true).is_none());
        let (_, _, down) = q.start(false).unwrap();
        up.pause();
        assert!(!down.is_paused());
        q.items[0].state = State::Cancelled;
        assert!(matches!(q.start(true), Some((_, Job::Upload(_, 5), _))));
        q.reset();
        assert!(down.is_cancelled());
    }
}
