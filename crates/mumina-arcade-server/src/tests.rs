//! Games made of a few lines of WebAssembly text, played without a network.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_arcade::abi::{ServerCall, ServerEvent, To};
use mumina_arcade::package::Package;
use mumina_arcade::wire::{self, Activity, PlayEvent};
use mumina_arcade::{ARCADE_API, Manifest, Permission, Rooms, encode};

use crate::StreamPeer;
use crate::hub::{Hub, Seat};
use crate::instance::Input;
use crate::outbox::Next;
use crate::store::tests::store;

pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mumina-arcade-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What a game does on events whose name starts with a letter.
enum Does {
    Call(ServerCall),
    Crash,
}

/// A server half that only knows what to do for which first letter of an event's name.
fn server(rules: &[(char, Vec<Does>)]) -> Vec<u8> {
    let mut data = String::new();
    let mut code = String::new();
    let mut at = 1024;
    for (letter, does) in rules {
        let letter = u32::from(*letter);
        let _ = write!(
            code,
            "(if (i32.eq (local.get $name) (i32.const {letter})) (then "
        );
        for does in does {
            match does {
                Does::Crash => code.push_str("unreachable "),
                Does::Call(call) => {
                    let bytes = encode(call);
                    let hex: String = bytes.iter().map(|b| format!("\\{b:02x}")).collect();
                    let _ = write!(data, "(data (i32.const {at}) \"{hex}\") ");
                    let len = bytes.len();
                    let _ = write!(
                        code,
                        "(drop (call $call (i32.const {at}) (i32.const {len}))) "
                    );
                    at += len;
                }
            }
        }
        code.push_str("))\n");
    }
    // Events are {"Name": ...}, so the third byte is the first letter.
    let text = format!(
        "(module
           (import \"mumina_arcade\" \"call\" (func $call (param i32 i32) (result i32)))
           (memory (export \"memory\") 4)
           {data}
           (func (export \"arcade_alloc\") (param i32) (result i32) (i32.const 65536))
           (func (export \"arcade_event\") (param i32 i32) (result i32) (local $name i32)
             (local.set $name (i32.load8_u (i32.const 65538)))
             {code}
             (i32.const 0)))"
    );
    wat::parse_str(text).unwrap()
}

pub(crate) fn game(id: &str, version: &str) -> Package {
    Package {
        manifest: Manifest {
            api: ARCADE_API,
            id: id.into(),
            name: id.to_uppercase(),
            version: version.into(),
            summary: String::new(),
            author: String::new(),
            rooms: Rooms::Rooms,
            max_players: 2,
            touch: true,
            landscape: false,
            gpu: false,
            permissions: Vec::new(),
            listens: Vec::new(),
        },
        icon: Vec::new(),
        server: server(&[]),
        client: b"\0asm".to_vec(),
    }
}

fn say(to: To, text: &str) -> Does {
    Does::Call(ServerCall::Send {
        to,
        data: text.as_bytes().to_vec().into(),
        latest: false,
    })
}

/// A hub that offers `games`.
fn hub(tag: &str, games: &[Package]) -> Arc<Hub> {
    let dir = temp_dir(tag);
    for game in games {
        crate::folder::install(&dir, &game.to_file().unwrap()).unwrap();
    }
    let mut folder = crate::folder::Folder::default();
    folder.scan(&dir, false);
    let hub = Hub::new(dir.clone(), store());
    hub.offer(folder.games());
    let _ = fs::remove_dir_all(dir);
    hub
}

fn join(hub: &Arc<Hub>, session: u16, game: &str, place: wire::Place) -> Result<Seat, String> {
    let peer = StreamPeer {
        session_id: session,
        account_id: [u8::try_from(session).unwrap(); 32],
        display_name: format!("Player {session}"),
        is_admin: false,
    };
    let digest = hub.game(game).unwrap().digest;
    hub.join(&peer, game, digest, place)
}

fn new_room(name: &str) -> wire::Place {
    wire::Place::NewRoom(name.into())
}

async fn heard(seat: &Seat) -> Result<String, String> {
    let next = tokio::time::timeout(Duration::from_secs(20), seat.outbox.next());
    match next.await.expect("the game says something") {
        Next::End(reason) => Err(reason),
        Next::Frame(frame) => match mumina_protocol::decode_cbor_payload(&frame[4..]).unwrap() {
            PlayEvent::Message(data) => Ok(String::from_utf8(data.into_vec()).unwrap()),
            other => panic!("{other:?}"),
        },
    }
}

fn send(seat: &Seat) {
    let turns = Arc::new(tokio::sync::Semaphore::new(1));
    let turn = turns.try_acquire_owned().unwrap();
    let message = Input::Message(seat.player.id, b"x".to_vec(), turn);
    seat.inputs.send(message).unwrap();
}

/// Wait for something that another thread does.
fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_secs(20), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[tokio::test]
async fn a_room_fills_up_and_everyone_hears_the_game() {
    let mut pong = game("pong", "1");
    pong.server = server(&[
        ('J', vec![say(To::Everyone, "hello")]),
        ('M', vec![say(To::EveryoneBut(1), "moved")]),
    ]);
    let hub = hub("rooms", &[pong]);
    let first = join(&hub, 1, "pong", new_room(" Fri\nday ")).unwrap();
    assert_eq!(first.room_name.as_deref(), Some("Fri day"));
    assert_eq!(heard(&first).await.unwrap(), "hello");

    let (_, room) = hub.activities().remove(0);
    let expected = Activity {
        id: first.room,
        title: "Fri day".into(),
        detail: String::new(),
        players: 1,
        max_players: 2,
        open: true,
    };
    assert_eq!(room, expected);

    let second = join(&hub, 2, "pong", wire::Place::Room(room.id)).unwrap();
    assert_eq!(heard(&second).await.unwrap(), "hello");
    assert!(!hub.activities()[0].1.open);
    assert!(
        join(&hub, 3, "pong", wire::Place::Room(room.id)).is_err(),
        "full"
    );
    assert!(
        join(&hub, 3, "pong", wire::Place::Room(99)).is_err(),
        "no such room"
    );
    assert!(join(&hub, 3, "pong", wire::Place::World).is_err());

    send(&first);
    assert_eq!(heard(&second).await.unwrap(), "moved");
    assert_eq!(
        heard(&first).await.unwrap(),
        "hello",
        "not what it sent itself"
    );

    hub.leave(&second);
    assert_eq!(hub.playing("pong"), 1);
    hub.stop_all("restart", Duration::from_secs(20));
    assert_eq!(heard(&first).await, Err("restart".into()));
    assert!(hub.activities().is_empty());
}

#[tokio::test]
async fn a_crash_ends_only_its_own_room() {
    let mut pong = game("pong", "1");
    pong.server = server(&[
        ('J', vec![say(To::Everyone, "hello")]),
        ('M', vec![Does::Crash]),
    ]);
    let hub = hub("crash", &[pong]);
    let one = join(&hub, 1, "pong", new_room("one")).unwrap();
    let two = join(&hub, 2, "pong", new_room("two")).unwrap();
    assert!(heard(&one).await.is_ok() && heard(&two).await.is_ok());
    send(&one);
    let reason = heard(&one).await.unwrap_err();
    assert!(reason.contains("stopped working"), "{reason}");
    assert_eq!(hub.activities().len(), 1);
    let third = join(&hub, 3, "pong", wire::Place::Room(two.room)).unwrap();
    assert!(heard(&third).await.is_ok(), "the other room goes on");
    hub.leave(&one);
}

#[tokio::test]
async fn games_with_presence_run_alone_and_listen_to_others() {
    let mut pong = game("pong", "1");
    pong.server = server(&[(
        'M',
        vec![Does::Call(ServerCall::Publish {
            topic: "won".into(),
            data: vec![7].into(),
        })],
    )]);
    let mut pets = game("pets", "1");
    pets.manifest.rooms = Rooms::World;
    pets.manifest.permissions = vec![Permission::Presence];
    pets.manifest.listens = vec!["pong/won".into()];
    let save = |key: &str| {
        Does::Call(ServerCall::Put {
            key: key.into(),
            value: vec![1].into(),
        })
    };
    let nudge = ServerCall::Nudge {
        account: [5; 32],
        text: Some("hungry".into()),
    };
    pets.server = server(&[('O', vec![Does::Call(nudge)]), ('T', vec![save("prize")])]);
    let hub = hub("presence", &[pong, pets]);
    let saved = |key| hub.store().get("pets", key).unwrap().is_some();

    assert!(hub.waiting([5; 32]).is_empty());
    hub.person(|_| {
        Some(mumina_arcade::abi::Person {
            session: 1,
            account: [5; 32],
            name: "A".into(),
            channel: None,
            bot: false,
        })
    });
    until("it hears who is online", || {
        !hub.waiting([5; 32]).is_empty()
    });
    assert!(hub.waiting([4; 32]).is_empty() && hub.waiting([6; 32]).is_empty());

    let seat = join(&hub, 1, "pong", new_room("a")).unwrap();
    send(&seat);
    until("the other game hears it", || saved("prize"));
    hub.stop_all("bye", Duration::from_secs(20));
}

#[test]
fn an_empty_room_closes_but_never_with_somebody_in_it() {
    let hub = hub("retire", &[game("pong", "1")]);
    let seat = join(&hub, 1, "pong", new_room("a")).unwrap();
    let place = crate::instance::Place {
        game: "pong".into(),
        room: seat.room,
        name: None,
        always_on: false,
    };
    assert!(!hub.retire(&place));
    hub.leave(&seat);
    assert!(hub.retire(&place));
    assert!(join(&hub, 2, "pong", wire::Place::Room(seat.room)).is_err());
    let _ = seat.inputs.send(Input::Event(ServerEvent::Stop));
}

#[tokio::test]
async fn an_update_ends_the_old_version() {
    let hub = hub("update", &[game("pong", "1")]);
    let seat = join(&hub, 1, "pong", new_room("a")).unwrap();
    hub.offer(std::collections::BTreeMap::new());
    assert!(heard(&seat).await.is_err());
    assert!(hub.game("pong").is_none());
}
