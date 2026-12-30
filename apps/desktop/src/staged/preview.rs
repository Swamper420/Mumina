//! A click on a staged file shows it full size, in the viewers of the chat and exactly as it
//! would be sent.

use std::rc::Rc;

use slint::{ComponentHandle, SharedString};

use super::{Upload, kind_of};
use crate::MediaState;
use crate::app::MainPresenter;
use crate::attach::{FULL_H, FULL_W};
use crate::chat::format_bytes;
use crate::pixels;

pub(super) fn open(app: &Rc<MainPresenter>, id: u64, file: Upload) {
    match kind_of(&file.mime) {
        1 => picture(app, id, file),
        2 | 3 => crate::media::open_staged(app, file),
        _ => {}
    }
}

fn picture(app: &Rc<MainPresenter>, id: u64, file: Upload) {
    let media = app.ui.global::<MediaState>();
    media.set_lightbox_title(format!("{} ({})", file.name, format_bytes(file.size)).into());
    media.set_lightbox_error(SharedString::new());
    media.set_lightbox_loading(true);
    media.set_lightbox_image(slint::Image::default());
    media.set_lightbox_can_save(false);
    media.set_lightbox_open(true);
    let shown = format!("staged:{id}");
    app.model.st.borrow_mut().media.lightbox_media = Some(shown.clone());
    let decode = move || pixels::decode_image(&file.source.read()?, FULL_W, FULL_H);
    app.spawn(super::look::blocking(decode), move |app, res| {
        if app.model.st.borrow().media.lightbox_media.as_ref() != Some(&shown) {
            return;
        }
        let media = app.ui.global::<MediaState>();
        media.set_lightbox_loading(false);
        match res {
            Ok(picture) => media.set_lightbox_image(slint::Image::from_rgba8(picture)),
            Err(e) => media.set_lightbox_error(format!("Could not open image: {e}").into()),
        }
    });
}
