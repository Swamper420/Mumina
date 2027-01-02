//! The music bot's page. The bot itself checks who asks, and answers each request with how
//! things are now.

use std::rc::Rc;

use mumina_client_core::{BotPanelsView, ClientError};
use mumina_protocol::{
    BotPanel, BotPanelRequest, BotPanelResponse, ChannelId, ChannelInfo, MAX_COOKIES_BYTES,
    MAX_MUSIC_BATCH, MusicBotSettings, MusicSettingsReply, MusicSettingsRequest, SessionId,
    YtDlpStatus,
};
use slint::SharedString;

use super::{amount, failed, shown, state};
use crate::app::ServerPresenter;
use crate::ui_util::string_model;
use crate::{BotData, ServerPage, ServerState};

#[derive(Default)]
pub struct BotUi {
    /// Bots whose settings can be changed.
    bots: Vec<(SessionId, String)>,
    /// The one shown, and what it answered last.
    session: Option<SessionId>,
    reply: Option<MusicSettingsReply>,
    /// The voice channels, in the order of the list. The first entry is "none chosen".
    channels: Vec<Option<ChannelId>>,
    /// What bots say is wrong with them: `(bot, warning)`.
    warnings: Vec<(String, String)>,
}

impl BotUi {
    pub fn warnings(&self) -> &[(String, String)] {
        &self.warnings
    }
}

const OUTDATED: &str = "This bot is too old to be changed from here. Update it on its computer.";
const NONE: &str = "No music bot is connected.";

pub fn install(app: &Rc<ServerPresenter>) {
    let st = state(app);
    st.set_most_songs(i32::try_from(MAX_MUSIC_BATCH).unwrap_or(i32::MAX));
    let a = Rc::clone(app);
    st.on_bot_chosen(move || {
        let index = usize::try_from(state(&a).get_bot_index()).unwrap_or(0);
        let session = a.model.borrow().bot.bots.get(index).map(|(id, _)| *id);
        choose(&a, session);
    });
    let a = Rc::clone(app);
    st.on_bot_edited(move || edited(&a));
    let a = Rc::clone(app);
    st.on_check_ytdlp(move || request(&a, MusicSettingsRequest::CheckYtDlp, ""));
    let a = Rc::clone(app);
    st.on_update_ytdlp(move || request(&a, MusicSettingsRequest::UpdateYtDlp, "yt-dlp is ready."));
    let a = Rc::clone(app);
    st.on_remove_cookies(move || {
        request(
            &a,
            MusicSettingsRequest::SetCookies(None),
            "The cookies were removed.",
        );
    });
    let a = Rc::clone(app);
    st.on_pick_cookies(move || pick_cookies(&a));
}

pub fn load(app: &Rc<ServerPresenter>) {
    list(app);
    if app.model.borrow().bot.session.is_some() && !state(app).get_bot_dirty() {
        request(app, MusicSettingsRequest::Get, "");
    }
}

/// See which bots are there, and how they are.
pub fn list(app: &Rc<ServerPresenter>) {
    #[cfg(test)]
    if app.model.borrow().fake.is_some() {
        return;
    }
    let turn = app.model.borrow().turn;
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.bot_panels().await }, move |app, view| {
        if app.model.borrow().turn != turn {
            return;
        }
        match view {
            Ok(view) => show_list(app, view),
            Err(e) => tracing::debug!("reading the bots failed: {e}"),
        }
    });
}

fn show_list(app: &Rc<ServerPresenter>, view: BotPanelsView) {
    let (mut bots, mut warnings, mut old) = (Vec::new(), Vec::new(), false);
    for bot in view.panels {
        let BotPanel::Music(panel) = bot.panel;
        if let Some(warning) = panel.warning {
            warnings.push((bot.bot_nickname.clone(), warning));
        }
        if panel.settings {
            bots.push((bot.bot_session_id, bot.bot_nickname));
        } else {
            old = true;
        }
    }
    let shown = {
        let ui = &mut app.model.borrow_mut().bot;
        ui.warnings = warnings;
        ui.bots.clone_from(&bots);
        ui.session
    };
    super::show_overview(app);
    let st = state(app);
    st.set_bots(string_model(bots.iter().map(|(_, name)| name.clone())));
    st.set_bot_text(
        match (bots.is_empty(), old) {
            (false, _) => "",
            (true, true) => OUTDATED,
            (true, false) => NONE,
        }
        .into(),
    );
    let index = bots.iter().position(|(id, _)| Some(*id) == shown);
    st.set_bot_index(i32::try_from(index.unwrap_or(0)).unwrap_or(0));
    if index.is_none() {
        // It left, or nothing was shown yet. Its page asks for the rest.
        choose(app, bots.first().map(|(id, _)| *id));
    }
}

fn choose(app: &Rc<ServerPresenter>, session: Option<SessionId>) {
    forget(app);
    app.model.borrow_mut().bot.session = session;
    if state(app).get_page() == ServerPage::Bot {
        request(app, MusicSettingsRequest::Get, "");
    }
}

pub fn forget(app: &ServerPresenter) {
    {
        let ui = &mut app.model.borrow_mut().bot;
        ui.session = None;
        ui.reply = None;
    }
    let st = state(app);
    st.set_bot_ready(false);
    st.set_bot_dirty(false);
    st.set_bot_busy(false);
}

/// `done` is said when it worked.
fn request(app: &Rc<ServerPresenter>, what: MusicSettingsRequest, done: &'static str) {
    let (turn, session) = {
        let ui = app.model.borrow();
        (ui.turn, ui.bot.session)
    };
    let Some(session) = session else { return };
    let st = state(app);
    let saving = matches!(what, MusicSettingsRequest::Save(_));
    st.set_bot_busy(true);
    st.set_error(SharedString::new());
    st.set_message(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let what = BotPanelRequest::Settings(what);
            ctrl.bot_panel_request(session, what).await
        },
        move |app, reply| {
            {
                let ui = app.model.borrow();
                if ui.turn != turn || ui.bot.session != Some(session) {
                    return;
                }
            }
            let st = state(app);
            st.set_bot_busy(false);
            match reply {
                Ok(BotPanelResponse::Settings(reply)) => {
                    // Checking yt-dlp does not undo what is being typed.
                    let keep = !saving && st.get_bot_dirty();
                    show(app, *reply, keep);
                    st.set_message(done.into());
                }
                Ok(BotPanelResponse::Failed { message }) => {
                    failed(app, &ClientError::BotPanel(message));
                }
                Ok(_) => {}
                Err(e) => failed(app, &e),
            }
        },
    );
}

fn show(app: &ServerPresenter, reply: MusicSettingsReply, keep_draft: bool) {
    put(&state(app), &reply);
    app.model.borrow_mut().bot.reply = Some(reply);
    if !keep_draft {
        discard(app);
    }
    state(app).set_bot_ready(true);
    edited(app);
}

fn put(st: &ServerState<'_>, reply: &MusicSettingsReply) {
    st.set_has_cookies(reply.has_cookies);
    let y = &reply.ytdlp;
    st.set_ytdlp_text(ytdlp_text(y).into());
    st.set_ytdlp_warn(y.version.is_none() || !y.has_js_runtime || is_new(y));
    st.set_ytdlp_error(y.error.clone().unwrap_or_default().into());
    st.set_ytdlp_new(y.version.is_none() || is_new(y));
}

/// Fill the form with what the bot said last.
pub fn discard(app: &ServerPresenter) {
    let channels = app.current().map_or_else(Vec::new, |s| s.channels.clone());
    {
        let ui = &mut app.model.borrow_mut().bot;
        let Some(reply) = &ui.reply else { return };
        let (ids, names) = channel_list(&channels, reply.settings.channel_id);
        let data = to_data(&reply.settings, &ids);
        ui.channels = ids;
        let st = state(app);
        st.set_bot_channels(string_model(names));
        st.set_bot(data);
    }
    edited(app);
}

fn edited(app: &ServerPresenter) {
    let ui = &app.model.borrow().bot;
    let Some(reply) = &ui.reply else { return };
    let st = state(app);
    let wanted = read(&st.get_bot(), &reply.settings, &ui.channels);
    st.set_bot_dirty(wanted.as_ref() != Ok(&reply.settings));
    st.set_bot_problem(wanted.err().unwrap_or_default().into());
}

pub fn save(app: &Rc<ServerPresenter>) {
    let wanted = {
        let ui = &app.model.borrow().bot;
        let Some(reply) = &ui.reply else { return };
        read(&state(app).get_bot(), &reply.settings, &ui.channels)
    };
    match wanted {
        Ok(settings) => request(
            app,
            MusicSettingsRequest::Save(Box::new(settings)),
            "Saved.",
        ),
        Err(problem) => state(app).set_bot_problem(problem.into()),
    }
}

fn pick_cookies(app: &Rc<ServerPresenter>) {
    let turn = app.model.borrow().turn;
    app.spawn(
        async {
            let path = crate::dialogs::pick_file("YouTube cookies (cookies.txt)").await?;
            let cookies = read_cookies(&path).await;
            // The picker's own copy.
            #[cfg(target_os = "android")]
            let _ = tokio::fs::remove_file(&path).await;
            Some(cookies)
        },
        move |app, cookies| {
            let page = state(app).get_page();
            if app.model.borrow().turn != turn || !shown(app) || page != ServerPage::Bot {
                return;
            }
            match cookies {
                Some(Ok(cookies)) => request(
                    app,
                    MusicSettingsRequest::SetCookies(Some(cookies)),
                    "The bot uses these cookies from now on.",
                ),
                Some(Err(problem)) => {
                    app.sound(mumina_client_core::SoundCue::Fail);
                    state(app).set_error(problem.into());
                }
                None => {}
            }
        },
    );
}

async fn read_cookies(path: &std::path::Path) -> Result<String, String> {
    use tokio::io::AsyncReadExt as _;
    let unreadable = |e: std::io::Error| format!("The file cannot be read: {e}");
    let limit = MAX_COOKIES_BYTES as u64;
    let file = tokio::fs::File::open(path).await.map_err(unreadable)?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(unreadable)?;
    if bytes.len() as u64 > limit {
        return Err("That file is too large to be a cookies.txt.".into());
    }
    String::from_utf8(bytes).map_err(|_| "That file is not a cookies.txt.".into())
}

/// The channels a bot can sit in, and `chosen` even if it is gone.
fn channel_list(
    channels: &[ChannelInfo],
    chosen: Option<ChannelId>,
) -> (Vec<Option<ChannelId>>, Vec<String>) {
    let mut ids = vec![None];
    let mut names = vec!["The server's default channel".to_string()];
    for channel in channels {
        ids.push(Some(channel.id));
        names.push(channel.name.clone());
    }
    if !ids.contains(&chosen) {
        ids.push(chosen);
        names.push("A channel that was deleted".into());
    }
    (ids, names)
}

fn to_data(s: &MusicBotSettings, channels: &[Option<ChannelId>]) -> BotData {
    let channel = channels.iter().position(|id| *id == s.channel_id);
    BotData {
        channel: i32::try_from(channel.unwrap_or(0)).unwrap_or(0),
        nickname: s.nickname.clone().into(),
        prefix: s.prefix.clone().into(),
        bitrate: s.bitrate_kbps.into(),
        cache_limit: match s.cache_limit_mb {
            0 => String::new(),
            mb => amount::write_mb(mb),
        }
        .into(),
        max_playlist: i32::try_from(s.max_playlist_items).unwrap_or(i32::MAX),
        normalize: s.normalize_loudness,
        autostop: s.autostop_when_empty,
        announce: s.announce_tracks,
        thumbnails: s.thumbnails,
        update_ytdlp: s.update_ytdlp,
    }
}

fn read(
    d: &BotData,
    old: &MusicBotSettings,
    channels: &[Option<ChannelId>],
) -> Result<MusicBotSettings, String> {
    let channel = usize::try_from(d.channel).ok();
    let settings = MusicBotSettings {
        channel_id: channel
            .and_then(|i| channels.get(i).copied())
            .unwrap_or(old.channel_id),
        nickname: d.nickname.trim().into(),
        prefix: d.prefix.trim().into(),
        bitrate_kbps: u16::try_from(d.bitrate).unwrap_or(old.bitrate_kbps),
        cache_limit_mb: amount::read_optional_mb(&d.cache_limit, Some(old.cache_limit_mb))
            .ok_or("Most disk space: write an amount like 20 GB, or nothing.")?
            .unwrap_or(0),
        max_playlist_items: u32::try_from(d.max_playlist).unwrap_or(old.max_playlist_items),
        normalize_loudness: d.normalize,
        autostop_when_empty: d.autostop,
        announce_tracks: d.announce,
        thumbnails: d.thumbnails,
        update_ytdlp: d.update_ytdlp,
    };
    settings.check()?;
    Ok(settings)
}

/// Versions are dates (`2026.12.05`), so they compare as text.
fn is_new(y: &YtDlpStatus) -> bool {
    match (&y.version, &y.latest) {
        (Some(have), Some(latest)) => latest > have,
        _ => false,
    }
}

fn ytdlp_text(y: &YtDlpStatus) -> String {
    let mut text = match &y.version {
        None => "The bot has no yt-dlp that works. Update installs one.".to_string(),
        Some(version) if is_new(y) => format!(
            "The bot uses {version}. {} is out.",
            y.latest.as_deref().unwrap_or_default()
        ),
        Some(version) if y.latest.is_some() => {
            format!("The bot uses {version}, the newest release.")
        }
        Some(version) => format!("The bot uses {version}."),
    };
    if y.version.is_some() && !y.managed {
        text.push_str(" It belongs to the bot's computer. Update gives the bot its own.");
    }
    if !y.has_js_runtime {
        text.push_str(" YouTube also needs Deno, which is not installed on the bot's computer.");
    }
    text
}

#[cfg(test)]
pub(super) fn sample(st: &ServerState<'_>, reply: &MusicSettingsReply, channels: &[ChannelInfo]) {
    put(st, reply);
    let (ids, names) = channel_list(channels, reply.settings.channel_id);
    st.set_bot_channels(string_model(names));
    st.set_bot(to_data(&reply.settings, &ids));
    st.set_most_songs(i32::try_from(MAX_MUSIC_BATCH).unwrap_or(i32::MAX));
    st.set_bot_ready(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: ChannelId, name: &str) -> ChannelInfo {
        ChannelInfo {
            id,
            name: name.into(),
            description: String::new(),
            position: 0,
            is_default: false,
        }
    }

    #[test]
    fn a_form_nobody_touched_changes_nothing() {
        let s = MusicBotSettings {
            channel_id: Some(7),
            cache_limit_mb: 12_345,
            ..MusicBotSettings::default()
        };
        // Its channel was deleted, and that alone is no reason to move it.
        let (ids, names) = channel_list(&[channel(1, "Lobby"), channel(2, "Music")], Some(7));
        assert_eq!(ids, [None, Some(1), Some(2), Some(7)]);
        assert_eq!(names.len(), 4);
        let mut d = to_data(&s, &ids);
        assert_eq!(read(&d, &s, &ids), Ok(s.clone()));
        d.channel = 2;
        d.cache_limit = "".into();
        let new = read(&d, &s, &ids).unwrap();
        assert_eq!((new.channel_id, new.cache_limit_mb), (Some(2), 0));
        d.cache_limit = "lots".into();
        assert!(read(&d, &s, &ids).unwrap_err().starts_with("Most disk"));
    }

    #[test]
    fn ytdlp_says_what_to_do() {
        let mut y = YtDlpStatus {
            version: Some("2026.11.01".into()),
            managed: true,
            has_js_runtime: true,
            ..YtDlpStatus::default()
        };
        assert_eq!(ytdlp_text(&y), "The bot uses 2026.11.01.");
        y.latest = Some("2026.12.05".into());
        assert!(is_new(&y) && ytdlp_text(&y).ends_with("2026.12.05 is out."));
        y.version = y.latest.clone();
        y.managed = false;
        assert!(!is_new(&y) && ytdlp_text(&y).contains("Update gives the bot its own"));
        y.version = None;
        y.has_js_runtime = false;
        assert!(ytdlp_text(&y).contains("Update installs one") && ytdlp_text(&y).contains("Deno"));
    }
}
