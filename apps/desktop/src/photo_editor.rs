//! The photo editor's window: opens a staged photo, shows what `mumina_photo::Editor` draws, and
//! stages the result in its place.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_photo::{Document, Editor, Encoded, Picture, Point, Rect, Tool};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::staged::{self, Edit, Source, Upload};
use crate::{PhotoEditState, PhotoTool, pixels};

/// Red first: it is what people mark things with.
const COLORS: [[u8; 3]; 7] = [
    [0xe8, 0x1c, 0x23],
    [0xff, 0xd4, 0x00],
    [0x2f, 0xb3, 0x44],
    [0x2b, 0x8c, 0xf0],
    [0xd0, 0x3c, 0xc8],
    [0xff, 0xff, 0xff],
    [0x10, 0x10, 0x10],
];
/// Mice report far more often than a screen shows.
const REDRAW: Duration = Duration::from_millis(12);

pub struct Session {
    id: u64,
    editor: Editor,
    redraw: Option<slint::Timer>,
}

pub fn install(app: &Rc<MainPresenter>) {
    let state = app.ui.global::<PhotoEditState>();
    let colors = COLORS.map(|[r, g, b]| slint::Color::from_rgb_u8(r, g, b));
    state.set_colors(ModelRc::new(VecModel::from(colors.to_vec())));

    let a = Rc::clone(app);
    state.on_view_sized(move |w, h| {
        change(&a, |e| {
            e.set_view(w.unsigned_abs(), h.unsigned_abs());
        });
    });
    let a = Rc::clone(app);
    state.on_press(move |x, y, sx, sy| {
        change(&a, |e| e.press(Point::new(x, y), Point::new(sx, sy)));
        show_text(&a);
    });
    let a = Rc::clone(app);
    state.on_drag(move |x, y| {
        with(&a, |s| s.editor.drag(Point::new(x, y)));
        show_soon(&a);
    });
    let a = Rc::clone(app);
    state.on_release(move || change(&a, Editor::release));
    let a = Rc::clone(app);
    state.on_pick_tool(move |tool| {
        a.ui.global::<PhotoEditState>().set_tool(tool);
        change(&a, |e| {
            e.set_tool(match tool {
                PhotoTool::Crop => Tool::Crop,
                PhotoTool::Pen => Tool::Pen,
                PhotoTool::Arrow => Tool::Arrow,
                PhotoTool::Text => Tool::Text,
                PhotoTool::Blur => Tool::Blur,
                PhotoTool::BlackOut => Tool::BlackOut,
            });
        });
        show_text(&a);
    });
    let a = Rc::clone(app);
    state.on_pick_color(move |i| {
        a.ui.global::<PhotoEditState>().set_color_index(i);
        if let Some(&color) = usize::try_from(i).ok().and_then(|i| COLORS.get(i)) {
            change(&a, |e| e.set_color(color));
        }
    });
    let a = Rc::clone(app);
    state.on_pick_thickness(move |i| {
        a.ui.global::<PhotoEditState>().set_thickness(i);
        change(&a, |e| e.set_thickness(usize::try_from(i).unwrap_or(1)));
    });
    let act = |act: fn(&mut Editor)| {
        let a = Rc::clone(app);
        move || {
            change(&a, act);
            show_text(&a);
        }
    };
    state.on_turn(act(Editor::turn));
    state.on_undo(act(Editor::undo));
    state.on_redo(act(Editor::redo));
    state.on_end_text(act(Editor::end_text));
    state.on_remove_text(act(Editor::remove_text));
    let a = Rc::clone(app);
    state.on_text_edited(move |text| change(&a, |e| e.set_text(&text)));
    let a = Rc::clone(app);
    state.on_done(move || finish(&a));
    let a = Rc::clone(app);
    state.on_cancel(move || {
        let changed = with(&a, |s| s.editor.document().can_undo()).unwrap_or(false);
        let state = a.ui.global::<PhotoEditState>();
        if state.get_saving() {
        } else if changed {
            state.set_confirm_open(true);
        } else {
            close(&a);
        }
    });
    let a = Rc::clone(app);
    state.on_discard(move || close(&a));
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
            let color = usize::try_from(state.get_color_index()).unwrap_or(0);
            editor.set_color(COLORS[color.min(COLORS.len() - 1)]);
            editor.set_thickness(usize::try_from(state.get_thickness()).unwrap_or(1));
            app.model.st.borrow_mut().media.photo_editor = Some(Session {
                id,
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
    match mumina_photo::open(&bytes, pixels::viewer_limits()) {
        Ok(picture) => Ok(picture),
        // AVIF: only FFmpeg reads it.
        Err(e) => {
            let decoded =
                mumina_client_core::decode_still_image_rgba(bytes.to_vec(), 8192, 8192).ok();
            decoded
                .and_then(|(w, h, rgba)| image::RgbaImage::from_raw(w, h, rgba))
                .map(Picture::from_pixels)
                .ok_or_else(|| e.to_string())
        }
    }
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
        let canvas = s.editor.canvas();
        if let Some(buffer) = pixels::rgba_from_bytes(&canvas, canvas.width(), canvas.height()) {
            state.set_picture(slint::Image::from_rgba8(buffer));
        }
        let doc = s.editor.document();
        state.set_can_undo(doc.can_undo());
        state.set_can_redo(doc.can_redo());
        let (w, h) = s.editor.result_size();
        state.set_size_text(format!("{w} × {h}").into());
        let frame = s.editor.crop_frame().or_else(|| s.editor.text_frame());
        let Rect { x, y, w, h } = frame.unwrap_or_default();
        state.set_frame_x(x);
        state.set_frame_y(y);
        state.set_frame_w(w);
        state.set_frame_h(h);
    });
}

/// Another text may have been picked. While typing, the line itself knows best.
fn show_text(app: &MainPresenter) {
    let text = with(app, |s| s.editor.selected_text().map(SharedString::from)).flatten();
    let state = app.ui.global::<PhotoEditState>();
    state.set_typing(text.is_some());
    state.set_text(text.unwrap_or_default());
}

fn close(app: &MainPresenter) {
    app.model.st.borrow_mut().media.photo_editor = None;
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
