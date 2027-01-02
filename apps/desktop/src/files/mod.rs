//! Files (a page of the main window, or its own window once detached): the Shared Files library as
//! a file manager. Channels are the top folders; what was only posted in chat has a folder of its
//! own in each. All library logic lives in the core (`ClientController::shared_files` and friends);
//! this maps it onto `FilesState`.

use std::cell::RefCell;
use std::collections::HashSet;
#[cfg(not(target_os = "android"))]
use std::path::PathBuf;
use std::rc::Rc;

use mumina_client_core::{ClientSnapshot, SharedFileView, SharedFilesView};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::FilesPresenter;
use crate::pages::{self, Host};
use crate::thumbs::Thumbs;
use crate::{FileTile, FileTreeRow, FilesMenu, FilesPrompt, FilesState, FilesWindow};

mod actions;
mod browser;
mod cache;
mod folders;
mod moving;
mod player;
mod preferences;
mod render;
#[cfg(test)]
pub mod testing;
mod transfers;
mod tree;
mod view;
mod window;
use tree::{Place, Tree};
use window::{wire, wire_window};

// Decode at twice the tile size for HiDPI rendering.
const THUMB_W: u32 = 272;
const THUMB_H: u32 = 208;

pub struct FilesUi {
    host: Host<FilesWindow>,
    viewers: Rc<crate::video::Viewers>,
    app: std::rc::Weak<FilesPresenter>,
    local: RefCell<Local>,
    items: Rc<VecModel<FileTile>>,
    tree: Rc<VecModel<FileTreeRow>>,
}

#[derive(Default)]
struct Local {
    /// Last library state read from the core (`None` before the first read).
    view: Option<SharedFilesView>,
    /// Why the last read failed (not connected, ...).
    load_error: Option<String>,
    connected: bool,
    /// Our role: what we may do with files follows from it.
    admin: bool,
    session: Option<u16>,
    channels: Vec<(u16, String)>,
    default_channel: Option<u16>,
    /// Media ids and folder keys on screen, in display order: folders first.
    shown: Vec<String>,
    thumbs: Thumbs,
    loading: bool,
    reload_again: bool,
    queue: transfers::Queue,
    generation: u64,
    server: String,
    selected: HashSet<String>,
    anchor: String,
    /// What the open menu is about, unless that is the selection.
    menu_place: Option<Place>,
    /// Select this and scroll to it once it is listed.
    select_next: Option<String>,
    /// The way to the open folder: where to go when it is deleted.
    path: Vec<Place>,
    /// Folders folded out in the side bar.
    expanded: HashSet<Place>,
    prompt: Option<folders::Prompt>,
    remove: folders::Removal,
    moving: moving::Moving,
    history: browser::History,
    /// Files opened or downloaded in this session, the last one first.
    opened: Vec<String>,
    prefs: preferences::Storage,
    requests: std::collections::HashMap<String, (u64, tokio::sync::oneshot::Sender<()>)>,
    next_request: u64,
    /// First item on screen, and how many.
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
    let ui = create(app);
    preferences::load(app, &ui);
    if let Some(snap) = app.snapshot() {
        ui.apply_snapshot(app, &snap);
    }
    ui.show(app);
    ui.reload(app);
}

fn create(app: &Rc<FilesPresenter>) -> Rc<FilesUi> {
    let ui = Rc::new(FilesUi {
        host: Host::new(&app.ui),
        viewers: crate::video::Viewers::new(app.ctrl.video_hub(), app.rt.clone()),
        app: Rc::downgrade(app),
        local: RefCell::default(),
        items: Rc::new(VecModel::default()),
        tree: Rc::new(VecModel::default()),
    });
    {
        let fs = ui.state();
        fs.set_items(ModelRc::from(Rc::clone(&ui.items)));
        fs.set_tree(ModelRc::from(Rc::clone(&ui.tree)));
        let sorts: Vec<SharedString> = view::SORT_OPTIONS.iter().map(|s| (*s).into()).collect();
        fs.set_sort_options(ModelRc::new(VecModel::from(sorts)));
    }
    wire(app, &ui, &ui.host.main_state());
    *app.model.borrow_mut() = Some(Rc::clone(&ui));
    ui
}

/// Leave the Files page. Transfers keep going (their progress shows when Files opens again);
/// media players stop.
pub fn back(app: &Rc<FilesPresenter>) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        player::close_all(app, &ui);
        ui.viewport(app, 0, 0);
        ui.forget_past();
    }
    pages::left(app, crate::PageId::Files);
    pages::hide(app, crate::PageId::Files);
}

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

/// Files and folders dropped on the main window while the Files page shows: upload them to the
/// open folder.
#[cfg(not(target_os = "android"))]
pub fn drop_on_page(app: &Rc<FilesPresenter>, paths: Vec<PathBuf>) {
    let ui = app.model.borrow().clone();
    if let Some(ui) = ui {
        transfers::queue_uploads(app, &ui, paths);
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
        let (changed, folders_changed, role_changed) = {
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
            let role_changed = l.admin != snap.is_admin();
            l.admin = snap.is_admin();
            l.connected = connected;
            l.session = snap.session_id;
            if changed {
                l.generation += 1;
                l.requests.clear();
                l.thumbs = Thumbs::default();
                l.selected.clear();
                l.opened.clear();
                l.expanded.clear();
                l.path.clear();
                l.menu_place = None;
                l.select_next = None;
                l.remove = folders::Removal::default();
                l.moving = moving::Moving::default();
                l.prompt = None;
                l.history = browser::History::default();
                l.view = None;
                l.load_error = None;
            }
            (changed, folders_changed, role_changed)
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
            fs.set_menu(FilesMenu::None);
            fs.set_prompt(FilesPrompt::None);
            fs.set_confirm_open(false);
            fs.set_move_open(false);
            fs.set_drag_active(false);
            fs.set_details_page(false);
            fs.set_can_undo(false);
            fs.set_notice(SharedString::new());
            fs.set_error(SharedString::new());
            fs.set_place(Place::All.key().into());
            fs.set_query(SharedString::new());
            fs.set_category(0);
            self.render();
            self.reload(app);
        } else if folders_changed || role_changed {
            self.render();
            if role_changed {
                self.reload(app);
            }
        } else {
            self.show_upload_target();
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

    fn channel_name(&self, id: u16) -> String {
        self.with_tree(|tree, _| tree.name(Place::Channel(id)))
    }

    /// Run `f` with the folders as they are now.
    fn with_tree<R>(&self, f: impl FnOnce(&Tree<'_>, &Local) -> R) -> R {
        let bots = self.state().get_show_bots();
        let l = self.local.borrow();
        let tree = Tree::new(&l.channels, l.view.as_ref(), |f| render::shows(f, bots));
        f(&tree, &l)
    }

    /// The open folder.
    fn place(&self) -> Place {
        Place::parse(&self.state().get_place()).unwrap_or_default()
    }

    fn file(&self, id: &str) -> Option<SharedFileView> {
        self.local
            .borrow()
            .view
            .as_ref()
            .and_then(|v| v.files.iter().find(|f| f.media_id == id).cloned())
    }
}
