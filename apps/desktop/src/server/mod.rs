//! Settings → Server: running the connected server, for its SuperUsers. Maps the answers to
//! `AdminRequest`s onto `ServerState`. Settings are typed into a draft and sent with Save;
//! everything else happens at once, after a question where it cannot be undone.

use std::collections::HashSet;
use std::rc::Rc;

use mumina_client_core::{ClientError, ClientSnapshot};
use mumina_protocol::{
    AdminReply, AdminRequest, BackupInfo, ChangeEntry, MAX_CHANGES_PAGE, ServerNotice,
    ServerOverview, SettingsReply, UnlistedFiles,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::ServerPresenter;
use crate::ui_util::string_model;
use crate::{ServerPage, ServerState, SettingsState};

mod amount;
mod arcade;
mod bot;
mod form;
mod stats;
mod text;

#[cfg(test)]
pub(crate) mod sample;
#[cfg(test)]
mod tests;

/// The server's count begins at 1, so it refuses this one.
const NO_REVISION: u64 = 0;
const CHANGED_ELSEWHERE: &str =
    "The settings were changed somewhere else. Discard what you typed to see them.";

/// Something that takes a second look before it is sent.
enum Action {
    Restart,
    DeleteUnlisted(Vec<String>),
    DeleteBackup(String),
    /// Id and name.
    RemoveGame(String, String),
    Install,
}

#[derive(Default)]
pub struct ServerUi {
    /// The certificate of the server all of this is from.
    server: Option<[u8; 32]>,
    /// Counts up when the server or its state is another: answers to older questions are dropped.
    turn: u32,
    settings: Option<SettingsReply>,
    overview: Option<ServerOverview>,
    refreshing: bool,
    unlisted: UnlistedFiles,
    chosen: HashSet<String>,
    backups: Vec<BackupInfo>,
    changes: Vec<ChangeEntry>,
    asked: Option<Action>,
    bot: bot::BotUi,
    notice: Option<ServerNotice>,
    #[cfg(test)]
    fake: Option<tests::Fake>,
}

fn state(app: &ServerPresenter) -> ServerState<'_> {
    app.ui.global::<ServerState>()
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

pub fn install(app: &Rc<ServerPresenter>) {
    let st = state(app);
    st.set_restart_delays(string_model(text::RESTART_DELAYS.map(|(name, _)| name)));
    st.set_periods(string_model(stats::PERIODS.map(|(name, _)| name)));
    let a = Rc::clone(app);
    st.on_page_changed(move || {
        let st = state(&a);
        st.set_error(SharedString::new());
        st.set_message(SharedString::new());
        load(&a);
    });
    let a = Rc::clone(app);
    st.on_refresh(move || refresh(&a));
    let a = Rc::clone(app);
    st.on_edited(move || edited(&a));
    let a = Rc::clone(app);
    st.on_save(move || {
        if state(&a).get_page() == ServerPage::Bot {
            bot::save(&a);
        } else {
            save(&a);
        }
    });
    let a = Rc::clone(app);
    st.on_discard(move || {
        state(&a).set_error(SharedString::new());
        if state(&a).get_page() == ServerPage::Bot {
            bot::discard(&a);
        } else {
            state(&a).set_dirty(false);
            show_settings(&a);
            // Somebody else may have saved something in the meantime.
            load_settings(&a);
        }
    });
    let a = Rc::clone(app);
    st.on_restart(move || {
        if restart_delay(&a) == 0 {
            ask(&a, Action::Restart);
        } else {
            restart(&a);
        }
    });
    let a = Rc::clone(app);
    st.on_cancel_restart(move || act(&a, AdminRequest::CancelRestart));
    let a = Rc::clone(app);
    st.on_choose_unlisted(move |row, on| {
        let id = usize::try_from(row).ok().and_then(|i| {
            let ui = a.model.borrow();
            ui.unlisted.files.get(i).map(|f| f.media_id.clone())
        });
        if let Some(id) = id {
            let mut ui = a.model.borrow_mut();
            if on {
                ui.chosen.insert(id);
            } else {
                ui.chosen.remove(&id);
            }
        }
        show_unlisted(&a);
    });
    let a = Rc::clone(app);
    st.on_choose_all_unlisted(move |on| {
        {
            let ui = &mut *a.model.borrow_mut();
            ui.chosen.clear();
            if on {
                let all = ui.unlisted.files.iter().map(|f| f.media_id.clone());
                ui.chosen.extend(all);
            }
        }
        show_unlisted(&a);
    });
    let a = Rc::clone(app);
    st.on_ask_delete_unlisted(move || {
        let ids: Vec<String> = a.model.borrow().chosen.iter().cloned().collect();
        if !ids.is_empty() {
            ask(&a, Action::DeleteUnlisted(ids));
        }
    });
    let a = Rc::clone(app);
    st.on_back_up(move || {
        state(&a).set_backing_up(true);
        act(&a, AdminRequest::CreateBackup);
    });
    let a = Rc::clone(app);
    st.on_ask_delete_backup(move |name| ask(&a, Action::DeleteBackup(name.into())));
    let a = Rc::clone(app);
    st.on_check_updates(move || act(&a, AdminRequest::CheckForUpdates));
    let a = Rc::clone(app);
    st.on_ask_install(move || ask(&a, Action::Install));
    let a = Rc::clone(app);
    st.on_period_chosen(move || {
        state(&a).set_error(SharedString::new());
        load_statistics(&a);
    });
    let a = Rc::clone(app);
    st.on_load_more_changes(move || {
        let before = a.model.borrow().changes.last().map(|c| c.id);
        load_changes(&a, before);
    });
    let a = Rc::clone(app);
    st.on_confirm(move || {
        let action = a.model.borrow_mut().asked.take();
        state(&a).set_confirm_open(false);
        match action {
            Some(Action::Restart) => restart(&a),
            Some(Action::DeleteUnlisted(media_ids)) => {
                act(&a, AdminRequest::DeleteUnlisted { media_ids });
            }
            Some(Action::DeleteBackup(name)) => act(&a, AdminRequest::DeleteBackup { name }),
            Some(Action::RemoveGame(id, _)) => act(&a, AdminRequest::RemoveGame { id }),
            Some(Action::Install) => act(&a, AdminRequest::InstallUpdates),
            None => {}
        }
    });
    let a = Rc::clone(app);
    st.on_cancel_confirm(move || cancel_question(&a));
    arcade::install(app);
    bot::install(app);
}

fn ask(app: &ServerPresenter, action: Action) {
    let (title, body, confirm, danger) = match &action {
        Action::Restart => (
            "Restart Server",
            "Everyone is disconnected without a warning. They connect again by themselves after a few seconds.".to_string(),
            "Restart",
            true,
        ),
        Action::DeleteUnlisted(ids) => (
            "Delete Files",
            format!(
                "{} deleted for good. Nothing shows them anymore.",
                text::count(ids.len() as u64, "file is", "files are")
            ),
            "Delete",
            true,
        ),
        Action::DeleteBackup(name) => {
            let ui = app.model.borrow();
            let made = ui.backups.iter().find(|b| b.name == *name);
            let when = made.map_or_else(|| name.clone(), |b| text::time(b.created_at_ms));
            (
                "Delete Backup",
                format!("The backup of {when} is deleted for good."),
                "Delete",
                true,
            )
        }
        Action::RemoveGame(_, name) => (
            "Remove Game",
            format!("{name} disappears from the arcade, and whoever plays it is out. What it saved stays, in case it comes back."),
            "Remove",
            true,
        ),
        Action::Install => {
            let ui = app.model.borrow();
            let backup = ui
                .settings
                .as_ref()
                .is_some_and(|s| s.settings.backups.before_updates);
            (
                "Update Server",
                format!(
                    "{}The new release is downloaded, and then the server restarts. Everyone is disconnected for a moment, also people in voice.",
                    if backup { "A backup is made first. " } else { "" }
                ),
                "Update",
                false,
            )
        }
    };
    let st = state(app);
    st.set_confirm_title(title.into());
    st.set_confirm_body(body.into());
    st.set_confirm_text(confirm.into());
    st.set_confirm_danger(danger);
    app.model.borrow_mut().asked = Some(action);
    st.set_confirm_open(true);
}

fn cancel_question(app: &ServerPresenter) {
    app.model.borrow_mut().asked = None;
    state(app).set_confirm_open(false);
}

/// The server pages are on screen.
fn shown(app: &ServerPresenter) -> bool {
    let ss = app.ui.global::<SettingsState>();
    ss.get_open() && ss.get_tab() == "server"
}

/// `error` belongs to something the user did or looks at.
fn failed(app: &ServerPresenter, error: &ClientError) {
    // The page already says that there is no connection.
    if !state(app).get_connected() || matches!(error, ClientError::NotConnected) {
        return;
    }
    if shown(app) {
        app.sound(mumina_client_core::SoundCue::Fail);
        state(app).set_error(error.to_string().into());
    } else {
        app.error(error.to_string());
    }
}

/// Ask the server, unless it is another by the time it answers.
fn request(
    app: &Rc<ServerPresenter>,
    request: AdminRequest,
    done: impl FnOnce(&Rc<ServerPresenter>, Result<AdminReply, ClientError>) + 'static,
) {
    #[cfg(test)]
    let fake = app.model.borrow().fake.clone();
    #[cfg(test)]
    if let Some(fake) = fake {
        let reply = fake.borrow_mut()(request);
        return done(app, reply);
    }
    let turn = app.model.borrow().turn;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.admin_request(request).await },
        move |app, reply| {
            if app.model.borrow().turn == turn {
                done(app, reply);
            }
        },
    );
}

/// Do something, say how it went, and read the page again.
fn act(app: &Rc<ServerPresenter>, what: AdminRequest) {
    begin(app);
    request(app, what, done);
}

fn begin(app: &ServerPresenter) {
    let st = state(app);
    st.set_busy(true);
    st.set_error(SharedString::new());
    st.set_message(SharedString::new());
}

fn done(app: &Rc<ServerPresenter>, reply: Result<AdminReply, ClientError>) {
    let st = state(app);
    st.set_busy(false);
    st.set_backing_up(false);
    match reply {
        Ok(AdminReply::Done { message }) => st.set_message(message.into()),
        Ok(_) => {}
        Err(e) => failed(app, &e),
    }
    load(app);
}

fn restart_delay(app: &ServerPresenter) -> u32 {
    usize::try_from(state(app).get_restart_delay())
        .ok()
        .and_then(|i| text::RESTART_DELAYS.get(i))
        .map_or(60, |(_, secs)| *secs)
}

fn restart(app: &Rc<ServerPresenter>) {
    let delay_secs = restart_delay(app);
    act(app, AdminRequest::Restart { delay_secs });
}

/// Read what the page shows.
fn load(app: &Rc<ServerPresenter>) {
    let st = state(app);
    if !st.get_connected() || !shown(app) {
        return;
    }
    match st.get_page() {
        ServerPage::Overview => {
            refresh(app);
            bot::list(app);
        }
        ServerPage::Settings => load_settings(app),
        ServerPage::Memory | ServerPage::Updates => {
            load_settings(app);
            refresh(app);
        }
        ServerPage::Storage => {
            refresh(app);
            load_unlisted(app);
        }
        ServerPage::Backups => {
            load_settings(app);
            load_backups(app);
        }
        ServerPage::Bot => bot::load(app),
        ServerPage::Arcade => {
            load_settings(app);
            arcade::load(app);
        }
        ServerPage::Statistics => load_statistics(app),
        ServerPage::Changes => load_changes(app, None),
    }
}

/// Read how the server is doing. The overview does this every few seconds.
fn refresh(app: &Rc<ServerPresenter>) {
    if !state(app).get_connected() || app.model.borrow().refreshing {
        return;
    }
    app.model.borrow_mut().refreshing = true;
    request(app, AdminRequest::Overview, |app, reply| {
        app.model.borrow_mut().refreshing = false;
        match reply {
            Ok(AdminReply::Overview(overview)) => {
                app.model.borrow_mut().overview = Some(*overview);
                show_overview(app);
                // The most memory the caches may have is known now.
                edited(app);
            }
            Ok(_) => {}
            Err(e) if state(app).get_overview_ready() => {
                tracing::debug!("reading the server's state failed: {e}");
            }
            Err(e) => failed(app, &e),
        }
    });
}

fn show_overview(app: &ServerPresenter) {
    let ui = app.model.borrow();
    if let Some(overview) = &ui.overview {
        put_overview(&state(app), overview, ui.bot.warnings());
    }
}

fn put_overview(st: &ServerState<'_>, o: &ServerOverview, bots: &[(String, String)]) {
    st.set_problems(model(text::problems(o, bots)));
    st.set_facts(model(text::tiles(o)));
    st.set_meters(model(text::meters(o)));
    st.set_caches(model(o.caches.iter().map(text::cache).collect()));
    st.set_restart_in(
        o.restart_in_secs
            .map_or(-1, |s| i32::try_from(s).unwrap_or(i32::MAX)),
    );
    st.set_restart_needed(o.restart_needed);
    st.set_memory_hint(text::memory_hint(o).into());
    st.set_storage_text(text::storage(o).into());
    st.set_storage_level(text::storage_level(o));
    st.set_versions(model(text::versions(&o.update)));
    st.set_update_text(text::update(&o.update).into());
    st.set_updater_found(o.update.updater_found);
    st.set_can_update(text::can_update(&o.update));
    st.set_updating(o.update.in_progress);
    st.set_overview_ready(true);
}

fn load_settings(app: &Rc<ServerPresenter>) {
    request(app, AdminRequest::Settings, |app, reply| match reply {
        Ok(AdminReply::Settings(reply)) => got_settings(app, *reply),
        Ok(_) => {}
        Err(e) => failed(app, &e),
    });
}

/// What is being typed stays, unless it was typed over settings that are not there anymore.
fn got_settings(app: &ServerPresenter, reply: SettingsReply) {
    if state(app).get_dirty() {
        let ui = &mut *app.model.borrow_mut();
        let Some(old) = &mut ui.settings else { return };
        if old.settings == reply.settings {
            // A server that restarted counts from the beginning.
            old.revision = reply.revision;
        } else {
            old.revision = NO_REVISION;
            state(app).set_error(CHANGED_ELSEWHERE.into());
        }
        return;
    }
    app.model.borrow_mut().settings = Some(reply);
    show_settings(app);
}

/// Fill the form with what the server has.
fn show_settings(app: &ServerPresenter) {
    if let Some(reply) = &app.model.borrow().settings {
        put_settings(&state(app), reply);
    }
    edited(app);
}

fn put_settings(st: &ServerState<'_>, reply: &SettingsReply) {
    let (s, f) = (&reply.settings, &reply.fixed);
    st.set_backup_periods(string_model(form::periods(s.backups.every_days)));
    st.set_draft(form::to_data(s));
    st.set_read_only(f.read_only.clone().unwrap_or_default().into());
    st.set_arcade_built(f.arcade_built);
    st.set_web_built(f.web_built);
    st.set_fixed(model(text::fixed(f)));
    st.set_memory_shares(text::memory_shares(&s.memory).into());
    st.set_restart_needed(reply.restart_needed);
    st.set_settings_ready(true);
}

/// Validate the form against the previous settings and the server's memory limit.
fn check_settings(
    draft: &crate::ServerData,
    old: &mumina_protocol::ServerSettings,
    overview: Option<&ServerOverview>,
) -> Result<mumina_protocol::ServerSettings, String> {
    let most = overview.and_then(text::most_memory_mb);
    form::read(draft, old).and_then(|s| match most {
        Some(most) if u64::from(s.memory.total_mb) > most => Err(format!(
            "Memory: at most {}, three quarters of the computer's memory.",
            amount::show(most * amount::MB)
        )),
        _ => Ok(s),
    })
}

/// The draft changed: see what is different, and whether it can be saved.
fn edited(app: &ServerPresenter) {
    let ui = app.model.borrow();
    let Some(reply) = &ui.settings else { return };
    let st = state(app);
    let draft = st.get_draft();
    let wanted = check_settings(&draft, &reply.settings, ui.overview.as_ref());
    st.set_memory_shares(
        form::memory(&draft, &reply.settings.memory)
            .map(|m| text::memory_shares(&m))
            .unwrap_or_default()
            .into(),
    );
    st.set_dirty(wanted.as_ref() != Ok(&reply.settings));
    st.set_problem(wanted.err().unwrap_or_default().into());
}

fn save(app: &Rc<ServerPresenter>) {
    let st = state(app);
    let what = {
        let ui = app.model.borrow();
        let Some(reply) = &ui.settings else { return };
        match check_settings(&st.get_draft(), &reply.settings, ui.overview.as_ref()) {
            Ok(settings) => AdminRequest::SaveSettings {
                revision: reply.revision,
                settings: Box::new(settings),
            },
            Err(problem) => {
                st.set_problem(problem.into());
                return;
            }
        }
    };
    st.set_busy(true);
    st.set_error(SharedString::new());
    request(app, what, |app, reply| {
        let st = state(app);
        st.set_busy(false);
        match reply {
            Ok(AdminReply::Settings(reply)) => {
                st.set_message(text::saved(&reply).into());
                app.model.borrow_mut().settings = Some(*reply);
                show_settings(app);
                refresh(app);
            }
            Ok(_) => {}
            Err(e) => failed(app, &e),
        }
    });
}

fn load_unlisted(app: &Rc<ServerPresenter>) {
    state(app).set_unlisted_ready(false);
    request(app, AdminRequest::Unlisted, |app, reply| match reply {
        Ok(AdminReply::Unlisted(files)) => {
            {
                let ui = &mut *app.model.borrow_mut();
                let listed: HashSet<&String> = files.files.iter().map(|f| &f.media_id).collect();
                ui.chosen.retain(|id| listed.contains(id));
                ui.unlisted = files;
            }
            state(app).set_unlisted_ready(true);
            show_unlisted(app);
        }
        Ok(_) => {}
        Err(e) => failed(app, &e),
    });
}

fn show_unlisted(app: &ServerPresenter) {
    let ui = app.model.borrow();
    let files = &ui.unlisted.files;
    let chosen = |f: &&mumina_protocol::UnlistedFile| ui.chosen.contains(&f.media_id);
    let bytes: u64 = files.iter().filter(chosen).map(|f| f.byte_len).sum();
    let st = state(app);
    st.set_unlisted_text(text::unlisted(&ui.unlisted).into());
    st.set_unlisted_chosen(i32::try_from(ui.chosen.len()).unwrap_or(i32::MAX));
    st.set_chosen_text(
        match ui.chosen.len() {
            0 => "Delete...".to_string(),
            n => format!("Delete {n} ({})...", amount::show(bytes)),
        }
        .into(),
    );
    let rows: Vec<_> = files
        .iter()
        .map(|f| text::unlisted_row(f, ui.chosen.contains(&f.media_id)))
        .collect();
    crate::ui_util::sync_model_prop(st.get_unlisted(), |m| st.set_unlisted(m), rows);
}

fn load_backups(app: &Rc<ServerPresenter>) {
    request(app, AdminRequest::Backups, |app, reply| match reply {
        Ok(AdminReply::Backups(backups)) => {
            let st = state(app);
            st.set_backups(model(backups.iter().map(text::backup_row).collect()));
            st.set_backups_ready(true);
            app.model.borrow_mut().backups = backups;
        }
        Ok(_) => {}
        Err(e) => failed(app, &e),
    });
}

fn load_statistics(app: &Rc<ServerPresenter>) {
    let period = state(app).get_period();
    let days = usize::try_from(period)
        .ok()
        .and_then(|i| stats::PERIODS.get(i))
        .map_or(7, |(_, days)| *days);
    let what = AdminRequest::Statistics {
        days,
        utc_offset_mins: stats::utc_offset_mins(),
    };
    request(app, what, move |app, reply| match reply {
        // Another period may have been chosen since.
        Ok(AdminReply::Statistics(s)) if state(app).get_period() == period => {
            let st = state(app);
            st.set_charts(model(stats::charts(&s)));
            st.set_by_person(model(stats::shares(&s.storage_by_person)));
            st.set_by_type(model(stats::shares(&s.storage_by_type)));
            st.set_statistics_ready(true);
        }
        Ok(_) => {}
        Err(e) => failed(app, &e),
    });
}

/// The newest changes, or those older than entry `before`.
fn load_changes(app: &Rc<ServerPresenter>, before: Option<i64>) {
    request(
        app,
        AdminRequest::Changes { before },
        move |app, reply| match reply {
            Ok(AdminReply::Changes(page)) => {
                let st = state(app);
                st.set_more_changes(page.len() >= MAX_CHANGES_PAGE);
                let ui = &mut *app.model.borrow_mut();
                // Asked twice, the same entries come twice.
                if before.is_none() {
                    ui.changes.clear();
                } else if ui.changes.last().map(|c| c.id) != before {
                    return;
                }
                ui.changes.extend(page);
                st.set_changes(model(ui.changes.iter().map(text::change_row).collect()));
                st.set_changes_ready(true);
            }
            Ok(_) => {}
            Err(e) => failed(app, &e),
        },
    );
}

pub fn on_snapshot(app: &Rc<ServerPresenter>, snap: &ClientSnapshot) {
    show_notice(app, snap.capabilities.notice.as_ref());
    let st = state(app);
    if !crate::view::is_connected(snap) {
        if st.get_connected() {
            // It may be restarting: the pages stay, and so does what was typed.
            st.set_connected(false);
            new_turn(app);
        }
        return;
    }
    if snap.can_run_server() == st.get_connected()
        && app.model.borrow().server == snap.server_fingerprint
    {
        return;
    }
    if app.model.borrow().server != snap.server_fingerprint || !snap.can_run_server() {
        forget_everything(app);
        app.model.borrow_mut().server = snap.server_fingerprint;
    }
    st.set_available(snap.can_run_server());
    st.set_connected(snap.can_run_server());
    let ss = app.ui.global::<SettingsState>();
    if !snap.can_run_server() && ss.get_tab() == "server" {
        ss.set_tab("general".into());
    }
    load(app);
}

/// Answers still on their way are not wanted anymore.
fn new_turn(app: &ServerPresenter) {
    {
        let ui = &mut *app.model.borrow_mut();
        ui.turn = ui.turn.wrapping_add(1);
        ui.refreshing = false;
    }
    let st = state(app);
    st.set_busy(false);
    st.set_backing_up(false);
    st.set_bot_busy(false);
    st.set_restart_in(-1);
    cancel_question(app);
}

/// Another server, or no SuperUser anymore: nothing on screen may be the last one's.
fn forget_everything(app: &ServerPresenter) {
    new_turn(app);
    {
        let ui = &mut *app.model.borrow_mut();
        *ui = ServerUi {
            turn: ui.turn,
            notice: ui.notice.take(),
            #[cfg(test)]
            fake: ui.fake.take(),
            ..ServerUi::default()
        };
    }
    let st = state(app);
    st.set_page(ServerPage::Overview);
    st.set_error(SharedString::new());
    st.set_message(SharedString::new());
    st.set_dirty(false);
    st.set_settings_ready(false);
    st.set_overview_ready(false);
    st.set_caches(ModelRc::default());
    st.set_unlisted(ModelRc::default());
    st.set_unlisted_ready(false);
    st.set_unlisted_chosen(0);
    st.set_backups(ModelRc::default());
    st.set_backups_ready(false);
    st.set_versions(ModelRc::default());
    st.set_update_text(SharedString::new());
    st.set_can_update(false);
    st.set_charts(ModelRc::default());
    st.set_statistics_ready(false);
    st.set_changes(ModelRc::default());
    st.set_changes_ready(false);
    st.set_more_changes(false);
    bot::forget(app);
}

/// What the server tells everyone. The window counts the seconds down by itself.
fn show_notice(app: &ServerPresenter, notice: Option<&ServerNotice>) {
    if app.model.borrow().notice.as_ref() == notice {
        return;
    }
    let store = app.store();
    store.set_server_notice(notice.map(|n| n.text.clone()).unwrap_or_default().into());
    store.set_server_notice_seconds(
        notice
            .and_then(|n| n.restart_in_secs)
            .map_or(-1, |s| i32::try_from(s).unwrap_or(i32::MAX)),
    );
    app.model.borrow_mut().notice = notice.cloned();
}

pub fn on_panels_changed(app: &Rc<ServerPresenter>) {
    if shown(app)
        && matches!(
            state(app).get_page(),
            ServerPage::Overview | ServerPage::Bot
        )
    {
        bot::list(app);
    }
}
