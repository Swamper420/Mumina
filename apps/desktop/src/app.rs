//! Shared bridge state and the controller event pump.
//!
//! Everything here lives on the Slint UI thread (`Rc`/`RefCell`). Controller calls run on the
//! tokio runtime via [`MainPresenter::spawn`], whose completion closure runs back on the UI thread.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{ClientController, ClientSnapshot, ControllerEvent, VoiceTelemetry};
use slint::ComponentHandle;
use tokio::sync::broadcast::error::RecvError;

use crate::logging::LogReload;
use crate::{AppWindow, Store};

/// UI-thread state that is not part of the Slint view model.
#[derive(Default)]
pub struct UiState {
    pub snap: Option<Rc<ClientSnapshot>>,
    pub telemetry: Option<VoiceTelemetry>,
    pub speaking: BTreeSet<u16>,
    pub connect: crate::connect::ConnectUi,
    pub media: crate::media::MediaUi,
    pub video: crate::video::VideoUi,
    pub keys: crate::window::KeyState,
    pub clipboard: crate::clipboard::ClipboardUi,
    pub notify: crate::notify::NotifyUi,
    pub update: crate::updater::UpdaterUi,
}

/// Services shared by presenters. The weak route is private to this module so
/// callbacks can request a specific action without borrowing another view's state.
pub struct UiContext {
    pub ui: AppWindow,
    pub rt: tokio::runtime::Handle,
    pub ctrl: Arc<ClientController>,
    main: std::rc::Weak<MainPresenter>,
}

impl UiContext {
    fn spawn<T: Send + 'static>(
        &self,
        fut: impl Future<Output = T> + Send + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        let task = self.rt.spawn(fut);
        let spawned = slint::spawn_local(async move {
            match task.await {
                Ok(value) => done(value),
                Err(e) => tracing::warn!("background task failed: {e}"),
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("could not schedule UI completion: {e}");
        }
    }

    pub fn main_viewers(&self) -> Rc<crate::video::Viewers> {
        self.main
            .upgrade()
            .expect("main presenter alive")
            .model
            .viewers
            .clone()
    }

    pub fn ctrl(&self) -> Arc<ClientController> {
        Arc::clone(&self.ctrl)
    }

    pub fn store(&self) -> Store<'_> {
        self.ui.global::<Store>()
    }

    pub fn error(&self, msg: impl Into<String>) {
        let msg = msg.into();
        tracing::debug!("UI error: {msg}");
        self.sound(mumina_client_core::SoundCue::Fail);
        self.store().set_error_text(msg.into());
    }

    pub fn notice(&self, msg: impl Into<String>) {
        self.store().set_notice_text(msg.into().into());
    }

    pub fn sound(&self, cue: mumina_client_core::SoundCue) {
        self.ctrl.play_cue_now(cue);
    }

    pub fn current(&self) -> Option<Rc<ClientSnapshot>> {
        self.main.upgrade()?.model.st.borrow().snap.clone()
    }

    pub fn snapshot(&self) -> Option<ClientSnapshot> {
        self.current().as_deref().cloned()
    }

    pub fn apply_snapshot(&self, snap: ClientSnapshot) {
        if let Some(main) = self.main.upgrade() {
            crate::view::apply_snapshot(&main, snap);
        }
    }
}

/// A task completion receives only the presenter that started it.
pub struct Presenter<M> {
    context: Rc<UiContext>,
    pub model: M,
}

impl<M> std::ops::Deref for Presenter<M> {
    type Target = UiContext;

    fn deref(&self) -> &UiContext {
        &self.context
    }
}

impl<M: 'static> Presenter<M> {
    fn bind(context: &Rc<UiContext>, model: M) -> Rc<Self> {
        Rc::new(Self {
            context: Rc::clone(context),
            model,
        })
    }
    /// Run `fut` on the runtime and hand its output to `done` on the UI thread.
    pub fn spawn<T, F, D>(self: &Rc<Self>, fut: F, done: D)
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
        D: FnOnce(&Rc<Self>, T) + 'static,
    {
        let presenter = Rc::clone(self);
        self.context
            .spawn(fut, move |value| done(&presenter, value));
    }

    /// Run `fut` on the runtime, showing its error (if any) in the main error banner.
    pub fn spawn_try<T, E, F>(self: &Rc<Self>, fut: F)
    where
        T: Send + 'static,
        E: std::fmt::Display + Send + 'static,
        F: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.spawn(fut, |app, res| {
            if let Err(e) = res {
                app.error(e.to_string());
            }
        });
    }

    /// Fetch a fresh snapshot and apply it.
    pub fn refresh(self: &Rc<Self>) {
        let ctrl = self.ctrl();
        self.spawn(async move { ctrl.snapshot().await }, |app, snap| {
            app.apply_snapshot(snap);
        });
    }

    /// Apply a snapshot returned by a controller call, or show its error.
    pub fn spawn_snapshot<E, F>(self: &Rc<Self>, fut: F)
    where
        E: std::fmt::Display + Send + 'static,
        F: Future<Output = Result<ClientSnapshot, E>> + Send + 'static,
    {
        self.spawn(fut, |app, res| match res {
            Ok(snap) => app.apply_snapshot(snap),
            Err(e) => app.error(e.to_string()),
        });
    }
}

pub struct Main {
    pub st: RefCell<UiState>,
    pub log_reload: LogReload,
    pub chat: Rc<ChatPresenter>,
    pub account: Rc<AccountInvitesPresenter>,
    pub settings: Rc<SettingsPresenter>,
    pub server: Rc<ServerPresenter>,
    pub music: Rc<MusicPresenter>,
    pub files: Rc<FilesPresenter>,
    pub viewers: Rc<crate::video::Viewers>,
    #[cfg(feature = "games")]
    pub arcade: Rc<ArcadeMenu>,
}

pub type MainPresenter = Presenter<Main>;
pub type ChatPresenter = Presenter<crate::chat::ChatModel>;
pub type AccountInvitesPresenter = Presenter<RefCell<crate::account::AccountUi>>;
pub type SettingsPresenter = Presenter<RefCell<crate::settings_ui::SettingsUi>>;
pub type ServerPresenter = Presenter<RefCell<crate::server::ServerUi>>;
pub type MusicPresenter = Presenter<crate::music::MusicUi>;
pub type FilesPresenter = Presenter<RefCell<Option<Rc<crate::files::FilesUi>>>>;
#[cfg(feature = "games")]
pub type ArcadeMenu = Presenter<crate::arcade::Arcade>;

impl MainPresenter {
    pub fn new(
        ui: AppWindow,
        rt: tokio::runtime::Handle,
        ctrl: Arc<ClientController>,
        log_reload: LogReload,
    ) -> Rc<Self> {
        Rc::new_cyclic(|main| {
            let context = Rc::new(UiContext {
                ui,
                rt,
                ctrl,
                main: main.clone(),
            });
            let model = Main {
                st: RefCell::default(),
                log_reload,
                chat: ChatPresenter::bind(&context, Default::default()),
                settings: SettingsPresenter::bind(&context, Default::default()),
                account: AccountInvitesPresenter::bind(&context, Default::default()),
                server: ServerPresenter::bind(&context, Default::default()),
                music: MusicPresenter::bind(&context, Default::default()),
                files: FilesPresenter::bind(&context, Default::default()),
                viewers: crate::video::Viewers::new(context.ctrl.video_hub(), context.rt.clone()),
                #[cfg(feature = "games")]
                arcade: ArcadeMenu::bind(&context, crate::arcade::Arcade::new(&context.ctrl)),
            };
            Self { context, model }
        })
    }

    /// Stop background work before the runtime shuts down.
    pub fn shutdown(&self) {
        crate::clipboard::shutdown(self);
        self.model.viewers.stop_all();
        crate::media::close_all(self);
        crate::files::close(&self.model.files);
        crate::music::close(&self.model.music);
        #[cfg(feature = "games")]
        crate::arcade::shutdown(&self.model.arcade);
    }
}

/// Wire every view-model callback and start the event pump.
pub fn install(app: &Rc<MainPresenter>) {
    app.store()
        .set_messages(slint::ModelRc::from(Rc::clone(&app.model.chat.model.rows)));
    crate::sound::wire(app, &app.ui.global::<crate::UiSound>());
    crate::window::install(app);
    #[cfg(target_os = "android")]
    crate::android::attach(app);
    crate::intents::install(app);
    crate::moderation::install(app);
    crate::share::install(app);
    crate::video::install(app);
    crate::chat::install(&app.model.chat);
    crate::attach::install(app);
    crate::photo_editor::install(app);
    crate::video_editor::install(app);
    crate::connect::install(app);
    crate::account::install(&app.model.account);
    crate::settings_ui::install(&app.model.settings);
    crate::server::install(&app.model.server);
    crate::media::install(app);
    crate::files::install(&app.model.files);
    crate::music::install(&app.model.music);
    #[cfg(feature = "games")]
    crate::arcade::install(&app.model.arcade);
    crate::updater::install(app);
    start_event_pump(app);
    app.refresh();
}

fn start_event_pump(app: &Rc<MainPresenter>) {
    let mut rx = app.ctrl.subscribe_events();
    let app = Rc::clone(app);
    let spawned = slint::spawn_local(async move {
        loop {
            match rx.recv().await {
                Ok(event) => on_event(&app, event),
                Err(RecvError::Lagged(n)) => {
                    tracing::debug!("UI lagged {n} controller events; resyncing");
                    app.refresh();
                    crate::files::on_changed(&app.model.files);
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
    if let Err(e) = spawned {
        tracing::error!("could not start the controller event pump: {e}");
    }
}

fn on_event(app: &Rc<MainPresenter>, event: ControllerEvent) {
    match event {
        ControllerEvent::VoiceWarning { message } => app.error(message),
        ControllerEvent::CertificateChanged {
            address,
            expected,
            actual,
        } => crate::connect::certificate_changed(app, address, &expected, actual),
        ControllerEvent::StateChanged(snap) => crate::view::apply_snapshot(app, *snap),
        ControllerEvent::VoiceTelemetry(t) => crate::view::apply_telemetry(app, t),
        ControllerEvent::ChatMessage(msg) => crate::chat::on_message(&app.model.chat, msg),
        ControllerEvent::Social(event) => crate::chat::social_event(&app.model.chat, event),
        ControllerEvent::AvatarChanged { fingerprint, rgba } => {
            crate::chat::avatar_changed(&app.model.chat, fingerprint, &rgba)
        }
        ControllerEvent::PinChanged {
            channel_id,
            message_id,
            pinned,
        } => crate::chat::pin_changed(&app.model.chat, channel_id, message_id, pinned),
        ControllerEvent::ChatMessageUpdated(msg) => crate::chat::on_updated(&app.model.chat, msg),
        ControllerEvent::ChatMessageDeleted(ev) => crate::chat::on_deleted(&app.model.chat, &ev),
        ControllerEvent::ChatError { message } => {
            let ss = app.ui.global::<crate::SettingsState>();
            if ss.get_open() && ss.get_tab() == "emoji" {
                app.store().set_emoji_status(message.clone().into());
            }
            app.error(message);
        }
        ControllerEvent::Account(event) => crate::account::on_event(&app.model.account, event),
        ControllerEvent::ShareSetupChanged(setup) => crate::share::on_setup(app, *setup),
        ControllerEvent::SharedFilesChanged => crate::files::on_changed(&app.model.files),
        ControllerEvent::BotPanelsChanged => {
            crate::music::on_changed(&app.model.music);
            crate::server::on_panels_changed(&app.model.server);
        }
    }
}

// Cross-view actions are routed here. No presenter needs the whole main window.
impl ChatPresenter {
    pub fn rebuild_tree(&self) {
        if let Some(main) = self.main.upgrade() {
            crate::view::rebuild_tree(&main);
        }
    }

    pub fn replace_pending(
        &self,
        files: Vec<crate::staged::Pending>,
    ) -> Vec<crate::staged::Pending> {
        let Some(main) = self.main.upgrade() else {
            return Vec::new();
        };
        let old = {
            let mut st = main.model.st.borrow_mut();
            st.media.send_when_ready = false;
            std::mem::replace(&mut st.media.pending, files)
        };
        crate::staged::sync(&main);
        old
    }

    pub fn has_pending(&self) -> bool {
        self.main
            .upgrade()
            .is_some_and(|main| crate::staged::has_pending(&main.model.st.borrow()))
    }

    /// Whether the post has to wait for a video that is being converted.
    pub fn wait_for_edits(&self) -> bool {
        self.main
            .upgrade()
            .is_some_and(|main| crate::staged::wait_for_edits(&main))
    }

    pub fn send_attached(&self, message: crate::chat::delivery::Outgoing) {
        if let Some(main) = self.main.upgrade() {
            crate::attach::send_with_attachment(&main, message);
        }
    }

    pub fn notify(&self, msg: &mumina_client_core::ChatMessageView, selected: bool) {
        if let Some(main) = self.main.upgrade() {
            crate::notify::on_chat_message(&main, msg, selected);
        }
    }

    #[cfg(feature = "games")]
    pub fn channel_changed(&self, snap: &ClientSnapshot) {
        if let Some(main) = self.main.upgrade() {
            crate::draw::on_snapshot(&main.model.arcade, snap);
        }
    }
}

impl SettingsPresenter {
    pub fn account_open(&self, open: bool) {
        if let Some(main) = self.main.upgrade() {
            if open {
                crate::account::opened(&main.model.account);
            } else {
                crate::account::closed(&main.model.account);
            }
        }
    }

    pub fn attach_pack(&self, path: std::path::PathBuf) {
        if let Some(main) = self.main.upgrade() {
            crate::attach::attach_paths(&main, vec![path]);
        }
    }

    pub fn sync_updater(&self) {
        if let Some(main) = self.main.upgrade() {
            crate::updater::sync_state(&main);
        }
    }

    pub fn reload_log(&self, level: &str) {
        if let Some(main) = self.main.upgrade() {
            crate::logging::reload(&main.model.log_reload, level);
        }
    }
}

impl FilesPresenter {
    pub fn go_to_message(&self, channel: u16, message: i64) {
        if let Some(main) = self.main.upgrade() {
            crate::chat::jump_to_message(&main.model.chat, channel, message);
        }
    }
}

impl MusicPresenter {
    pub fn open_link(&self, url: &str) {
        if let Some(main) = self.main.upgrade() {
            crate::links::open(&main, url);
        }
    }
}

#[cfg(feature = "games")]
impl ArcadeMenu {
    pub fn session_id(&self) -> Option<u16> {
        self.current().and_then(|snap| snap.session_id)
    }
    pub fn set_games(&self, rooms: std::collections::HashSet<u32>) {
        if let Some(main) = self.main.upgrade() {
            crate::chat::set_games(&main.model.chat, rooms);
        }
    }
}
