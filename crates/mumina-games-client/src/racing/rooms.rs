//! Hears about race rooms as they open.
use std::sync::Arc;

use mumina_audio::SoundCue;
use mumina_client_core::{ClientController, ClientSession};
use mumina_protocol::{SessionId, StreamKind};
use mumina_racing::wire::{Event, LobbySummary, Request};
use tokio::sync::broadcast;

use crate::GameEvent;
use crate::rooms::{Room, RoomWatch};

impl Room for LobbySummary {
    type Request = Request;
    type Event = Event;
    const KIND: StreamKind = StreamKind::Racing;
    const WATCH: Request = Request::WatchLobbies;

    fn list(event: Event) -> Option<Vec<Self>> {
        match event {
            Event::Lobbies(rooms) => Some(rooms),
            _ => None,
        }
    }

    fn id(&self) -> u32 {
        self.id
    }

    fn host(&self) -> SessionId {
        self.host_id
    }
}

/// Runs until the session ends.
pub(crate) async fn watch_lobbies(
    session: Arc<ClientSession>,
    controller: Arc<ClientController>,
    events: broadcast::Sender<GameEvent>,
) {
    let mut watch = RoomWatch::<LobbySummary>::new(session);
    while let Some((rooms, opened)) = watch.next().await {
        if !opened.is_empty() {
            controller.announce_cue(SoundCue::RaceRoomOpened).await;
        }
        let _ = events.send(GameEvent::RaceRooms { rooms, opened });
    }
}
