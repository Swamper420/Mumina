//! What the Windows capturers decide, free of any Windows call so that it is tested everywhere:
//! when a frame is due, what the pointer looks like, how to come back after Windows takes the
//! desktop away, and how fast a backend really is.

#![cfg_attr(not(target_os = "windows"), allow(unused_imports))]

mod damage;
mod pointer;
mod rate;
mod recovery;
mod rotate;

pub use damage::Damage;
pub use pointer::{Placed, Pointer, ShapeInfo, decode_shape};
pub use rate::{Throughput, nominal_hz};
pub use recovery::{Next, Recovery};
pub use rotate::{Rotation, upright};
