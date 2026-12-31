//! What the two halves say to each other.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Cube {
    pub x: f32,
    pub z: f32,
    pub color: [f32; 3],
}

/// Where a player pushes, from -1 to 1 each.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Push {
    pub x: f32,
    pub z: f32,
}
