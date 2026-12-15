//! Keep both packs on the same variant schedule so numbered overrides work in either.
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
            Self::DrawStart => "draw_start",
            Self::DrawTimeLow => "draw_time_low",
            Self::DrawEnd => "draw_end",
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
            Self::DrawGameStarted => "draw_game_started",
            Self::DrawTimeCritical => "draw_time_critical",
            Self::DrawCorrect => "draw_correct",
            Self::DrawClose => "draw_close",
        }
    }

    /// Number of bundled acoustic takes available for this cue (1 or 2).
    #[must_use]
    pub const fn variant_count(self) -> usize {
        self.classic_variants().len()
    }

    pub(super) const fn classic_variants(self) -> &'static [&'static [u8]] {
        match self {
            Self::JoinChannel => embed_one!("join_channel"),
            Self::LeaveChannel | Self::PeerLeft => embed_one!("leave_channel"),
            Self::PeerJoined => embed_one!("peer_joined"),
            Self::Mute | Self::Deafen => embed_one!("mute"),
            Self::Unmute | Self::Undeafen => embed_one!("unmute"),
            Self::DrawStart => embed_one!("draw_start"),
            Self::DrawTimeLow => embed_two!("draw_time_low"),
            Self::DrawEnd => embed_one!("draw_end"),
            Self::ChatSend
            | Self::UiClick
            | Self::UiPrimary
            | Self::UiToggleOn
            | Self::UiToggleOff
            | Self::UiSelect => embed_one!("ui_click"),
            Self::UiDanger | Self::Fail => embed_two!("fail"),
            Self::UiBack => embed_one!("ui_back"),
            Self::AppStartup => embed_one!("app_startup"),
            Self::AppClose => embed_one!("app_close"),
            Self::Connect => embed_one!("connect"),
            Self::Disconnect => embed_one!("disconnect"),
            Self::PeerJoinedServer => embed_one!("peer_joined_server"),
            Self::BotJoinedChannel => embed_one!("bot_joined_channel"),
            Self::PeerJoinedKalle => embed_one!("peer_joined_kalle"),
            Self::PeerJoinedLinuxinvuosi2026 => embed_one!("peer_joined_linuxinvuosi2026"),
            Self::PeerJoinedTappi => embed_one!("peer_joined_tappi"),
            Self::PeerJoinedTomu => embed_one!("peer_joined_tomu"),
            Self::SaveSettings => embed_one!("save_settings"),
            Self::ChatImageSend => embed_one!("chat_image_send"),
            Self::ScreenShareStart => embed_one!("screen_share_start"),
            Self::WatchPartyStart => embed_one!("watch_party_start"),
            Self::DrawGameStarted => embed_one!("draw_game_started"),
            Self::DrawTimeCritical => embed_two!("draw_time_critical"),
            Self::DrawCorrect => embed_one!("draw_correct"),
            Self::DrawClose => embed_one!("draw_close"),
        }
    }

    pub(super) const fn dial_up_variants(self) -> &'static [&'static [u8]] {
        match self {
            Self::JoinChannel => embed_one!("dial_up/join_channel"),
            Self::LeaveChannel => embed_one!("dial_up/leave_channel"),
            Self::PeerJoined => embed_one!("dial_up/peer_joined"),
            Self::PeerLeft => embed_one!("dial_up/peer_left"),
            Self::Mute => embed_one!("dial_up/mute"),
            Self::Unmute => embed_one!("dial_up/unmute"),
            Self::Deafen => embed_one!("dial_up/deafen"),
            Self::Undeafen => embed_one!("dial_up/undeafen"),
            Self::DrawStart => embed_one!("dial_up/draw_start"),
            Self::DrawTimeLow => embed_two!("dial_up/draw_time_low"),
            Self::DrawEnd => embed_one!("dial_up/draw_end"),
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
            Self::DrawGameStarted => embed_one!("dial_up/draw_game_started"),
            Self::DrawTimeCritical => embed_two!("dial_up/draw_time_critical"),
            Self::DrawCorrect => embed_one!("dial_up/draw_correct"),
            Self::DrawClose => embed_one!("dial_up/draw_close"),
        }
    }
}
