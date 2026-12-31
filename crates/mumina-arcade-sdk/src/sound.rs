//! Plays sounds over each other.
//!
//! ```ignore
//! static HIT: &[u8] = include_bytes!("hit.pcm"); // ffmpeg -i hit.wav -f s16le -ar 48000 -ac 1 hit.pcm
//! self.hit = Clip::from_pcm(HIT);
//! self.mixer.play(&self.hit);
//! // At the end of every event:
//! wake.or_sooner(self.mixer.pump())
//! ```

use std::rc::Rc;

use mumina_arcade::abi::AUDIO_RATE;

use crate::{Wake, client};

/// Sound ahead of the speakers, in frames: enough for a game that runs at 20 frames per second.
const AHEAD: u32 = AUDIO_RATE * 70 / 1000;
/// Before looking again while something plays.
const PUMP_MS: u32 = 20;
/// Frames mixed at once.
const BLOCK: usize = 480;

/// A short mono sound at 48 kHz. Copies share it.
#[derive(Clone, Default)]
pub struct Clip(Rc<[f32]>);

impl Clip {
    #[must_use]
    pub fn new(samples: Vec<f32>) -> Self {
        Self(samples.into())
    }

    /// From signed 16-bit little-endian samples, such as a recording.
    #[must_use]
    pub fn from_pcm(pcm: &[u8]) -> Self {
        let samples = pcm.as_chunks().0.iter();
        Self(
            samples
                .map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.)
                .collect(),
        )
    }

    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.0
    }
}

/// Something that sounds as long as it likes, such as an engine.
pub trait Source {
    /// Add the next frames to `out`, left and right in turn. False when it is over.
    fn mix(&mut self, out: &mut [f32]) -> bool;
}

struct Playing {
    clip: Clip,
    at: usize,
    left: f32,
    right: f32,
}

impl Source for Playing {
    fn mix(&mut self, out: &mut [f32]) -> bool {
        let rest = &self.clip.0[self.at..];
        for (frame, sample) in out.as_chunks_mut::<2>().0.iter_mut().zip(rest) {
            frame[0] += sample * self.left;
            frame[1] += sample * self.right;
        }
        self.at = (self.at + out.len() / 2).min(self.clip.0.len());
        self.at < self.clip.0.len()
    }
}

/// Mixes sounds and keeps the speakers fed.
#[derive(Default)]
pub struct Mixer {
    playing: Vec<Box<dyn Source>>,
}

impl Mixer {
    pub fn play(&mut self, clip: &Clip) {
        self.play_with(clip, 1., 0.);
    }

    /// `pan` goes from -1 (left) to 1 (right).
    pub fn play_with(&mut self, clip: &Clip, gain: f32, pan: f32) {
        let pan = pan.clamp(-1., 1.);
        self.start(Playing {
            clip: clip.clone(),
            at: 0,
            left: gain * (1. - pan.max(0.)),
            right: gain * (1. + pan.min(0.)),
        });
    }

    pub fn start(&mut self, source: impl Source + 'static) {
        self.playing.push(Box::new(source));
    }

    /// Stop everything.
    pub fn clear(&mut self) {
        self.playing.clear();
    }

    /// Hand on as much sound as is due. The result says when to do it again.
    pub fn pump(&mut self) -> Wake {
        if self.playing.is_empty() {
            return Wake::Idle;
        }
        let mut waiting = client::queue_sound(&[]);
        while waiting < AHEAD && !self.playing.is_empty() {
            let block = self.mix();
            // Never waits for speakers that take nothing.
            waiting = client::queue_sound(&block).max(waiting + BLOCK as u32);
        }
        Wake::After(PUMP_MS)
    }

    fn mix(&mut self) -> [f32; BLOCK * 2] {
        let mut out = [0.; BLOCK * 2];
        self.playing.retain_mut(|source| source.mix(&mut out));
        // Many sounds at once get squeezed together instead of crackling.
        for sample in &mut out {
            if sample.abs() > 0.8 {
                *sample = sample.signum() * (0.8 + 0.2 * ((sample.abs() - 0.8) * 5.).tanh());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_add_up_stay_in_range_and_end() {
        let clip = Clip::from_pcm(&[0, 0x40].repeat(BLOCK + 1));
        assert_eq!(clip.samples()[0], 0.5);
        let mut mixer = Mixer::default();
        mixer.play_with(&clip, 1., 1.);
        let out = mixer.mix();
        assert_eq!((out[0], out[1]), (0., 0.5));
        for _ in 0..4 {
            mixer.play(&clip);
        }
        let out = mixer.mix();
        assert!(out[0] > 0.9 && out[0] <= 1.);
        assert_eq!(mixer.playing.len(), 4, "the first one is over");
        mixer.mix();
        assert!(mixer.playing.is_empty());
        assert_eq!(mixer.pump(), Wake::Idle);
    }
}
