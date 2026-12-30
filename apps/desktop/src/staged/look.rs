//! What the background finds out about a staged file: its preview, and whether it can be edited.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::video_edit::EditableVideo;

use super::{Pending, Source, Upload, kind_of, sync};
use crate::app::MainPresenter;
use crate::pixels;

/// Composer preview bounds in physical pixels (tiles are ~96 px wide: 2x for HiDPI).
const PREVIEW_W: u16 = 256;
const PREVIEW_H: u16 = 192;
/// Larger local images are sent without a preview rather than read into memory for one.
pub(super) const MAX_IMAGE_PREVIEW_BYTES: u64 = 48 * 1024 * 1024;

/// What a look at the file found, in the background. It arrives even while another channel's
/// draft is on screen.
#[derive(Default)]
pub(super) struct Looks {
    pub preview: RefCell<Option<slint::Image>>,
    pub photo: Cell<bool>,
    pub video: RefCell<Option<Rc<EditableVideo>>>,
}

pub(super) type PreviewJob = Box<dyn FnOnce() -> Result<(pixels::Rgba, bool), String> + Send>;

/// The background work for one file: a preview, and whether it can be edited.
pub(super) struct Look {
    looks: Rc<Looks>,
    preview: Option<PreviewJob>,
    video: Option<PathBuf>,
}

impl Look {
    pub fn new(p: &Pending) -> Self {
        let video = match &p.file.source {
            // The result of an edit is not edited again, its original is.
            Source::File(path) if kind_of(&p.file.mime) == 2 && p.original.is_none() => {
                Some(path.clone())
            }
            _ => None,
        };
        Self {
            looks: Rc::clone(&p.looks),
            preview: preview_job(&p.file),
            video,
        }
    }

    pub fn start(self, app: &Rc<MainPresenter>) {
        if let Some(job) = self.preview {
            let looks = Rc::clone(&self.looks);
            app.spawn(blocking(job), move |app, res| match res {
                Ok((picture, editable)) => {
                    looks
                        .preview
                        .replace(Some(slint::Image::from_rgba8(picture)));
                    looks.photo.set(editable);
                    sync(app);
                }
                Err(e) => tracing::debug!("composer preview failed: {e}"),
            });
        }
        if let Some(path) = self.video {
            let looks = self.looks;
            let inspect = move || EditableVideo::inspect(&path);
            app.spawn(blocking(inspect), move |app, res| match res {
                Ok(video) => {
                    looks.video.replace(Some(Rc::new(video)));
                    sync(app);
                }
                Err(e) => tracing::debug!("this video cannot be edited: {e}"),
            });
        }
    }
}

pub(super) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

/// Decode a preview of an image (any size the decoder handles) or the first meaningful frame of
/// a local video. Other files get an icon tile.
pub(super) fn preview_job(file: &Upload) -> Option<PreviewJob> {
    let (w, h) = (PREVIEW_W, PREVIEW_H);
    let source = file.source.clone();
    match kind_of(&file.mime) {
        1 if file.size <= MAX_IMAGE_PREVIEW_BYTES => {
            let mime = file.mime.clone();
            Some(Box::new(move || {
                let bytes = source.read()?;
                let editable = mumina_photo::can_edit(&mime, &bytes);
                Ok((pixels::decode_image(&bytes, w.into(), h.into())?, editable))
            }))
        }
        2 => {
            let path = source.path()?.to_owned();
            Some(Box::new(move || {
                let (w, h, rgba) =
                    mumina_client_core::decode_local_video_preview_rgba(&path, w, h)?;
                let picture = pixels::rgba_from_bytes(&rgba, w, h).ok_or("empty video frame")?;
                Ok((picture, false))
            }))
        }
        _ => None,
    }
}

impl Source {
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Self::File(path) => Some(path),
            Self::Edited(video) => Some(&video.path),
            Self::Bytes(_) => None,
        }
    }

    /// The whole file. Blocking.
    pub fn read(&self) -> Result<Arc<Vec<u8>>, String> {
        match (self, self.path()) {
            (Self::Bytes(bytes), _) => Ok(Arc::clone(bytes)),
            (_, Some(path)) => std::fs::read(path).map(Arc::new).map_err(|e| e.to_string()),
            (_, None) => Err("no file".into()),
        }
    }
}
