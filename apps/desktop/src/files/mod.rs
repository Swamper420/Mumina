//! Files (a page of the main window, or its own window once detached): browse the Shared Files library (library uploads and chat attachments), with
//! thumbnails, filters and per-file actions. All library logic lives in the core
//! (`ClientController::shared_files` and friends); this maps it onto `FilesState`.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use mumina_client_core::{ClientSnapshot, SharedFileView, SharedFilesStatus, SharedFilesView};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::FilesPresenter;
use crate::chat::{format_bytes, format_time};
use crate::pages::{self, Host};
use crate::thumbs::Thumbs;
use crate::{FileNavItem, FileRow, FileTile, FilesState, FilesWindow};

mod actions;
mod browser;
mod cache;
mod player;
mod preferences;
mod transfers;
mod view;
mod window;
use window::{wire, wire_window};

// Decode at twice the tile size for HiDPI rendering.
const THUMB_W: u32 = 272;
const THUMB_H: u32 = 208;

pub struct FilesUi {
    host: Host<FilesWindow>,
    viewers: Rc<crate::video::Viewers>,
    app: std::rc::Weak<FilesPresenter>,
    local: RefCell<Local>,
    rows: Rc<VecModel<FileRow>>,
    list: Rc<VecModel<FileTile>>,
}

#[derive(Default)]
struct Local {
    /// Last library state read from the core (`None` before the first read).
    view: Option<SharedFilesView>,
    /// Why the last read failed (not connected, ...).
    load_error: Option<String>,
    connected: bool,
    session: Option<u16>,
    channels: Vec<(u16, String)>,
    default_channel: Option<u16>,
    columns: usize,
    /// Ids on screen, in display order.
    shown: Vec<String>,
    thumbs: Thumbs,
    loading: bool,
    reload_again: bool,
    queue: transfers::Queue,
    generation: u64,
    server: String,
    selected: HashSet<String>,
    anchor: String,
    rename: Option<String>,
    remove: Vec<SharedFileView>,
    history: browser::History,
    accessed: Vec<String>,
    prefs: preferences::Storage,
    requests: std::collections::HashMap<String, (u64, tokio::sync::oneshot::Sender<()>)>,
    next_request: u64,
    viewport: (i32, i32),
    viewer: player::ViewerState,
}

pub fn install(app: &Rc<FilesPresenter>) {
    let a = Rc::clone(app);
    app.store().on_open_files(move || open(&a));
}

/// Show Files (a page of the main window unless it was detached) and load the list.
pub fn open(app: &Rc<FilesPresenter>) {
    let existing = app.model.borrow().clone();
    if let Some(ui) = existing {
        ui.show(app);
        ui.reload(app);
        return;
    }
    let ui = Rc::new(FilesUi {
        host: Host::new(&app.ui),
        viewers: crate::video::Viewers::new(app.ctrl.video_hub(), app.rt.clone()),
        app: Rc::downgrade(app),
        local: RefCell::new(Local {
            columns: 1,
            ..Local::default()
        }),
        rows: Rc::new(VecModel::default()),
        list: Rc::new(VecModel::default()),
    });
    {
        let fs = ui.state();
        fs.set_rows(ModelRc::from(Rc::clone(&ui.rows)));
        fs.set_list(ModelRc::from(Rc::clone(&ui.list)));
        let sorts: Vec<SharedString> = view::SORT_OPTIONS.iter().map(|s| (*s).into()).collect();
        fs.set_sort_options(ModelRc::new(VecModel::from(sorts)));
    }
    wire(app, &ui, &ui.host.main_state());
    preferences::load(app, &ui);
    *app.model.borrow_mut() = Some(Rc::clone(&ui));
    if let Some(snap) = app.snapshot() {
        ui.apply_snapshot(app, &snap);
    }
    ui.show(app);
    ui.reload(app);
}

/// Leave the Files page. Transfers keep going (their progress shows when Files opens again);
/// media players stop.
pub fn back(app: &Rc<FilesPresenter>) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        player::close_all(app, &ui);
        ui.viewport(app, 0, 0);
    }
    pages::hide(app, crate::PageId::Files);
}

/// A file dropped on the main window while the Files page shows: upload it to the library.
/// Files dropped over Wayland on surface `surface`: upload them when it is the detached Files
/// window. Returns whether they were taken.
#[cfg(target_os = "linux")]
pub fn drop_on_surface(app: &Rc<FilesPresenter>, surface: usize, paths: &[PathBuf]) -> bool {
    use slint::winit_030::WinitWindowAccessor as _;
    let Some(ui) = app.model.borrow().clone() else {
        return false;
    };
    let Some(own) = ui.host.window() else {
        return false;
    };
    let ours = own
        .window()
        .with_winit_window(crate::clipboard_wayland::surface_id)
        .flatten();
    if ours != Some(surface) {
        return false;
    }
    transfers::queue_uploads(app, &ui, paths.to_vec());
    true
}

pub fn drop_on_page(app: &Rc<FilesPresenter>, path: PathBuf) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        transfers::queue_uploads(app, &ui, vec![path]);
    }
}

/// Move Files into its own window.
fn detach(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    // Android has a single window: views stay pages.
    if cfg!(target_os = "android") {
        return;
    }
    let (own, created) = match ui.host.own_or_create(FilesWindow::new) {
        Ok(own) => own,
        Err(e) => {
            ui.state()
                .set_error(format!("Cannot open the Files window: {e}").into());
            return;
        }
    };
    if created {
        crate::sound::wire(app, &own.global::<crate::UiSound>());
        wire(app, ui, &own.global::<FilesState>());
        wire_window(app, ui, own);
        ui.viewers.attach(own.window());
        let weak = own.as_weak();
        ui.viewers.listen(move || {
            if let Some(own) = weak.upgrade() {
                own.window().request_redraw();
            }
        });
    }
    // A borrowed GL texture is valid only in the old window.
    ui.state().set_player_frame(slint::Image::default());
    ui.state().set_player_has_frame(false);
    pages::copy_files_state(&ui.host.main_state(), &own.global::<FilesState>());
    ui.host.set_detached(true);
    ui.move_player(app);
    pages::hide(app, crate::PageId::Files);
    pages::focus(own);
}

/// Put the detached Files window back into the main window.
fn attach(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let Some(own) = ui.host.window() else {
        return;
    };
    // A borrowed GL texture is valid only in the old window.
    ui.state().set_player_frame(slint::Image::default());
    ui.state().set_player_has_frame(false);
    pages::copy_files_state(&own.global::<FilesState>(), &ui.host.main_state());
    ui.host.set_detached(false);
    ui.move_player(app);
    let _ = own.hide();
    pages::show(app, crate::PageId::Files);
}

/// The library changed in the core.
pub fn on_changed(app: &Rc<FilesPresenter>) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        ui.reload(app);
    }
}

/// Connection, channels or server changed.
pub fn on_snapshot(app: &Rc<FilesPresenter>, snap: &ClientSnapshot) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        ui.apply_snapshot(app, snap);
    }
}

pub fn close(app: &FilesPresenter) {
    let ui = app.model.borrow_mut().take();
    if let Some(ui) = ui {
        ui.local.borrow_mut().generation += 1;
        ui.local.borrow_mut().requests.clear();
        transfers::reset(&ui);
        player::close_all(app, &ui);
        if let Some(own) = ui.host.window() {
            let _ = own.hide();
        }
    }
    pages::hide(app, crate::PageId::Files);
}

impl FilesUi {
    fn viewers(&self, app: &FilesPresenter) -> Rc<crate::video::Viewers> {
        if self.host.window().is_some() {
            self.viewers.clone()
        } else {
            app.main_viewers()
        }
    }

    fn move_player(&self, app: &FilesPresenter) {
        if let Some(pump) = self.local.borrow_mut().viewer.pump.as_mut() {
            pump.move_to(self.viewers(app));
        }
    }

    fn state(&self) -> FilesState<'_> {
        self.host.state::<FilesState>()
    }

    /// Bring Files up where it lives: its own window, or the main window's page.
    fn show(&self, app: &Rc<FilesPresenter>) {
        match self.host.window() {
            Some(own) => pages::focus(own),
            None => pages::show(app, crate::PageId::Files),
        }
    }

    fn apply_snapshot(self: &Rc<Self>, app: &Rc<FilesPresenter>, snap: &ClientSnapshot) {
        let connected = crate::view::is_connected(snap);
        let (changed, folders_changed) = {
            let mut l = self.local.borrow_mut();
            let channels: Vec<_> = snap
                .channels
                .iter()
                .map(|c| (c.id, c.name.clone()))
                .collect();
            let folders_changed = l.channels != channels;
            l.channels = channels;
            l.default_channel = snap
                .channels
                .iter()
                .find(|c| c.is_default)
                .or_else(|| snap.channels.first())
                .map(|c| c.id);
            let server = crate::thumb_cache::server_key(snap);
            let changed =
                l.connected != connected || l.session != snap.session_id || l.server != server;
            l.server = server;
            l.connected = connected;
            l.session = snap.session_id;
            if changed {
                l.generation += 1;
                l.requests.clear();
                l.thumbs = Thumbs::default();
                l.selected.clear();
                l.accessed.clear();
                l.remove.clear();
                l.rename = None;
                l.history = browser::History::default();
                l.view = None;
                l.load_error = None;
            }
            (changed, folders_changed)
        };
        let fs = self.state();
        fs.set_subtitle(snap.server_name.clone().unwrap_or_default().into());
        let voice_channel_name = snap
            .current_channel_id
            .and_then(|cid| snap.channels.iter().find(|c| c.id == cid))
            .map(|c| c.name.clone())
            .unwrap_or_default();
        fs.set_can_play_for_everyone(connected && snap.current_channel_id.is_some());
        fs.set_voice_channel_name(voice_channel_name.into());
        actions::sync_speed_limits(
            self,
            snap.settings.upload_speed_limit_kib_s,
            snap.settings.download_speed_limit_kib_s,
        );
        if !connected {
            player::close_all(app, self);
        }
        if changed {
            transfers::reset(self);
            fs.set_rename_open(false);
            fs.set_confirm_open(false);
            fs.set_folder(-1);
            self.render();
            self.reload(app);
        } else if folders_changed {
            self.render();
        } else {
            fs.set_upload_target(
                self.upload_target(app)
                    .map(|(_, n)| n)
                    .unwrap_or_default()
                    .into(),
            );
        }
    }

    /// Read the library from the core (coalescing bursts of changes).
    fn reload(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        {
            let mut l = self.local.borrow_mut();
            if !l.connected {
                drop(l);
                self.render();
                return;
            }
            if l.loading {
                l.reload_again = true;
                return;
            }
            l.loading = true;
        }
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        let generation = self.local.borrow().generation;
        app.spawn(async move { ctrl.shared_files().await }, move |app, res| {
            let again = {
                let mut l = me.local.borrow_mut();
                l.loading = false;
                if generation == l.generation {
                    match res {
                        Ok(view) => {
                            l.view = Some(view);
                            l.load_error = None;
                        }
                        Err(e) => l.load_error = Some(e.to_string()),
                    }
                }
                std::mem::take(&mut l.reload_again)
            };
            me.render();
            if again {
                me.reload(app);
            }
        });
    }

    fn filters(&self) -> view::Filters {
        let fs = self.state();
        view::Filters {
            mine: fs.get_mine(),
            recent: fs.get_recent(),
            accessed: fs
                .get_accessed()
                .then(|| self.local.borrow().accessed.clone()),
            category: fs.get_category(),
            folder: fs.get_folder(),
            query: fs.get_query().to_string(),
            sort: usize::try_from(fs.get_sort_index()).unwrap_or(0),
            show_bots: fs.get_show_bots(),
            library_only: fs.get_library_only(),
        }
    }

    fn channel_name(&self, id: u16) -> String {
        self.local
            .borrow()
            .channels
            .iter()
            .find(|(c, _)| *c == id)
            .map_or_else(|| format!("channel {id}"), |(_, n)| n.clone())
    }

    /// Where uploads go: the chosen folder, else the main window's channel, else the default.
    fn upload_target(&self, app: &FilesPresenter) -> Option<(u16, String)> {
        let l = self.local.borrow();
        let exists = |id: i32| {
            u16::try_from(id)
                .ok()
                .and_then(|id| l.channels.iter().find(|(c, _)| *c == id).cloned())
        };
        let folder = self.state().get_folder();
        if folder >= 0 {
            return exists(folder);
        }
        exists(app.store().get_selected_channel())
            .or_else(|| l.default_channel.and_then(|id| exists(i32::from(id))))
    }

    fn render_status(&self) -> bool {
        let fs = self.state();
        let l = self.local.borrow();
        let (status, text) = if !l.connected {
            (4, "Connect to a server to see its files.".to_string())
        } else if let Some(err) = &l.load_error {
            (3, format!("Could not load the files: {err}"))
        } else {
            match l.view.as_ref().map(|v| &v.status) {
                None | Some(SharedFilesStatus::Loading) => (0, "Loading files...".to_string()),
                Some(SharedFilesStatus::Ready) => (1, String::new()),

                Some(SharedFilesStatus::Failed(reason)) => {
                    (3, format!("The file list stopped updating: {reason}"))
                }
            }
        };
        fs.set_status(status);
        fs.set_status_text(text.into());
        status == 1
    }

    fn render(&self) {
        let ready = self.render_status();
        let fs = self.state();
        let target = self
            .app
            .upgrade()
            .and_then(|app| self.upload_target(&app))
            .map(|(_, n)| n)
            .unwrap_or_default();
        fs.set_upload_target(target.into());
        if !ready {
            fs.set_shown(0);
            self.list.set_vec(Vec::new());
            self.rows.set_vec(Vec::new());
            fs.set_summary(SharedString::new());
            self.local.borrow_mut().shown.clear();
            self.reconcile();
            self.render_details();
            return;
        }
        let filters = self.filters();
        self.local.borrow_mut().history.visit(filters.clone());
        let name_of = |id: u16| self.channel_name(id);
        let (tiles, shown, summary, empty, categories, folders) = {
            let l = self.local.borrow();
            let files: &[SharedFileView] = l.view.as_ref().map_or(&[], |v| &v.files);
            let visible = view::visible(files, &filters, &name_of);
            let tiles: Vec<FileTile> = visible.iter().map(|f| self.tile(f, &l.thumbs)).collect();
            let shown: Vec<String> = visible.iter().map(|f| f.media_id.clone()).collect();
            let bytes: u64 = visible.iter().map(|f| f.byte_len).sum();
            let summary = format!(
                "{} of {} file{} · {}",
                visible.len(),
                files.len(),
                if files.len() == 1 { "" } else { "s" },
                format_bytes(bytes)
            );
            let empty = if files.is_empty() {
                "Nothing has been shared yet. Upload files, drop them here, or attach them in chat."
            } else {
                "No files match these filters."
            };
            let (cats, by_folder, all) = view::counts(files, &filters, &name_of);
            let categories: Vec<FileNavItem> = cats
                .iter()
                .zip(view::CATEGORIES)
                .map(|((id, n), (_, label))| FileNavItem {
                    id: *id,
                    label: label.into(),
                    count: i32::try_from(*n).unwrap_or(i32::MAX),
                })
                .collect();
            let mut folders = vec![FileNavItem {
                id: -1,
                label: "All folders".into(),
                count: i32::try_from(all).unwrap_or(i32::MAX),
            }];
            folders.extend(l.channels.iter().map(|(id, name)| FileNavItem {
                id: i32::from(*id),
                label: format!("#{name}").into(),
                count: i32::try_from(by_folder.get(id).copied().unwrap_or(0)).unwrap_or(i32::MAX),
            }));
            (tiles, shown, summary, empty, categories, folders)
        };
        fs.set_categories(ModelRc::new(VecModel::from(categories)));
        fs.set_folders(ModelRc::new(VecModel::from(folders)));
        fs.set_shown(i32::try_from(tiles.len()).unwrap_or(i32::MAX));
        fs.set_summary(summary.into());
        fs.set_empty_text(empty.into());
        let columns = self.local.borrow().columns.max(1);
        let rows: Vec<FileRow> = tiles
            .chunks(columns)
            .map(|chunk| FileRow {
                tiles: ModelRc::new(VecModel::from(chunk.to_vec())),
            })
            .collect();
        self.local.borrow_mut().shown = shown;
        self.reconcile();
        browser::sync_models(self, tiles, rows);
        self.render_details();
        player::refresh_nav(self);
    }

    fn tile(&self, f: &SharedFileView, thumbs: &Thumbs) -> FileTile {
        let kind = view::kind_of(&f.mime_type, &f.filename);
        let thumb = thumbs.get(&f.media_id);
        FileTile {
            selected: self.local.borrow().selected.contains(&f.media_id),
            duration: f
                .details
                .duration_ms
                .map(|d| format!("{}:{:02}", d / 60000, d / 1000 % 60))
                .unwrap_or_default()
                .into(),
            resolution: f
                .details
                .dimensions
                .map(|(w, h)| format!("{w}×{h}"))
                .unwrap_or_default()
                .into(),
            modified: f
                .details
                .modified_ms
                .map(format_time)
                .unwrap_or_default()
                .into(),
            id: f.media_id.clone().into(),
            name: f.filename.clone().into(),
            detail: format!(
                "{}{}{} · {}",
                format_bytes(f.byte_len),
                f.details
                    .dimensions
                    .map(|(w, h)| format!(" · {w}×{h}"))
                    .unwrap_or_default(),
                f.details
                    .duration_ms
                    .map(|d| format!(" · {}:{:02}", d / 60000, d / 1000 % 60))
                    .unwrap_or_default(),
                f.uploader_nickname
            )
            .into(),
            kind,
            type_label: view::type_label(kind, &f.filename).into(),
            size: format_bytes(f.byte_len).into(),
            uploader: if f.uploader_is_bot {
                format!("{} (bot)", f.uploader_nickname)
            } else {
                f.uploader_nickname.clone()
            }
            .into(),
            channel: self.channel_name(f.channel_id).into(),
            date: format_time(f.created_at_unix_ms).into(),
            has_thumb: thumb.is_some(),
            thumb: thumb.unwrap_or_default(),
            in_library: f.in_library,
            in_chat: f.message_id.is_some(),
        }
    }

    /// The selected file, if it is still listed.
    fn selected(&self) -> Option<SharedFileView> {
        let id = self.state().get_selected_id();
        if id.is_empty() {
            return None;
        }
        self.local
            .borrow()
            .view
            .as_ref()
            .and_then(|v| v.files.iter().find(|f| f.media_id == id.as_str()).cloned())
    }

    fn render_details(&self) {
        let fs = self.state();
        let Some(file) = self.selected() else {
            fs.set_has_selection(false);
            fs.set_sel_has_preview(false);
            fs.set_sel_preview(slint::Image::default());
            if !fs.get_selected_id().is_empty() {
                fs.set_selected_id(SharedString::new());
            }
            return;
        };
        let tile = self.tile(&file, &self.local.borrow().thumbs);
        fs.set_sel_has_preview(tile.has_thumb);
        fs.set_sel_preview(tile.thumb.clone());
        fs.set_sel(tile);
        fs.set_sel_where(view::where_text(&file).into());
        fs.set_sel_can_manage(file.can_manage);
        fs.set_sel_can_publish(!file.in_library && file.can_manage);
        fs.set_has_selection(true);
    }

    fn file(&self, id: &str) -> Option<SharedFileView> {
        self.local
            .borrow()
            .view
            .as_ref()
            .and_then(|v| v.files.iter().find(|f| f.media_id == id).cloned())
    }
}
