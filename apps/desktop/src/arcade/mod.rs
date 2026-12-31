//! The Arcade: the games of the connected server, on a page of the main window. A game plays in a
//! window of its own, or over the main window on phones ([`game`]). `mumina-arcade-client`
//! downloads and runs them; a build without the `arcade` feature has none of it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use mumina_arcade_client::mumina_arcade::Rooms;
use mumina_arcade_client::mumina_arcade::wire::{MAX_ROOM_NAME, Place, clean_room_name};
use mumina_arcade_client::{Choice, Lobby};
use mumina_client_core::{ClientController, ClientSnapshot};
use slint::{ComponentHandle, Image, Timer};

use crate::app::ArcadePresenter;
use crate::{ArcadeState, PageId, ServerPage, ServerState, SettingsState};

mod game;
mod keys;
mod page;
mod shell;
#[cfg(target_os = "android")]
pub mod touch;

use game::GameUi;

/// Icon bytes, and the picture made of them.
type Icons = HashMap<String, (Arc<[u8]>, Image)>;

/// UI-thread state (lives in `ArcadePresenter`).
pub struct Arcade {
    client: mumina_arcade_client::Arcade,
    lobby: RefCell<Arc<Lobby>>,
    icons: RefCell<Icons>,
    rooms: RefCell<page::Rooms>,
    /// The games being played: one on phones, any number elsewhere, but each only once.
    games: RefCell<Vec<Rc<GameUi>>>,
    volume: Cell<f32>,
}

impl Arcade {
    /// Call it inside the tokio runtime, on a thread of its own.
    pub fn new(ctrl: &Arc<ClientController>) -> Self {
        let dir = ctrl.config_dir_blocking().join("arcade");
        Self {
            client: mumina_arcade_client::Arcade::new(Arc::clone(ctrl), dir),
            lobby: RefCell::default(),
            icons: RefCell::default(),
            rooms: RefCell::default(),
            games: RefCell::default(),
            volume: Cell::new(1.),
        }
    }

    fn game(&self, id: &str) -> Option<Rc<GameUi>> {
        self.games.borrow().iter().find(|g| g.id == id).cloned()
    }
}

pub fn install(app: &Rc<ArcadePresenter>) {
    macro_rules! on {
        ($global:expr, $setter:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = Rc::downgrade(app);
            $global.$setter(move |$($arg),*| {
                if let Some($app) = weak.upgrade() {
                    $body;
                }
            });
        }};
    }
    let store = app.store();
    on!(store, on_open_arcade, |app| {
        page::show(&app);
        crate::pages::show(&app, PageId::Arcade);
    });
    on!(store, on_open_game, |app, invite| {
        if let Some((game, activity)) = parse_invite(&invite) {
            join(&app, game, activity);
        }
    });
    let page = app.ui.global::<ArcadeState>();
    on!(page, on_back, |app| {
        crate::pages::left(&app, PageId::Arcade);
        crate::pages::hide(&app, PageId::Arcade);
    });
    on!(page, on_play, |app, id| match app.model.game(&id) {
        Some(game) => game.present(),
        None => start(&app, &id, Place::World, None),
    });
    on!(page, on_name_room, |app, id| name_room(&app, &id));
    on!(page, on_open_room, |app| open_room(&app));
    on!(page, on_join, |app, id, activity| {
        if let Ok(activity) = u32::try_from(activity) {
            join(&app, &id, activity);
        }
    });
    on!(page, on_invite, |app, id, activity| {
        if let Ok(activity) = u32::try_from(activity) {
            invite(&app, &id, activity);
        }
    });
    on!(page, on_manage, |app| {
        app.store().invoke_open_settings("general".into());
        app.ui.global::<SettingsState>().set_tab("server".into());
        let server = app.ui.global::<ServerState>();
        server.set_page(ServerPage::Arcade);
    });
    follow_lobby(app);
}

fn follow_lobby(app: &Rc<ArcadePresenter>) {
    let mut lobby = app.model.client.lobby();
    let weak = Rc::downgrade(app);
    let spawned = slint::spawn_local(async move {
        while lobby.changed().await.is_ok() {
            let Some(app) = weak.upgrade() else { return };
            let now = Arc::clone(&lobby.borrow_and_update());
            app.model.lobby.replace(now);
            page::show(&app);
        }
    });
    if let Err(e) = spawned {
        tracing::error!("could not follow the arcade: {e}");
    }
}

/// The controller's state changed.
pub fn on_snapshot(app: &Rc<ArcadePresenter>, snap: &ClientSnapshot) {
    let offered = crate::view::is_connected(snap) && snap.capabilities.arcade;
    let store = app.store();
    store.set_arcade(offered);
    if !offered && store.get_page() == PageId::Arcade {
        crate::pages::hide(app, PageId::Arcade);
    }
    let volume = if snap.self_deafened {
        0.
    } else {
        snap.settings.output_volume_pct as f32 / 100.
    };
    app.model.volume.set(volume);
    for game in &*app.model.games.borrow() {
        game.set_volume(volume);
    }
    page::show(app);
}

/// Join a room, or whatever the game listed under this number.
fn join(app: &Rc<ArcadePresenter>, id: &str, activity: u32) {
    let lobby = Arc::clone(&app.model.lobby.borrow());
    let Some(game) = lobby.game(id) else {
        app.error("This server doesn't have that game any more.");
        return;
    };
    match game.manifest.rooms {
        Rooms::World => start(app, id, Place::World, Some(activity)),
        Rooms::Rooms => start(app, id, Place::Room(activity), Some(activity)),
    }
}

fn start(app: &Rc<ArcadePresenter>, id: &str, place: Place, activity: Option<u32>) {
    let touch = app.ui.global::<crate::Theme>().get_touch();
    let lobby = Arc::clone(&app.model.lobby.borrow());
    let Some(game) = lobby.game(id) else {
        app.error("This server doesn't have that game any more.");
        return;
    };
    if let Some(reason) = Lobby::obstacle(game, touch) {
        app.error(reason);
        return;
    }
    let choice = Choice {
        game: id.to_owned(),
        place,
        activity,
    };
    let running = app.model.game(id);
    if let Some(game) = running {
        game.play(app, choice);
        game.present();
        return;
    }
    if touch {
        // It has the same place on the screen.
        app.model.games.borrow_mut().clear();
    }
    let icon = app.model.icons.borrow().get(id).map(|(_, i)| i.clone());
    match GameUi::open(app, &game.manifest, icon, touch, choice) {
        Ok(game) => app.model.games.borrow_mut().push(game),
        Err(e) => app.error(format!("The game's window could not be opened: {e}")),
    }
    page::show(app);
}

/// A game is over for the player: its window goes away.
fn close(app: &Rc<ArcadePresenter>, number: u64) {
    let closed = {
        let mut games = app.model.games.borrow_mut();
        let at = games.iter().position(|game| game.number == number);
        at.map(|at| games.remove(at))
    };
    let Some(game) = closed else { return };
    game.hide();
    page::show(app);
    // We may be in a callback of its window.
    Timer::single_shot(std::time::Duration::ZERO, move || drop(game));
}

fn name_room(app: &Rc<ArcadePresenter>, id: &str) {
    let lobby = Arc::clone(&app.model.lobby.borrow());
    let Some(game) = lobby.game(id) else { return };
    let page = app.ui.global::<ArcadeState>();
    let me = app.current().and_then(|snap| {
        let me = snap
            .peers
            .iter()
            .find(|p| Some(p.session_id) == snap.session_id)?;
        Some(me.nickname.clone())
    });
    let name = me.map_or_else(|| "New room".into(), |me| format!("{me}'s room"));
    page.set_naming_game(game.manifest.name.as_str().into());
    page.set_room_name(name.chars().take(MAX_ROOM_NAME).collect::<String>().into());
    page.set_naming(id.into());
}

fn open_room(app: &Rc<ArcadePresenter>) {
    let page = app.ui.global::<ArcadeState>();
    let Some(name) = clean_room_name(&page.get_room_name()) else {
        return;
    };
    let id = page.get_naming();
    page.set_naming("".into());
    start(app, &id, Place::NewRoom(name), None);
}

/// Ask everybody in the channel that is open to come and play.
fn invite(app: &Rc<ArcadePresenter>, id: &str, activity: u32) {
    let lobby = Arc::clone(&app.model.lobby.borrow());
    let (Some(game), Some(to_join)) = (lobby.game(id), lobby.activity(id, activity)) else {
        return;
    };
    let Some(channel) = app.selected_channel() else {
        return;
    };
    let body = invite_body(&game.manifest.name, &to_join.title, id, activity);
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.send_chat_message(channel, body, None).await },
        |app, sent| match sent {
            Ok(_) => app.notice("Invited everyone in the channel."),
            Err(e) => app.error(e.to_string()),
        },
    );
}

/// The chat message of an invite. [`crate::chat::rows::strip_invite`] reads it.
fn invite_body(game: &str, title: &str, id: &str, activity: u32) -> String {
    format!("\u{1F3AE} Join \"{title}\" in {game}! [arcade:{id}:{activity}]")
}

fn parse_invite(invite: &str) -> Option<(&str, u32)> {
    let (game, activity) = invite.split_once(':')?;
    Some((game, activity.parse().ok()?))
}

/// The app became active or inactive (phones; windows hear it themselves).
#[cfg(target_os = "android")]
pub fn focus(app: &ArcadePresenter, focused: bool) {
    for game in &*app.model.games.borrow() {
        game.focus(focused);
    }
}

/// Close the games before the runtime shuts down.
pub fn shutdown(app: &ArcadePresenter) {
    let games = app.model.games.take();
    if games.is_empty() {
        return;
    }
    for game in &games {
        game.hide();
    }
    drop(games);
    app.model.client.wait_for_games();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invites_lead_back_to_the_room() {
        let body = invite_body("Pong", "Friday [2]", "pong", 5);
        let (text, invite) = crate::chat::strip_invite(&body).unwrap();
        assert_eq!(text, "\u{1F3AE} Join \"Friday [2]\" in Pong!");
        assert_eq!(parse_invite(&invite), Some(("pong", 5)));
    }
}
