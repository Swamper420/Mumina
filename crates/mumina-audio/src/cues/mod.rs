//! UI, voice, presence and game sounds: what there is to announce ([`SoundCue`]), which audio
//! each one plays ([`SoundBank`]), and playing it ([`CueMixer`]).
//!
//! A cue's sound is the user's own file, else a clip of the active sound pack, else the bundled
//! one: homemade Ogg Opus clips (`assets/sounds/`, rendered by `render.py`), notes synthesised
//! here, or audio the app synthesises ([`CueSynth`]). [`SoundClip`] turns a recording or an
//! audio file into a custom sound.

mod assets;
mod bank;
mod clip;
mod codec;
mod cue;
mod mixer;
mod notes;
mod ogg;
#[cfg(test)]
mod tests;

pub use bank::{CueSynth, PackClip, SoundBank, SoundOrigin, custom_sound_files};
pub use clip::{MAX_SOUND_BYTES, MAX_SOUND_SECS, SoundClip};
pub use cue::{SOUND_GROUPS, SoundCue, SoundGroup};
pub use mixer::{CueMixer, CueSound};
