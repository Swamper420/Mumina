//! Optional race stream. A driver sends controls only. All motion and times come from the server.
use crate::SessionId;
use serde::{Deserialize, Serialize};

/// Classic circuits retain their original metre grid.
pub const WIDTH: usize = 192;
pub const HEIGHT: usize = 128;
pub const MAX_DRIVERS: usize = 16;
pub const MAX_OBJECTS: usize = 1536;
pub const MAX_GATES: usize = 48;
pub const HZ: u32 = 60;
pub const ROTATIONS: u8 = 24;
pub const SINK_TICKS: u16 = 2 * HZ as u16;
/// How long tires keep printing red after running through a spectator.
pub const STAIN_TICKS: u16 = 3 * HZ as u16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    Classic,
    Grand,
    /// One-metre grid for the standard desktop circuit.
    #[default]
    Standard,
    /// Four times the area of `Grand`, for long road courses.
    Huge,
}

/// Metres between the points of the coarse `Track::hills` grid.
pub const HILL_PITCH: usize = 25;
/// Metres per unit of `Track::hills`, so the tallest hill is just under 64 m.
pub const HILL_STEP: f32 = 0.25;

impl Layout {
    pub fn width(self) -> usize {
        match self {
            Self::Classic => WIDTH,
            Self::Grand => 1500,
            Self::Standard => 300,
            Self::Huge => 3000,
        }
    }
    pub fn height(self) -> usize {
        match self {
            Self::Classic => HEIGHT,
            Self::Grand => 800,
            Self::Standard => 152,
            Self::Huge => 1600,
        }
    }
    /// Two-metre terrain, wider roads and slower wear.
    pub fn is_large(self) -> bool {
        matches!(self, Self::Grand | Self::Huge)
    }
    /// Terrain resolution in metres. World coordinates remain in metres on every layout.
    pub fn pitch(self) -> usize {
        match self {
            Self::Classic | Self::Standard => 1,
            Self::Grand | Self::Huge => 2,
        }
    }
    pub fn columns(self) -> usize {
        self.width() / self.pitch()
    }
    pub fn rows(self) -> usize {
        self.height() / self.pitch()
    }
    pub fn cells(self) -> usize {
        self.columns() * self.rows()
    }
    /// Columns and rows of the coarse hill grid. It covers the far edges too.
    pub fn hill_grid(self) -> (usize, usize) {
        (
            self.width().div_ceil(HILL_PITCH) + 1,
            self.height().div_ceil(HILL_PITCH) + 1,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prop {
    Tree,
    House,
    Stand,
    Barrier,
    Pit,
    Bridge,
    /// Trackside fan. Not solid: driving through one costs speed and stains the tires.
    Spectator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Object {
    pub at: Point,
    pub kind: Prop,
    /// Clockwise 15° steps.
    pub turns: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    pub a: Point,
    pub b: Point,
}

/// The low nibble of each terrain byte indexes this list. The high nibble is elevation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Surface {
    Grass,
    Asphalt,
    Dirt,
    Sand,
    Gravel,
    Snow,
    Concrete,
    Mud,
    Oil,
    Water,
}

pub const SURFACES: [Surface; 10] = [
    Surface::Grass,
    Surface::Asphalt,
    Surface::Dirt,
    Surface::Sand,
    Surface::Gravel,
    Surface::Snow,
    Surface::Concrete,
    Surface::Mud,
    Surface::Oil,
    Surface::Water,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub layout: Layout,
    pub name: String,
    #[serde(with = "crate::cbor_bytes")]
    pub terrain: Vec<u8>,
    /// Large smooth relief under the terrain's one-metre steps: `Layout::hill_grid` points,
    /// row by row, in `HILL_STEP` units. Empty means flat.
    #[serde(default, with = "crate::cbor_bytes")]
    pub hills: Vec<u8>,
    pub objects: Vec<Object>,
    pub gates: Vec<Gate>,
    pub start: Point,
    /// Clockwise 15° steps from east.
    pub direction: u8,
    pub laps: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Model {
    #[default]
    Korolla,
    Nauris,
    Vipera,
    Brawler,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Livery {
    #[default]
    Solid,
    TwinStripe,
    CenterStripe,
    TwoTone,
    SideFlash,
    Checkered,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Spoiler {
    #[default]
    None,
    Lip,
    GtWing,
    Ducktail,
    /// Shallow full-width blade for long straights.
    LowDrag,
    /// Top-mounted wing: nearly the bite of a biplane for less drag.
    SwanNeck,
    /// Two stacked planes. The most rear downforce and the most drag.
    Biplane,
}

/// Nose aero. Together with the spoiler it sets drag, downforce and balance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrontWing {
    #[default]
    None,
    Splitter,
    Canards,
    /// Slim single plane for long straights.
    LowDrag,
    /// Multi-element wing. The most front downforce, and the most to lose in dirty air.
    HighDownforce,
}

/// Road tires suit asphalt. Off-road tires give some of that up to bite on loose ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tires {
    #[default]
    Road,
    OffRoad,
}

pub const TUNE_BUDGET: u8 = 18;
pub const TUNE_MAX: u8 = 10;
pub const MAX_LOBBIES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tune {
    pub engine: u8,
    pub handling: u8,
    pub drift: u8,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            engine: 6,
            handling: 6,
            drift: 6,
        }
    }
}

fn default_accent() -> u32 {
    0xf0f4f8
}

fn default_wheel() -> u32 {
    0x2a2f3d
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Paint {
    pub model: Model,
    pub rgb: u32,
    #[serde(default = "default_accent")]
    pub accent: u32,
    #[serde(default)]
    pub livery: Livery,
    #[serde(default)]
    pub spoiler: Spoiler,
    #[serde(default)]
    pub front_wing: FrontWing,
    #[serde(default = "default_wheel")]
    pub wheel_rgb: u32,
    #[serde(default)]
    pub number: u8,
    #[serde(default)]
    pub tune: Tune,
    #[serde(default)]
    pub tires: Tires,
}

impl Default for Paint {
    fn default() -> Self {
        Self::basic(Model::Korolla, 0xf54232)
    }
}

impl Paint {
    pub const fn basic(model: Model, rgb: u32) -> Self {
        Self {
            model,
            rgb,
            accent: 0xf0f4f8,
            livery: Livery::Solid,
            spoiler: Spoiler::None,
            front_wing: FrontWing::None,
            wheel_rgb: 0x2a2f3d,
            number: 0,
            tune: Tune {
                engine: 6,
                handling: 6,
                drift: 6,
            },
            tires: Tires::Road,
        }
    }

    pub fn normalized(mut self) -> Self {
        self.rgb &= 0x00ff_ffff;
        self.accent &= 0x00ff_ffff;
        self.wheel_rgb &= 0x00ff_ffff;
        self.number = self.number.min(99);
        self.tune.engine = self.tune.engine.min(TUNE_MAX);
        self.tune.handling = self.tune.handling.min(TUNE_MAX);
        self.tune.drift = self.tune.drift.min(TUNE_MAX);
        while self.tune.engine + self.tune.handling + self.tune.drift > TUNE_BUDGET {
            if self.tune.engine >= self.tune.handling && self.tune.engine >= self.tune.drift {
                self.tune.engine -= 1;
            } else if self.tune.handling >= self.tune.drift {
                self.tune.handling -= 1;
            } else {
                self.tune.drift -= 1;
            }
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCar {
    pub name: String,
    pub paint: Paint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbySummary {
    pub id: u32,
    pub name: String,
    pub host: String,
    /// Session of the host, 0 from servers before 8.5.
    #[serde(default)]
    pub host_id: SessionId,
    pub track: String,
    pub drivers: u8,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Countdown(u16),
    Racing,
    Results,
}

/// Buttons to press, in order, before the crew lets the car go.
pub const PIT_KEYS: usize = 10;

/// A stop in progress. The driver sees the whole sequence and may type ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitStop {
    /// Each entry is one of `GAS`, `LEFT`, `BRAKE` or `RIGHT` (W, A, S, D).
    pub keys: [u8; PIT_KEYS],
    /// How many of `keys` have been pressed correctly.
    pub done: u8,
    /// Ticks until the crew accepts buttons again after a wrong one.
    pub fumble: u8,
    /// Ticks of bodywork repairs left. The crew starts once every button is in, and the car
    /// leaves when both are done.
    #[serde(default)]
    pub repair: u16,
}

/// Broken bodywork per side in percent, 0 (straight) to 100 (wrecked).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    pub front: u8,
    pub rear: u8,
    pub left: u8,
    pub right: u8,
}

impl Damage {
    pub fn worst(self) -> u8 {
        self.front.max(self.rear).max(self.left).max(self.right)
    }
    /// Mean of the four sides, 0–100.
    pub fn total(self) -> u8 {
        ((u16::from(self.front)
            + u16::from(self.rear)
            + u16::from(self.left)
            + u16::from(self.right))
            / 4) as u8
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Car {
    pub id: SessionId,
    pub name: String,
    pub paint: Paint,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub speed: f32,
    /// Absolute chassis height and current tire contact, including bridge decks.
    pub z: f32,
    pub airborne: bool,
    pub skidding: bool,
    pub on_bridge: bool,
    /// Remaining time until recovery on dry ground.
    pub sinking: u16,
    /// Last significant impact survives coalesced snapshots.
    pub impact_tick: u32,
    pub impact_speed: f32,
    /// Remaining ticks of red tire marks after hitting a spectator.
    pub stained: u16,
    pub fuel: f32,
    pub tires: f32,
    /// Ticks spent in the current pit stop, or zero when not being serviced.
    pub service: u16,
    pub laps: u8,
    pub gates: u8,
    pub finished: Option<u32>,
    pub best_lap: Option<u32>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub pit: Option<PitStop>,
    /// Slipstream from cars ahead, 0–1. Lowers drag.
    #[serde(default)]
    pub draft: f32,
    /// Turbulence from cars ahead, 0–1. Robs the wings of downforce.
    #[serde(default)]
    pub dirty_air: f32,
    #[serde(default)]
    pub damage: Damage,
    /// Grip the worn-in ground under the car adds (rubbered asphalt, packed dirt) or takes
    /// away (churned grass and mud), in percent.
    #[serde(default)]
    pub line_grip: i8,
}

/// Grid order is stable. The first remaining driver is the host.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Standings {
    pub phase: Phase,
    pub ticks: u32,
    pub cars: Vec<Car>,
    /// Object indices of spectators knocked over this race, in the order they fell.
    pub downed: Vec<u16>,
}

pub const GAS: u8 = 1;
pub const BRAKE: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;
pub const HANDBRAKE: u8 = 16;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Request {
    Garage(Paint),
    Circuit(Track),
    Start,
    Lobby,
    Input(u8),
    Ready(bool),
    Laps(u8),
    Kick(SessionId),
    ListLobbies,
    CreateLobby {
        name: String,
        paint: Paint,
    },
    JoinLobby {
        lobby_id: u32,
        paint: Paint,
    },
    /// Keep the stream open and send `Event::Lobbies` now and whenever the list changes.
    WatchLobbies,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Event {
    Circuit(Track),
    Update(Standings),
    Lobbies(Vec<LobbySummary>),
    Error(String),
}

/// One authenticated request per library stream, independent of joining a grid.
#[derive(Debug, Serialize, Deserialize)]
pub enum TrackRequest {
    List,
    Load(String),
    Save(Track),
    Remove(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrackEntry {
    pub name: String,
    pub mine: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum TrackResponse {
    Catalog(Vec<TrackEntry>),
    Loaded(Track),
    Error(String),
}
