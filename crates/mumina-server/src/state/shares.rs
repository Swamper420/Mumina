//! Screen shares: who presents, who watches. The frames themselves pass through each share's
//! [`ShareRelay`], without the state.

use std::sync::Arc;

use mumina_protocol::{
    ChannelId, MAX_SCREEN_SOURCE_NAME_CHARS, PeerInfo, ScreenShareInfo, SessionId, VideoCodec,
};
use tokio::sync::watch;

use super::{ControlTarget, ServerState};
use crate::transport::PeerConn;
use crate::video_relay::{PICTURE_SIDE, PictureQueue, ShareRelay, SoundQueue};

/// Longest encoder label or codec string accepted from a presenter (informational only).
const MAX_LABEL_CHARS: usize = 32;
const MAX_FPS: u8 = 240;

pub(super) struct ActiveShare {
    pub(super) info: ScreenShareInfo,
    relay: Arc<ShareRelay>,
}

impl ActiveShare {
    pub(super) fn info(&self) -> ScreenShareInfo {
        ScreenShareInfo {
            watcher_count: self.relay.watcher_count(),
            ..self.info.clone()
        }
    }
}

/// Stream parameters a presenter announces with `StartScreenShare` (checked by
/// [`ServerState::start_screen_share`]).
pub struct ScreenShareRequest {
    pub generation: u32,
    pub format_rev: u16,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub codec: VideoCodec,
    pub source_name: String,
    pub encoder_name: String,
    pub bitrate_kbps: u32,
    pub has_audio: bool,
    pub codec_profile: Option<String>,
}

/// An accepted `StartScreenShare`.
pub(crate) struct ShareStart {
    pub(crate) info: ScreenShareInfo,
    /// Only for a new share. An update changes nothing but the announcement.
    pub(crate) begun: Option<Begun>,
    pub(crate) targets: Vec<ControlTarget>,
}

pub(crate) struct Begun {
    pub(crate) relay: Arc<ShareRelay>,
    pub(crate) peer: PeerInfo,
    /// Channel of the presenter's share before, which this one ended.
    pub(crate) replaced: Option<ChannelId>,
}

/// Queues that the caller must spawn writers for.
pub struct WatchSubscription {
    pub watcher_conn: PeerConn,
    pub relay: Arc<ShareRelay>,
    pub pictures: Arc<PictureQueue>,
    /// `None` when the stream before goes on.
    pub sound: Option<Arc<SoundQueue>>,
}

pub struct WatchChange {
    pub subscription: Option<WatchSubscription>,
    pub updated_shares: Vec<ScreenShareInfo>,
    pub control_targets: Vec<ControlTarget>,
}

/// Keep the first characters of a label that `allowed` lets through.
fn label(text: &str, allowed: impl Fn(char) -> bool) -> String {
    let kept = text.trim().chars().filter(|c| allowed(*c));
    kept.take(MAX_LABEL_CHARS).collect()
}

impl ServerState {
    /// Start a screen share in the voice channel of `session_id`. With the generation of the share
    /// that runs already it is an update of size, frame rate and labels. Another generation is
    /// another share and ends the one before.
    pub(crate) fn start_screen_share(
        &mut self,
        session_id: SessionId,
        request: ScreenShareRequest,
    ) -> Result<ShareStart, String> {
        let session = self.sessions.get(&session_id).ok_or("session not found")?;
        let channel_id = session
            .peer
            .channel_id
            .ok_or("join a voice channel before starting screen sharing")?;
        let presenter_tx = session.control_tx.clone();
        let info = self.checked(session_id, channel_id, request)?;

        if let Some(share) = self.screen_shares.get_mut(&session_id)
            && share.info.generation == info.generation
        {
            share.relay.update(&info)?;
            share.info = info;
            return Ok(ShareStart {
                info: share.info(),
                begun: None,
                targets: self.all_control_txs(),
            });
        }

        let replaced = self.end_share(session_id);
        let relay = Arc::new(ShareRelay::new(&info, presenter_tx, self.max_share_kbps));
        let share = ActiveShare {
            info: info.clone(),
            relay: Arc::clone(&relay),
        };
        self.screen_shares.insert(session_id, share);
        self.share_starts.send_replace(());
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or("session not found")?;
        session.peer.screen_sharing = true;
        let peer = session.peer.clone();
        Ok(ShareStart {
            info,
            begun: Some(Begun {
                relay,
                peer,
                replaced,
            }),
            targets: self.all_control_txs(),
        })
    }

    /// Turn a claim into an announcement, or say what is wrong with it.
    fn checked(
        &self,
        session_id: SessionId,
        channel_id: ChannelId,
        request: ScreenShareRequest,
    ) -> Result<ScreenShareInfo, String> {
        let ScreenShareRequest {
            generation,
            format_rev,
            width,
            height,
            fps,
            codec,
            source_name,
            encoder_name,
            bitrate_kbps,
            has_audio,
            codec_profile,
        } = request;
        if codec.is_audio() {
            return Err("a screen share's video codec cannot be an audio codec".into());
        }
        if !PICTURE_SIDE.contains(&width) || !PICTURE_SIDE.contains(&height) {
            return Err(format!("a screen share cannot be {width} × {height}"));
        }
        if !(1..=MAX_FPS).contains(&fps) {
            return Err(format!("a screen share cannot run at {fps} fps"));
        }
        if let Some(limit) = self.max_share_kbps
            && bitrate_kbps > limit
        {
            return Err(format!(
                "this server allows {} for a screen share",
                megabits(limit)
            ));
        }
        let source_name: String = source_name
            .trim()
            .chars()
            .take(MAX_SCREEN_SOURCE_NAME_CHARS)
            .collect();
        let codec_profile = codec_profile
            .map(|p| label(&p, |c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')))
            .filter(|p| !p.is_empty());
        Ok(ScreenShareInfo {
            session_id,
            channel_id,
            codec,
            generation,
            format_rev,
            width,
            height,
            fps,
            source_name: if source_name.is_empty() {
                "Screen".into()
            } else {
                source_name
            },
            watcher_count: 0,
            encoder_name: label(&encoder_name, |c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
            }),
            bitrate_kbps,
            has_audio,
            codec_profile,
        })
    }

    /// Forget the share of `session_id` and end its watchers' streams. Returns its channel.
    pub(super) fn end_share(&mut self, session_id: SessionId) -> Option<ChannelId> {
        let share = self.screen_shares.remove(&session_id)?;
        share.relay.close();
        Some(share.info.channel_id)
    }

    /// Stop an active screen share owned by `session_id` and drop all watcher streams.
    pub fn stop_screen_share(
        &mut self,
        session_id: SessionId,
    ) -> Option<(ChannelId, Option<PeerInfo>, Vec<ControlTarget>)> {
        let channel_id = self.end_share(session_id)?;
        let peer = self.sessions.get_mut(&session_id).map(|session| {
            session.peer.screen_sharing = false;
            session.peer.clone()
        });
        Some((channel_id, peer, self.all_control_txs()))
    }

    /// Where the frames of `session_id` go, while it shares.
    #[must_use]
    pub(crate) fn share_relay(&self, session_id: SessionId) -> Option<Arc<ShareRelay>> {
        let share = self.screen_shares.get(&session_id)?;
        Some(Arc::clone(&share.relay))
    }

    /// Hears of every share that starts from now on.
    pub(crate) fn share_starts(&self) -> watch::Receiver<()> {
        self.share_starts.subscribe()
    }

    /// Subscribe (`watch = true`) or unsubscribe `watcher_id` from one presenter. Watchers may
    /// follow any number of presenters at once. Subscribing again starts the streams anew.
    pub fn set_watching_screen_share(
        &mut self,
        watcher_id: SessionId,
        presenter_id: SessionId,
        watch: bool,
    ) -> Result<WatchChange, String> {
        let session = self.sessions.get(&watcher_id).ok_or("session not found")?;
        let watcher_conn = session.conn.clone();
        if presenter_id == watcher_id {
            return Err("cannot watch your own screen share".to_string());
        }
        let share = self.screen_shares.get(&presenter_id);
        let mut updated_shares = Vec::new();
        let subscription = if watch {
            let share = share.ok_or("peer is not currently sharing their screen")?;
            let (pictures, sound) = share.relay.watch(watcher_id);
            updated_shares.push(share.info());
            Some(WatchSubscription {
                watcher_conn,
                relay: Arc::clone(&share.relay),
                pictures,
                sound: Some(sound),
            })
        } else {
            updated_shares.extend(
                share
                    .filter(|share| share.relay.unwatch(watcher_id))
                    .map(ActiveShare::info),
            );
            None
        };
        Ok(WatchChange {
            subscription,
            updated_shares,
            control_targets: self.all_control_txs(),
        })
    }

    /// Take a session that is gone off every share it watched. Returns the shares that changed.
    pub(super) fn stop_watching_all(&self, session_id: SessionId) -> Vec<ScreenShareInfo> {
        self.screen_shares
            .values()
            .filter(|share| share.relay.unwatch(session_id))
            .map(ActiveShare::info)
            .collect()
    }

    /// Restart the pictures of a lagging watcher: discard everything queued and resume at the
    /// next keyframe. Nobody else notices.
    #[must_use]
    pub fn resync_watcher(
        &self,
        watcher_id: SessionId,
        presenter_id: SessionId,
    ) -> Option<WatchSubscription> {
        let watcher_conn = self.sessions.get(&watcher_id)?.conn.clone();
        let relay = self.share_relay(presenter_id)?;
        let pictures = relay.resync(watcher_id)?;
        Some(WatchSubscription {
            watcher_conn,
            relay,
            pictures,
            sound: None,
        })
    }
}

/// A rate for people.
pub(crate) fn megabits(kbps: u32) -> String {
    let text = format!("{:.2}", f64::from(kbps) / 1_000.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("at most {text} Mbit/s")
}
