//! Which video stream feeds a screen share.
//!
//! Control messages and video travel on separate streams, so the video of a share that was stopped
//! can end after the next share of the same person has started. It must not take that one along.

use mumina_protocol::{ChannelId, PeerInfo, SessionId};

use super::{ControlTarget, ServerState};

impl ServerState {
    /// Note that frames now come from `stream`. Called with its first frame, and again until there
    /// is a share: the video may overtake the message that starts it.
    pub fn feed_screen_share(&mut self, session_id: SessionId, stream: u64) -> bool {
        let share = self.screen_shares.get_mut(&session_id);
        share.is_some_and(|share| {
            share.feed = Some(stream);
            true
        })
    }

    /// `stream` ended without a word. Stops the share it fed, but no other.
    pub fn screen_share_feed_ended(
        &mut self,
        session_id: SessionId,
        stream: u64,
    ) -> Option<(ChannelId, Option<PeerInfo>, Vec<ControlTarget>)> {
        let share = self.screen_shares.get(&session_id)?;
        if share.feed != Some(stream) {
            return None;
        }
        self.stop_screen_share(session_id)
    }
}

#[cfg(test)]
mod tests {
    use mumina_protocol::{ScreenShareInfo, VideoCodec};
    use tokio::sync::mpsc;

    use super::*;
    use crate::video_relay::ActiveScreenShare;

    const ANN: SessionId = 1;

    fn share(state: &mut ServerState) {
        let info = ScreenShareInfo {
            session_id: ANN,
            channel_id: 1,
            codec: VideoCodec::H264,
            generation: 1,
            format_rev: 0,
            width: 320,
            height: 180,
            fps: 10,
            source_name: "Screen".into(),
            watcher_count: 0,
            encoder_name: String::new(),
            bitrate_kbps: 0,
            has_audio: false,
            codec_profile: None,
        };
        let share = ActiveScreenShare::new(info, mpsc::channel(1).0);
        state.screen_shares.insert(ANN, share);
    }

    #[test]
    fn the_end_of_an_old_video_stream_leaves_the_next_share_alone() {
        let mut state = ServerState::new(8, true, Vec::new());
        assert!(!state.feed_screen_share(ANN, 1), "nothing to feed yet");
        share(&mut state);
        assert!(state.feed_screen_share(ANN, 1));
        assert!(state.stop_screen_share(ANN).is_some());

        share(&mut state);
        assert!(state.screen_share_feed_ended(ANN, 1).is_none());
        assert!(state.feed_screen_share(ANN, 2));
        assert!(state.screen_share_feed_ended(ANN, 1).is_none());
        assert!(state.screen_share_feed_ended(ANN, 2).is_some());
        assert!(state.screen_share_feed_ended(ANN, 2).is_none());
    }
}
