//! Attachments staged in the composer: the list, preview pictures decoded off the UI thread,
//! size / compatibility warnings, and the preview strip above the message box.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use mumina_client_core::video_edit::{self, EditableVideo, EditedVideo};
use mumina_client_core::{ClientError, MediaCompatibility, Wish, check_media_compatibility};
use mumina_photo::Document;
use slint::SharedString;
use tokio::sync::watch;

mod look;
mod preview;
#[cfg(test)]
mod tests;

use look::{Look, Looks};

use crate::PendingAttachment;
use crate::app::{MainPresenter, UiState};
use crate::chat::format_bytes;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Where a staged attachment's bytes come from.
#[derive(Clone)]
pub enum Source {
    File(PathBuf),
    Bytes(Arc<Vec<u8>>),
    /// Made by the video editor, deleted with the last copy of this.
    Edited(Arc<EditedVideo>),
}

/// The file that is sent. Also what the uploader gets (`Send`, unlike the previews).
#[derive(Clone)]
pub struct Upload {
    pub source: Source,
    pub name: String,
    pub mime: String,
    pub size: u64,
}

/// What someone changed, to go on from there.
#[derive(Clone)]
pub enum Edit {
    Photo(Box<Document>),
    Video { wish: Wish, compatible: bool },
}

/// A conversion in the background. Dropping it stops it.
struct Job {
    edit: Edit,
    cancel: Arc<AtomicBool>,
    progress: Cell<f32>,
    /// `None` inside: the original is the better file.
    result: RefCell<Option<Result<Option<Upload>, String>>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// An attachment staged in the composer.
pub struct Pending {
    id: u64,
    file: Upload,
    looks: Rc<Looks>,
    /// Before it was edited, and how it was.
    original: Option<(Upload, Rc<Looks>, Edit)>,
    job: Option<Rc<Job>>,
}

impl Pending {
    pub fn file(path: PathBuf, name: String, mime: String, size: u64) -> Self {
        Self::new(Source::File(path), name, mime, size)
    }

    pub fn bytes(name: String, mime: String, bytes: Vec<u8>) -> Self {
        let size = bytes.len() as u64;
        Self::new(Source::Bytes(Arc::new(bytes)), name, mime, size)
    }

    fn new(source: Source, name: String, mime: String, size: u64) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            file: Upload {
                source,
                name,
                mime,
                size,
            },
            looks: Rc::default(),
            original: None,
            job: None,
        }
    }

    /// The untouched file, and the changes made to it so far.
    pub fn unedited(&self) -> (&Upload, Option<&Edit>) {
        match &self.original {
            Some((file, _, edit)) => (file, Some(edit)),
            None => (&self.file, None),
        }
    }

    /// The video before any editing, if it can be edited.
    pub fn video(&self) -> Option<Rc<EditableVideo>> {
        let looks = self.original.as_ref().map_or(&self.looks, |o| &o.1);
        looks.video.borrow().clone()
    }

    fn revert(&mut self) {
        self.job = None;
        if let Some((file, looks, _)) = self.original.take() {
            self.file = file;
            self.looks = looks;
        }
    }

    fn replace(&mut self, file: Upload, edit: Edit) {
        self.revert();
        let before = std::mem::replace(&mut self.file, file);
        let looks = std::mem::take(&mut self.looks);
        self.original = Some((before, looks, edit));
    }

    fn can_edit(&self) -> bool {
        self.job.is_none()
            && match kind_of(&self.file.mime) {
                1 => self.original.is_some() || self.looks.photo.get(),
                2 => self.video().is_some(),
                _ => false,
            }
    }

    /// A large video nobody has looked at yet.
    fn could_shrink(&self, limit: Option<u64>) -> bool {
        let video = self.video();
        self.job.is_none()
            && self.original.is_none()
            && video.is_some_and(|v| {
                v.codec.is_some()
                    && (v.worth_shrinking() || limit.is_some_and(|max| self.file.size > max))
            })
    }

    /// Why this file will not upload or play, if anything.
    fn warning(&self, limit: Option<u64>) -> Option<String> {
        if self.job.is_some() {
            return None;
        }
        let file = &self.file;
        if let Some(max) = limit
            && file.size > max
        {
            return Some(format!(
                "{} is larger than this server's upload limit ({}).",
                file.name,
                format_bytes(max)
            ));
        }
        match check_media_compatibility(&file.name, &file.mime, file.size) {
            MediaCompatibility::IncompatibleMedia { reason } => Some(reason),
            MediaCompatibility::Compatible => None,
        }
    }
}

/// Tile kind: 1 image, 2 video, 3 audio, 4 other file.
fn kind_of(mime: &str) -> i32 {
    let mime = mime.to_ascii_lowercase();
    if mime.starts_with("image/") {
        1
    } else if mime.starts_with("video/") {
        2
    } else if mime.starts_with("audio/") {
        3
    } else {
        4
    }
}

pub fn has_pending(st: &UiState) -> bool {
    !st.media.pending.is_empty()
}

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_clear_attachment(move || clear(&a));
    let a = Rc::clone(app);
    store.on_remove_attachment(move |index| {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        {
            let mut st = a.model.st.borrow_mut();
            if index >= st.media.pending.len() {
                return;
            }
            st.media.pending.remove(index);
        }
        sync(&a);
    });
    let a = Rc::clone(app);
    store.on_edit_attachment(move |index, smaller| {
        let Some((id, kind)) = usize::try_from(index).ok().and_then(|index| {
            let st = a.model.st.borrow();
            let p = st.media.pending.get(index).filter(|p| p.can_edit())?;
            Some((p.id, kind_of(&p.file.mime)))
        }) else {
            return;
        };
        if kind == 1 {
            crate::photo_editor::open(&a, id);
        } else {
            crate::video_editor::open(&a, id, smaller);
        }
    });
    let a = Rc::clone(app);
    store.on_preview_attachment(move |index| {
        let shown = usize::try_from(index).ok().and_then(|index| {
            let st = a.model.st.borrow();
            let p = st.media.pending.get(index)?;
            Some((p.id, p.file.clone()))
        });
        if let Some((id, file)) = shown {
            preview::open(&a, id, file);
        }
    });
    let a = Rc::clone(app);
    store.on_stop_attachment_edit(move |index| {
        if let Ok(index) = usize::try_from(index)
            && let Some(p) = a.model.st.borrow_mut().media.pending.get_mut(index)
        {
            p.revert();
        }
        a.model.st.borrow_mut().media.send_when_ready = false;
        sync(&a);
    });
}

pub fn clear(app: &Rc<MainPresenter>) {
    {
        let mut st = app.model.st.borrow_mut();
        st.media.pending.clear();
        st.media.send_when_ready = false;
    }
    sync(app);
}

pub fn add(app: &Rc<MainPresenter>, pending: Pending) {
    let looks = Look::new(&pending);
    {
        let mut st = app.model.st.borrow_mut();
        if st.media.pending.len() >= mumina_protocol::MAX_MESSAGE_ATTACHMENTS {
            drop(st);
            app.error(format!(
                "You can attach up to {} files per message.",
                mumina_protocol::MAX_MESSAGE_ATTACHMENTS
            ));
            return;
        }
        st.media.pending.push(pending);
    }
    sync(app);
    looks.start(app);
}

/// Work on the attachment `id` of the draft on screen, if it is still there.
pub fn with<T>(app: &MainPresenter, id: u64, f: impl FnOnce(&mut Pending) -> T) -> Option<T> {
    let mut st = app.model.st.borrow_mut();
    st.media.pending.iter_mut().find(|p| p.id == id).map(f)
}

/// Send the file as it was.
pub fn revert(app: &Rc<MainPresenter>, id: u64) {
    with(app, id, Pending::revert);
    sync(app);
}

/// Send `file` instead. False if the attachment is gone.
pub fn replace(app: &Rc<MainPresenter>, id: u64, file: Upload, edit: Edit) -> bool {
    let look = with(app, id, |p| {
        p.replace(file, edit);
        Look::new(p)
    });
    sync(app);
    look.is_some_and(|look| {
        look.start(app);
        true
    })
}

/// Convert the video `id` in the background. The original stays until that is done.
pub fn convert(app: &Rc<MainPresenter>, id: u64, wish: Wish, compatible: bool) {
    let cancel = Arc::new(AtomicBool::new(false));
    let job = Rc::new(Job {
        edit: Edit::Video { wish, compatible },
        cancel: Arc::clone(&cancel),
        progress: Cell::new(0.0),
        result: RefCell::default(),
    });
    let video = with(app, id, |p| {
        p.revert();
        p.job = Some(Rc::clone(&job));
        p.video()
    });
    let Some(video) = video.flatten() else {
        return;
    };
    sync(app);
    let job = Rc::downgrade(&job);
    let (tx, mut progress) = watch::channel(0.0);
    let (weak, seen) = (Rc::downgrade(app), job.clone());
    let _ = slint::spawn_local(async move {
        while progress.changed().await.is_ok() {
            let at = *progress.borrow_and_update();
            let (Some(app), Some(job)) = (weak.upgrade(), seen.upgrade()) else {
                break;
            };
            job.progress.set(at);
            sync(&app);
        }
    });
    let video = EditableVideo::clone(&video);
    app.spawn(
        video_edit::convert_video(video, wish, compatible, cancel, tx),
        move |app, result| {
            // Stopped, removed or edited again: nobody waits for this one.
            let Some(job) = job.upgrade() else { return };
            job.result.replace(Some(match result {
                Ok(Some(video)) => Ok(Some(Upload {
                    name: file_name(&video.path),
                    mime: "video/mp4".into(),
                    size: video.bytes,
                    source: Source::Edited(Arc::new(video)),
                })),
                Ok(None) => Ok(None),
                Err(ClientError::Cancelled) => return,
                Err(e) => Err(e.to_string()),
            }));
            sync(app);
        },
    );
}

fn file_name(path: &std::path::Path) -> String {
    let name = path.file_name().unwrap_or("video.mp4".as_ref());
    name.to_string_lossy().into_owned()
}

/// Put finished conversions in place.
fn settle(app: &Rc<MainPresenter>) {
    let mut looks = Vec::new();
    let mut failed = None;
    let mut kept = None;
    {
        let mut st = app.model.st.borrow_mut();
        for p in &mut st.media.pending {
            let Some(job) = p.job.clone() else { continue };
            let Some(result) = job.result.take() else {
                continue;
            };
            p.job = None;
            match result {
                Ok(Some(file)) => {
                    p.replace(file, job.edit.clone());
                    looks.push(Look::new(p));
                }
                Ok(None) => kept = Some(p.file.name.clone()),
                Err(e) => failed = Some(format!("Could not convert {}: {e}", p.file.name)),
            }
        }
        if failed.is_some() {
            // Not without having seen that this is the original.
            st.media.send_when_ready = false;
        }
    }
    if let Some(name) = kept {
        app.notice(format!(
            "{name} would not get smaller, so it stays as it is."
        ));
    }
    if let Some(error) = failed {
        app.error(error);
    }
    for look in looks {
        look.start(app);
    }
}

/// True if Send has to wait for a conversion. The post goes out when it is done.
pub fn wait_for_edits(app: &Rc<MainPresenter>) -> bool {
    {
        let mut st = app.model.st.borrow_mut();
        if st.media.pending.iter().all(|p| p.job.is_none()) {
            return false;
        }
        st.media.send_when_ready = true;
    }
    sync(app);
    true
}

/// Hand every staged attachment to the uploader. The tiles stay on screen (their remove buttons
/// disabled) until [`sync`] runs when the upload ends.
pub fn take(app: &Rc<MainPresenter>) -> Vec<Upload> {
    let pending = std::mem::take(&mut app.model.st.borrow_mut().media.pending);
    let store = app.store();
    store.set_attachment_name(SharedString::new());
    store.set_attachment_warning(SharedString::new());
    store.set_attachment_offer(-1);
    pending.into_iter().map(|p| p.file).collect()
}

/// Push the staged list onto the composer's preview strip.
pub fn sync(app: &Rc<MainPresenter>) {
    settle(app);
    let store = app.store();
    let send = {
        let mut st = app.model.st.borrow_mut();
        let limit = st.snap.as_ref().and_then(|s| s.max_upload_bytes);
        let waiting = st.media.send_when_ready;
        let list = &st.media.pending;
        let tiles = list.iter().map(|p| tile(p, limit)).collect();
        let warning = list.iter().find_map(|p| p.warning(limit));
        let offer = list.iter().position(|p| p.could_shrink(limit));
        let offer_text = offer.map(|i| {
            let file = &list[i].file;
            format!("{} is large ({}).", file.name, format_bytes(file.size))
        });
        store.set_attachment_name(summary(list).into());
        store.set_attachment_status(status(list, waiting).into());
        store.set_attachment_warning(warning.or(offer_text).unwrap_or_default().into());
        store.set_attachment_offer(offer.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
        crate::ui_util::sync_model_prop(
            store.get_pending_attachments(),
            |m| store.set_pending_attachments(m),
            tiles,
        );
        let send = waiting && list.iter().all(|p| p.job.is_none());
        st.media.send_when_ready &= !send;
        send && !st.media.pending.is_empty()
    };
    if send {
        store.invoke_send_message();
    }
}

fn tile(p: &Pending, limit: Option<u64>) -> PendingAttachment {
    let preview = p.looks.preview.borrow().clone();
    PendingAttachment {
        name: p.file.name.clone().into(),
        size: format_bytes(p.file.size).into(),
        kind: kind_of(&p.file.mime),
        has_preview: preview.is_some(),
        preview: preview.unwrap_or_default(),
        warning: p.warning(limit).is_some(),
        can_edit: p.can_edit(),
        edited: p.original.is_some(),
        busy: p.job.is_some(),
        progress: p.job.as_ref().map_or(0.0, |job| job.progress.get()),
    }
}

/// What is being converted, and what happens then.
fn status(list: &[Pending], send_when_ready: bool) -> String {
    let mut jobs = list.iter().filter_map(|p| Some((p, p.job.as_ref()?)));
    let Some((p, job)) = jobs.next() else {
        return String::new();
    };
    let done = (job.progress.get().clamp(0.0, 1.0) * 100.0).round();
    let more = jobs.count();
    let what = if more == 0 {
        format!("Converting {} ({done}%)", p.file.name)
    } else {
        format!("Converting {} ({done}%) and {more} more", p.file.name)
    };
    if send_when_ready {
        format!("{what}. Your message is sent when it is done.")
    } else {
        what
    }
}

fn summary(list: &[Pending]) -> String {
    let total: u64 = list.iter().map(|p| p.file.size).sum();
    match list {
        [] => String::new(),
        [one] => format!("{} ({})", one.file.name, format_bytes(total)),
        _ => format!("{} files ({})", list.len(), format_bytes(total)),
    }
}
