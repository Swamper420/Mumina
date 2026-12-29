//! What the Share Screen dialog shows: the upload test, the chosen source, and the qualities that
//! both of them allow. The controller owns the state; a UI only renders it and sends intents.

use serde::{Deserialize, Serialize};

use super::quality::{Quality, Resolution};

/// State of the upload test.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TestState {
    /// No valid result and no test running (e.g. after a cancel).
    #[default]
    Needed,
    Running {
        progress_pct: u8,
        /// Highest rate that got through so far.
        reached_kbps: u32,
    },
    Ready {
        upload_kbps: u32,
        age_secs: u64,
        /// Taken from an earlier test instead of one in this dialog.
        reused: bool,
    },
    Failed {
        reason: TestFailure,
        /// Do not offer the retry before this many seconds.
        retry_after_secs: u32,
    },
}

/// Why there is no usable result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestFailure {
    NotConnected,
    Disconnected,
    /// Other people are testing right now.
    ServerBusy,
    /// This account is testing on another device, or tested a moment ago.
    TooSoon,
    /// The rate never held still long enough to trust it.
    Unstable,
    /// Voice suffered, so the test was stopped.
    VoiceImpaired,
    TimedOut,
    /// A share of our own is running.
    Sharing,
    /// The server measures differently.
    ServerMismatch,
}

impl TestFailure {
    /// One sentence for the user.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NotConnected => "Connect to a server to test the connection.",
            Self::Disconnected => "The connection dropped during the test.",
            Self::ServerBusy => "Others are testing their connection right now.",
            Self::TooSoon => "A test of this account ran a moment ago.",
            Self::Unstable => "The connection was too uneven to measure.",
            Self::VoiceImpaired => "The test was stopped because it disturbed voice.",
            Self::TimedOut => "The test took too long.",
            Self::Sharing => "Stop sharing before you test the connection.",
            Self::ServerMismatch => "This server uses another version of the test.",
        }
    }
}

/// State of the chosen source.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SourceState {
    #[default]
    None,
    /// The desktop has to ask which screen or window (Wayland). Nothing is captured yet.
    NeedsPicking,
    /// The desktop's picker is open, or the source and the encoder are being checked.
    Checking,
    /// Capture runs locally from here on. Nothing is sent before the share starts.
    Ready {
        width: u32,
        height: u32,
        refresh_hz: Option<u16>,
    },
    Failed {
        message: String,
    },
}

/// Why the list of qualities is empty or shorter than the connection alone would allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityLimit {
    /// Not even the lowest quality fits into the upload.
    UploadTooSlow,
    /// It would fit without sound.
    TooSlowWithSound,
    ServerCap,
    /// Encoder or capture cannot keep up with more.
    Device,
    /// The source is smaller or slower than the qualities left out.
    Source,
}

/// One quality the user may pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityChoice {
    pub quality: Quality,
    /// What is actually sent for this source.
    pub width: u16,
    pub height: u16,
    pub video_kbps: u32,
}

/// Everything the dialog shows about quality.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ShareSetup {
    pub open: bool,
    pub test: TestState,
    pub source: SourceState,
    pub sound: bool,
    /// Best first. Empty until test and source are ready.
    pub choices: Vec<QualityChoice>,
    pub selected: Option<Quality>,
    pub limit: Option<QualityLimit>,
    /// The encoder that will be used, for diagnostics.
    pub encoder: Option<String>,
}

impl ShareSetup {
    /// Resolutions with at least one frame rate, smallest first.
    #[must_use]
    pub fn resolutions(&self) -> Vec<Resolution> {
        let mut found: Vec<Resolution> =
            self.choices.iter().map(|c| c.quality.resolution).collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Frame rates of `resolution`, slowest first.
    #[must_use]
    pub fn frame_rates(&self, resolution: Resolution) -> Vec<u8> {
        let mut found: Vec<u8> = self
            .choices
            .iter()
            .filter(|c| c.quality.resolution == resolution)
            .map(|c| c.quality.fps)
            .collect();
        found.sort_unstable();
        found
    }

    #[must_use]
    pub fn selected_choice(&self) -> Option<&QualityChoice> {
        self.choices
            .iter()
            .find(|c| Some(c.quality) == self.selected)
    }

    /// The share can start now.
    #[must_use]
    pub fn can_start(&self) -> bool {
        self.open
            && matches!(self.test, TestState::Ready { .. })
            && matches!(self.source, SourceState::Ready { .. })
            && self.selected_choice().is_some()
    }
}

/// Why a running share is below the selected quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReducedBy {
    Network,
    Encoder,
}

impl ReducedBy {
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Network => "Reduced for now: the connection is slower than when it was tested.",
            Self::Encoder => "Reduced for now: this computer cannot encode fast enough.",
        }
    }
}

/// What our own share is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalShareStatus {
    /// `None` for cameras.
    pub selected: Option<Quality>,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub video_kbps: u32,
    pub reduced: Option<ReducedBy>,
}

/// Why a watched share does not play well here. Never the fault of the presenter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum ViewerProblem {
    /// This device has no decoder for the stream.
    Unsupported { detail: String },
    /// The decoder is slower than the stream.
    DecodeTooSlow,
    /// The download cannot carry the stream.
    SlowDownload,
}

impl ViewerProblem {
    /// What to tell the viewer about a `height`p stream at `fps`.
    #[must_use]
    pub fn message(&self, height: u16, fps: u8) -> String {
        match self {
            Self::Unsupported { .. } | Self::DecodeTooSlow => format!(
                "This device can’t decode {height}p at {fps} fps. Ask the presenter to choose a \
                 lower setting."
            ),
            Self::SlowDownload => format!(
                "Your connection is too slow for {height}p at {fps} fps. Ask the presenter to \
                 choose a lower setting."
            ),
        }
    }
}
