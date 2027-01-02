//! Which games there are, which of their rooms run, and who plays where.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mumina_arcade::abi::{Account, Person, Player, PlayerId, ServerEvent};
use mumina_arcade::wire::{self, Activity, Game, MAX_GAMES, MAX_ROOMS};
use mumina_arcade::{Permission, Rooms};
use mumina_protocol::SessionId;
use tokio::sync::watch;
use tracing::{error, warn};

use crate::StreamPeer;
use crate::folder::Loaded;
use crate::instance::{self, Input, Place};
use crate::outbox::Outbox;
use crate::store::ArcadeStore;

/// Longest text of a nudge, and of an activity's title or detail, in characters.
const MAX_LINE: usize = 120;
/// Longest pause before a game that has to run all the time starts again after a crash.
const MAX_BACKOFF: Duration = Duration::from_secs(300);
/// Most rooms one account may have created and open at once in a single game.
const MAX_ROOMS_PER_ACCOUNT: usize = 4;
/// Bounded capacity of a room's incoming event queue.
const ROOM_INPUT_CAPACITY: usize = 1024;
/// Most nudges stored per game across all accounts.
const MAX_WAITING_PER_GAME: usize = 1024;
/// Most cross-game topic publishes a game may emit in [`PUBLISH_WINDOW`].
const MAX_PUBLISH_PER_WINDOW: u32 = 100;
const PUBLISH_WINDOW: Duration = Duration::from_secs(10);

/// A room, or the one world of a game without rooms.
struct Room {
    place: Place,
    creator: Option<Account>,
    inputs: SyncSender<Input>,
    players: HashMap<PlayerId, (SessionId, Player)>,
    activities: Vec<Activity>,
}

struct Offered {
    loaded: Arc<Loaded>,
    rooms: BTreeMap<u32, Room>,
    /// Crashes since it last ran for a while.
    crashes: u32,
    start_after: Instant,
    publish_window: Instant,
    publish_count: u32,
}

#[derive(Default)]
struct State {
    games: BTreeMap<String, Offered>,
    people: BTreeMap<SessionId, Person>,
    waiting: BTreeMap<(Account, String), String>,
    last_room: u32,
    last_player: PlayerId,
}

pub(crate) struct Hub {
    pub(crate) dir: PathBuf,
    store: ArcadeStore,
    state: Mutex<State>,
    /// Counts what changed about what watchers see.
    changed: watch::Sender<u64>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

/// A player's place in a game.
pub(crate) struct Seat {
    pub(crate) game: String,
    pub(crate) room: u32,
    pub(crate) room_name: Option<String>,
    pub(crate) player: Player,
    pub(crate) outbox: Arc<Outbox>,
    pub(crate) inputs: SyncSender<Input>,
}

fn short(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(MAX_LINE).collect()
}

impl Offered {
    fn always_on(&self) -> bool {
        self.loaded.manifest.may(Permission::Presence)
    }

    fn tell(&self, event: &ServerEvent) {
        for room in self.rooms.values() {
            let _ = room.inputs.try_send(Input::Event(event.clone()));
        }
    }

    fn stop(&mut self, reason: &str) {
        for room in std::mem::take(&mut self.rooms).into_values() {
            let _ = room.inputs.try_send(Input::Stop(reason.to_owned()));
        }
    }

    fn activities(&self) -> Vec<Activity> {
        let manifest = &self.loaded.manifest;
        if manifest.rooms == Rooms::World {
            let rooms = self.rooms.values();
            return rooms.flat_map(|r| r.activities.clone()).collect();
        }
        let describe = |(id, room): (&u32, &Room)| {
            // Who is in the room is not up to the game.
            let players = u16::try_from(room.players.len()).unwrap_or(u16::MAX);
            let own = room.activities.first();
            Activity {
                id: *id,
                title: room.place.name.clone().unwrap_or_default(),
                detail: own.map(|a| a.detail.clone()).unwrap_or_default(),
                players,
                max_players: manifest.max_players,
                open: players < manifest.max_players && own.is_none_or(|a| a.open),
            }
        };
        self.rooms.iter().map(describe).collect()
    }
}

impl Hub {
    pub(crate) fn new(dir: PathBuf, store: ArcadeStore) -> Arc<Self> {
        Arc::new(Self {
            dir,
            store,
            state: Mutex::default(),
            changed: watch::Sender::new(0),
            threads: Mutex::default(),
        })
    }

    pub(crate) fn store(&self) -> &ArcadeStore {
        &self.store
    }

    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn touch(&self) {
        self.changed.send_modify(|n| *n += 1);
    }

    /// Offer exactly these games from now on.
    pub(crate) fn offer(self: &Arc<Self>, mut games: BTreeMap<String, Arc<Loaded>>) {
        while games.len() > MAX_GAMES {
            if let Some((id, _)) = games.pop_last() {
                warn!(
                    game = id,
                    "too many games in the arcade folder: at most {MAX_GAMES}"
                );
            }
        }
        {
            let mut state = self.state();
            state.games.retain(|id, offered| {
                let reason = match games.get(id) {
                    Some(new) if Arc::ptr_eq(new, &offered.loaded) => return true,
                    Some(_) => "The game was updated. Open it again to play the new version.",
                    None => "The game was taken off the server.",
                };
                offered.stop(reason);
                false
            });
            for (id, loaded) in games {
                state.games.entry(id).or_insert_with(|| Offered {
                    loaded,
                    rooms: BTreeMap::new(),
                    crashes: 0,
                    start_after: Instant::now(),
                    publish_window: Instant::now(),
                    publish_count: 0,
                });
            }
        }
        self.keep_running();
        self.touch();
    }

    /// Start the games that run even when nobody plays.
    pub(crate) fn keep_running(self: &Arc<Self>) {
        let mut state = self.state();
        let State {
            games,
            people,
            last_room,
            ..
        } = &mut *state;
        for offered in games.values_mut() {
            let due = offered.start_after <= Instant::now();
            if offered.always_on() && offered.rooms.is_empty() && due {
                self.start(offered, None, None, people, last_room);
            }
        }
    }

    /// Run another copy of a game. Returns its number.
    fn start(
        self: &Arc<Self>,
        offered: &mut Offered,
        name: Option<String>,
        creator: Option<Account>,
        people: &BTreeMap<SessionId, Person>,
        last_room: &mut u32,
    ) -> Option<u32> {
        *last_room = last_room.wrapping_add(1);
        let place = Place {
            game: offered.loaded.manifest.id.clone(),
            room: *last_room,
            name,
            always_on: offered.always_on(),
        };
        let (inputs, received) = sync_channel(ROOM_INPUT_CAPACITY);
        if place.always_on {
            for person in people.values() {
                let _ = inputs.try_send(Input::Event(ServerEvent::Online(person.clone())));
            }
        }
        let thread = {
            let (hub, loaded, place) =
                (Arc::clone(self), Arc::clone(&offered.loaded), place.clone());
            std::thread::Builder::new()
                .name(format!("arcade-{}", place.game))
                .spawn(move || instance::run(&hub, &loaded, &place, &received))
        };
        let thread = thread
            .inspect_err(|e| error!("could not start a game: {e}"))
            .ok()?;
        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads.retain(|t| !t.is_finished());
            threads.push(thread);
        }
        let room = Room {
            place,
            creator,
            inputs,
            players: HashMap::new(),
            activities: Vec::new(),
        };
        offered.rooms.insert(*last_room, room);
        Some(*last_room)
    }

    /// Let somebody into a game.
    ///
    /// # Errors
    /// Why not, for them to read.
    pub(crate) fn join(
        self: &Arc<Self>,
        peer: &StreamPeer,
        game: &str,
        digest: [u8; 32],
        wanted: wire::Place,
    ) -> Result<Seat, String> {
        const GONE: &str = "This server doesn't have that game any more.";
        let mut state = self.state();
        let State {
            games,
            people,
            last_room,
            last_player,
            ..
        } = &mut *state;
        let offered = games.get_mut(game).ok_or(GONE)?;
        if offered.loaded.digest != digest {
            return Err("The game was just updated. Open it again.".into());
        }
        let manifest = &offered.loaded.manifest;
        let max_players = usize::from(manifest.max_players);
        let room = match (manifest.rooms, wanted) {
            (Rooms::World, wire::Place::World) => match offered.rooms.keys().next() {
                Some(room) => Some(*room),
                None if offered.start_after > Instant::now() => {
                    return Err("The game just stopped. Try again in a moment.".into());
                }
                None => self.start(offered, None, None, people, last_room),
            },
            (Rooms::Rooms, wire::Place::Room(room)) => {
                let there = offered.rooms.contains_key(&room);
                Some(there.then_some(room).ok_or("That room has closed.")?)
            }
            (Rooms::Rooms, wire::Place::NewRoom(name)) => {
                if offered.rooms.len() >= MAX_ROOMS {
                    return Err("There are too many rooms already. Join one of them.".into());
                }
                let own_rooms = offered
                    .rooms
                    .values()
                    .filter(|r| r.creator == Some(peer.account_id))
                    .count();
                if own_rooms >= MAX_ROOMS_PER_ACCOUNT {
                    return Err("You already have too many rooms open. Join one of them.".into());
                }
                let name = wire::clean_room_name(&name)
                    .unwrap_or_else(|| format!("{}'s room", peer.display_name));
                self.start(
                    offered,
                    Some(name),
                    Some(peer.account_id),
                    people,
                    last_room,
                )
            }
            _ => return Err("The game was just updated. Open it again.".into()),
        };
        let room = room.ok_or("The server could not start the game.")?;
        let room = offered.rooms.get_mut(&room).ok_or(GONE)?;
        if room.players.len() >= max_players {
            return Err("The game is full.".into());
        }
        *last_player = last_player.wrapping_add(1);
        let player = Player {
            id: *last_player,
            account: peer.account_id,
            name: peer.display_name.clone(),
            admin: peer.is_admin,
        };
        let outbox = Arc::new(Outbox::default());
        let join = Input::Join(player.clone(), Arc::clone(&outbox));
        if room.inputs.try_send(join).is_err() {
            return Err("The game is too busy right now. Try again.".into());
        }
        room.players
            .insert(player.id, (peer.session_id, player.clone()));
        let seat = Seat {
            game: game.to_owned(),
            room: room.place.room,
            room_name: room.place.name.clone(),
            player,
            outbox,
            inputs: room.inputs.clone(),
        };
        drop(state);
        self.touch();
        Ok(seat)
    }

    pub(crate) fn leave(&self, seat: &Seat) {
        let mut state = self.state();
        let offered = state.games.get_mut(&seat.game);
        // The room may be gone, or belong to an older version of the game.
        if let Some(room) = offered.and_then(|o| o.rooms.get_mut(&seat.room)) {
            room.players.remove(&seat.player.id);
        }
        let _ = seat
            .inputs
            .try_send(Input::Event(ServerEvent::Leave(seat.player.id)));
        drop(state);
        self.touch();
    }

    /// Take a room off the list if nobody is in it. Returns whether it is off.
    pub(crate) fn retire(&self, place: &Place) -> bool {
        let mut state = self.state();
        let Some(offered) = state.games.get_mut(&place.game) else {
            return true;
        };
        if offered
            .rooms
            .get(&place.room)
            .is_some_and(|room| !room.players.is_empty())
        {
            return false;
        }
        offered.rooms.remove(&place.room);
        drop(state);
        self.touch();
        true
    }

    /// A room is over. Nobody can join it after this.
    pub(crate) fn ended(&self, place: &Place, crashed: bool) {
        let mut state = self.state();
        if let Some(offered) = state.games.get_mut(&place.game)
            && offered.rooms.remove(&place.room).is_some()
        {
            // A game that ran for longer than the longest pause is fine again.
            if offered.start_after.elapsed() > MAX_BACKOFF {
                offered.crashes = 0;
            }
            if crashed {
                offered.crashes += 1;
            }
            let pause = Duration::from_secs(2 << offered.crashes.min(10)).min(MAX_BACKOFF);
            offered.start_after = Instant::now() + pause;
        }
        drop(state);
        self.touch();
    }

    pub(crate) fn set_activities(&self, place: &Place, mut activities: Vec<Activity>) {
        for activity in &mut activities {
            activity.title = short(&activity.title);
            activity.detail = short(&activity.detail);
        }
        let mut state = self.state();
        let offered = state.games.get_mut(&place.game);
        let Some(room) = offered.and_then(|o| o.rooms.get_mut(&place.room)) else {
            return;
        };
        if room.activities != activities {
            room.activities = activities;
            drop(state);
            self.touch();
        }
    }

    pub(crate) fn nudge(&self, game: &str, account: Account, text: Option<String>) {
        let who = (account, game.to_owned());
        let mut state = self.state();
        match text {
            Some(text) => {
                if !state.waiting.contains_key(&who) {
                    let count = state.waiting.keys().filter(|(_, g)| g == game).count();
                    if count >= MAX_WAITING_PER_GAME {
                        return;
                    }
                }
                state.waiting.insert(who, short(&text));
            }
            None => {
                state.waiting.remove(&who);
            }
        }
        drop(state);
        self.touch();
    }

    pub(crate) fn publish(&self, game: &str, topic: &str, data: &[u8]) {
        let topic = format!("{game}/{topic}");
        let mut state = self.state();
        let Some(sender) = state.games.get_mut(game) else {
            return;
        };
        if sender.publish_window.elapsed() > PUBLISH_WINDOW {
            sender.publish_window = Instant::now();
            sender.publish_count = 0;
        }
        if sender.publish_count >= MAX_PUBLISH_PER_WINDOW {
            return;
        }
        sender.publish_count += 1;
        for offered in state.games.values() {
            if offered.loaded.manifest.listens.contains(&topic) {
                offered.tell(&ServerEvent::Topic {
                    topic: topic.clone(),
                    data: data.to_vec().into(),
                });
            }
        }
    }

    /// Somebody connected, or something about them changed.
    pub(crate) fn person(
        &self,
        change: impl FnOnce(&mut BTreeMap<SessionId, Person>) -> Option<Person>,
    ) {
        let mut state = self.state();
        let State { games, people, .. } = &mut *state;
        let Some(person) = change(people) else { return };
        for offered in games.values_mut() {
            if offered.always_on() {
                offered.tell(&ServerEvent::Online(person.clone()));
            }
            for room in offered.rooms.values_mut() {
                let mine = room.players.values_mut();
                for (_, player) in mine.filter(|(session, _)| u32::from(*session) == person.session)
                {
                    if player.name != person.name {
                        player.name.clone_from(&person.name);
                        let changed = ServerEvent::Changed(player.clone());
                        let _ = room.inputs.try_send(Input::Event(changed));
                    }
                }
            }
        }
    }

    pub(crate) fn person_left(&self, session: SessionId) {
        let mut state = self.state();
        if state.people.remove(&session).is_some() {
            for offered in state.games.values().filter(|o| o.always_on()) {
                offered.tell(&ServerEvent::Offline(session.into()));
            }
        }
    }

    pub(crate) fn games(&self) -> Vec<Arc<Loaded>> {
        let state = self.state();
        state
            .games
            .values()
            .map(|o| Arc::clone(&o.loaded))
            .collect()
    }

    pub(crate) fn game(&self, id: &str) -> Option<Arc<Loaded>> {
        self.state().games.get(id).map(|o| Arc::clone(&o.loaded))
    }

    pub(crate) fn activities(&self) -> Vec<(String, Activity)> {
        let state = self.state();
        let games = state.games.iter();
        games
            .flat_map(|(id, o)| o.activities().into_iter().map(|a| (id.clone(), a)))
            .collect()
    }

    pub(crate) fn waiting(&self, account: Account) -> Vec<(String, String)> {
        let state = self.state();
        let mine = state.waiting.range((account, String::new())..);
        mine.take_while(|((who, _), _)| *who == account)
            .filter(|((_, game), _)| state.games.contains_key(game))
            .map(|((_, game), text)| (game.clone(), text.clone()))
            .collect()
    }

    /// People in the rooms of a game.
    pub(crate) fn playing(&self, id: &str) -> usize {
        let state = self.state();
        let rooms = state
            .games
            .get(id)
            .into_iter()
            .flat_map(|o| o.rooms.values());
        rooms.map(|r| r.players.len()).sum()
    }

    /// Let every game save what it has to, for at most `patience`. Blocking.
    pub(crate) fn stop_all(&self, reason: &str, patience: Duration) {
        for offered in self.state().games.values_mut() {
            offered.stop(reason);
        }
        let threads = {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *threads)
        };
        let until = Instant::now() + patience;
        while Instant::now() < until && !threads.iter().all(JoinHandle::is_finished) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

pub(crate) fn describe(loaded: &Loaded) -> Game {
    Game {
        manifest: loaded.manifest.clone(),
        digest: loaded.digest,
        download_bytes: loaded.download.len() as u64,
    }
}
