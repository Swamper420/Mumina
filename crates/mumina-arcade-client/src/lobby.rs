//! What the server's arcade has to offer right now.

use std::collections::BTreeMap;
use std::sync::Arc;

use mumina_arcade::ARCADE_API;
use mumina_arcade::package::MAX_ICON_BYTES;
use mumina_arcade::wire::{Activity, Game, MAX_GAMES, Open, WatchEvent};
use mumina_client_core::ClientSession;
use mumina_net::read_cbor_frame;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lobby {
    /// The server answered: an empty list means that it has no games.
    pub known: bool,
    pub games: Vec<Game>,
    /// PNGs by game.
    pub icons: BTreeMap<String, Arc<[u8]>>,
    /// What there is to join, with the game's id.
    pub activities: Vec<(String, Activity)>,
    /// What waits for us, by game.
    pub waiting: Vec<(String, String)>,
}

impl Lobby {
    #[must_use]
    pub fn game(&self, id: &str) -> Option<&Game> {
        self.games.iter().find(|game| game.manifest.id == id)
    }

    #[must_use]
    pub fn activity(&self, game: &str, id: u32) -> Option<&Activity> {
        let mut all = self.activities.iter();
        all.find(|(of, activity)| of == game && activity.id == id)
            .map(|(_, activity)| activity)
    }

    /// Why this device can't play `game`, if it can't.
    #[must_use]
    pub fn obstacle(game: &Game, touch: bool) -> Option<&'static str> {
        let manifest = &game.manifest;
        if manifest.api > ARCADE_API {
            Some("Update Mumina to play this game.")
        } else if manifest.check().is_err() {
            Some("This game doesn't work with this version of Mumina.")
        } else if touch && !manifest.touch {
            Some("This game needs a keyboard.")
        } else {
            None
        }
    }

    fn apply(&mut self, event: WatchEvent) {
        match event {
            WatchEvent::Games(mut games) => {
                games.retain(|g| g.manifest.check().is_ok());
                games.truncate(MAX_GAMES);
                self.known = true;
                self.icons
                    .retain(|id, _| games.iter().any(|g| g.manifest.id == *id));
                self.games = games;
            }
            WatchEvent::Icon { game, png } => {
                if png.len() <= MAX_ICON_BYTES
                    && (self.icons.contains_key(&game) || self.icons.len() < MAX_GAMES)
                {
                    self.icons.insert(game, png.into_vec().into());
                }
            }
            WatchEvent::Activities(activities) => self.activities = activities,
            WatchEvent::Waiting(waiting) => self.waiting = waiting,
        }
    }
}

/// Follow the list until the stream ends or `update` returns nothing.
pub(crate) async fn watch(
    session: &ClientSession,
    update: impl Fn(&Lobby) -> Option<()>,
) -> Result<(), String> {
    let (_send, mut recv) = crate::open(session, &Open::Watch).await?;
    let mut lobby = Lobby::default();
    loop {
        let event = read_cbor_frame::<WatchEvent>(&mut recv).await;
        let Some(event) = event.map_err(|e| e.to_string())? else {
            return Err("the server closed it".into());
        };
        lobby.apply(event);
        if update(&lobby).is_none() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_leave_with_their_games() {
        let mut lobby = Lobby::default();
        let icon = |game: &str| WatchEvent::Icon {
            game: game.into(),
            png: vec![1].into(),
        };
        lobby.apply(icon("pong"));
        assert!(!lobby.known && lobby.icons.contains_key("pong"));
        lobby.apply(WatchEvent::Games(Vec::new()));
        assert!(lobby.known && lobby.icons.is_empty());
    }
}
