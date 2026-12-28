//! Hears about game rooms as they open, over one stream that lasts as long as the session.
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::ClientSession;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{SessionId, StreamKind};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Before asking again when the server ended a stream that had worked.
const RETRY: Duration = Duration::from_secs(10);

/// One room in a game's list, and how to watch that list.
pub(crate) trait Room: Clone {
    type Request: Serialize + Send + Sync;
    type Event: DeserializeOwned;
    const KIND: StreamKind;
    const WATCH: Self::Request;

    fn list(event: Self::Event) -> Option<Vec<Self>>;
    fn id(&self) -> u32;
    fn host(&self) -> SessionId;
}

/// Tells new rooms from known ones.
struct News {
    me: SessionId,
    /// None until the first list: rooms that were there before me are no news.
    known: Option<BTreeSet<u32>>,
}

impl News {
    /// Rooms somebody else opened since the last list.
    fn opened<R: Room>(&mut self, rooms: &[R]) -> Vec<R> {
        let ids = rooms.iter().map(Room::id).collect();
        let Some(known) = self.known.replace(ids) else {
            return Vec::new();
        };
        rooms
            .iter()
            .filter(|r| !known.contains(&r.id()) && r.host() != self.me)
            .cloned()
            .collect()
    }
}

pub(crate) struct RoomWatch<R> {
    session: Arc<ClientSession>,
    news: News,
    /// The sending half only keeps the stream open.
    stream: Option<(quinn::SendStream, quinn::RecvStream)>,
    /// The current stream has brought a list.
    heard: bool,
    rooms: std::marker::PhantomData<fn() -> R>,
}

impl<R: Room> RoomWatch<R> {
    pub(crate) fn new(session: Arc<ClientSession>) -> Self {
        Self {
            news: News {
                me: session.session_id(),
                known: None,
            },
            session,
            stream: None,
            heard: false,
            rooms: std::marker::PhantomData,
        }
    }

    /// Wait for the next list: all rooms, and those somebody else just opened. `None` once
    /// there is nothing more to hear in this session.
    pub(crate) async fn next(&mut self) -> Option<(Vec<R>, Vec<R>)> {
        loop {
            if let Some((_, recv)) = &mut self.stream
                && let Ok(Some(event)) = read_cbor_frame::<R::Event>(recv).await
                && let Some(rooms) = R::list(event)
            {
                self.heard = true;
                let opened = self.news.opened(&rooms);
                return Some((rooms, opened));
            }
            if self.stream.take().is_some() {
                // A server that closes the stream at once is not asked again.
                if !self.heard {
                    return None;
                }
                tokio::time::sleep(RETRY).await;
            }
            self.heard = false;
            self.stream = Some(self.open().await?);
        }
    }

    async fn open(&self) -> Option<(quinn::SendStream, quinn::RecvStream)> {
        let (mut send, recv) = self.session.open_stream(R::KIND).await.ok()?;
        write_cbor_frame(&mut send, &R::WATCH).await.ok()?;
        Some((send, recv))
    }
}

#[cfg(test)]
mod tests {
    use mumina_racing::wire::{LobbySummary, Phase};

    use super::*;

    fn room(id: u32, host_id: SessionId) -> LobbySummary {
        LobbySummary {
            id,
            name: format!("Room {id}"),
            host: String::new(),
            host_id,
            track: String::new(),
            drivers: 1,
            phase: Phase::Lobby,
        }
    }

    #[test]
    fn only_rooms_others_open_later_are_news() {
        let mut news = News { me: 7, known: None };
        let mut opened =
            |list: &[LobbySummary]| news.opened(list).iter().map(|r| r.id).collect::<Vec<_>>();
        assert!(opened(&[room(1, 3)]).is_empty(), "already there");
        assert_eq!(opened(&[room(1, 3), room(2, 4)]), [2]);
        assert!(opened(&[room(1, 3), room(2, 4)]).is_empty());
        assert!(opened(&[room(2, 4), room(3, 7)]).is_empty());
        assert!(
            opened(&[room(3, 4)]).is_empty(),
            "I left my room to somebody"
        );
    }
}
