//! Optional race stream. A driver sends controls only. All motion and times come from the server.
use crate::SessionId;
use serde::{Deserialize, Serialize};

/// Classic circuits retain their original metre grid.
pub const WIDTH: usize = 192;
pub const HEIGHT: usize = 128;
pub const MAX_DRIVERS: usize = 16;
pub const MAX_OBJECTS: usize = 768;
pub const MAX_GATES: usize = 24;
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
}

impl Layout {
    pub fn width(self) -> usize {
        match self {
            Self::Classic => WIDTH,
            Self::Grand => 1500,
            Self::Standard => 300,
        }
    }
    pub fn height(self) -> usize {
        match self {
            Self::Classic => HEIGHT,
            Self::Grand => 800,
            Self::Standard => 152,
        }
    }
    /// Terrain resolution in metres. World coordinates remain in metres on every layout.
    pub fn pitch(self) -> usize {
        match self {
            Self::Classic | Self::Standard => 1,
            Self::Grand => 2,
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
    pub objects: Vec<Object>,
    pub gates: Vec<Gate>,
    pub start: Point,
    /// Clockwise 15° steps from east.
    pub direction: u8,
    pub laps: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    #[default]
    Korolla,
    Nauris,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paint {
    pub model: Model,
    pub rgb: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Countdown(u16),
    Racing,
    Results,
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
    pub service: u16,
    pub laps: u8,
    pub gates: u8,
    pub finished: Option<u32>,
    pub best_lap: Option<u32>,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Request {
    Garage(Paint),
    Circuit(Track),
    Start,
    Lobby,
    Input(u8),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Event {
    Circuit(Track),
    Update(Standings),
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
