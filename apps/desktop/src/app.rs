//! Shared bridge state and the controller event pump.
//!
//! Everything here lives on the Slint UI thread (`Rc`/`RefCell`). Controller calls run on the
//! tokio runtime via [`App::spawn`], whose completion closure runs back on the UI thread.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{ClientController, ClientSnapshot, ControllerEvent, VoiceTelemetry};
use slint::{ComponentHandle, VecModel};
use tokio::sync::broadcast::error::RecvError;

use crate::logging::LogReload;
use crate::{AppWindow, ChatRow, Store};

/// UI-thread state that is not part of the Slint view model.
#[derive(Default)]
pub struct UiState {
    pub snap: Option<ClientSnapshot>,
    pub telemetry: Option<VoiceTelemetry>,
    pub speaking: BTreeSet<u16>,
    pub chat: crate::chat::ChatState,
    pub connect: crate::connect::ConnectUi,
    pub settings: crate::settings_ui::SettingsUi,
    pub media: crate::media::MediaUi,
    pub video: crate::video::VideoUi,
    pub keys: crate::window::KeyState,
    pub clipboard: crate::clipboard::ClipboardUi,
    pub notify: crate::notify::NotifyUi,
    pub update: crate::updater::UpdaterUi,
    /// Channel whose freshly created Draw & Guess game still needs its chat invite.
    pub pending_invite: Option<u16>,
}

pub struct App {
    pub ui: AppWindow,
    pub rt: tokio::runtime::Handle,
    pub ctrl: Arc<ClientController>,
    pub log_reload: LogReload,
    pub st: RefCell<UiState>,
    pub chat_rows: Rc<VecModel<ChatRow>>,
    pub draw: RefCell<Option<Rc<crate::draw::DrawUi>>>,
    pub files: RefCell<Option<Rc<crate::files::FilesUi>>>,
    pub music: crate::music::MusicUi,
    pub racing: RefCell<Option<Rc<crate::racing::Game>>>,
    pub coop: crate::coop::CoopUi,
}

impl App {
    pub fn new(
        ui: AppWindow,
        rt: tokio::runtime::Handle,
        ctrl: Arc<ClientController>,
        log_reload: LogReload,
    ) -> Rc<Self> {
        Rc::new(Self {
            ui,
            rt,
            ctrl,
            log_reload,
            st: RefCell::new(UiState::default()),
            chat_rows: Rc::new(VecModel::default()),
            draw: RefCell::new(None),
            files: RefCell::new(None),
            music: crate::music::MusicUi::default(),
            racing: RefCell::default(),
            coop: crate::coop::CoopUi::default(),
        })
    }

    /// Run `fut` on the runtime and hand its output to `done` on the UI thread.
    pub fn spawn<T, F, D>(self: &Rc<Self>, fut: F, done: D)
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
        D: FnOnce(&Rc<Self>, T) + 'static,
    {
        let task = self.rt.spawn(fut);
        let app = Rc::clone(self);
        let spawned = slint::spawn_local(async move {
            match task.await {
                Ok(value) => done(&app, value),
                Err(e) => tracing::warn!("background task failed: {e}"),
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("could not schedule UI completion: {e}");
        }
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

    pub fn ctrl(&self) -> Arc<ClientController> {
        Arc::clone(&self.ctrl)
    }

    pub fn store(&self) -> Store<'_> {
        self.ui.global::<Store>()
    }

    pub fn error(&self, msg: impl Into<String>) {
        let msg = msg.into();
        tracing::debug!("UI error: {msg}");
        self.ctrl.play_cue_now(mumina_client_core::SoundCue::Fail);
        self.store().set_error_text(msg.into());
    }

    pub fn notice(&self, msg: impl Into<String>) {
        self.store().set_notice_text(msg.into().into());
    }

    /// Latest snapshot (clone), if any arrived yet.
    pub fn snapshot(&self) -> Option<ClientSnapshot> {
        self.st.borrow().snap.clone()
    }

    pub fn session_id(&self) -> Option<u16> {
        self.st.borrow().snap.as_ref().and_then(|s| s.session_id)
    }

    /// Fetch a fresh snapshot and apply it.
    pub fn refresh(self: &Rc<Self>) {
        let ctrl = self.ctrl();
        self.spawn(async move { ctrl.snapshot().await }, |app, snap| {
            crate::view::apply_snapshot(app, snap);
        });
    }

    /// Apply a snapshot returned by a controller call, or show its error.
    pub fn spawn_snapshot<E, F>(self: &Rc<Self>, fut: F)
    where
        E: std::fmt::Display + Send + 'static,
        F: Future<Output = Result<ClientSnapshot, E>> + Send + 'static,
    {
        self.spawn(fut, |app, res| match res {
            Ok(snap) => crate::view::apply_snapshot(app, snap),
            Err(e) => app.error(e.to_string()),
        });
    }

    /// Stop background work before the runtime shuts down.
    pub fn shutdown(&self) {
        crate::clipboard::shutdown(self);
        self.st.borrow_mut().video.stop_all();
        crate::media::close_all(self);
        if let Some(draw) = self.draw.borrow_mut().take() {
            draw.close();
        }
        crate::files::close(self);
        crate::music::close(self);
        self.racing.borrow_mut().take();
    }
}

/// Wire every view-model callback and start the event pump.
pub fn install(app: &Rc<App>) {
    app.store()
        .set_messages(slint::ModelRc::from(Rc::clone(&app.chat_rows)));
    crate::sound::wire(app, &app.ui.global::<crate::UiSound>());
    crate::window::install(app);
    #[cfg(target_os = "android")]
    crate::android::attach(app);
    crate::intents::install(app);
    crate::share::install(app);
    crate::chat::install(app);
    crate::attach::install(app);
    crate::connect::install(app);
    crate::settings_ui::install(app);
    crate::media::install(app);
    crate::files::install(app);
    crate::music::install(app);
    crate::racing::install(app);
    crate::coop::install(app);
    crate::updater::install(app);
    start_event_pump(app);
    app.refresh();
}

fn start_event_pump(app: &Rc<App>) {
    let mut rx = app.ctrl.subscribe_events();
    let app = Rc::clone(app);
    let spawned = slint::spawn_local(async move {
        loop {
            match rx.recv().await {
                Ok(event) => on_event(&app, event),
                Err(RecvError::Lagged(n)) => {
                    tracing::debug!("UI lagged {n} controller events; resyncing");
                    app.refresh();
                    if let Some(draw) = app.draw.borrow().clone() {
                        draw.resync(&app);
                    }
                    crate::files::on_changed(&app);
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
    if let Err(e) = spawned {
        tracing::error!("could not start the controller event pump: {e}");
    }
}

fn on_event(app: &Rc<App>, event: ControllerEvent) {
    match event {
        ControllerEvent::StateChanged(snap) => crate::view::apply_snapshot(app, *snap),
        ControllerEvent::VoiceTelemetry(t) => crate::view::apply_telemetry(app, t),
        ControllerEvent::ChatMessage(msg) => crate::chat::on_message(app, msg),
        ControllerEvent::Social(event) => crate::chat::social_event(app, event),
        ControllerEvent::AvatarChanged { fingerprint, rgba } => {
            crate::chat::avatar_changed(app, fingerprint, &rgba)
        }
        ControllerEvent::PinChanged {
            channel_id,
            message_id,
            pinned,
        } => crate::chat::pin_changed(app, channel_id, message_id, pinned),
        ControllerEvent::ChatMessageUpdated(msg) => crate::chat::on_updated(app, msg),
        ControllerEvent::ChatMessageDeleted(ev) => crate::chat::on_deleted(app, &ev),
        ControllerEvent::ChatError { message } => {
            let ss = app.ui.global::<crate::SettingsState>();
            if ss.get_open() && ss.get_tab() == "emoji" {
                app.store().set_emoji_status(message.clone().into());
            }
            app.error(message);
        }
        ControllerEvent::RaceRooms { opened, .. } => {
            if let Some(room) = opened.first() {
                app.notice(format!(
                    "{} opened the race room \"{}\" ({})",
                    room.host, room.name, room.track
                ));
            }
        }
        ControllerEvent::SharedFilesChanged => crate::files::on_changed(app),
        ControllerEvent::BotPanelsChanged => crate::music::on_changed(app),
        ControllerEvent::DrawGame(env) => {
            let draw = app.draw.borrow().clone();
            if let Some(draw) = draw {
                draw.on_event(app, env);
            }
        }
    }
}
