//! Recording and playing clucks. Opus decoding runs on a short-lived OS thread so the UI thread
//! never waits for it.
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use mumina_audio::{CueSound, decode_clip, encode_clip};
use mumina_protocol::coop::{cluck_packets, encode_cluck};

use crate::ClientError;
use crate::controller::ClientController;
use crate::controller::mic::MicTake;

/// The longest cluck; recording stops there on its own.
pub const CLUCK_MAX: Duration = Duration::from_secs(2);

/// A cluck being recorded from the configured input device. Dropping it cancels.
pub struct CluckRecording(MicTake);

impl ClientController {
    /// Start recording a cluck (at most [`CLUCK_MAX`]) from the configured input device.
    ///
    /// Returns at once; the microphone opens in the background, and a device failure shows up
    /// in [`CluckRecording::error`] and [`CluckRecording::finish`].
    pub fn record_cluck(&self) -> Result<CluckRecording, ClientError> {
        self.record_mic(CLUCK_MAX).map(CluckRecording)
    }

    /// Decode and play a cluck (`encode_cluck` bytes) on the configured output, through the
    /// voice engine when it runs. Silent while deafened. Never blocks: decoding runs on its own
    /// thread (100 Opus packets can take several milliseconds).
    pub fn play_cluck(&self, data: &[u8]) {
        if cluck_packets(data).is_none_or(|p| p.is_empty()) {
            return;
        }
        let data = data.to_vec();
        let state = Arc::clone(&self.state);
        let router = Arc::clone(&self.cue_router);
        let spawned = thread::Builder::new()
            .name("mumina-cluck-play".to_string())
            .spawn(move || {
                let Some(packets) = cluck_packets(&data) else {
                    return;
                };
                let pcm = match decode_clip(&packets) {
                    Ok(pcm) if !pcm.is_empty() => pcm,
                    Ok(_) => return,
                    Err(e) => {
                        tracing::debug!("undecodable cluck: {e}");
                        return;
                    }
                };
                if !state.blocking_read().self_deafened {
                    router.play_sound(CueSound::mono(pcm.into()));
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("could not start cluck playback: {e}");
        }
    }
}

impl CluckRecording {
    /// Live input level in dBFS (−100 before the microphone is open).
    #[must_use]
    pub fn level_db(&self) -> f32 {
        self.0.level_db()
    }

    /// Audio recorded so far; stops growing at [`CLUCK_MAX`].
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }

    /// Why the microphone could not be opened, if it failed.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        self.0.error()
    }

    /// Stop and encode the cluck (`encode_cluck` bytes for `CoopRequest::SetCluck`).
    ///
    /// Silence is trimmed; an all-silent take is an error. Takes up to a few tens of
    /// milliseconds (Opus encoding), so call it off the UI thread.
    pub fn finish(self) -> Result<Vec<u8>, ClientError> {
        let packets = encode_clip(&self.0.finish().map_err(ClientError::Coop)?)?;
        if packets.is_empty() {
            return Err(ClientError::Coop(
                "Nothing was heard. Try clucking a little louder!".into(),
            ));
        }
        Ok(encode_cluck(&packets))
    }
}
