//! Pet chickens (`StreamKind::Coop`): hatching, XP, looks, clucks, hats and battles.
//!
//! Chickens are opt-in: an identity gets its egg when it first opens a coop stream. Until then
//! nothing is stored for it, no online time is credited and no neglect clock runs. Identities
//! that already have a chicken are followed from the moment they connect.
//!
//! An identity is an account (`pubkey` holds the account id), which may be connected from several
//! devices at once. Its time counts once, from the first session to the last, and every device
//! with an open stream shows the same chicken, challenges and battle. On the wire a device is
//! always known to itself by its own session id, and an account to others by the lowest session
//! id among its open streams ([`Hub::face`]).
//!
//! One [`Hub`] per server behind a Tokio mutex. Chickens loaded during a run are never evicted,
//! so departed players stay consistent (forfeits, claims, reconnects). Store writes are awaited
//! under the lock so they land in order. Frames are queued with `try_send` under the lock (it
//! never waits), so every stream sees changes in order; a full queue drops that stream. The hub
//! never touches `ServerState`, so the two locks are never held together.

mod battles;
mod neglect;
mod results;
mod roam;
mod solo;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_chicken::RoamWorld;
use mumina_chicken::breeds::{BREEDS, EGG_STYLES};
use mumina_chicken::career::{credit_online, ensure_career};
use mumina_chicken::hats::roll_hat;
use mumina_chicken::learn::{hatch, learn};
use mumina_chicken::rng::Rng;
use mumina_chicken::wire::{
    Chicken, CoopEvent, CoopPlayer, CoopRequest, HatId, MAX_CHICKEN_NAME_CHARS, MAX_HATS, Obituary,
    PATTERN_BYTES, cluck_packets,
};
use mumina_crypto::random_bytes;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{PublicKeyBytes, SessionId};
use tokio::sync::{Mutex, Notify, mpsc};
use tokio::task::JoinHandle;
use tracing::warn;

use crate::store::GameStore;
use battles::{Fight, Pending};
use neglect::{Clock, new_egg, system_clock};

const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const CREDIT_EVERY: Duration = Duration::from_secs(60);
const STREAM_QUEUE: usize = 128;
const UNAVAILABLE: &str = "Your chicken is unavailable right now. Try again later.";

type Reply = Result<(), &'static str>;

/// The outbound half of one coop stream.
#[derive(Clone)]
struct Link {
    tx: mpsc::Sender<CoopEvent>,
    /// Ends the stream (queue full or writer gone).
    kill: Arc<Notify>,
}

impl Link {
    fn send(&self, event: CoopEvent) {
        if self.tx.try_send(event).is_err() {
            self.kill.notify_one();
        }
    }
}

struct Stream {
    pubkey: PublicKeyBytes,
    token: u64,
    link: Link,
    roaming: bool,
    last_roam_act: Option<Instant>,
}

/// Online time is credited per identity, however many sessions it has.
struct Online {
    sessions: u32,
    /// Credited up to here (whole seconds; the remainder stays in the `Instant`).
    since: Instant,
}

/// Shared coop of one server.
pub struct Coop {
    hub: Mutex<Hub>,
}

struct Hub {
    store: GameStore,
    chickens: HashMap<PublicKeyBytes, Chicken>,
    /// Connected human sessions.
    nicknames: HashMap<SessionId, String>,
    /// Current channel of each connected session (`None` = lobby).
    channels: HashMap<SessionId, Option<u16>>,
    online: HashMap<PublicKeyBytes, Online>,
    streams: BTreeMap<SessionId, Stream>,
    /// Active roaming simulations, keyed by channel (`None` = lobby). Present only while at
    /// least one stream in that channel has `roaming == true`.
    rooms: HashMap<Option<u16>, RoamWorld>,
    challenges: Vec<Pending>,
    battles: Vec<Fight>,
    next_token: u64,
    last_credit: Instant,
    last_slow_tick: Instant,
    /// Wall clock for neglect (unix seconds).
    clock: Clock,
    /// When each loaded owner was last connected (unix seconds; mirrors the store).
    last_seen: HashMap<PublicKeyBytes, u64>,
    /// Chickens that died of neglect, until their owner's next stream opens.
    obituaries: HashMap<PublicKeyBytes, Obituary>,
    last_touch: Instant,
}

impl Coop {
    pub fn new(store: GameStore) -> Arc<Self> {
        let now = Instant::now();
        Arc::new(Self {
            hub: Mutex::new(Hub {
                store,
                chickens: HashMap::new(),
                nicknames: HashMap::new(),
                channels: HashMap::new(),
                online: HashMap::new(),
                streams: BTreeMap::new(),
                rooms: HashMap::new(),
                challenges: Vec::new(),
                battles: Vec::new(),
                next_token: 0,
                last_credit: now,
                last_slow_tick: now,
                clock: system_clock(),
                last_seen: HashMap::new(),
                obituaries: HashMap::new(),
                last_touch: now,
            }),
        })
    }

    /// Roaming step (200 ms), challenge expiry, battle deadlines and online time, until aborted.
    pub fn spawn_ticker(self: &Arc<Self>) -> JoinHandle<()> {
        let coop = Arc::clone(self);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(roam::ROAM_TICK);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                let now = Instant::now();
                let mut hub = coop.hub.lock().await;
                hub.step_rooms();
                if now.saturating_duration_since(hub.last_slow_tick) >= Duration::from_secs(1) {
                    hub.last_slow_tick = now;
                    hub.tick(now).await;
                }
            }
        })
    }

    /// A session authenticated (bots are ignored).
    pub async fn connect(
        &self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        nick: String,
        channel_id: Option<u16>,
        bot: bool,
    ) {
        if !bot {
            let now = Instant::now();
            self.hub
                .lock()
                .await
                .connect(id, pubkey, nick, channel_id, now)
                .await;
        }
    }

    /// A session moved to another channel (or lobby when `None`).
    pub async fn set_channel(&self, id: SessionId, channel_id: Option<u16>) {
        self.hub.lock().await.set_channel(id, channel_id);
    }

    /// A session ended: like closing its coop stream, then credit its online time.
    pub async fn disconnect(&self, id: SessionId, pubkey: PublicKeyBytes) {
        let now = Instant::now();
        self.hub.lock().await.disconnect(id, pubkey, now).await;
    }

    pub async fn rename(&self, id: SessionId, nickname: &str) {
        self.hub.lock().await.rename(id, nickname);
    }

    /// A correct Draw & Guess guess: maybe find a hat. Returns the hat found (never one for
    /// somebody without a chicken).
    pub async fn hat_drop(&self, pubkey: PublicKeyBytes) -> Option<HatId> {
        let hat = roll_hat(&mut Rng::new(u64::from_ne_bytes(random_bytes())))?;
        self.hub
            .lock()
            .await
            .give_hat(pubkey, hat)
            .await
            .then_some(hat)
    }

    /// Serve one `StreamKind::Coop` stream until it closes.
    pub async fn serve(
        &self,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        id: SessionId,
        pubkey: PublicKeyBytes,
        bot: bool,
    ) {
        let Ok(Ok(Some(CoopRequest::Hello))) =
            tokio::time::timeout(HELLO_TIMEOUT, read_cbor_frame(&mut recv)).await
        else {
            return;
        };
        let (tx, mut rx) = mpsc::channel(STREAM_QUEUE);
        let link = Link {
            tx,
            kill: Arc::default(),
        };
        let kill = Arc::clone(&link.kill);
        let opened = if bot {
            Err("Bots don't keep chickens")
        } else {
            let now = Instant::now();
            self.hub.lock().await.open(id, pubkey, link, now).await
        };
        let token = match opened {
            Ok(token) => token,
            Err(text) => {
                let _ = write_cbor_frame(&mut send, &CoopEvent::Error(text.into())).await;
                let _ = send.finish();
                return;
            }
        };
        let writer_kill = Arc::clone(&kill);
        let writer = tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                if write_cbor_frame(&mut send, &event).await.is_err() {
                    break;
                }
            }
            writer_kill.notify_one();
            let _ = send.finish();
        });
        // A request is never cancelled halfway: only reading and the kill switch race.
        loop {
            let request = tokio::select! {
                read = read_cbor_frame::<CoopRequest>(&mut recv) => match read {
                    Ok(Some(request)) => request,
                    _ => break,
                },
                () = kill.notified() => break,
            };
            let now = Instant::now();
            self.hub.lock().await.request(id, token, request, now).await;
        }
        let now = Instant::now();
        self.hub
            .lock()
            .await
            .close_stream(id, Some(token), now)
            .await;
        writer.abort();
    }
}

/// Fields other players see. Online time and XP only matter through the level: both tick up
/// every minute and must not cost a broadcast.
fn same_look(a: &Chicken, b: &Chicken) -> bool {
    let badges = |c: &Chicken| c.career.map_or(0, |c| c.badges);
    (a.name == b.name)
        && (a.color, a.hat, a.level(), a.has_cluck, a.wins, a.losses)
            == (b.color, b.hat, b.level(), b.has_cluck, b.wins, b.losses)
        && (a.breed, a.egg_style) == (b.breed, b.egg_style)
        && badges(a) == badges(b)
        && a.pattern == b.pattern
}

/// The look fields of `CoopRequest::Customize`.
struct Style {
    color: u32,
    pattern: Vec<u8>,
    hat: Option<HatId>,
    breed: u8,
    egg_style: u8,
}

impl Hub {
    /// Load the chicken of `pubkey` once per run. `Ok(false)`: it never had one.
    async fn load(&mut self, pubkey: PublicKeyBytes) -> Result<bool, &'static str> {
        if self.chickens.contains_key(&pubkey) {
            return Ok(true);
        }
        let stored = self.store.load_chicken(pubkey).await.map_err(|err| {
            warn!(error = %err, "could not load a chicken");
            UNAVAILABLE
        })?;
        let Some(mut chicken) = stored else {
            return Ok(false);
        };
        // Rows from before careers keep their level; an old egg may hatch right away.
        let migrated = ensure_career(&mut chicken);
        if hatch(&mut chicken) || migrated {
            self.save(&chicken).await;
        }
        self.chickens.insert(pubkey, chicken);
        Ok(true)
    }

    /// The owner opened the coop: load the chicken, or give a first visitor an egg.
    async fn adopt(&mut self, pubkey: PublicKeyBytes, now: Instant) -> Reply {
        if self.load(pubkey).await? {
            return Ok(());
        }
        let egg = new_egg(pubkey);
        self.save(&egg).await;
        self.chickens.insert(pubkey, egg);
        // The time online before the egg doesn't count, and neither do earlier absences.
        if let Some(online) = self.online.get_mut(&pubkey) {
            online.since = now;
        }
        let wall = self.wall_now();
        self.seen(vec![pubkey], wall).await;
        Ok(())
    }

    fn chicken(&self, pubkey: PublicKeyBytes) -> Result<&Chicken, &'static str> {
        self.chickens.get(&pubkey).ok_or(UNAVAILABLE)
    }

    /// Memory is the truth; a failed write is retried by the next save of that chicken.
    async fn save(&self, chicken: &Chicken) {
        if let Err(err) = self.store.save_chicken(chicken).await {
            warn!(error = %err, "could not save a chicken");
        }
    }

    /// Save a changed chicken, push `Me` to its owner and `Players` when others see a change.
    async fn commit(&mut self, chicken: Chicken) {
        self.save(&chicken).await;
        let pubkey = chicken.pubkey;
        let old = self.chickens.insert(pubkey, chicken.clone());
        let hatched_or_changed = old
            .as_ref()
            .is_none_or(|old| old.level().is_none() != chicken.level().is_none());
        let visible = old.is_none_or(|old| !same_look(&old, &chicken));
        self.to_pubkey(pubkey, &CoopEvent::Me(chicken));
        if visible {
            self.broadcast_players();
        }
        if hatched_or_changed {
            let affected: HashSet<Option<u16>> = self
                .streams
                .iter()
                .filter(|(_, s)| s.pubkey == pubkey)
                .map(|(&id, _)| self.channel_of(id))
                .collect();
            for ch in affected {
                self.sync_room(ch, false);
            }
        }
    }

    /// The session id other accounts know `pubkey` by, while it has an open stream.
    fn face(&self, pubkey: &PublicKeyBytes) -> Option<SessionId> {
        self.streams
            .iter()
            .find(|(_, s)| s.pubkey == *pubkey)
            .map(|(&id, _)| id)
    }

    /// The session id the stream of `viewer` is told for `pubkey`.
    fn id_for(&self, viewer: SessionId, pubkey: &PublicKeyBytes) -> Option<SessionId> {
        match self.streams.get(&viewer) {
            Some(own) if own.pubkey == *pubkey => Some(viewer),
            _ => self.face(pubkey),
        }
    }

    fn nick(&self, id: SessionId) -> String {
        self.nicknames
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "Guest".into())
    }

    fn to_session(&self, id: SessionId, event: CoopEvent) {
        if let Some(stream) = self.streams.get(&id) {
            stream.link.send(event);
        }
    }

    fn to_pubkey(&self, pubkey: PublicKeyBytes, event: &CoopEvent) {
        for stream in self.streams.values().filter(|s| s.pubkey == pubkey) {
            stream.link.send(event.clone());
        }
    }

    /// Everyone with an open stream gets everyone else (one entry per identity).
    fn broadcast_players(&self) {
        let mut seen = HashSet::new();
        let mut players = Vec::new();
        for (&session_id, stream) in &self.streams {
            if seen.insert(stream.pubkey)
                && let Some(chicken) = self.chickens.get(&stream.pubkey)
            {
                players.push(CoopPlayer {
                    session_id,
                    nickname: self.nick(session_id),
                    chicken: chicken.clone(),
                    busy: self.busy(&stream.pubkey),
                });
            }
        }
        for stream in self.streams.values() {
            let others = players.iter().filter(|p| p.chicken.pubkey != stream.pubkey);
            stream
                .link
                .send(CoopEvent::Players(others.cloned().collect()));
        }
    }

    async fn connect(
        &mut self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        nick: String,
        channel_id: Option<u16>,
        now: Instant,
    ) {
        self.nicknames.insert(id, nick);
        self.channels.insert(id, channel_id);
        if self.load(pubkey).await == Ok(true) && !self.online.contains_key(&pubkey) {
            self.arrive(pubkey).await;
        }
        self.online
            .entry(pubkey)
            .and_modify(|o| o.sessions += 1)
            .or_insert(Online {
                sessions: 1,
                since: now,
            });
    }

    async fn disconnect(&mut self, id: SessionId, pubkey: PublicKeyBytes, now: Instant) {
        self.close_stream(id, None, now).await;
        self.channels.remove(&id);
        if self.nicknames.remove(&id).is_none() {
            return;
        }
        let Some(online) = self.online.get_mut(&pubkey) else {
            return;
        };
        online.sessions = online.sessions.saturating_sub(1);
        if online.sessions == 0 {
            let secs = now.saturating_duration_since(online.since).as_secs();
            self.online.remove(&pubkey);
            self.add_time(pubkey, secs).await;
            self.leave(pubkey).await;
        }
    }

    fn rename(&mut self, id: SessionId, nickname: &str) {
        if let Some(nick) = self.nicknames.get_mut(&id) {
            nickname.clone_into(nick);
            if self.streams.contains_key(&id) {
                self.broadcast_players();
            }
        }
    }

    /// Credit every online identity up to `now`.
    async fn credit(&mut self, now: Instant) {
        let due: Vec<(PublicKeyBytes, u64)> = self
            .online
            .iter_mut()
            .map(|(&pubkey, online)| {
                let secs = now.saturating_duration_since(online.since).as_secs();
                online.since += Duration::from_secs(secs);
                (pubkey, secs)
            })
            .collect();
        for (pubkey, secs) in due {
            self.add_time(pubkey, secs).await;
        }
    }

    /// `Me` keeps the egg's progress and XP live; `Players` follows only level changes.
    async fn add_time(&mut self, pubkey: PublicKeyBytes, secs: u64) {
        if secs == 0 {
            return;
        }
        let Some(mut chicken) = self.chickens.get(&pubkey).cloned() else {
            return;
        };
        credit_online(&mut chicken, secs);
        hatch(&mut chicken);
        self.commit(chicken).await;
    }

    async fn tick(&mut self, now: Instant) {
        self.expire_challenges(now);
        self.battle_deadlines(now).await;
        let minute = now.saturating_duration_since(self.last_credit) >= CREDIT_EVERY;
        if minute || self.egg_due(now) {
            self.last_credit = now;
            self.credit(now).await;
        }
        self.touch_online(now).await;
    }

    /// Whether a connected owner's egg hatches now, so that it doesn't wait for the next credit.
    fn egg_due(&self, now: Instant) -> bool {
        self.online.iter().any(|(pubkey, online)| {
            let secs = now.saturating_duration_since(online.since).as_secs();
            self.chickens.get(pubkey).is_some_and(|c| {
                c.level().is_none() && c.online_secs.saturating_add(secs) >= c.hatch_secs()
            })
        })
    }

    /// Add `hat` unless there is no chicken or its hat box is full. True when it was added.
    async fn give_hat(&mut self, pubkey: PublicKeyBytes, hat: HatId) -> bool {
        if self.load(pubkey).await != Ok(true) {
            return false;
        }
        let Some(mut chicken) = self.chickens.get(&pubkey).cloned() else {
            return false;
        };
        if chicken.hats.len() >= MAX_HATS {
            return false;
        }
        chicken.hats.push(hat);
        self.commit(chicken).await;
        self.to_pubkey(pubkey, &CoopEvent::HatFound { hat });
        true
    }

    /// Register a stream that said `Hello`. A second stream of a session replaces the first.
    async fn open(
        &mut self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        link: Link,
        now: Instant,
    ) -> Result<u64, &'static str> {
        if !self.nicknames.contains_key(&id) {
            return Err("Your session has ended");
        }
        self.adopt(pubkey, now).await?;
        self.next_token += 1;
        let token = self.next_token;
        let me = CoopEvent::Me(self.chicken(pubkey)?.clone());
        link.send(me);
        if let Some(obituary) = self.take_obituary(pubkey) {
            link.send(obituary);
        }
        let stream = Stream {
            pubkey,
            token,
            link,
            roaming: false,
            last_roam_act: None,
        };
        if let Some(old) = self.streams.insert(id, stream) {
            old.link.kill.notify_one();
        }
        self.broadcast_players();
        self.sync_rooms_of(&pubkey, self.channel_of(id));
        self.refresh_challenges(&pubkey, now);
        if let Some((i, _)) = self.battle_of(&pubkey) {
            self.send_views(&self.battles[i], &[], now);
        }
        Ok(token)
    }

    /// The stream `token` of `id` closed (`None`: whichever is open). With the last stream of an
    /// account its battle is forfeited.
    async fn close_stream(&mut self, id: SessionId, token: Option<u64>, now: Instant) {
        let pubkey = match self.streams.get(&id) {
            Some(s) if token.is_none_or(|t| t == s.token) => s.pubkey,
            _ => return,
        };
        self.streams.remove(&id);
        if self.face(&pubkey).is_none() {
            self.depart(pubkey, now).await;
        }
        self.broadcast_players();
        self.sync_rooms_of(&pubkey, self.channel_of(id));
        self.refresh_challenges(&pubkey, now);
    }

    async fn request(&mut self, id: SessionId, token: u64, request: CoopRequest, now: Instant) {
        let Some(pubkey) = self
            .streams
            .get(&id)
            .filter(|s| s.token == token)
            .map(|s| s.pubkey)
        else {
            return;
        };
        let reply = match request {
            CoopRequest::Hello => Ok(()),
            CoopRequest::Customize {
                name,
                color,
                pattern,
                hat,
                breed,
                egg_style,
            } => {
                let style = Style {
                    color,
                    pattern,
                    hat,
                    breed,
                    egg_style,
                };
                self.customize(pubkey, &name, style).await
            }
            CoopRequest::SetCluck { data } => self.set_cluck(pubkey, data).await,
            CoopRequest::GetCluck { pubkey: of } => self.get_cluck(id, of).await,
            CoopRequest::Learn {
                level,
                pick,
                replace,
            } => self.learn(pubkey, level, pick, replace).await,
            CoopRequest::Challenge { session_id } => self.challenge(pubkey, session_id, now),
            CoopRequest::Answer { from, accept } => self.answer(id, pubkey, from, accept, now),
            CoopRequest::Withdraw => {
                self.withdraw(pubkey, now);
                Ok(())
            }
            CoopRequest::Act(action) => self.act(pubkey, action, now).await,
            CoopRequest::Claim { hat } => self.claim(pubkey, hat, now).await,
            CoopRequest::SetRoaming { enabled } => {
                self.set_roaming(id, enabled);
                Ok(())
            }
            // Older clients still report their cursor; chickens no longer react to it.
            CoopRequest::RoamCursor { .. } => Ok(()),
            CoopRequest::RoamAct(action) => {
                self.roam_act(id, action, now);
                Ok(())
            }
            CoopRequest::Fight(encounter) => self.fight(id, pubkey, encounter, now),
        };
        if let Err(text) = reply {
            self.to_session(id, CoopEvent::Error(text.into()));
        }
    }

    async fn customize(&mut self, pubkey: PublicKeyBytes, name: &str, style: Style) -> Reply {
        let Style {
            color,
            pattern,
            hat,
            breed,
            egg_style,
        } = style;
        if self.busy(&pubkey) {
            return Err("You can't restyle your chicken during a battle");
        }
        let name = name.trim();
        let chars = name.chars().count();
        if chars == 0 || chars > MAX_CHICKEN_NAME_CHARS || name.chars().any(char::is_control) {
            return Err("Chicken names need 1 to 20 characters");
        }
        if color > 0xFF_FFFF {
            return Err("That feather colour is invalid");
        }
        if !pattern.is_empty() && pattern.len() != PATTERN_BYTES {
            return Err("That pattern is invalid");
        }
        if usize::from(breed) >= BREEDS.len() {
            return Err("That breed doesn't exist");
        }
        if usize::from(egg_style) >= EGG_STYLES.len() {
            return Err("That egg style doesn't exist");
        }
        let mut chicken = self.chicken(pubkey)?.clone();
        if hat.is_some_and(|h| !chicken.hats.contains(&h)) {
            return Err("You don't own that hat");
        }
        name.clone_into(&mut chicken.name);
        chicken.color = color;
        chicken.pattern = pattern;
        chicken.hat = hat;
        chicken.breed = breed;
        chicken.egg_style = egg_style;
        self.commit(chicken).await;
        Ok(())
    }

    /// Everyone gets the new cluck so cached copies stay current.
    async fn set_cluck(&mut self, pubkey: PublicKeyBytes, data: Vec<u8>) -> Reply {
        let valid = data.is_empty() || cluck_packets(&data).is_some_and(|p| !p.is_empty());
        if !valid {
            return Err("That cluck recording is invalid");
        }
        let mut chicken = self.chicken(pubkey)?.clone();
        let stored = (!data.is_empty()).then(|| data.clone());
        if let Err(err) = self.store.save_cluck(pubkey, stored).await {
            warn!(error = %err, "could not save a cluck");
            return Err("The server could not save your cluck");
        }
        chicken.has_cluck = !data.is_empty();
        self.commit(chicken).await;
        let event = CoopEvent::Cluck { pubkey, data };
        for stream in self.streams.values() {
            stream.link.send(event.clone());
        }
        Ok(())
    }

    async fn get_cluck(&self, id: SessionId, pubkey: PublicKeyBytes) -> Reply {
        match self.store.load_cluck(pubkey).await {
            Ok(data) => {
                let data = data.unwrap_or_default();
                self.to_session(id, CoopEvent::Cluck { pubkey, data });
                Ok(())
            }
            Err(err) => {
                warn!(error = %err, "could not load a cluck");
                Err("The server could not load that cluck")
            }
        }
    }

    async fn learn(
        &mut self,
        pubkey: PublicKeyBytes,
        level: u8,
        pick: Option<u8>,
        replace: Option<u8>,
    ) -> Reply {
        let mut chicken = self.chicken(pubkey)?.clone();
        learn(&mut chicken, level, pick, replace)?;
        self.commit(chicken).await;
        Ok(())
    }
}
