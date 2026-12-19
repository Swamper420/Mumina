//! Optional pet-chicken stream (`StreamKind::Coop`). Rules, moves and sprites live in
//! `mumina-chicken`; the server owns progression, hats and battles.
use crate::{PublicKeyBytes, SessionId};
use serde::{Deserialize, Serialize};

/// Index into `mumina_chicken::MOVES` (append-only catalog).
pub type MoveId = u8;
/// Index into `mumina_chicken::HATS` (append-only catalog).
pub type HatId = u8;

/// Online seconds until the egg hatches, and per level after that.
pub const HATCH_SECS: u64 = 3 * 3600;
pub const LEVEL_SECS: u64 = 3 * 3600;
pub const MAX_LEVEL: u8 = 100;
pub const MAX_MOVES: usize = 4;
pub const MAX_HATS: usize = 64;
pub const MAX_CHICKEN_NAME_CHARS: usize = 20;
/// The pattern is a `PATTERN_SIDE`² grid over the chicken's body, two 4-bit pixels per byte
/// (high nibble first). 0 is transparent, 1..=15 index `mumina_chicken::PATTERN_PALETTE`.
pub const PATTERN_SIDE: usize = 32;
pub const PATTERN_BYTES: usize = PATTERN_SIDE * PATTERN_SIDE / 2;
/// A cluck is 48 kHz mono Opus in 20 ms packets, each prefixed by its big-endian `u16` length.
pub const CLUCK_FRAME_SAMPLES: usize = 960;
pub const MAX_CLUCK_PACKETS: usize = 100;
pub const MAX_CLUCK_PACKET_BYTES: usize = 400;
pub const MAX_CLUCK_BYTES: usize = 16 * 1024;
/// Seconds to accept a challenge, to pick a move and for the winner to claim a hat.
pub const CHALLENGE_SECS: u32 = 60;
pub const TURN_SECS: u32 = 45;
pub const CLAIM_SECS: u32 = 60;
/// A battle still running after this many turns is a draw.
pub const MAX_TURNS: u16 = 200;
/// Normalized roaming playfield dimensions (`0..=ROAM_SCALE`, left/top = 0, right/bottom = max).
pub const ROAM_SCALE: u16 = 10_000;
/// Maximum number of active placed items in a channel's roaming world.
pub const MAX_ROAM_ITEMS: usize = 12;
/// A chicken whose owner stays away (not connected) this long dies of neglect; the owner
/// gets a fresh egg and a `CoopEvent::Obituary` on their next visit.
pub const NEGLECT_SECS: u64 = 14 * 24 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoamItemKind {
    Seeds,
    Treat,
    Water,
    Toy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoamPose {
    #[default]
    Idle,
    Walk,
    Run,
    Peck,
    Hop,
    Sleep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoamEmote {
    #[default]
    None,
    Heart,
    Exclaim,
    Question,
    Music,
    Zzz,
    Crumb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoamChicken {
    pub session_id: SessionId,
    pub x: u16,
    pub y: u16,
    pub facing_left: bool,
    pub pose: RoamPose,
    pub emote: RoamEmote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoamItem {
    pub id: u32,
    pub kind: RoamItemKind,
    pub x: u16,
    pub y: u16,
    pub charges: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoamSnapshot {
    pub tick: u32,
    pub chickens: Vec<RoamChicken>,
    pub items: Vec<RoamItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoamAction {
    Place { kind: RoamItemKind, x: u16, y: u16 },
    Call { x: u16, y: u16 },
    Scatter { x: u16, y: u16 },
    Pet { target: SessionId },
    ClearItems,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chicken {
    pub pubkey: PublicKeyBytes,
    pub name: String,
    /// Time spent connected to this server; drives hatching and levels.
    pub online_secs: u64,
    /// Feather colour `0xRRGGBB`; its hue also sets the chicken's battle type.
    pub color: u32,
    /// Empty, or exactly `PATTERN_BYTES`.
    #[serde(with = "crate::cbor_bytes")]
    pub pattern: Vec<u8>,
    pub hat: Option<HatId>,
    /// Owned hats (duplicates allowed), at most `MAX_HATS`.
    pub hats: Vec<HatId>,
    /// Known moves, at most `MAX_MOVES`.
    pub moves: Vec<MoveId>,
    /// Move offers up to and including this level are resolved (hatching resolves level 1).
    pub learned_level: u8,
    pub wins: u32,
    pub losses: u32,
    pub has_cluck: bool,
    /// Body style, an index into `mumina_chicken::BREEDS` (0 = the classic hen).
    #[serde(default)]
    pub breed: u8,
    /// Egg shell style, an index into `mumina_chicken::EGG_STYLES` (0 = speckled cream).
    #[serde(default)]
    pub egg_style: u8,
}

impl Chicken {
    /// `None` while still an egg.
    #[must_use]
    pub fn level(&self) -> Option<u8> {
        level_for(self.online_secs)
    }
}

/// `None` while still an egg.
#[must_use]
pub fn level_for(online_secs: u64) -> Option<u8> {
    let after = online_secs.checked_sub(HATCH_SECS)?;
    Some(u8::try_from(1 + after / LEVEL_SECS).map_or(MAX_LEVEL, |l| l.min(MAX_LEVEL)))
}

/// Split a cluck into its Opus packets, or `None` when it is malformed.
#[must_use]
pub fn cluck_packets(data: &[u8]) -> Option<Vec<&[u8]>> {
    if data.len() > MAX_CLUCK_BYTES {
        return None;
    }
    let (mut rest, mut out) = (data, Vec::new());
    while let [hi, lo, tail @ ..] = rest {
        let len = usize::from(u16::from_be_bytes([*hi, *lo]));
        if len == 0 || len > MAX_CLUCK_PACKET_BYTES || len > tail.len() {
            return None;
        }
        out.push(&tail[..len]);
        rest = &tail[len..];
    }
    (rest.is_empty() && out.len() <= MAX_CLUCK_PACKETS).then_some(out)
}

/// Join Opus packets into a cluck (packets past the limits are dropped).
#[must_use]
pub fn encode_cluck<P: AsRef<[u8]>>(packets: &[P]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in packets.iter().take(MAX_CLUCK_PACKETS).map(AsRef::as_ref) {
        if p.is_empty() || p.len() > MAX_CLUCK_PACKET_BYTES {
            continue;
        }
        if out.len() + 2 + p.len() > MAX_CLUCK_BYTES {
            break;
        }
        out.extend_from_slice(&(p.len() as u16).to_be_bytes());
        out.extend_from_slice(p);
    }
    out
}

/// Client -> server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoopRequest {
    /// First frame. The server answers `Me` then `Players`.
    Hello,
    /// Name, colour, pattern and worn hat (which must be owned). Refused during a battle.
    Customize {
        name: String,
        color: u32,
        #[serde(with = "crate::cbor_bytes")]
        pattern: Vec<u8>,
        hat: Option<HatId>,
        /// Index into `mumina_chicken::BREEDS`.
        #[serde(default)]
        breed: u8,
        /// Index into `mumina_chicken::EGG_STYLES`.
        #[serde(default)]
        egg_style: u8,
    },
    /// Replace the cluck (`encode_cluck` format); empty removes it.
    SetCluck {
        #[serde(with = "crate::cbor_bytes")]
        data: Vec<u8>,
    },
    GetCluck {
        pubkey: PublicKeyBytes,
    },
    /// Resolve the offer of level `learned_level + 1`: learn offer `pick` (0 or 1), replacing
    /// `moves[replace]` when four are known; `pick: None` skips the offer.
    Learn {
        level: u8,
        pick: Option<u8>,
        replace: Option<u8>,
    },
    Challenge {
        session_id: SessionId,
    },
    Answer {
        from: SessionId,
        accept: bool,
    },
    /// Cancel my open challenge.
    Withdraw,
    Act(BattleAction),
    /// The winner takes one of the loser's hats.
    Claim {
        hat: HatId,
    },
    /// Enable or disable receiving and participating in channel-synced desktop roaming.
    SetRoaming {
        enabled: bool,
    },
    /// Report the user's cursor position in the roaming playfield (`None` when outside window).
    RoamCursor {
        pos: Option<(u16, u16)>,
    },
    /// Trigger a roaming yard action in the user's current channel.
    RoamAct(RoamAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleAction {
    /// Index into the fighter's moves (any index when every move is out of PP: Struggle).
    Move(u8),
    Forfeit,
}

/// Server -> client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoopEvent {
    /// My chicken, after `Hello` and every change (level, hats, record...).
    Me(Chicken),
    /// Everyone else with an open coop stream.
    Players(Vec<CoopPlayer>),
    Cluck {
        pubkey: PublicKeyBytes,
        #[serde(with = "crate::cbor_bytes")]
        data: Vec<u8>,
    },
    /// A hat dropped for a correct Draw & Guess guess.
    HatFound {
        hat: HatId,
    },
    /// Open challenges involving me (incoming and my outgoing one), replaced on each change.
    Challenges(Vec<Challenge>),
    /// Battle snapshot with the events of the turn just resolved.
    Battle(Box<BattleView>),
    /// The battle I was in is over and closed.
    BattleClosed {
        battle_id: u32,
    },
    Error(String),
    /// Channel-synced roaming state snapshot.
    Roam(RoamSnapshot),
    /// Sent to the owner on their first visit after their chicken died of neglect
    /// (`NEGLECT_SECS` away). They already have a fresh egg (the next `Me`).
    Obituary(Obituary),
}

/// The chicken that died of neglect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Obituary {
    pub name: String,
    /// `None` when it died still an egg.
    pub level: Option<u8>,
    pub wins: u32,
    pub losses: u32,
    /// Whole days the owner was away.
    pub days_away: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoopPlayer {
    pub session_id: SessionId,
    pub nickname: String,
    pub chicken: Chicken,
    /// In a battle right now.
    pub busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    pub from: SessionId,
    pub to: SessionId,
    pub expires_in_ms: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[default]
    None,
    Burn,
    Poison,
    Paralysis,
    Sleep,
    Freeze,
}

/// Battle stages run from -6 to +6, indexed by `Stat as usize` in `Fighter::stages`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Attack,
    Defense,
    SpAttack,
    SpDefense,
    Speed,
    Accuracy,
    Evasion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fighter {
    pub session_id: SessionId,
    pub nickname: String,
    /// Snapshot taken when the battle started (look, moves, level).
    pub chicken: Chicken,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub status: Status,
    pub stages: [i8; 7],
    /// Remaining PP per known move.
    pub pp: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattlePhase {
    /// Pick an action; `chosen` per side.
    Choose { deadline_ms: u32, chosen: [bool; 2] },
    /// `winner` picks one of the loser's hats.
    Claim { winner: u8, deadline_ms: u32 },
    /// `None` is a draw.
    Over { winner: Option<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleView {
    pub battle_id: u32,
    /// My side (0 or 1).
    pub you: u8,
    pub turn: u16,
    pub fighters: [Fighter; 2],
    pub phase: BattlePhase,
    pub log: Vec<BattleEvent>,
}

/// Effectiveness in quarters: 0 immune, 1 = ¼, 2 = ½, 4 = neutral, 8 = 2×, 16 = 4×.
pub type Effectiveness = u8;

/// One step of a resolved turn. `side` is the fighter it happens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleEvent {
    /// `mv` is `mumina_chicken::STRUGGLE` when no PP is left.
    Used {
        side: u8,
        mv: MoveId,
    },
    Missed {
        side: u8,
    },
    Failed {
        side: u8,
    },
    /// The target was protected.
    Protected {
        side: u8,
    },
    Damage {
        side: u8,
        amount: u16,
        effectiveness: Effectiveness,
        critical: bool,
    },
    /// Number of hits of a multi-hit move.
    Hits {
        count: u8,
    },
    Healed {
        side: u8,
        amount: u16,
    },
    Recoil {
        side: u8,
        amount: u16,
    },
    /// `delta` 0 means the stage could not go further.
    StatChange {
        side: u8,
        stat: Stat,
        delta: i8,
    },
    Afflicted {
        side: u8,
        status: Status,
    },
    /// Residual burn or poison damage.
    Hurt {
        side: u8,
        status: Status,
        amount: u16,
    },
    /// Asleep, frozen or fully paralysed.
    CantMove {
        side: u8,
        status: Status,
    },
    Flinched {
        side: u8,
    },
    Woke {
        side: u8,
    },
    Thawed {
        side: u8,
    },
    Fainted {
        side: u8,
    },
    Forfeited {
        side: u8,
    },
    /// A timed-out side had a move picked for it.
    TimedOut {
        side: u8,
    },
    HatClaimed {
        side: u8,
        hat: HatId,
    },
    /// The side spent this turn charging a two-turn move; it strikes next turn.
    Charging {
        side: u8,
    },
    /// A one-hit-KO move knocked out `side`.
    OneHitKo {
        side: u8,
    },
    /// `side` cured its own `status`.
    Cured {
        side: u8,
        status: Status,
    },
    /// A random-type move rolled `element` (`mumina_chicken::ELEMENTS` index) for `side`.
    ElementRolled {
        side: u8,
        element: u8,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_cbor_payload, encode_cbor_frame};

    #[test]
    fn levels_follow_online_time() {
        assert_eq!(level_for(0), None);
        assert_eq!(level_for(HATCH_SECS - 1), None);
        assert_eq!(level_for(HATCH_SECS), Some(1));
        assert_eq!(level_for(HATCH_SECS + LEVEL_SECS - 1), Some(1));
        assert_eq!(level_for(HATCH_SECS + LEVEL_SECS), Some(2));
        assert_eq!(level_for(u64::MAX), Some(MAX_LEVEL));
    }

    #[test]
    fn clucks_round_trip_and_reject_garbage() {
        let packets = [vec![1u8; 10], vec![2u8; MAX_CLUCK_PACKET_BYTES]];
        let data = encode_cluck(&packets);
        let parsed = cluck_packets(&data).unwrap();
        assert_eq!(parsed, vec![&packets[0][..], &packets[1][..]]);
        assert_eq!(cluck_packets(&[]), Some(vec![]));
        assert_eq!(cluck_packets(&[0, 5, 1]), None);
        assert_eq!(cluck_packets(&[0, 0]), None);
        assert_eq!(cluck_packets(&[0]), None);
        let many = vec![vec![7u8; 100]; MAX_CLUCK_PACKETS + 20];
        let capped = encode_cluck(&many);
        assert!(capped.len() <= MAX_CLUCK_BYTES);
        assert!(cluck_packets(&capped).is_some());
    }

    #[test]
    fn frames_round_trip() {
        let chicken = Chicken {
            name: "Nugget".into(),
            pattern: vec![0x12; PATTERN_BYTES],
            moves: vec![0, 1],
            ..Chicken::default()
        };
        let event = CoopEvent::Me(chicken);
        let frame = encode_cbor_frame(&event).unwrap();
        assert_eq!(
            decode_cbor_payload::<CoopEvent>(&frame[4..]).unwrap(),
            event
        );
        let request = CoopRequest::Act(BattleAction::Move(2));
        let frame = encode_cbor_frame(&request).unwrap();
        assert_eq!(
            decode_cbor_payload::<CoopRequest>(&frame[4..]).unwrap(),
            request
        );
    }

    #[test]
    fn roam_frames_round_trip() {
        let requests = [
            CoopRequest::SetRoaming { enabled: true },
            CoopRequest::RoamCursor {
                pos: Some((1234, 5678)),
            },
            CoopRequest::RoamCursor { pos: None },
            CoopRequest::RoamAct(RoamAction::Place {
                kind: RoamItemKind::Seeds,
                x: 5000,
                y: 7000,
            }),
            CoopRequest::RoamAct(RoamAction::Call { x: 2000, y: 3000 }),
            CoopRequest::RoamAct(RoamAction::Scatter { x: 8000, y: 9000 }),
            CoopRequest::RoamAct(RoamAction::Pet { target: 7 }),
            CoopRequest::RoamAct(RoamAction::ClearItems),
        ];
        for req in requests {
            let frame = encode_cbor_frame(&req).unwrap();
            assert_eq!(
                decode_cbor_payload::<CoopRequest>(&frame[4..]).unwrap(),
                req
            );
        }

        let snap = RoamSnapshot {
            tick: 42,
            chickens: vec![RoamChicken {
                session_id: 3,
                x: 4500,
                y: 7200,
                facing_left: true,
                pose: RoamPose::Peck,
                emote: RoamEmote::Crumb,
            }],
            items: vec![RoamItem {
                id: 9,
                kind: RoamItemKind::Treat,
                x: 4600,
                y: 7250,
                charges: 1,
            }],
        };
        let event = CoopEvent::Roam(snap);
        let frame = encode_cbor_frame(&event).unwrap();
        assert_eq!(
            decode_cbor_payload::<CoopEvent>(&frame[4..]).unwrap(),
            event
        );
    }
}
