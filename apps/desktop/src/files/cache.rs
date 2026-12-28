//! Viewport-driven preview requests for the Files browser (see `crate::thumb_cache`).
use super::{FilesPresenter, FilesUi, THUMB_H, THUMB_W, view};
use crate::thumb_cache::preview;
use slint::Model;
use std::rc::Rc;

impl FilesUi {
    pub(super) fn viewport(self: &Rc<Self>, app: &Rc<FilesPresenter>, first: i32, count: i32) {
        let mut l = self.local.borrow_mut();
        l.viewport = (first, count);
        let start = usize::try_from(first).unwrap_or_default() * l.columns;
        let len = usize::try_from(count).unwrap_or_default() * l.columns;
        let mut ids: Vec<_> = l.shown.iter().skip(start).take(len).cloned().collect();
        if count > 0 && self.state().get_has_selection() {
            ids.push(self.state().get_selected_id().to_string());
        }
        let needed = ids
            .iter()
            .map(String::as_str)
            .collect::<std::collections::HashSet<_>>();
        l.requests.retain(|id, _| needed.contains(id.as_str()));
        l.thumbs.retain_requests(&needed);
        drop(l);
        for id in ids {
            self.want_thumb(app, &id);
        }
    }
    pub(super) fn want_thumb(self: &Rc<Self>, app: &Rc<FilesPresenter>, id: &str) {
        let Some(file) = self.file(id) else { return };
        if matches!(
            view::kind_of(&file.mime_type, &file.filename),
            view::VIDEO | view::IMAGE
        ) {
            self.local.borrow_mut().thumbs.want(id);
            self.pump_thumbs(app);
        }
    }

    fn pump_thumbs(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        loop {
            let Some(id) = self.local.borrow_mut().thumbs.next() else {
                return;
            };
            let (cancel, rx) = tokio::sync::oneshot::channel();
            let mut l = self.local.borrow_mut();
            let server = l.server.clone();
            l.next_request += 1;
            let request = l.next_request;
            l.requests.insert(id.clone(), (request, cancel));
            drop(l);
            let ctrl = app.ctrl();
            let me = self.clone();
            let key = id.clone();
            app.spawn(
                async move {
                    tokio::select! {biased;
                        _=rx=>None,
                        result=preview(&ctrl,&server,&key,THUMB_W,THUMB_H)=>Some(result),
                    }
                },
                move |app, result| {
                    let Some(res) = result else { return };
                    let mut l = me.local.borrow_mut();
                    if l.requests.get(&id).is_none_or(|(key, _)| *key != request) {
                        return;
                    }
                    l.requests.remove(&id);
                    drop(l);
                    let image = match res {
                        Ok(buf) => Some(slint::Image::from_rgba8(buf)),
                        Err(e) => {
                            tracing::debug!("thumbnail of {id} failed: {e}");
                            None
                        }
                    };
                    let ready = image.is_some();
                    me.local.borrow_mut().thumbs.done(&id, image);
                    if ready {
                        me.update_tile(&id);
                    }
                    me.pump_thumbs(app);
                },
            );
        }
    }

    /// Put a freshly loaded thumbnail into the tile on screen, without resetting the lists.
    pub(super) fn update_tile(&self, id: &str) {
        let (pos, columns) = {
            let l = self.local.borrow();
            (l.shown.iter().position(|s| s == id), l.columns.max(1))
        };
        let Some(pos) = pos else { return };
        let Some(file) = self.file(id) else { return };
        let tile = self.tile(&file, &self.local.borrow().thumbs);
        if pos < self.list.row_count() {
            self.list.set_row_data(pos, tile.clone());
        }
        if let Some(row) = self.rows.row_data(pos / columns) {
            let col = pos % columns;
            if col < row.tiles.row_count() {
                row.tiles.set_row_data(col, tile);
            }
        }
        if self.state().get_selected_id().as_str() == id {
            self.render_details();
        }
    }
}
