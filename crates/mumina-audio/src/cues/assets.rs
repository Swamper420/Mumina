//! Bundled sounds for each cue.
use super::SoundCue;

macro_rules! embed_one {
    ($stem:literal) => {
        &[include_bytes!(concat!(
            "../../assets/sounds/",
            $stem,
            ".opus"
        ))]
    };
}

macro_rules! embed_two {
    ($stem:literal) => {
        &[
            include_bytes!(concat!("../../assets/sounds/", $stem, "_0.opus")),
            include_bytes!(concat!("../../assets/sounds/", $stem, "_1.opus")),
        ]
    };
}

impl SoundCue {
    /// File stem used for bundled assets and optional user overrides (`<stem>.opus` / `<stem>.wav`).
    #[must_use]
    pub const fn file_stem(self) -> &'static str {
        match self {
            Self::JoinChannel => "join_channel",
            Self::LeaveChannel => "leave_channel",
            Self::PeerJoined => "peer_joined",
            Self::PeerLeft => "peer_left",
            Self::Mute => "mute",
            Self::Unmute => "unmute",
            Self::Deafen => "deafen",
            Self::Undeafen => "undeafen",
            Self::ChatSend => "chat_send",
            Self::UiClick => "ui_click",
            Self::UiPrimary => "ui_primary",
            Self::UiDanger => "ui_danger",
            Self::UiToggleOn => "ui_toggle_on",
            Self::UiToggleOff => "ui_toggle_off",
            Self::UiSelect => "ui_select",
            Self::UiBack => "ui_back",
            Self::AppStartup => "app_startup",
            Self::AppClose => "app_close",
            Self::Connect => "connect",
            Self::Disconnect => "disconnect",
            Self::PeerJoinedServer => "peer_joined_server",
            Self::BotJoinedChannel => "bot_joined_channel",
            Self::PeerJoinedKalle => "peer_joined_kalle",
            Self::PeerJoinedLinuxinvuosi2026 => "peer_joined_linuxinvuosi2026",
            Self::PeerJoinedTappi => "peer_joined_tappi",
            Self::PeerJoinedTomu => "peer_joined_tomu",
            Self::Fail => "fail",
            Self::SaveSettings => "save_settings",
            Self::ChatImageSend => "chat_image_send",
            Self::ScreenShareStart => "screen_share_start",
            Self::WatchPartyStart => "watch_party_start",
            Self::MessageReceived => "message_received",
            Self::Mentioned => "mentioned",
            Self::ReactionReceived => "reaction_received",
            Self::FileShared => "file_shared",
            Self::ScreenShareStop => "screen_share_stop",
            Self::WatchPartyEnd => "watch_party_end",
            Self::PeerLeftServer => "peer_left_server",
            Self::MusicStarted => "music_started",
        }
    }

    /// Number of bundled acoustic takes available for this cue (1 or 2).
    #[must_use]
    pub const fn variant_count(self) -> usize {
        self.bundled().len()
    }

    /// Its own takes as Ogg Opus, before any user file or sound pack.
    pub(super) const fn bundled(self) -> &'static [&'static [u8]] {
        match self {
            Self::JoinChannel => embed_one!("dial_up/join_channel"),
            Self::LeaveChannel => embed_one!("dial_up/leave_channel"),
            Self::PeerJoined => embed_one!("dial_up/peer_joined"),
            Self::PeerLeft => embed_one!("dial_up/peer_left"),
            Self::Mute => embed_one!("dial_up/mute"),
            Self::Unmute => embed_one!("dial_up/unmute"),
            Self::Deafen => embed_one!("dial_up/deafen"),
            Self::Undeafen => embed_one!("dial_up/undeafen"),
            Self::ChatSend => embed_one!("dial_up/chat_send"),
            Self::UiClick => embed_one!("dial_up/ui_click"),
            Self::UiPrimary => embed_one!("dial_up/ui_primary"),
            Self::UiDanger => embed_two!("dial_up/ui_danger"),
            Self::UiToggleOn => embed_one!("dial_up/ui_toggle_on"),
            Self::UiToggleOff => embed_one!("dial_up/ui_toggle_off"),
            Self::UiSelect => embed_one!("dial_up/ui_select"),
            Self::UiBack => embed_one!("dial_up/ui_back"),
            Self::AppStartup => embed_one!("dial_up/app_startup"),
            Self::AppClose => embed_one!("dial_up/app_close"),
            Self::Connect => embed_one!("dial_up/connect"),
            Self::Disconnect => embed_one!("dial_up/disconnect"),
            Self::PeerJoinedServer => embed_one!("dial_up/peer_joined_server"),
            Self::BotJoinedChannel => embed_one!("dial_up/bot_joined_channel"),
            Self::PeerJoinedKalle => embed_one!("dial_up/peer_joined_kalle"),
            Self::PeerJoinedLinuxinvuosi2026 => embed_one!("dial_up/peer_joined_linuxinvuosi2026"),
            Self::PeerJoinedTappi => embed_one!("dial_up/peer_joined_tappi"),
            Self::PeerJoinedTomu => embed_one!("dial_up/peer_joined_tomu"),
            Self::Fail => embed_two!("dial_up/fail"),
            Self::SaveSettings => embed_one!("dial_up/save_settings"),
            Self::ChatImageSend => embed_one!("dial_up/chat_image_send"),
            Self::ScreenShareStart => embed_one!("dial_up/screen_share_start"),
            Self::WatchPartyStart => embed_one!("dial_up/watch_party_start"),
            Self::MessageReceived => embed_one!("dial_up/message_received"),
            Self::Mentioned => embed_one!("dial_up/mentioned"),
            Self::ReactionReceived => embed_one!("dial_up/reaction_received"),
            Self::FileShared => embed_one!("dial_up/file_shared"),
            Self::ScreenShareStop => embed_one!("dial_up/screen_share_stop"),
            Self::WatchPartyEnd => embed_one!("dial_up/watch_party_end"),
            Self::PeerLeftServer => embed_one!("dial_up/peer_left_server"),
            Self::MusicStarted => embed_one!("dial_up/music_started"),
        }
    }
}
