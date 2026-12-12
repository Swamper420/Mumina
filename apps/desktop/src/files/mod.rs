//! Files (a page of the main window, or its own window once detached): browse the Shared Files library (library uploads and chat attachments), with
//! thumbnails, filters and per-file actions. All library logic lives in the core
//! (`ClientController::shared_files` and friends); this maps it onto `FilesState`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{
    ClientSnapshot, SharedFileView, SharedFilesStatus, SharedFilesView, TransferControl,
};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::app::App;
use crate::chat::{attachment_kind, format_bytes, format_time};
use crate::pages::{self, Host};
use crate::{FileNavItem, FileRow, FileTile, FilesState, FilesWindow};
use crate::{pixels, thumbs::Thumbs};

mod actions;
mod player;
mod view;

// Decode at twice the tile size for HiDPI rendering.
const THUMB_W: u32 = 272;
const THUMB_H: u32 = 208;

pub struct FilesUi {
    host: Host<FilesWindow>,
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
    uploads: VecDeque<PathBuf>,
    upload_done: usize,
    upload_dedup: usize,
    upload_total: usize,
    upload_failed: usize,
    transfer_control: Option<Arc<TransferControl>>,
    viewer: player::ViewerState,
}

pub fn install(app: &Rc<App>) {
    let a = Rc::clone(app);
    app.store().on_open_files(move || open(&a));
}

/// Show Files (a page of the main window unless it was detached) and load the list.
pub fn open(app: &Rc<App>) {
    let existing = app.files.borrow().clone();
    if let Some(ui) = existing {
        ui.show(app);
        ui.reload(app);
        return;
    }
    let ui = Rc::new(FilesUi {
        host: Host::new(&app.ui),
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
    *app.files.borrow_mut() = Some(Rc::clone(&ui));
    if let Some(snap) = app.snapshot() {
        ui.apply_snapshot(app, &snap);
    }
    ui.show(app);
    ui.reload(app);
}

/// Leave the Files page. Transfers keep going (their progress shows when Files opens again);
/// media players stop.
pub fn back(app: &Rc<App>) {
    let ui = app.files.borrow().clone();
    if let Some(ui) = ui {
        player::close_all(app, &ui);
    }
    pages::hide(app, pages::FILES);
}

/// A file dropped on the main window while the Files page shows: upload it to the library.
/// Files dropped over Wayland on surface `surface`: upload them when it is the detached Files
/// window. Returns whether they were taken.
#[cfg(target_os = "linux")]
pub fn drop_on_surface(app: &Rc<App>, surface: usize, paths: &[PathBuf]) -> bool {
    use slint::winit_030::WinitWindowAccessor as _;
    let Some(ui) = app.files.borrow().clone() else {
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
    actions::queue_uploads(app, &ui, paths.to_vec());
    true
}

pub fn drop_on_page(app: &Rc<App>, path: PathBuf) {
    let ui = app.files.borrow().clone();
    if let Some(ui) = ui {
        actions::queue_uploads(app, &ui, vec![path]);
    }
}

/// Move Files into its own window.
fn detach(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let (own, created) = match ui.host.own_or_create(FilesWindow::new) {
        Ok(own) => own,
        Err(e) => {
            ui.state()
                .set_error(format!("Cannot open the Files window: {e}").into());
            return;
        }
    };
    if created {
        wire(app, ui, &own.global::<FilesState>());
        wire_window(app, ui, own);
    }
    pages::copy_files_state(&ui.host.main_state(), &own.global::<FilesState>());
    ui.host.set_detached(true);
    pages::hide(app, pages::FILES);
    pages::focus(own);
}

/// Put the detached Files window back into the main window.
fn attach(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let Some(own) = ui.host.window() else {
        return;
    };
    pages::copy_files_state(&own.global::<FilesState>(), &ui.host.main_state());
    let _ = own.hide();
    ui.host.set_detached(false);
    pages::show(app, pages::FILES);
}

/// The library changed in the core.
pub fn on_changed(app: &Rc<App>) {
    let ui = app.files.borrow().clone();
    if let Some(ui) = ui {
        ui.reload(app);
    }
}

/// Connection, channels or server changed.
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot) {
    let ui = app.files.borrow().clone();
    if let Some(ui) = ui {
        ui.apply_snapshot(app, snap);
    }
}

pub fn close(app: &App) {
    let ui = app.files.borrow_mut().take();
    if let Some(ui) = ui {
        actions::cancel_transfer(&ui);
        player::close_all(app, &ui);
        if let Some(own) = ui.host.window() {
            let _ = own.hide();
        }
    }
    pages::hide(app, pages::FILES);
}

/// Connect the callbacks of one window's copy of `FilesState`.
fn wire(app: &Rc<App>, ui: &Rc<FilesUi>, fs: &FilesState<'_>) {
    macro_rules! on {
        ($setter:ident, |$ui:ident, $app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = Rc::downgrade(ui);
            let a = Rc::downgrade(app);
            fs.$setter(move |$($arg),*| {
                if let (Some($ui), Some($app)) = (w.upgrade(), a.upgrade()) {
                    $body;
                }
            });
        }};
    }
    on!(on_filters_changed, |ui, app| {
        let _ = &app;
        ui.render();
    });
    on!(on_sort_by_column, |ui, app, col| {
        let _ = &app;
        let fs = ui.state();
        let cur = fs.get_sort_index();
        let next = match col {
            // Name: A-Z (2) <-> Z-A (3)
            0 => {
                if cur == 2 {
                    3
                } else {
                    2
                }
            }
            // Size: Largest (4) <-> Smallest (5)
            1 => {
                if cur == 4 {
                    5
                } else {
                    4
                }
            }
            // Date: Newest (0) <-> Oldest (1)
            _ => {
                if cur == 0 {
                    1
                } else {
                    0
                }
            }
        };
        fs.set_sort_index(next);
        ui.render();
    });
    on!(on_columns_changed, |ui, app, n| {
        let _ = &app;
        let n = usize::try_from(n).unwrap_or(1).max(1);
        if ui.local.borrow().columns != n {
            ui.local.borrow_mut().columns = n;
            ui.render();
        }
    });
    on!(on_select, |ui, app, id| {
        ui.state().set_selected_id(id.clone());
        ui.render_details();
        ui.want_thumb(&app, &id);
    });
    on!(on_want_thumb, |ui, app, id| ui.want_thumb(&app, &id));
    on!(on_open, |ui, app, id| actions::open(&app, &ui, &id));
    on!(on_upload, |ui, app| actions::pick_uploads(&app, &ui));
    on!(on_save_file, |ui, app, id| actions::save_by_id(
        &app, &ui, &id
    ));
    on!(on_go_to_message, |ui, app, id| actions::go_to_message(
        &app, &ui, &id
    ));
    on!(on_play_for_everyone, |ui, app, id| {
        actions::play_for_everyone(&app, &ui, &id)
    });
    on!(on_toggle_pause_transfer, |ui, app| {
        let _ = &app;
        actions::toggle_pause_transfer(&ui);
    });
    on!(on_cancel_transfer, |ui, app| {
        let _ = &app;
        actions::cancel_transfer(&ui);
    });
    on!(on_apply_speed_limits, |ui, app| {
        actions::apply_speed_limits(&app, &ui);
    });
    on!(on_viewer_close, |ui, app| {
        let _ = &app;
        player::close_image(&ui);
    });
    on!(on_viewer_step, |ui, app, delta| player::step_image(
        &app, &ui, delta
    ));
    on!(on_player_play_pause, |ui, app| player::play_pause(
        &app, &ui
    ));
    on!(on_player_seek, |ui, app, ms| player::seek(&app, &ui, ms));
    on!(on_player_seek_relative, |ui, app, delta| {
        player::seek_relative(&app, &ui, delta)
    });
    on!(on_player_set_volume, |ui, app, v| player::set_volume(
        &app, &ui, v
    ));
    on!(on_player_step, |ui, app, delta| player::step_media(
        &app, &ui, delta
    ));
    on!(on_player_close, |ui, app| player::close_media(&app, &ui));
    on!(on_post, |ui, app| actions::post(&app, &ui));
    on!(on_publish, |ui, app| actions::publish(&app, &ui));
    on!(on_rename_start, |ui, app| {
        let _ = &app;
        actions::rename_start(&ui);
    });
    on!(on_rename_commit, |ui, app| actions::rename_commit(
        &app, &ui
    ));
    on!(on_remove_ask, |ui, app| {
        let _ = &app;
        actions::remove_ask(&ui);
    });
    on!(on_remove_confirm, |ui, app| actions::remove_confirm(
        &app, &ui
    ));
    on!(on_refresh, |ui, app| actions::refresh(&app, &ui));
    on!(on_close_window, |ui, app| {
        let _ = &ui;
        close(&app);
    });
    on!(on_back, |ui, app| {
        let _ = &ui;
        back(&app);
    });
    on!(on_detach, |ui, app| detach(&app, &ui));
    on!(on_attach, |ui, app| attach(&app, &ui));
    on!(on_drag_window, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::start_move(own);
        }
    });
    on!(on_start_resize, |ui, app, dir| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::start_resize(own, dir);
        }
    });
    on!(on_minimize, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::minimize(own);
        }
    });
    on!(on_toggle_maximize, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            let next = crate::window::toggle_maximize(own);
            ui.state().set_maximized(next);
        }
    });
}

/// Native window events of the Files window once detached.
fn wire_window(app: &Rc<App>, ui: &Rc<FilesUi>, own: &FilesWindow) {
    let w = Rc::downgrade(ui);
    let a = Rc::downgrade(app);
    own.window().on_winit_window_event(move |window, event| {
        if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
            let fs = ui.state();
            match event {
                WindowEvent::Focused(focused) => fs.set_focused(*focused),
                WindowEvent::Resized(_) => fs.set_maximized(window.is_maximized()),
                WindowEvent::DroppedFile(path) => {
                    actions::queue_uploads(&app, &ui, vec![path.clone()]);
                }
                _ => {}
            }
        }
        EventResult::Propagate
    });
    let a = Rc::downgrade(app);
    own.window().on_close_requested(move || {
        if let Some(app) = a.upgrade() {
            close(&app);
        }
        slint::CloseRequestResponse::HideWindow
    });
}

impl FilesUi {
    fn state(&self) -> FilesState<'_> {
        self.host.state::<FilesState>()
    }

    /// Bring Files up where it lives: its own window, or the main window's page.
    fn show(&self, app: &Rc<App>) {
        match self.host.window() {
            Some(own) => pages::focus(own),
            None => pages::show(app, pages::FILES),
        }
    }

    fn apply_snapshot(self: &Rc<Self>, app: &Rc<App>, snap: &ClientSnapshot) {
        let connected = crate::view::is_connected(snap);
        let changed = {
            let mut l = self.local.borrow_mut();
            l.channels = snap
                .channels
                .iter()
                .map(|c| (c.id, c.name.clone()))
                .collect();
            l.default_channel = snap
                .channels
                .iter()
                .find(|c| c.is_default)
                .or_else(|| snap.channels.first())
                .map(|c| c.id);
            let changed = l.connected != connected || l.session != snap.session_id;
            l.connected = connected;
            l.session = snap.session_id;
            if changed {
                l.view = None;
                l.load_error = None;
            }
            changed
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
            self.reload(app);
        } else {
            self.render();
        }
    }

    /// Read the library from the core (coalescing bursts of changes).
    fn reload(self: &Rc<Self>, app: &Rc<App>) {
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
        app.spawn(async move { ctrl.shared_files().await }, move |app, res| {
            let again = {
                let mut l = me.local.borrow_mut();
                l.loading = false;
                match res {
                    Ok(view) => {
                        l.view = Some(view);
                        l.load_error = None;
                    }
                    Err(e) => l.load_error = Some(e.to_string()),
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
    fn upload_target(&self, app: &App) -> Option<(u16, String)> {
        let l = self.local.borrow();
        let exists = |id: i32| {
            u16::try_from(id)
                .ok()
                .and_then(|id| l.channels.iter().find(|(c, _)| *c == id).cloned())
        };
        exists(self.state().get_folder())
            .or_else(|| exists(app.store().get_selected_channel()))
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
                Some(SharedFilesStatus::Unsupported) => (
                    2,
                    "This server does not have the Files library yet. Ask its admin to update \
                     mumina-server; chat attachments still work."
                        .to_string(),
                ),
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
        let target = self.upload_target_name();
        fs.set_upload_target(target.into());
        if !ready {
            fs.set_shown(0);
            self.list.set_vec(Vec::new());
            self.rows.set_vec(Vec::new());
            fs.set_summary(SharedString::new());
            self.local.borrow_mut().shown.clear();
            self.render_details();
            return;
        }
        let filters = self.filters();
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
        replace_if_changed(&self.list, tiles);
        self.rows.set_vec(rows);
        self.render_details();
        player::refresh_nav(self);
    }

    fn upload_target_name(&self) -> String {
        let fs = self.state();
        let l = self.local.borrow();
        let folder = u16::try_from(fs.get_folder()).ok();
        folder
            .and_then(|id| l.channels.iter().find(|(c, _)| *c == id))
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    }

    fn tile(&self, f: &SharedFileView, thumbs: &Thumbs) -> FileTile {
        let kind = view::kind_of(&f.mime_type, &f.filename);
        let thumb = thumbs.get(&f.media_id);
        FileTile {
            id: f.media_id.clone().into(),
            name: f.filename.clone().into(),
            detail: format!("{} · {}", format_bytes(f.byte_len), f.uploader_nickname).into(),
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

    fn want_thumb(self: &Rc<Self>, app: &Rc<App>, id: &str) {
        let Some(file) = self.file(id) else { return };
        let video = view::kind_of(&file.mime_type, &file.filename) == view::VIDEO;
        if video || attachment_kind(&file.mime_type, file.byte_len) == 1 {
            self.local.borrow_mut().thumbs.want(id);
            self.pump_thumbs(app);
        }
    }

    fn pump_thumbs(self: &Rc<Self>, app: &Rc<App>) {
        loop {
            let Some(id) = self.local.borrow_mut().thumbs.next() else {
                return;
            };
            let Some(file) = self.file(&id) else {
                self.local.borrow_mut().thumbs.done(&id, None);
                continue;
            };
            let video = view::kind_of(&file.mime_type, &file.filename) == view::VIDEO;
            let ctrl = app.ctrl();
            let me = Rc::clone(self);
            let media_id = id.clone();
            app.spawn(
                async move {
                    if video {
                        return pixels::download_video_thumb(&ctrl, &media_id, THUMB_W, THUMB_H)
                            .await;
                    }
                    let media = ctrl
                        .download_media_bytes(&media_id)
                        .await
                        .map_err(|e| e.to_string())?;
                    tokio::task::spawn_blocking(move || {
                        pixels::decode_image(&media.bytes, THUMB_W, THUMB_H)
                    })
                    .await
                    .map_err(|e| e.to_string())?
                },
                move |app, res| {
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
    fn update_tile(&self, id: &str) {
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

/// Replace the list only when it changed, so an unrelated update keeps its scroll position.
fn replace_if_changed(model: &VecModel<FileTile>, tiles: Vec<FileTile>) {
    let same = model.row_count() == tiles.len()
        && tiles
            .iter()
            .enumerate()
            .all(|(i, t)| model.row_data(i).is_some_and(|old| old == *t));
    if !same {
        model.set_vec(tiles);
    }
}
