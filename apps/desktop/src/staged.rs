//! Attachments staged in the composer: the list, preview pictures decoded off the UI thread,
//! size / compatibility warnings, and the preview strip above the message box.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use mumina_client_core::{MediaCompatibility, check_media_compatibility};
use slint::{ModelRc, SharedString, VecModel};

use crate::app::{MainPresenter, UiState};
use crate::chat::format_bytes;
use crate::{PendingAttachment, pixels};

/// Composer preview bounds in physical pixels (tiles are ~96 px wide: 2x for HiDPI).
const PREVIEW_W: u16 = 256;
const PREVIEW_H: u16 = 192;
/// Larger local images are sent without a preview rather than read into memory for one.
const MAX_IMAGE_PREVIEW_BYTES: u64 = 48 * 1024 * 1024;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Where a staged attachment's bytes come from.
pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

/// An attachment staged in the composer.
pub struct Pending {
    id: u64,
    source: Source,
    name: String,
    mime: String,
    size: u64,
    preview: Option<slint::Image>,
}

/// A staged attachment handed to the uploader (`Send`, unlike its preview picture).
pub struct Upload {
    pub source: Source,
    pub name: String,
    pub mime: String,
    pub size: u64,
}

impl Pending {
    pub fn file(path: PathBuf, name: String, mime: String, size: u64) -> Self {
        Self::new(Source::File(path), name, mime, size)
    }

    pub fn bytes(name: String, mime: String, bytes: Vec<u8>) -> Self {
        let size = bytes.len() as u64;
        Self::new(Source::Bytes(bytes), name, mime, size)
    }

    fn new(source: Source, name: String, mime: String, size: u64) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            source,
            name,
            mime,
            size,
            preview: None,
        }
    }

    /// Why this file will not upload or play, if anything.
    fn warning(&self, limit: Option<u64>) -> Option<String> {
        if let Some(max) = limit
            && self.size > max
        {
            return Some(format!(
                "{} is larger than this server's upload limit ({}).",
                self.name,
                format_bytes(max)
            ));
        }
        match check_media_compatibility(&self.name, &self.mime, self.size) {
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
}

pub fn clear(app: &Rc<MainPresenter>) {
    app.model.st.borrow_mut().media.pending.clear();
    sync(app);
}

pub fn add(app: &Rc<MainPresenter>, pending: Pending) {
    let job = preview_job(&pending);
    let id = pending.id;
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
    if let Some(job) = job {
        start_preview(app, id, job);
    }
}

/// Hand every staged attachment to the uploader. The tiles stay on screen (their remove buttons
/// disabled) until [`sync`] runs when the upload ends.
pub fn take(app: &Rc<MainPresenter>) -> Vec<Upload> {
    let pending = std::mem::take(&mut app.model.st.borrow_mut().media.pending);
    let store = app.store();
    store.set_attachment_name(SharedString::new());
    store.set_attachment_warning(SharedString::new());
    pending
        .into_iter()
        .map(|p| Upload {
            source: p.source,
            name: p.name,
            mime: p.mime,
            size: p.size,
        })
        .collect()
}

/// Push the staged list onto the composer's preview strip.
pub fn sync(app: &MainPresenter) {
    let store = app.store();
    let st = app.model.st.borrow();
    let list = &st.media.pending;
    let limit = st.snap.as_ref().and_then(|s| s.max_upload_bytes);
    let mut first_warning = None;
    let tiles: Vec<PendingAttachment> = list
        .iter()
        .map(|p| {
            let warning = p.warning(limit);
            let warned = warning.is_some();
            if first_warning.is_none() {
                first_warning = warning;
            }
            PendingAttachment {
                name: p.name.clone().into(),
                size: format_bytes(p.size).into(),
                kind: kind_of(&p.mime),
                has_preview: p.preview.is_some(),
                preview: p.preview.clone().unwrap_or_default(),
                warning: warned,
            }
        })
        .collect();
    store.set_attachment_name(summary(list).into());
    store.set_attachment_warning(first_warning.unwrap_or_default().into());
    store.set_pending_attachments(ModelRc::new(VecModel::from(tiles)));
}

fn summary(list: &[Pending]) -> String {
    let total: u64 = list.iter().map(|p| p.size).sum();
    match list {
        [] => String::new(),
        [one] => format!("{} ({})", one.name, format_bytes(total)),
        _ => format!("{} files ({})", list.len(), format_bytes(total)),
    }
}

type PreviewJob = Box<dyn FnOnce() -> Result<pixels::Rgba, String> + Send>;

/// Decode a preview of an image (any size the decoder handles) or the first meaningful frame of
/// a local video. Other files get an icon tile.
fn preview_job(p: &Pending) -> Option<PreviewJob> {
    match (kind_of(&p.mime), &p.source) {
        (1, _) if p.size > MAX_IMAGE_PREVIEW_BYTES => None,
        (1, Source::Bytes(bytes)) => {
            let bytes = bytes.clone();
            Some(Box::new(move || {
                pixels::decode_image(&bytes, PREVIEW_W.into(), PREVIEW_H.into())
            }))
        }
        (1, Source::File(path)) => {
            let path = path.clone();
            Some(Box::new(move || {
                let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                pixels::decode_image(&bytes, PREVIEW_W.into(), PREVIEW_H.into())
            }))
        }
        (2, Source::File(path)) => {
            let path = path.clone();
            Some(Box::new(move || {
                let (w, h, rgba) = mumina_client_core::decode_local_video_preview_rgba(
                    &path, PREVIEW_W, PREVIEW_H,
                )?;
                pixels::rgba_from_bytes(&rgba, w, h).ok_or_else(|| "empty video frame".into())
            }))
        }
        _ => None,
    }
}

fn start_preview(app: &Rc<MainPresenter>, id: u64, job: PreviewJob) {
    app.spawn(
        async move {
            tokio::task::spawn_blocking(job)
                .await
                .map_err(|e| e.to_string())?
        },
        move |app, res: Result<pixels::Rgba, String>| {
            let image = match res {
                Ok(buf) => slint::Image::from_rgba8(buf),
                Err(e) => {
                    tracing::debug!("composer preview failed: {e}");
                    return;
                }
            };
            {
                let mut st = app.model.st.borrow_mut();
                // Removed or already sent: nothing to show.
                let Some(p) = st.media.pending.iter_mut().find(|p| p.id == id) else {
                    return;
                };
                p.preview = Some(image);
            }
            sync(app);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_kinds_and_summaries() {
        assert_eq!(kind_of("IMAGE/PNG"), 1);
        assert_eq!(kind_of("video/mp4"), 2);
        assert_eq!(kind_of("audio/ogg"), 3);
        assert_eq!(kind_of("application/zip"), 4);

        let a = Pending::bytes("a.png".into(), "image/png".into(), vec![0; 1024]);
        let b = Pending::file(
            "b.zip".into(),
            "b.zip".into(),
            "application/zip".into(),
            1024,
        );
        assert_ne!(a.id, b.id);
        assert!(summary(&[]).is_empty());
        assert!(summary(std::slice::from_ref(&a)).starts_with("a.png ("));
        assert!(summary(&[a, b]).starts_with("2 files ("));
    }

    #[test]
    fn previews_only_for_pictures_and_local_videos() {
        let image = Pending::bytes("a.png".into(), "image/png".into(), vec![1, 2, 3]);
        let huge = Pending::file(
            "big.png".into(),
            "big.png".into(),
            "image/png".into(),
            MAX_IMAGE_PREVIEW_BYTES + 1,
        );
        let video = Pending::file("v.mp4".into(), "v.mp4".into(), "video/mp4".into(), 10);
        let pasted_video = Pending::bytes("v.mp4".into(), "video/mp4".into(), vec![0; 10]);
        let other = Pending::file("x.zip".into(), "x.zip".into(), "application/zip".into(), 1);
        assert!(preview_job(&image).is_some());
        assert!(preview_job(&huge).is_none());
        assert!(preview_job(&video).is_some());
        assert!(preview_job(&pasted_video).is_none());
        assert!(preview_job(&other).is_none());
        // A bogus picture fails cleanly instead of panicking.
        assert!(preview_job(&image).unwrap()().is_err());
    }

    #[test]
    fn warnings_flag_oversized_files() {
        let p = Pending::bytes("a.png".into(), "image/png".into(), vec![0; 2048]);
        assert!(p.warning(Some(1024)).is_some());
        assert!(p.warning(Some(4096)).is_none());
        assert!(p.warning(None).is_none());
    }
}
