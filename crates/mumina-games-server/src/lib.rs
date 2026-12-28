//! Server side of the optional Mumina games: race lobbies, Draw & Guess and pet chickens.
//!
//! `mumina-server` links this crate behind its `games` feature and never the other way round.
//! The server hands over its database ([`GameStore`]), the games' streams and what happens to its
//! sessions; everything goes through [`Games`].

mod coop;
mod draw;
mod racing;
mod room_list;
mod store;

use std::sync::Arc;

use mumina_net::quinn;
use mumina_protocol::{AccountId, ChannelId, ServerCapabilities, SessionId, StreamKind};
use tokio::task::JoinHandle;

use coop::Coop;
use draw::DrawRoomHub;
use racing::RacingHub;

pub use store::{GameError, GameStore};

/// Which games a server offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offered {
    pub racing: bool,
    pub draw: bool,
    pub chickens: bool,
}

/// The session behind a game stream.
pub struct StreamPeer {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub display_name: String,
    pub is_admin: bool,
    pub is_bot: bool,
}

/// All games of one server.
pub struct Games {
    store: GameStore,
    racing: Option<RacingHub>,
    draw: Option<Arc<DrawRoomHub>>,
    coop: Option<Arc<Coop>>,
}

impl Games {
    /// Set up the offered games. Blocking (database).
    ///
    /// # Errors
    /// Database failure.
    pub fn open(store: GameStore, offered: Offered) -> Result<Self, GameError> {
        if !offered.chickens {
            store.pause_neglect()?;
        }
        Ok(Self {
            racing: offered.racing.then(RacingHub::new),
            draw: offered.draw.then(DrawRoomHub::new),
            coop: offered.chickens.then(|| Coop::new(store.clone())),
            store,
        })
    }

    /// The games' part of what the server tells its clients it offers.
    #[must_use]
    pub fn offered(&self) -> ServerCapabilities {
        ServerCapabilities {
            racing: self.racing.is_some(),
            draw: self.draw.is_some(),
            chickens: self.coop.is_some(),
            ..ServerCapabilities::default()
        }
    }

    /// Whether streams of `kind` are served.
    #[must_use]
    pub fn offers(&self, kind: StreamKind) -> bool {
        match kind {
            StreamKind::Racing | StreamKind::TrackLibrary => self.racing.is_some(),
            StreamKind::DrawGame | StreamKind::DrawWordLists => self.draw.is_some(),
            StreamKind::Coop => self.coop.is_some(),
            _ => false,
        }
    }

    /// Start the games' timers and what one game does for another; they run until aborted.
    /// Call it once, inside a tokio runtime.
    pub fn spawn_tickers(&self) -> Vec<JoinHandle<()>> {
        let mut tasks = Vec::new();
        if let Some(draw) = &self.draw {
            tasks.push(tokio::spawn(Arc::clone(draw).run_timers()));
            if let Some(coop) = &self.coop {
                let rewards = Arc::clone(draw).reward_solvers(Arc::clone(coop));
                tasks.push(tokio::spawn(rewards));
            }
        }
        tasks.extend(self.coop.as_ref().map(Coop::spawn_ticker));
        tasks
    }

    /// Serve one game stream until it closes. Streams [`Games::offers`] denies are dropped.
    pub async fn serve(
        &self,
        kind: StreamKind,
        send: quinn::SendStream,
        recv: quinn::RecvStream,
        peer: StreamPeer,
    ) {
        match kind {
            StreamKind::Racing => {
                if let Some(racing) = &self.racing {
                    racing
                        .serve(send, recv, peer.session_id, peer.display_name)
                        .await;
                }
            }
            StreamKind::TrackLibrary => {
                if self.racing.is_some() {
                    racing::library(send, recv, &self.store, peer.account_id).await;
                }
            }
            StreamKind::DrawGame => {
                if let Some(draw) = &self.draw {
                    draw.serve(send, recv, peer, &self.store).await;
                }
            }
            StreamKind::DrawWordLists => {
                if self.draw.is_some() {
                    let (account_id, is_admin) = (peer.account_id, peer.is_admin);
                    draw::word_lists::serve(send, recv, &self.store, account_id, is_admin).await;
                }
            }
            StreamKind::Coop => {
                if let Some(coop) = &self.coop {
                    coop.serve(send, recv, peer.session_id, peer.account_id, peer.is_bot)
                        .await;
                }
            }
            _ => {}
        }
    }

    /// A session authenticated. An account may have several at once; [`Games::disconnected`]
    /// must follow for each.
    pub async fn connected(
        &self,
        id: SessionId,
        account_id: AccountId,
        display_name: String,
        channel_id: Option<ChannelId>,
        is_bot: bool,
    ) {
        if let Some(coop) = &self.coop {
            coop.connect(id, account_id, display_name, channel_id, is_bot)
                .await;
        }
    }

    /// A session ended.
    pub async fn disconnected(&self, id: SessionId, account_id: AccountId) {
        if let Some(draw) = &self.draw {
            draw.disconnected(id);
        }
        if let Some(coop) = &self.coop {
            coop.disconnect(id, account_id).await;
        }
    }

    /// A session moved to another channel (`None`: the lobby).
    pub async fn moved(&self, id: SessionId, channel_id: Option<ChannelId>) {
        if let Some(coop) = &self.coop {
            coop.set_channel(id, channel_id).await;
        }
    }

    /// A session shows another name. Call it for every session of a renamed account.
    pub async fn renamed(&self, id: SessionId, display_name: &str) {
        if let Some(draw) = &self.draw {
            draw.rename(id, display_name);
        }
        if let Some(coop) = &self.coop {
            coop.rename(id, display_name).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_offered_games_are_announced_and_served() {
        let dir = std::env::temp_dir().join(format!("mumina-offered-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = GameStore::open_in_dir(&dir).unwrap();
        let open = |racing, draw, chickens| {
            let offered = Offered {
                racing,
                draw,
                chickens,
            };
            Games::open(store.clone(), offered).unwrap()
        };
        let games = open(false, true, false);
        let expected = ServerCapabilities {
            draw: true,
            ..ServerCapabilities::default()
        };
        assert_eq!(games.offered(), expected);
        assert!(games.offers(StreamKind::DrawGame) && games.offers(StreamKind::DrawWordLists));
        assert!(!games.offers(StreamKind::Racing) && !games.offers(StreamKind::Coop));
        let none = open(false, false, false);
        assert_eq!(none.offered(), ServerCapabilities::default());
        assert!(!none.offers(StreamKind::DrawGame));
        drop((games, none, store));
        let _ = std::fs::remove_dir_all(dir);
    }
}
