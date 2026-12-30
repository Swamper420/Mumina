//! The pages against a server that is only a closure: what is asked, and what stays on screen.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{ClientController, ClientError, ClientSnapshot, ConnectionState};
use mumina_protocol::{AdminReply, AdminRequest, Role, ServerNotice, SettingsReply};
use slint::ComponentHandle;

use super::{amount, sample};
use crate::app::{MainPresenter, ServerPresenter};
use crate::{AppWindow, ServerPage, ServerState, SettingsState, Store};

type Answer = dyn FnMut(AdminRequest) -> Result<AdminReply, ClientError>;
pub type Fake = Rc<RefCell<Answer>>;

struct Owner {
    app: Rc<ServerPresenter>,
    main: Rc<MainPresenter>,
    snap: ClientSnapshot,
    /// What the server has.
    settings: Rc<RefCell<SettingsReply>>,
    asked: Rc<RefCell<Vec<AdminRequest>>>,
    rt: tokio::runtime::Runtime,
    dir: std::path::PathBuf,
}

impl Owner {
    fn new() -> Self {
        crate::fit::headless();
        let dir = std::env::temp_dir().join(format!(
            "mumina-owner-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let main = {
            let _in = rt.enter();
            let ctrl = Arc::new(ClientController::open_in_dir(&dir).unwrap());
            let filter = tracing_subscriber::EnvFilter::new("off");
            let log = tracing_subscriber::reload::Layer::new(filter).1;
            MainPresenter::new(AppWindow::new().unwrap(), rt.handle().clone(), ctrl, log)
        };
        let app = Rc::clone(&main.model.server);
        super::install(&app);
        let mut start = sample::settings();
        start.fixed.read_only = None;
        let settings = Rc::new(RefCell::new(start));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let (s, log) = (Rc::clone(&settings), Rc::clone(&asked));
        let fake: Fake = Rc::new(RefCell::new(move |request: AdminRequest| {
            log.borrow_mut().push(request.clone());
            let mut s = s.borrow_mut();
            Ok(match request {
                AdminRequest::Overview => AdminReply::Overview(Box::new(sample::overview())),
                AdminRequest::Settings => AdminReply::Settings(Box::new(s.clone())),
                AdminRequest::SaveSettings { revision, settings } => {
                    if revision != s.revision {
                        return Err(ClientError::Server("Changed in the meantime.".into()));
                    }
                    s.revision += 1;
                    s.settings = *settings;
                    AdminReply::Settings(Box::new(s.clone()))
                }
                AdminRequest::Backups => AdminReply::Backups(Vec::new()),
                _ => AdminReply::Done {
                    message: "Done.".into(),
                },
            })
        }));
        app.model.borrow_mut().fake = Some(fake);

        let mut snap = rt.block_on(main.ctrl.snapshot());
        snap.connection = ConnectionState::Connected {
            server: "example.org".into(),
            rtt_ms: 5,
        };
        snap.server_fingerprint = Some([1; 32]);
        snap.capabilities.server_admin = true;
        snap.account = Some(mumina_client_core::AccountSnapshot {
            account_id: [7; 32],
            username: "terry".into(),
            display_name: "Terry".into(),
            role: Role::Admin,
            superuser: true,
            device_pubkey: [8; 32],
        });
        let owner = Self {
            app,
            main,
            snap,
            settings,
            asked,
            rt,
            dir,
        };
        owner.arrives();
        let ss = owner.main.ui.global::<SettingsState>();
        ss.set_open(true);
        ss.set_tab("server".into());
        owner
    }

    fn st(&self) -> ServerState<'_> {
        self.main.ui.global::<ServerState>()
    }

    fn arrives(&self) {
        super::on_snapshot(&self.app, &self.snap);
    }

    fn goes_away(&self) {
        let gone = ClientSnapshot {
            connection: ConnectionState::Disconnected,
            capabilities: Default::default(),
            account: None,
            ..self.snap.clone()
        };
        super::on_snapshot(&self.app, &gone);
    }

    fn show(&self, page: ServerPage) {
        self.st().set_page(page);
        self.st().invoke_page_changed();
    }

    fn types_memory(&self, text: &str) {
        let mut draft = self.st().get_draft();
        draft.memory = text.into();
        self.st().set_draft(draft);
        self.st().invoke_edited();
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.main.shutdown();
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = &self.rt;
    }
}

#[test]
fn settings_are_typed_checked_and_saved() {
    let owner = Owner::new();
    let st = owner.st();
    assert!(st.get_available() && !st.get_settings_ready());
    owner.show(ServerPage::Memory);
    assert!(st.get_settings_ready() && !st.get_dirty());
    assert_eq!(st.get_draft().memory, "64 GB");

    owner.types_memory("plenty");
    assert!(st.get_dirty() && st.get_problem().starts_with("Memory"));
    owner.types_memory("100 GB");
    assert_eq!(
        st.get_problem(),
        "Memory: at most 96 GB, three quarters of the computer's memory."
    );
    owner.types_memory("80 GB");
    assert!(st.get_dirty() && st.get_problem().is_empty());
    st.invoke_save();
    assert!(!st.get_dirty() && !st.get_busy());
    assert!(st.get_message().starts_with("Saved."));
    assert_eq!(owner.settings.borrow().settings.memory.total_mb, 80 * 1024);

    owner.types_memory("32 GB");
    st.invoke_discard();
    assert!(!st.get_dirty());
    assert_eq!(st.get_draft().memory, "80 GB");
}

#[test]
fn what_was_typed_survives_a_restart_of_the_server() {
    let owner = Owner::new();
    let st = owner.st();
    owner.show(ServerPage::Memory);
    owner.settings.borrow_mut().revision = 9;
    st.invoke_page_changed();
    owner.types_memory("48 GB");

    owner.goes_away();
    assert!(st.get_available() && !st.get_connected());
    owner.settings.borrow_mut().revision = 1;
    owner.arrives();
    assert_eq!(st.get_draft().memory, "48 GB");
    st.invoke_save();
    assert_eq!(st.get_error(), "");
    assert_eq!(owner.settings.borrow().settings.memory.total_mb, 48 * 1024);
}

#[test]
fn nobody_overwrites_what_somebody_else_saved() {
    let owner = Owner::new();
    let st = owner.st();
    owner.show(ServerPage::Settings);
    owner.types_memory("48 GB");
    owner.settings.borrow_mut().settings.max_upload_bytes = amount::GB;
    owner.show(ServerPage::Memory);
    assert_eq!(st.get_error(), super::CHANGED_ELSEWHERE);
    st.invoke_save();
    assert!(st.get_dirty(), "refused, although the revision is the same");
    assert_eq!(
        owner.settings.borrow().settings.max_upload_bytes,
        amount::GB
    );
    st.invoke_discard();
    assert_eq!(st.get_draft().upload_limit, "1 GB");
    assert!(!st.get_dirty());
}

#[test]
fn some_things_are_asked_first() {
    let owner = Owner::new();
    let st = owner.st();
    owner.show(ServerPage::Updates);
    owner.asked.borrow_mut().clear();
    st.invoke_ask_install();
    assert!(st.get_confirm_open() && owner.asked.borrow().is_empty());
    assert!(st.get_confirm_body().starts_with("A backup is made first."));
    st.invoke_cancel_confirm();
    st.invoke_confirm();
    assert!(owner.asked.borrow().is_empty(), "the answer was no");
    st.invoke_ask_install();
    st.invoke_confirm();
    assert_eq!(
        owner.asked.borrow().first(),
        Some(&AdminRequest::InstallUpdates)
    );
    assert_eq!(st.get_message(), "Done.");

    // With a warning, a restart can still be cancelled. Without one it needs a yes.
    owner.asked.borrow_mut().clear();
    st.set_restart_delay(1);
    st.invoke_restart();
    let restart = AdminRequest::Restart { delay_secs: 60 };
    assert_eq!(owner.asked.borrow().first(), Some(&restart));
    owner.asked.borrow_mut().clear();
    st.set_restart_delay(0);
    st.invoke_restart();
    assert!(st.get_confirm_open() && owner.asked.borrow().is_empty());
}

#[test]
fn the_pages_go_away_with_the_right_to_see_them() {
    let mut owner = Owner::new();
    owner.show(ServerPage::Backups);
    owner.types_memory("48 GB");
    owner.snap.account.as_mut().unwrap().superuser = false;
    owner.arrives();
    let st = owner.st();
    assert!(!st.get_available() && !st.get_dirty() && !st.get_settings_ready());
    assert_eq!(st.get_page(), ServerPage::Overview);
    let ss = owner.main.ui.global::<SettingsState>();
    assert_eq!(ss.get_tab(), "general");
}

#[test]
fn a_warning_is_counted_down_once() {
    let mut owner = Owner::new();
    owner.snap.capabilities.notice = Some(ServerNotice {
        text: "The server is about to restart.".into(),
        restart_in_secs: Some(60),
    });
    owner.arrives();
    let store = owner.main.ui.global::<Store>();
    assert_eq!(store.get_server_notice_seconds(), 60);
    store.set_server_notice_seconds(41);
    owner.arrives();
    assert_eq!(store.get_server_notice_seconds(), 41, "an old snapshot");
    owner.goes_away();
    assert_eq!(store.get_server_notice(), "");
}
