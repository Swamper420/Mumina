//! The photo editor's window: opens a staged photo, shows what `mumina_photo::Editor` draws, and
//! stages the result in its place.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_photo::{Document, Editor, Encoded, Picture, Rect};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::staged::{self, Edit, Source, Upload};
use crate::{PhotoEditState, PhotoPoint, PhotoTool, pixels};

mod controls;
mod keys;

pub use controls::install;
#[cfg(test)]
pub use controls::palette;
#[cfg(test)]
pub use keys::rows;

/// Mice report far more often than a screen shows.
const REDRAW: Duration = Duration::from_millis(12);

pub struct Session {
    id: u64,
    pub(crate) editor: Editor,
    /// What it looked like when it was opened.
    before: Document,
    redraw: Option<slint::Timer>,
}

fn with<T>(app: &MainPresenter, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    app.model.st.borrow_mut().media.photo_editor.as_mut().map(f)
}

fn change(app: &Rc<MainPresenter>, f: impl FnOnce(&mut Editor)) {
    with(app, |s| f(&mut s.editor));
    show(app);
}

/// Open the staged photo `id`, with the changes made to it before.
pub fn open(app: &Rc<MainPresenter>, id: u64) {
    let Some((file, doc)) = staged::with(app, id, |p| {
        let (file, edit) = p.unedited();
        let doc = match edit {
            Some(Edit::Photo(doc)) => Some((**doc).clone()),
            _ => None,
        };
        (file.clone(), doc)
    }) else {
        return;
    };
    let state = app.ui.global::<PhotoEditState>();
    state.set_name(file.name.clone().into());
    state.set_error(SharedString::new());
    state.set_size_text(SharedString::new());
    state.set_loading(true);
    state.set_saving(false);
    state.set_confirm_open(false);
    state.set_typing(false);
    state.set_can_undo(false);
    state.set_can_redo(false);
    state.set_picking(false);
    state.set_in_field(false);
    state.set_field_open(false);
    state.set_keys_open(false);
    state.set_sizing(false);
    state.set_tool(PhotoTool::Pen);
    state.set_open(true);
    let work = move || {
        let picture = read(&file.source)?;
        let fonts = crate::fonts::bold_sans().to_vec();
        let editor = Editor::new(picture.pixels, fonts);
        Ok(match doc {
            Some(doc) => editor.resume(doc),
            None => editor,
        })
    };
    app.spawn(
        tokio::task::spawn_blocking(work),
        move |app, result: Result<Result<Editor, String>, _>| {
            let state = app.ui.global::<PhotoEditState>();
            if !state.get_open() || !state.get_loading() {
                return;
            }
            state.set_loading(false);
            let mut editor = match result.map_err(|e| e.to_string()).flatten() {
                Ok(editor) => editor,
                Err(e) => {
                    state.set_error(format!("This photo can't be edited: {e}").into());
                    return;
                }
            };
            state.set_can_write(!editor.fonts().is_empty());
            if let Some(styles) = &app.model.st.borrow().media.photo_styles {
                editor = editor.styled_like(styles);
            }
            app.model.st.borrow_mut().media.photo_editor = Some(Session {
                id,
                before: editor.document().clone(),
                editor,
                redraw: None,
            });
            show(app);
        },
    );
}

/// The whole picture at its full size, upright.
fn read(source: &Source) -> Result<Picture, String> {
    let bytes = source.read()?;
    mumina_photo::open(&bytes, pixels::viewer_limits()).map_err(|e| e.to_string())
}

fn show_soon(app: &Rc<MainPresenter>) {
    let weak = Rc::downgrade(app);
    with(app, |s| {
        if s.redraw.is_none() {
            let timer = slint::Timer::default();
            timer.start(slint::TimerMode::SingleShot, REDRAW, move || {
                if let Some(app) = weak.upgrade() {
                    show(&app);
                }
            });
            s.redraw = Some(timer);
        }
    });
}

fn show(app: &MainPresenter) {
    let state = app.ui.global::<PhotoEditState>();
    with(app, |s| {
        s.redraw = None;
        present(&state, &mut s.editor);
    });
}

/// Everything the window shows of the picture and what is chosen.
pub fn present(state: &PhotoEditState, editor: &mut Editor) {
    let canvas = editor.canvas();
    if let Some(buffer) = pixels::rgba_from_bytes(&canvas, canvas.width(), canvas.height()) {
        state.set_picture(slint::Image::from_rgba8(buffer));
    }
    let doc = editor.document();
    state.set_can_undo(doc.can_undo());
    state.set_can_redo(doc.can_redo());
    let (w, h) = editor.result_size();
    state.set_size_text(format!("{w} × {h}").into());
    let e = &*editor;
    let selection = e.selection();
    state.set_has_selection(selection.is_some());
    state.set_selected_text(matches!(
        e.selected(),
        Some(mumina_photo::Mark::Text { .. })
    ));
    let (around, handles) = selection.unzip();
    let handles = handles.unwrap_or_default();
    let handles: Vec<_> = handles
        .iter()
        .map(|p| PhotoPoint { x: p.x, y: p.y })
        .collect();
    state.set_handles(ModelRc::new(VecModel::from(handles)));
    let frame = e.crop_frame().or_else(|| e.text_frame()).or(around);
    let Rect { x, y, w, h } = frame.unwrap_or_default();
    state.set_frame_x(x);
    state.set_frame_y(y);
    state.set_frame_w(w);
    state.set_frame_h(h);
    state.set_zoom(e.zoom());
    controls::show(state, e);
}

/// Another text may have been picked. While typing, the line itself knows best.
fn show_text(app: &MainPresenter) {
    let text = with(app, |s| s.editor.selected_text().map(SharedString::from)).flatten();
    let state = app.ui.global::<PhotoEditState>();
    state.set_typing(text.is_some());
    state.set_text(text.unwrap_or_default());
}

fn close(app: &MainPresenter) {
    {
        let media = &mut app.model.st.borrow_mut().media;
        if let Some(s) = media.photo_editor.take() {
            media.photo_styles = Some(s.editor.styles());
        }
    }
    let state = app.ui.global::<PhotoEditState>();
    state.set_confirm_open(false);
    state.set_typing(false);
    state.set_open(false);
    state.set_picture(slint::Image::default());
}

fn finish(app: &Rc<MainPresenter>) {
    let Some((id, doc, fonts)) = with(app, |s| {
        s.editor.end_text();
        let e = &s.editor;
        (s.id, e.document().clone(), e.fonts().to_vec())
    }) else {
        return;
    };
    show_text(app);
    if !doc.is_changed() {
        staged::revert(app, id);
        close(app);
        return;
    }
    let Some(file) = staged::with(app, id, |p| p.unedited().0.clone()) else {
        close(app);
        app.error("This photo is no longer attached.");
        return;
    };
    app.ui.global::<PhotoEditState>().set_saving(true);
    let source = file.source.clone();
    let drawn = doc.clone();
    app.spawn(
        tokio::task::spawn_blocking(move || {
            mumina_photo::finish(&drawn, &fonts, read(&source)?).map_err(|e| e.to_string())
        }),
        move |app, result: Result<Result<Encoded, String>, _>| {
            app.ui.global::<PhotoEditState>().set_saving(false);
            match result.map_err(|e| e.to_string()).flatten() {
                Ok(photo) => {
                    close(app);
                    stage(app, id, &file, doc, photo);
                }
                // The editor stays open: nothing is lost.
                Err(e) => app.error(format!("Could not save the edited photo: {e}")),
            }
        },
    );
}

fn stage(app: &Rc<MainPresenter>, id: u64, before: &Upload, doc: Document, photo: Encoded) {
    let file = Upload {
        name: renamed(&before.name, photo.extension),
        mime: photo.mime.into(),
        size: photo.bytes.len() as u64,
        source: Source::Bytes(Arc::new(photo.bytes)),
    };
    if !staged::replace(app, id, file, Edit::Photo(Box::new(doc))) {
        app.error("This photo is no longer attached.");
    }
}

/// `holiday.webp` becomes `holiday.jpg` when that is what it is now.
fn renamed(name: &str, extension: &str) -> String {
    let path = std::path::Path::new(name);
    let same = path.extension().is_some_and(|old| {
        let old = old.to_string_lossy().to_ascii_lowercase();
        old == extension || (old == "jpeg" && extension == "jpg")
    });
    if same {
        return name.to_owned();
    }
    path.with_extension(extension)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_format() {
        assert_eq!(renamed("a.JPG", "jpg"), "a.JPG");
        assert_eq!(renamed("a.b.jpeg", "jpg"), "a.b.jpeg");
        assert_eq!(renamed("a.b.webp", "png"), "a.b.png");
        assert_eq!(renamed("photo", "jpg"), "photo.jpg");
    }
}
