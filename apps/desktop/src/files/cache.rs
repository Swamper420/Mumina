//! Cache only server-provided previews. Cache misses never trigger original downloads.
use super::{THUMB_H, THUMB_W};
use crate::pixels::{self, Rgba};
use mumina_client_core::ClientController;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
fn location(server: &str, id: &str) -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();
    (server, id).hash(&mut hash);
    Some(
        directories::ProjectDirs::from("org", "mumina", "Mumina")?
            .cache_dir()
            .join("files")
            .join(format!("{:016x}.jpg", hash.finish())),
    )
}
fn trim(dir: &Path, limit: u64) -> std::io::Result<()> {
    let mut files = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "jpg")
            && let Ok(meta) = entry.metadata()
        {
            total += meta.len();
            files.push((meta.modified().ok(), meta.len(), path));
        }
    }
    files.sort_unstable();
    for (_, size, path) in files {
        if total <= limit {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
    Ok(())
}
pub async fn preview(ctrl: &ClientController, server: &str, id: &str) -> Result<Rgba, String> {
    let path = location(server, id);
    if let Some(p) = path.clone()
        && let Ok(Some(image)) = tokio::task::spawn_blocking(move || {
            if fs::metadata(&p).ok()?.len() > 2 * 1024 * 1024 {
                return None;
            }
            pixels::decode_image(&fs::read(p).ok()?, THUMB_W, THUMB_H).ok()
        })
        .await
    {
        return Ok(image);
    }
    let bytes = ctrl
        .download_video_thumbnail(id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Preview unavailable")?;
    tokio::task::spawn_blocking(move || {
        let image = pixels::decode_image(&bytes, THUMB_W, THUMB_H)?;
        if let Some(path) = path
            && let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
            && fs::write(&path, bytes).is_ok()
        {
            let _ = trim(dir, MAX_BYTES);
        }
        Ok(image)
    })
    .await
    .map_err(|e| e.to_string())?
}
use super::{App, FilesUi, view};
use slint::Model;
use std::rc::Rc;

impl FilesUi {
    pub(super) fn viewport(self: &Rc<Self>, app: &Rc<App>, first: i32, count: i32) {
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
    pub(super) fn want_thumb(self: &Rc<Self>, app: &Rc<App>, id: &str) {
        let Some(file) = self.file(id) else { return };
        if matches!(
            view::kind_of(&file.mime_type, &file.filename),
            view::VIDEO | view::IMAGE
        ) {
            self.local.borrow_mut().thumbs.want(id);
            self.pump_thumbs(app);
        }
    }

    fn pump_thumbs(self: &Rc<Self>, app: &Rc<App>) {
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
                        result=preview(&ctrl,&server,&key)=>Some(result),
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_and_server_isolation() {
        assert_ne!(location("one", "id"), location("two", "id"));
        let dir = std::env::temp_dir().join(format!("mumina-preview-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in ["a.jpg", "b.jpg", "keep.txt"] {
            fs::write(dir.join(name), b"123").unwrap();
        }
        trim(&dir, 3).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(dir.join("keep.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
