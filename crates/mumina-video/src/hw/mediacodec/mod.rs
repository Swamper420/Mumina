//! H.264 through Android's MediaCodec (NDK), with the bundled FFmpeg as software decoder.
//!
//! - [`catalog`]: which codecs the device has and which fits a stream.
//! - `decoder`: picks a decoder, shares the few hardware sessions, gives up on slow ones.
//! - `session`, `frame`: one running decoder and the buffers it renders into.
//! - `encoder`: the camera's encoder.
//!
//! Only the parts that call Android are limited to it, the rest is tested on every system.

pub mod catalog;
pub mod health;
pub mod slots;
pub mod sps;
pub mod yuv;

#[cfg(target_os = "android")]
mod codec;
#[cfg(target_os = "android")]
mod decoder;
#[cfg(target_os = "android")]
mod encoder;
#[cfg(target_os = "android")]
mod frame;
#[cfg(target_os = "android")]
mod session;
#[cfg(target_os = "android")]
mod thermal;

pub use catalog::{CodecBridge, install};
#[cfg(target_os = "android")]
pub use decoder::{H264Decoder, set_suspended};
#[cfg(target_os = "android")]
pub use encoder::{H264Encoder, encoder_names};
#[cfg(target_os = "android")]
pub use frame::HardwareFrame;
#[cfg(target_os = "android")]
pub use thermal::heat;
