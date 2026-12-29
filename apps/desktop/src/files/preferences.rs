//! Local presentation choices only. Never persist search terms or filenames.
use super::FilesUi;
use crate::app::FilesPresenter;
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use tokio::sync::watch;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Layout {
    mode: i32,
    sort: i32,
    tile: i32,
    details: i32,
    #[serde(default = "yes")]
    details_open: bool,
    size: i32,
    author: i32,
    date: i32,
}
fn yes() -> bool {
    true
}
impl Layout {
    fn read(ui: &FilesUi) -> Self {
        let fs = ui.state();
        Self {
            mode: fs.get_view_mode(),
            sort: fs.get_sort_index(),
            tile: fs.get_tile_size(),
            details: fs.get_details_width(),
            details_open: fs.get_details_open(),
            size: fs.get_size_width(),
            author: fs.get_author_width(),
            date: fs.get_date_width(),
        }
    }
    fn apply(self, ui: &FilesUi) {
        let fs = ui.state();
        fs.set_view_mode(self.mode.clamp(0, 1));
        fs.set_sort_index(self.sort.clamp(0, 11));
        fs.set_tile_size(self.tile.clamp(100, 244));
        fs.set_details_width(self.details.clamp(210, 480));
        fs.set_details_open(self.details_open);
        fs.set_size_width(self.size.clamp(58, 160));
        fs.set_author_width(self.author.clamp(60, 200));
        fs.set_date_width(self.date.clamp(80, 190));
    }
}
#[derive(Default)]
pub(super) struct Storage {
    tx: Option<watch::Sender<Layout>>,
}
pub fn load(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let Some(dirs) = crate::ui_util::app_project_dirs() else {
        return;
    };
    let path = dirs.config_dir().join("files-layout.json");
    let (tx, mut rx) = watch::channel(Layout::read(ui));
    ui.local.borrow_mut().prefs.tx = Some(tx);
    let weak = Rc::downgrade(ui);
    let input = path.clone();
    app.spawn(
        async move { serde_json::from_slice::<Layout>(&tokio::fs::read(input).await.ok()?).ok() },
        move |_, layout| {
            let (Some(layout), Some(ui)) = (layout, weak.upgrade()) else {
                return;
            };
            let unchanged = ui
                .local
                .borrow()
                .prefs
                .tx
                .as_ref()
                .is_some_and(|tx| *tx.borrow() == Layout::read(&ui));
            if unchanged {
                layout.apply(&ui);
                ui.render();
            }
        },
    );
    app.spawn_try(async move {
        while rx.changed().await.is_ok() {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            let layout = *rx.borrow_and_update();
            if let Some(dir) = path.parent() {
                tokio::fs::create_dir_all(dir).await?;
            }
            tokio::fs::write(&path, serde_json::to_vec(&layout)?).await?;
        }
        Ok::<_, std::io::Error>(())
    });
}
pub fn save(ui: &FilesUi) {
    let layout = Layout::read(ui);
    if let Some(tx) = &ui.local.borrow().prefs.tx {
        tx.send_if_modified(|old| {
            let changed = *old != layout;
            *old = layout;
            changed
        });
    }
}
