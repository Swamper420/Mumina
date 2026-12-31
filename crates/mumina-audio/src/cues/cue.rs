//! Everything Mumina can announce with a sound. Discriminants and file stems are stable: user
//! files and sound packs are named after them.

/// Discrete UI, chat, presence, game, and voice audio feedback cues controlled by
/// `ClientSettings::sound_cues`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SoundCue {
    /// Local user joined a voice channel (or switched channels).
    JoinChannel = 0,
    /// Local user left voice for the lobby.
    LeaveChannel = 1,
    /// Another user entered our current voice channel.
    PeerJoined = 2,
    /// Another user left our current voice channel.
    PeerLeft = 3,
    /// Local microphone (or a peer) muted.
    Mute = 4,
    /// Local microphone (or a peer) unmuted.
    Unmute = 5,
    /// Local audio deafened.
    Deafen = 6,
    /// Local audio undeafened.
    Undeafen = 7,
    /// Chat message sent (via Enter or Send button).
    ChatSend = 8,
    /// Standard tactile button press.
    UiClick = 9,
    /// Primary / confirmation button press.
    UiPrimary = 10,
    /// Destructive / stop / danger button press.
    UiDanger = 11,
    /// Checkbox or toggle switched on.
    UiToggleOn = 12,
    /// Checkbox or toggle switched off.
    UiToggleOff = 13,
    /// Light selection (tab, channel, dropdown item, segmented button, link).
    UiSelect = 14,
    /// Back, cancel, or dialog dismiss.
    UiBack = 15,
    /// Desktop application started up.
    AppStartup = 16,
    /// Desktop application closing.
    AppClose = 17,
    /// Connected to a Mumina server.
    Connect = 18,
    /// Disconnected from a Mumina server.
    Disconnect = 19,
    /// Another user connected to the server.
    PeerJoinedServer = 20,
    /// A bot joined our current voice channel.
    BotJoinedChannel = 21,
    /// User "Kalle" joined our current voice channel.
    PeerJoinedKalle = 22,
    /// User "Linuxinvuosi2026" joined our current voice channel.
    PeerJoinedLinuxinvuosi2026 = 23,
    /// User "Tappi" joined our current voice channel.
    PeerJoinedTappi = 24,
    /// User "tomu" joined our current voice channel.
    PeerJoinedTomu = 25,
    /// An action or request failed.
    Fail = 26,
    /// Settings were saved.
    SaveSettings = 27,
    /// A picture or media attachment was sent to chat.
    ChatImageSend = 28,
    /// Screen sharing started in the current voice channel.
    ScreenShareStart = 29,
    /// A watch party started in the current voice channel.
    WatchPartyStart = 30,
    /// Someone else wrote a chat message (off unless the user turns it on).
    MessageReceived = 31,
    /// Someone mentioned the local user or answered one of their messages.
    Mentioned = 32,
    /// Someone reacted to one of the local user's messages.
    ReactionReceived = 33,
    /// Someone else posted a picture or file.
    FileShared = 34,
    /// Somebody's screen share in the current voice channel ended.
    ScreenShareStop = 35,
    /// The watch party in the current voice channel ended.
    WatchPartyEnd = 36,
    /// Another user (not in our voice channel) left the server.
    PeerLeftServer = 37,
    /// A music bot started playing in the current voice channel (off unless turned on).
    MusicStarted = 38,
}

impl SoundCue {
    pub const COUNT: usize = 39;

    pub const ALL: [Self; Self::COUNT] = [
        Self::JoinChannel,
        Self::LeaveChannel,
        Self::PeerJoined,
        Self::PeerLeft,
        Self::Mute,
        Self::Unmute,
        Self::Deafen,
        Self::Undeafen,
        Self::ChatSend,
        Self::UiClick,
        Self::UiPrimary,
        Self::UiDanger,
        Self::UiToggleOn,
        Self::UiToggleOff,
        Self::UiSelect,
        Self::UiBack,
        Self::AppStartup,
        Self::AppClose,
        Self::Connect,
        Self::Disconnect,
        Self::PeerJoinedServer,
        Self::BotJoinedChannel,
        Self::PeerJoinedKalle,
        Self::PeerJoinedLinuxinvuosi2026,
        Self::PeerJoinedTappi,
        Self::PeerJoinedTomu,
        Self::Fail,
        Self::SaveSettings,
        Self::ChatImageSend,
        Self::ScreenShareStart,
        Self::WatchPartyStart,
        Self::MessageReceived,
        Self::Mentioned,
        Self::ReactionReceived,
        Self::FileShared,
        Self::ScreenShareStop,
        Self::WatchPartyEnd,
        Self::PeerLeftServer,
        Self::MusicStarted,
    ];

    /// Heard unless the user turned it off. Chat is quiet by default: only messages meant for
    /// the user make a sound. Music announces itself.
    #[must_use]
    pub const fn on_by_default(self) -> bool {
        !matches!(self, Self::MessageReceived | Self::MusicStarted)
    }

    /// The cue whose [`Self::file_stem`] is `stem`.
    #[must_use]
    pub fn from_stem(stem: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cue| cue.file_stem() == stem)
    }

    /// What the cue announces, for lists of sounds.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::JoinChannel => "You join a voice channel",
            Self::LeaveChannel => "You leave voice",
            Self::PeerJoined => "Someone joins your channel",
            Self::PeerLeft => "Someone leaves your channel",
            Self::Mute => "Microphone muted",
            Self::Unmute => "Microphone unmuted",
            Self::Deafen => "Sound off (deafened)",
            Self::Undeafen => "Sound back on",
            Self::ChatSend => "You send a message",
            Self::UiClick => "Button",
            Self::UiPrimary => "Main button",
            Self::UiDanger => "Stop or delete button",
            Self::UiToggleOn => "Switch turned on",
            Self::UiToggleOff => "Switch turned off",
            Self::UiSelect => "Tab, channel or list item",
            Self::UiBack => "Back or cancel",
            Self::AppStartup => "Mumina starts",
            Self::AppClose => "Mumina closes",
            Self::Connect => "Connected to the server",
            Self::Disconnect => "Disconnected or connection lost",
            Self::PeerJoinedServer => "Someone comes online",
            Self::BotJoinedChannel => "A bot joins your channel",
            Self::PeerJoinedKalle => "Kalle joins your channel",
            Self::PeerJoinedLinuxinvuosi2026 => "Linuxinvuosi2026 joins your channel",
            Self::PeerJoinedTappi => "Tappi joins your channel",
            Self::PeerJoinedTomu => "tomu joins your channel",
            Self::Fail => "Something failed",
            Self::SaveSettings => "Settings saved",
            Self::ChatImageSend => "You send a picture or file",
            Self::ScreenShareStart => "A screen share starts",
            Self::WatchPartyStart => "A watch party starts",
            Self::MessageReceived => "New message",
            Self::Mentioned => "Someone mentions or answers you",
            Self::ReactionReceived => "Reaction to your message",
            Self::FileShared => "Someone shares a picture or file",
            Self::ScreenShareStop => "A screen share ends",
            Self::WatchPartyEnd => "A watch party ends",
            Self::PeerLeftServer => "Someone goes offline",
            Self::MusicStarted => "Music starts in your channel",
        }
    }
}

/// A heading of the sound list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundGroup {
    pub title: &'static str,
    pub cues: &'static [SoundCue],
}

/// Every cue a user can hear, in the order a sound list shows them. [`SoundCue::SaveSettings`]
/// is left out: settings save themselves now, silently.
pub const SOUND_GROUPS: &[SoundGroup] = {
    use SoundCue as C;
    &[
        SoundGroup {
            title: "Voice",
            cues: &[
                C::JoinChannel,
                C::LeaveChannel,
                C::PeerJoined,
                C::PeerLeft,
                C::Mute,
                C::Unmute,
                C::Deafen,
                C::Undeafen,
            ],
        },
        SoundGroup {
            title: "People & Server",
            cues: &[
                C::Connect,
                C::Disconnect,
                C::PeerJoinedServer,
                C::PeerLeftServer,
                C::BotJoinedChannel,
                C::PeerJoinedKalle,
                C::PeerJoinedLinuxinvuosi2026,
                C::PeerJoinedTappi,
                C::PeerJoinedTomu,
            ],
        },
        SoundGroup {
            title: "Chat",
            cues: &[
                C::MessageReceived,
                C::Mentioned,
                C::ReactionReceived,
                C::FileShared,
                C::ChatSend,
                C::ChatImageSend,
            ],
        },
        SoundGroup {
            title: "Sharing & Music",
            cues: &[
                C::ScreenShareStart,
                C::ScreenShareStop,
                C::WatchPartyStart,
                C::WatchPartyEnd,
                C::MusicStarted,
            ],
        },
        SoundGroup {
            title: "Buttons & App",
            cues: &[
                C::UiClick,
                C::UiPrimary,
                C::UiDanger,
                C::UiToggleOn,
                C::UiToggleOff,
                C::UiSelect,
                C::UiBack,
                C::Fail,
                C::AppStartup,
                C::AppClose,
            ],
        },
    ]
};
