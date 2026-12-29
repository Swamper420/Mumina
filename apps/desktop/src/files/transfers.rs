//! One queue per direction. Each attempt owns its control and progress stream.
use super::{
    FilesUi,
    actions::{error, notice},
    render,
    tree::Place,
};
use crate::{FileTransfer, app::FilesPresenter, chat::format_bytes};
use mumina_client_core::{
    FilesPlace, TransferControl, TransferObserver, TransferPhase, TransferProgress,
};
use slint::{ModelRc, VecModel};
use std::{path::PathBuf, rc::Rc, sync::Arc};
use tokio::sync::watch;

/// Transfers listed at once; a whole folder can be thousands.
const MAX_ROWS: usize = 100;

#[derive(Clone)]
enum Job {
    Upload(PathBuf, FilesPlace),
    /// A media id, and the folders in Downloads to put it in.
    Download(String, Vec<String>),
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
            | "avif"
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
    let mut moving = Vec::new();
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
                moving.push(i.progress);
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
    let failed = rows.iter().filter(|r| r.failed).count();
    let text = match (pending, failed) {
        _ if rows.is_empty() => String::new(),
        (0, 0) => "Transfers done".into(),
        (0, n) => format!("{n} not transferred"),
        (1, _) => "1 transfer".into(),
        (n, _) => format!("{n} transfers"),
    };
    rows.truncate(MAX_ROWS);
    let fs = ui.state();
    fs.set_transfer_text(text.into());
    fs.set_transferring(!moving.is_empty());
    #[allow(clippy::cast_precision_loss)]
    fs.set_transfer_progress(moving.iter().sum::<f32>() / moving.len().max(1) as f32);
    fs.set_transfers(ModelRc::new(VecModel::from(rows)));
}
pub fn reset(ui: &FilesUi) {
    ui.local.borrow_mut().queue.reset();
    display(ui);
    ui.state().set_transfers_open(false);
}

/// Choose files to upload to `place`.
pub fn pick_uploads(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, place: Place) {
    let picked = crate::dialogs::pick_files("Upload files");
    pick(app, ui, place, picked);
}

/// Choose a folder to upload to `place`, with everything in it.
pub fn pick_upload_folder(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, place: Place) {
    let picked = crate::dialogs::pick_folder("Upload a folder");
    pick(app, ui, place, async { Vec::from_iter(picked.await) });
}

fn pick(
    app: &Rc<FilesPresenter>,
    ui: &Rc<FilesUi>,
    place: Place,
    picked: impl Future<Output = Vec<PathBuf>> + Send + 'static,
) {
    let Some((target, name)) = ui.upload_target(place) else {
        return error(ui, "There is no channel to upload to.");
    };
    let generation = ui.local.borrow().generation;
    let me = ui.clone();
    app.spawn(picked, move |app, paths| {
        if generation == me.local.borrow().generation {
            enqueue(app, &me, target, name, paths);
        }
    });
}

/// Upload dropped files and folders to the open folder.
pub fn queue_uploads(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, paths: Vec<PathBuf>) {
    let Some((target, name)) = ui.upload_target(ui.place()) else {
        return error(ui, "There is no channel to upload to.");
    };
    enqueue(app, ui, target, name, paths);
}

fn enqueue(
    app: &Rc<FilesPresenter>,
    ui: &Rc<FilesUi>,
    target: FilesPlace,
    name: String,
    paths: Vec<PathBuf>,
) {
    if paths.is_empty() {
        return;
    }
    if ui.state().get_status() != 1 {
        return error(ui, "The files are not available right now.");
    }
    let ctrl = app.ctrl();
    let me = ui.clone();
    let generation = ui.local.borrow().generation;
    app.spawn(
        async move {
            let mut files = Vec::new();
            let mut skipped = 0;
            for path in paths {
                if tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_dir()) {
                    let folder = path.file_name().unwrap_or_default().to_string_lossy();
                    let folder = folder.into_owned();
                    match ctrl.prepare_folder_upload(target, path).await {
                        Ok(found) => {
                            files.extend(found.files);
                            skipped += found.skipped;
                        }
                        Err(e) => return (files, skipped, Some(format!("“{folder}”: {e}"))),
                    }
                } else {
                    files.push((path, target));
                }
            }
            (files, skipped, None)
        },
        move |app, (files, skipped, failed)| {
            if generation != me.local.borrow().generation {
                return;
            }
            if let Some(e) = failed {
                error(&me, format!("Could not upload {e}"));
            } else if skipped > 0 {
                notice(&me, format!("Left out {skipped} empty files and links."));
            }
            if files.is_empty() {
                return;
            }
            for (path, place) in files {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let label = if place == target {
                    format!("↑ {file} → {name}")
                } else {
                    let folder = path.parent().and_then(|p| p.file_name());
                    let folder = folder.unwrap_or_default().to_string_lossy();
                    format!("↑ {file} → {name} / {folder}")
                };
                let mut l = me.local.borrow_mut();
                l.queue.add(Job::Upload(path, place), label);
            }
            me.state().set_transfers_open(true);
            pump(app, &me);
        },
    );
}

/// Download files, and folders with everything in them.
pub fn download(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, ids: &[String]) {
    let bots = ui.state().get_show_bots();
    let jobs = ui.with_tree(|tree, l| {
        let files = l.view.iter().flat_map(|v| &v.files);
        let mut jobs = Vec::new();
        for file in files.filter(|f| render::shows(f, bots)) {
            let way = tree.path(Place::of(file));
            let folder = way.iter().find(|p| ids.contains(&p.key()));
            let names = match folder {
                Some(folder) => tree.download_names(file, *folder),
                None if ids.contains(&file.media_id) => Vec::new(),
                None => continue,
            };
            jobs.push((file.media_id.clone(), names, file.filename.clone()));
        }
        jobs
    });
    if jobs.is_empty() {
        return;
    }
    for (id, names, filename) in jobs {
        let mut l = ui.local.borrow_mut();
        let waiting = l.queue.items.iter().any(|i| {
            matches!(&i.job, Job::Download(other, _) if *other == id)
                && matches!(i.state, State::Waiting | State::Running(_))
        });
        if !waiting {
            let label = match names.last() {
                Some(folder) => format!("↓ {folder} / {filename}"),
                None => format!("↓ {filename}"),
            };
            l.queue.add(Job::Download(id, names), label);
        }
    }
    ui.state().set_transfers_open(true);
    pump(app, ui);
}

pub fn command(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: i32, action: &str) {
    let mut l = ui.local.borrow_mut();
    if action == "clear" {
        l.queue
            .items
            .retain(|i| matches!(i.state, State::Running(_) | State::Waiting));
    } else if action == "cancel-all" {
        for i in &mut l.queue.items {
            match &i.state {
                State::Running(c) => c.cancel(),
                State::Waiting => i.state = State::Cancelled,
                _ => {}
            }
        }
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
                        crate::ui_util::open_path_in_os(target)
                    })
                    .await
                    .map_err(|e| e.to_string())?
                });
            }
            _ => {}
        }
    }
    drop(l);
    pump(app, ui);
}
fn pump(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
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
                    Job::Upload(path, place) => {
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
                        ctrl.upload_to_library_with_progress(place, &path, &observer)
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
                    Job::Download(key, names) => ctrl
                        .save_shared_file(&key, &names, &observer)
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
                    (State::Done(_), Job::Download(id, _)) => Some(id.clone()),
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

/// For UI tests: transfers in every state, none of which does anything.
#[cfg(test)]
pub fn pretend(ui: &FilesUi, n: usize) {
    {
        let queue = &mut ui.local.borrow_mut().queue;
        for i in 0..n {
            let job = if i % 2 == 0 {
                Job::Upload("a".into(), FilesPlace::channel(1))
            } else {
                Job::Download("id".into(), Vec::new())
            };
            queue.add(job, format!("↑ IMG_{}.jpg → #Lobby / Trip 2026", 2040 + i));
        }
        if let Some(item) = queue.start(true).map(|(id, ..)| id)
            && let Some(item) = queue.items.iter_mut().find(|i| i.id == item)
        {
            item.progress = 0.4;
            item.detail = "Uploading · 4.1 MiB / 10.2 MiB · 2.0 MiB/s · 0:03 left".into();
        }
        if let Some(last) = queue.items.last_mut() {
            last.state = State::Failed;
            last.detail = "Exceeds server limit of 10.0 MiB".into();
        }
    }
    ui.state().set_transfers_open(true);
    display(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_are_bound_and_controls_independent() {
        let mut q = Queue::default();
        for channel in [3, 5] {
            let place = FilesPlace::channel(channel);
            q.add(Job::Upload("a".into(), place), String::new());
        }
        q.add(Job::Download("id".into(), Vec::new()), String::new());
        let (_, Job::Upload(_, first), up) = q.start(true).unwrap() else {
            panic!()
        };
        assert_eq!(first, FilesPlace::channel(3));
        assert!(q.start(true).is_none());
        let (_, _, down) = q.start(false).unwrap();
        up.pause();
        assert!(!down.is_paused());
        q.items[0].state = State::Cancelled;
        let Some((_, Job::Upload(_, second), _)) = q.start(true) else {
            panic!()
        };
        assert_eq!(second, FilesPlace::channel(5));
        q.reset();
        assert!(down.is_cancelled());
    }
}
