//! Saving music bots' songs to the Downloads folder, one after another. The queue lives in
//! `MusicUi` so it keeps going when the Music window is closed; progress shows in the window's
//! strip above the deck.

use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{
    SONG_DOWNLOAD_CANCELLED, TransferControl, TransferObserver, TransferProgress,
};
use tokio::sync::watch;

use super::{rows, window};
use crate::app::MusicPresenter;

/// One song to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub bot: u16,
    pub key: String,
    pub title: String,
}

#[derive(Default)]
pub struct Downloads {
    queue: VecDeque<Job>,
    active: Option<(Job, Arc<TransferControl>)>,
    progress: Option<TransferProgress>,
    /// Songs of the current run: queued in total, saved, failed.
    total: usize,
    saved: usize,
    failed: usize,
    last_saved: Option<(String, String)>,
}

impl Downloads {
    fn has(&self, job: &Job) -> bool {
        self.queue
            .iter()
            .chain(self.active.as_ref().map(|(j, _)| j))
            .any(|j| j.bot == job.bot && j.key == job.key)
    }

    /// Progress bar fraction and status text while a song downloads.
    fn view(&self) -> Option<(f32, String)> {
        let (job, _) = self.active.as_ref()?;
        let number = if self.total > 1 {
            format!("{} of {}: ", self.saved + self.failed + 1, self.total)
        } else {
            String::new()
        };
        let Some(p) = self.progress.filter(|p| p.total_bytes > 0) else {
            return Some((0.0, format!("Downloading {number}{}…", job.title)));
        };
        let fraction = (p.bytes_done as f64 / p.total_bytes as f64) as f32;
        let speed = if p.bytes_per_sec > 0 {
            format!(" · {}/s", rows::bytes(p.bytes_per_sec))
        } else {
            String::new()
        };
        Some((
            fraction,
            format!(
                "Downloading {number}{} — {} of {}{speed}",
                job.title,
                rows::bytes(p.bytes_done),
                rows::bytes(p.total_bytes)
            ),
        ))
    }
}

/// Queue songs to save (songs already queued or downloading are skipped).
pub fn enqueue(app: &Rc<MusicPresenter>, jobs: Vec<Job>) {
    let idle = {
        let mut d = app.model.downloads.borrow_mut();
        let idle = d.active.is_none();
        if idle && d.queue.is_empty() {
            d.total = 0;
            d.saved = 0;
            d.failed = 0;
            d.last_saved = None;
        }
        for job in jobs {
            if !d.has(&job) {
                d.total += 1;
                d.queue.push_back(job);
            }
        }
        idle
    };
    if idle {
        next(app);
    }
}

/// Stop the running download and forget the queued ones.
pub fn cancel(app: &Rc<MusicPresenter>) {
    let mut d = app.model.downloads.borrow_mut();
    d.queue.clear();
    if let Some((_, control)) = &d.active {
        control.cancel();
    }
}

/// Push the download state to the Music window (when open).
pub fn show(app: &Rc<MusicPresenter>) {
    let view = app.model.downloads.borrow().view();
    window::show_download(app, view);
}

fn next(app: &Rc<MusicPresenter>) {
    let job = app.model.downloads.borrow_mut().queue.pop_front();
    let Some(job) = job else {
        finish(app);
        return;
    };
    let control = TransferControl::new();
    {
        let mut d = app.model.downloads.borrow_mut();
        d.active = Some((job.clone(), Arc::clone(&control)));
        d.progress = None;
    }
    show(app);

    let (tx, mut rx) = watch::channel::<Option<TransferProgress>>(None);
    let weak = Rc::downgrade(app);
    let _ = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let progress = *rx.borrow_and_update();
            let Some(app) = weak.upgrade() else {
                break;
            };
            app.model.downloads.borrow_mut().progress = progress;
            show(&app);
        }
    });
    let observer = TransferObserver {
        control: Some(control),
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            let _ = tx.send(Some(p));
        })),
    };
    let ctrl = app.ctrl();
    let key = job.key.clone();
    app.spawn(
        async move {
            ctrl.save_bot_song_to_downloads(job.bot, &key, &observer)
                .await
                .map_err(|e| e.to_string())
        },
        move |app, res| {
            let cancelled = {
                let mut d = app.model.downloads.borrow_mut();
                let title = d.active.take().map(|(j, _)| j.title).unwrap_or_default();
                d.progress = None;
                match res {
                    Ok(saved) => {
                        d.saved += 1;
                        d.last_saved = Some((
                            saved.file_name,
                            saved
                                .path
                                .parent()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        ));
                        false
                    }
                    Err(e) if e.contains(SONG_DOWNLOAD_CANCELLED) => {
                        d.queue.clear();
                        true
                    }
                    Err(e) => {
                        d.failed += 1;
                        drop(d);
                        window::show_error(app, &format!("Could not download \"{title}\": {e}"));
                        false
                    }
                }
            };
            if cancelled {
                show(app);
                window::show_status(app, "Download cancelled.");
            } else {
                next(app);
            }
        },
    );
}

fn finish(app: &Rc<MusicPresenter>) {
    let message = {
        let d = app.model.downloads.borrow();
        match (d.saved, &d.last_saved) {
            (0, _) | (_, None) => None,
            (1, Some((name, dir))) => Some(format!("Saved \"{name}\" to {dir}")),
            (n, Some((_, dir))) => Some(format!("Saved {n} songs to {dir}")),
        }
    };
    show(app);
    if let Some(m) = message {
        window::show_status(app, &m);
    }
}
