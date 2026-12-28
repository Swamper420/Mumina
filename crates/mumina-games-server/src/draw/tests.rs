//! The rooms without a network: a player's queue is a plain channel.
use mumina_draw::wire::{DrawGamePhase, DrawGameSettings, DrawOp, MAX_DRAW_ROOMS};
use tokio::sync::watch;

use super::*;

const ANN: SessionId = 1;
const BO: SessionId = 2;
const CY: SessionId = 3;

struct Rig {
    rooms: Rooms,
    listed: watch::Receiver<()>,
    now: Instant,
}

impl Rig {
    fn new() -> Self {
        let (changed, listed) = watch::channel(());
        Self {
            rooms: Rooms::new(changed),
            listed,
            now: Instant::now(),
        }
    }

    fn enter(
        &mut self,
        id: SessionId,
        door: Door,
        queue: usize,
    ) -> Result<(u64, mpsc::Receiver<DrawGameEvent>), String> {
        let (tx, rx) = mpsc::channel(queue);
        let guest = Guest {
            session_id: id,
            account_id: [id as u8; 32],
            name: format!("P{id}"),
            is_bot: id == CY,
        };
        let token = self.rooms.enter(guest, door, tx, self.now)?;
        Ok((token, rx))
    }

    fn open(&mut self, id: SessionId, name: &str) -> (u32, u64, mpsc::Receiver<DrawGameEvent>) {
        let door = Door::New { name: name.into() };
        let (token, rx) = self.enter(id, door, 64).expect("a new room");
        let room = self.rooms.summaries().last().expect("the room").room_id;
        (room, token, rx)
    }

    fn request(&mut self, id: SessionId, token: u64, request: DrawGameRequest) -> Vec<Solver> {
        self.rooms.request(id, token, request, None, self.now)
    }

    /// Whether the room list changed since the last look.
    fn news(&mut self) -> bool {
        let changed = self.listed.has_changed().expect("the rooms are alive");
        self.listed.borrow_and_update();
        changed
    }
}

fn drain(rx: &mut mpsc::Receiver<DrawGameEvent>) -> Vec<DrawGameEvent> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn players(events: &[DrawGameEvent]) -> Option<Vec<SessionId>> {
    events.iter().rev().find_map(|e| match e {
        DrawGameEvent::State(s) => Some(s.players.iter().map(|p| p.session_id).collect()),
        _ => None,
    })
}

fn refusals(events: &[DrawGameEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, DrawGameEvent::Chat(c) if c.kind == DrawChatKind::Error))
        .count()
}

/// Let whoever draws pick the first word; returns the drawer and the word.
fn choose(
    rig: &mut Rig,
    seats: &mut [(SessionId, u64, &mut mpsc::Receiver<DrawGameEvent>)],
) -> (SessionId, String) {
    let mut word = None;
    for (id, token, rx) in seats.iter_mut() {
        let choices = drain(rx).into_iter().rev().find_map(|e| match e {
            DrawGameEvent::State(s) => match s.phase {
                DrawGamePhase::Choosing { choices, .. } => Some(choices),
                _ => None,
            },
            _ => None,
        });
        if let Some(first) = choices.and_then(|c| c.into_iter().next()) {
            word = Some((*id, *token, first));
        }
    }
    let (drawer, token, word) = word.expect("somebody chooses");
    rig.request(drawer, token, DrawGameRequest::ChooseWord { index: 0 });
    (drawer, word)
}

#[test]
fn a_room_is_listed_until_its_last_player_leaves() {
    let mut rig = Rig::new();
    let (room, ann, mut ra) = rig.open(ANN, " Friday ");
    assert!(rig.news());
    let listed = &rig.rooms.summaries()[0];
    assert_eq!(
        (listed.name.as_str(), listed.host_name.as_str()),
        ("Friday", "P1")
    );
    let (bo, mut rb) = rig.enter(BO, Door::Room(room), 64).expect("join");
    assert!(rig.news());
    assert_eq!(players(&drain(&mut rb)), Some(vec![ANN, BO]));
    assert_eq!(players(&drain(&mut ra)), Some(vec![ANN, BO]));

    // The host leaves: the next player has the room.
    rig.rooms.leave(ANN, Some(ann), rig.now);
    assert_eq!(rig.rooms.summaries()[0].host_name, "P2");
    rig.news();
    rig.rooms.leave(BO, Some(bo), rig.now);
    assert!(rig.news());
    assert!(rig.rooms.summaries().is_empty());
    let gone = rig.enter(CY, Door::Room(room), 64).err();
    assert_eq!(gone.as_deref(), Some("That room has closed."));
}

#[test]
fn a_session_plays_in_one_room() {
    let mut rig = Rig::new();
    let (first, old, mut ra) = rig.open(ANN, "One");
    let (_, mut rb) = rig.enter(BO, Door::Room(first), 64).expect("join");
    drain(&mut ra);
    let (second, new, mut ra2) = rig.open(ANN, "Two");
    assert_ne!(first, second);
    assert!(matches!(&drain(&mut ra)[..], [DrawGameEvent::Error(_)]));
    assert!(ra.is_closed(), "the first stream ends");
    assert_eq!(players(&drain(&mut rb)), Some(vec![BO]));
    assert_eq!(players(&drain(&mut ra2)), Some(vec![ANN]));

    // What is left of the first stream has no say any more.
    rig.request(ANN, old, DrawGameRequest::Guess { text: "hi".into() });
    rig.rooms.leave(ANN, Some(old), rig.now);
    assert!(drain(&mut ra2).is_empty());
    assert_eq!(rig.rooms.summaries().len(), 2);

    // A second stream into the same room keeps the place in it.
    let (_, mut ra3) = rig.enter(ANN, Door::Room(second), 64).expect("again");
    rig.rooms.leave(ANN, Some(new), rig.now);
    assert_eq!(players(&drain(&mut ra3)), Some(vec![ANN]));
    rig.rooms.leave(ANN, None, rig.now);
    assert_eq!(rig.rooms.summaries().len(), 1);
}

#[test]
fn rooms_and_seats_are_limited() {
    let mut rig = Rig::new();
    let mut queues = Vec::new();
    for id in 0..MAX_DRAW_ROOMS as SessionId {
        queues.push(rig.open(100 + id, "").2);
    }
    let door = Door::New {
        name: String::new(),
    };
    assert!(rig.enter(ANN, door, 8).is_err(), "no room for a room");
    let room = rig.rooms.summaries()[0].room_id;
    for id in 1..mumina_draw::MAX_PLAYERS as SessionId {
        queues.push(rig.enter(200 + id, Door::Room(room), 64).expect("a seat").1);
    }
    let full = rig.enter(ANN, Door::Room(room), 8).err();
    assert!(full.is_some_and(|text| text.contains("full")));
    // Refused at the door of a full room, a player keeps the one it has.
    assert!(rig.enter(101, Door::Room(room), 8).is_err());
    assert_eq!(rig.rooms.summaries().len(), MAX_DRAW_ROOMS);
}

#[test]
fn a_slow_player_is_skipped_and_then_caught_up() {
    let mut rig = Rig::new();
    let (room, ann, mut ra) = rig.open(ANN, "Slow");
    let (bo, mut rb) = rig.enter(BO, Door::Room(room), 8).expect("join");
    let settings = DrawGameSettings {
        word_choices: 1,
        ..DrawGameSettings::default()
    };
    rig.request(ANN, ann, DrawGameRequest::Configure { settings });
    rig.request(ANN, ann, DrawGameRequest::Start);
    let (drawer, _) = choose(&mut rig, &mut [(ANN, ann, &mut ra), (BO, bo, &mut rb)]);
    assert_eq!(drawer, ANN, "the host draws first");
    drain(&mut ra);
    drain(&mut rb);

    // Bo reads nothing while Ann draws far more than fits the queue.
    let stroke = DrawOp::Stroke {
        color: 0,
        points: vec![4, 4, 8],
    };
    for _ in 0..50 {
        let ops = vec![stroke.clone()];
        rig.request(ANN, ann, DrawGameRequest::Draw { ops });
    }
    rig.rooms.tick(rig.now);
    let missed = drain(&mut rb);
    assert_eq!(missed.len(), 8, "the full queue, and nothing after it");
    rig.request(
        BO,
        bo,
        DrawGameRequest::Guess {
            text: "zzzzzzzz".into(),
        },
    );
    assert_eq!(drain(&mut ra).len(), 1, "the others play on");
    assert!(drain(&mut rb).is_empty());

    rig.rooms.tick(rig.now);
    let got = drain(&mut rb);
    assert!(
        matches!(&got[..], [DrawGameEvent::State(_), DrawGameEvent::Canvas { ops, .. }] if ops.len() == 50),
        "{got:?}"
    );
    rig.request(
        BO,
        bo,
        DrawGameRequest::Guess {
            text: "zzzzzzzz".into(),
        },
    );
    assert_eq!(drain(&mut rb).len(), 1, "back to normal");
}

#[test]
fn humans_who_guess_the_word_are_named_for_a_hat() {
    let mut rig = Rig::new();
    let (room, ann, mut ra) = rig.open(ANN, "Hats");
    let (bo, mut rb) = rig.enter(BO, Door::Room(room), 64).expect("join");
    let (cy, mut rc) = rig.enter(CY, Door::Room(room), 64).expect("join");
    rig.request(BO, bo, DrawGameRequest::Start);
    assert_eq!(refusals(&drain(&mut rb)), 1, "only the host starts");
    rig.request(ANN, ann, DrawGameRequest::Start);
    let (drawer, word) = choose(
        &mut rig,
        &mut [(ANN, ann, &mut ra), (BO, bo, &mut rb), (CY, cy, &mut rc)],
    );
    assert_eq!(drawer, ANN);
    let guess = || DrawGameRequest::Guess { text: word.clone() };
    assert!(rig.request(CY, cy, guess()).is_empty(), "a bot");
    let solver = Solver {
        session_id: BO,
        account_id: [2; 32],
    };
    assert_eq!(rig.request(BO, bo, guess()), [solver]);

    rig.rooms.rename(BO, "Bob", rig.now);
    let named = drain(&mut ra).iter().rev().any(
        |e| matches!(e, DrawGameEvent::State(s) if s.players.iter().any(|p| p.nickname == "Bob")),
    );
    assert!(named);
}
