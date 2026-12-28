//! The Arcade: racing, Draw & Guess and Chickens, each in its own window and opened from one menu
//! of the main window. Everything the app keeps for the games hangs off [`Arcade`], so a build
//! without the `games` feature has none of it.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{ClientController, ClientSnapshot};
use mumina_games_client::{GameEvent, GamesClient, GamesSnapshot};
use mumina_games_ui::{Theme, UiSound};
use mumina_protocol::ServerCapabilities;
use slint::{ComponentHandle, Global};
use tokio::sync::broadcast::error::RecvError;

use crate::MenuState;
use crate::app::ArcadeMenu;

/// `MenuState.kind` of the Arcade menu.
const MENU: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Racing,
    Draw,
    Chickens,
}

impl Game {
    const ALL: [Self; 3] = [Self::Racing, Self::Draw, Self::Chickens];

    /// Whether to show the game: always, unless the connected server doesn't offer it.
    pub fn available(self, snap: &ClientSnapshot) -> bool {
        let connected = crate::view::is_connected(snap);
        self.offered_by(connected.then_some(&snap.capabilities))
    }

    fn offered_by(self, server: Option<&ServerCapabilities>) -> bool {
        server.is_none_or(|offered| match self {
            Self::Racing => offered.racing,
            Self::Draw => offered.draw,
            Self::Chickens => offered.chickens,
        })
    }
}

/// UI-thread state of the games (lives in `ArcadeMenu`).
pub struct Arcade {
    client: GamesClient,
    /// The open Draw & Guess rooms, as last heard.
    pub snap: RefCell<GamesSnapshot>,
    /// Numbers the requests for `snap`, so an answer that comes late can't undo a newer one.
    asked: Cell<u64>,
    applied: Cell<u64>,
    pub draw: RefCell<Option<Rc<crate::draw::DrawUi>>>,
    pub racing: RefCell<Option<Rc<crate::racing::Game>>>,
    pub coop: crate::coop::CoopUi,
    main_focused: Cell<bool>,
    coop_focused: Cell<bool>,
}

impl Arcade {
    /// Call it inside the tokio runtime.
    pub fn new(ctrl: &Arc<ClientController>) -> Self {
        Self {
            client: GamesClient::new(Arc::clone(ctrl)),
            snap: RefCell::default(),
            asked: Cell::default(),
            applied: Cell::default(),
            draw: RefCell::default(),
            racing: RefCell::default(),
            coop: crate::coop::CoopUi::default(),
            // Until a focus event says otherwise.
            main_focused: Cell::new(true),
            coop_focused: Cell::new(false),
        }
    }

    pub fn main_focus(&self, focused: bool) {
        self.main_focused.set(focused);
        self.tell_focus();
    }

    pub fn coop_focus(&self, focused: bool) {
        self.coop_focused.set(focused);
        self.tell_focus();
    }

    /// Chicken sounds play while the main or the Chickens window has focus.
    fn tell_focus(&self) {
        self.client
            .set_window_focused(self.main_focused.get() || self.coop_focused.get());
    }
}

impl ArcadeMenu {
    pub fn games(&self) -> GamesClient {
        self.model.client.clone()
    }
}

pub fn install(app: &Rc<ArcadeMenu>) {
    let store = app.store();
    match app.snapshot() {
        Some(snap) => show_offered(app, &snap),
        None => store.set_arcade(!app.ui.global::<crate::Theme>().get_touch()),
    }
    show_waiting(app);
    let weak = Rc::downgrade(app);
    store.on_open_arcade_menu(move |x, y| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let menu = app.ui.global::<MenuState>();
        menu.set_title("Arcade".into());
        menu.set_x(x);
        menu.set_y(y);
        menu.set_kind(MENU);
    });
    let weak = Rc::downgrade(app);
    store.on_open_arcade(move |game| {
        // Past the menu's own click: the menu item that raised this is going away.
        let weak = weak.clone();
        slint::Timer::single_shot(Duration::ZERO, move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let game = match game {
                1 => Game::Racing,
                2 => Game::Draw,
                _ => Game::Chickens,
            };
            if app.snapshot().is_some_and(|snap| !game.available(&snap)) {
                app.error("This server doesn't offer that game.");
                return;
            }
            match game {
                Game::Racing => crate::racing::show_window(&app),
                Game::Draw => crate::draw::show_window(&app),
                Game::Chickens => crate::coop::show_window(&app),
            }
        });
    });
    let weak = Rc::downgrade(app);
    store.on_open_game(move |room_id| {
        if let (Some(app), Ok(room_id)) = (weak.upgrade(), u32::try_from(room_id)) {
            crate::draw::open_game(&app, room_id);
        }
    });
    start_event_pump(app);
}

fn start_event_pump(app: &Rc<ArcadeMenu>) {
    let mut rx = app.model.client.subscribe();
    let app = Rc::clone(app);
    let spawned = slint::spawn_local(async move {
        loop {
            match rx.recv().await {
                Ok(event) => on_event(&app, event),
                Err(RecvError::Lagged(n)) => {
                    tracing::debug!("UI lagged {n} game events; resyncing");
                    refresh(&app);
                    let draw = app.model.draw.borrow().clone();
                    if let Some(draw) = draw {
                        draw.resync(&app);
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
    if let Err(e) = spawned {
        tracing::error!("could not start the game event pump: {e}");
    }
}

fn on_event(app: &Rc<ArcadeMenu>, event: GameEvent) {
    match event {
        GameEvent::DrawGame(env) => {
            let draw = app.model.draw.borrow().clone();
            if let Some(draw) = draw {
                draw.on_event(app, env);
            }
        }
        GameEvent::RaceRooms { opened, .. } => {
            if let Some(room) = opened.first() {
                app.notice(format!(
                    "{} opened the race room \"{}\" ({})",
                    room.host, room.name, room.track
                ));
            }
        }
    }
}

/// The controller's state changed, and the games' part may have with it.
pub fn on_snapshot(app: &Rc<ArcadeMenu>, snap: &ClientSnapshot) {
    crate::coop::on_snapshot(app, snap);
    crate::draw::on_snapshot(app, snap);
    show_offered(app, snap);
    refresh(app);
}

/// Hide the games this server doesn't offer.
fn show_offered(app: &ArcadeMenu, snap: &ClientSnapshot) {
    let touch = app.ui.global::<crate::Theme>().get_touch();
    let any = Game::ALL.iter().any(|game| game.available(snap));
    let store = app.store();
    store.set_arcade(!touch && any);
    store.set_arcade_racing(Game::Racing.available(snap));
    store.set_arcade_draw(Game::Draw.available(snap));
    store.set_arcade_chickens(Game::Chickens.available(snap));
}

/// Fetch the games' snapshot and apply it.
fn refresh(app: &Rc<ArcadeMenu>) {
    let number = app.model.asked.get() + 1;
    app.model.asked.set(number);
    let games = app.games();
    app.spawn(async move { games.snapshot().await }, move |app, games| {
        let applied = &app.model.applied;
        if number > applied.get() {
            applied.set(number);
            apply(app, games);
        }
    });
}

fn apply(app: &Rc<ArcadeMenu>, games: GamesSnapshot) {
    if *app.model.snap.borrow() == games {
        return;
    }
    let rooms: HashSet<u32> = games.draw_rooms.iter().map(|room| room.room_id).collect();
    app.model.snap.replace(games);
    app.set_games(rooms);
    show_waiting(app);
    if let Some(snap) = app.snapshot() {
        crate::draw::on_snapshot(app, &snap);
    }
}

/// Mirror what waits for an answer onto the Arcade button: chicken challenges, and Draw & Guess
/// rooms somebody else has open.
pub fn show_waiting(app: &ArcadeMenu) {
    let games = {
        let snap = app.model.snap.borrow();
        snap.draw_rooms
            .iter()
            .filter(|room| Some(room.room_id) != snap.draw_room_id)
            .count() as i32
    };
    let challenges = crate::coop::challenges(app);
    let store = app.store();
    store.set_arcade_games(games);
    store.set_arcade_challenges(challenges);
    store.set_arcade_tip(tip(challenges, games).into());
}

fn tip(challenges: i32, games: i32) -> String {
    let mut lines = vec!["Race, Draw & Guess and Chickens".to_owned()];
    match challenges {
        0 => {}
        1 => lines.push("A player challenges your chicken to a battle".into()),
        n => lines.push(format!("{n} players challenge your chicken to a battle")),
    }
    match games {
        0 => {}
        1 => lines.push("A Draw & Guess room is open".into()),
        n => lines.push(format!("{n} Draw & Guess rooms are open")),
    }
    lines.join("\n")
}

/// Bring what is shared with the main window into a new game window. Slint generates globals per
/// crate and keeps a copy per window, so the games' `Theme` and `UiSound` start out unset.
pub fn dress<W>(app: &ArcadeMenu, window: &W)
where
    W: ComponentHandle,
    for<'a> Theme<'a>: Global<'a, W>,
    for<'a> UiSound<'a>: Global<'a, W>,
{
    let touch = app.ui.global::<crate::Theme>().get_touch();
    window.global::<Theme<'_>>().set_touch(touch);
    let ctrl = app.ctrl();
    window
        .global::<UiSound<'_>>()
        .on_play(move |id| crate::sound::play(&ctrl, id));
}

/// Show a game window and bring it to the front, also from the taskbar.
pub fn present<W: ComponentHandle>(window: &W) {
    window.window().set_minimized(false);
    crate::pages::focus(window);
}

/// Close the game windows before the runtime shuts down.
pub fn shutdown(app: &ArcadeMenu) {
    let draw = app.model.draw.borrow_mut().take();
    if let Some(draw) = draw {
        draw.close();
    }
    app.model.racing.borrow_mut().take();
    app.model.coop.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_says_who_is_waiting() {
        assert_eq!(tip(0, 0), "Race, Draw & Guess and Chickens");
        assert_eq!(
            tip(1, 2),
            "Race, Draw & Guess and Chickens\nA player challenges your chicken to a battle\n\
             2 Draw & Guess rooms are open"
        );
    }

    #[test]
    fn only_a_connected_server_takes_games_away() {
        assert!(Game::ALL.iter().all(|game| game.offered_by(None)));
        let server = ServerCapabilities {
            draw: true,
            ..ServerCapabilities::default()
        };
        assert!(Game::Draw.offered_by(Some(&server)));
        assert!(!Game::Racing.offered_by(Some(&server)));
        assert!(!Game::Chickens.offered_by(Some(&server)));
    }
}
