//! What the Share Screen dialog says about a [`ShareSetup`]. No state and no calls, only words.

use mumina_client_core::{
    Quality, QualityChoice, QualityLimit, Resolution, ScreenSourceKind, ShareSetup, SourceState,
    TestState,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{AppWindow, ShareDialogState, ShareSourceState, ShareTest};

const ABOUT_THE_TEST: &str = "The test takes 5 to 7 seconds and uses up to 40 MB of data.";
const STAYS_HERE: &str = "Nothing is sent before you click Start Sharing.";

/// The part of the dialog that follows from the setup.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub source: ShareSourceState,
    pub source_text: String,
    pub source_button: &'static str,
    pub test: ShareTest,
    pub test_progress: f32,
    pub test_text: String,
    pub test_detail: String,
    pub test_button: String,
    pub test_blocked: bool,
    pub quality_shown: bool,
    pub resolutions: Vec<Resolution>,
    pub resolution: Option<usize>,
    pub frame_rates: Vec<u8>,
    pub frame_rate: Option<usize>,
    pub output_size: String,
    pub limit_text: String,
    pub fits_without_sound: bool,
    pub details: String,
    pub can_start: bool,
}

impl View {
    /// `kind` is that of the chosen source.
    pub fn of(setup: &ShareSetup, kind: Option<ScreenSourceKind>) -> Self {
        let mut view = Self {
            can_start: setup.can_start(),
            ..Self::default()
        };
        view.source(setup, kind == Some(ScreenSourceKind::Portal));
        view.test(setup);
        view.quality(setup);
        view
    }

    fn source(&mut self, setup: &ShareSetup, portal: bool) {
        let (state, text, button) = match &setup.source {
            SourceState::None => (ShareSourceState::None, String::new(), ""),
            SourceState::NeedsPicking => (
                ShareSourceState::Picking,
                if cfg!(target_os = "android") {
                    format!("Allow screen capture in Android. {STAYS_HERE}")
                } else {
                    format!("Your desktop asks which screen or window to share. {STAYS_HERE}")
                },
                "Choose…",
            ),
            SourceState::Checking if portal => (
                ShareSourceState::Checking,
                if cfg!(target_os = "android") {
                    "Waiting for Android screen capture…".into()
                } else {
                    "Choose a screen or window in the dialog of your desktop…".into()
                },
                "",
            ),
            SourceState::Checking => (
                ShareSourceState::Checking,
                "Checking the source and the video encoder…".into(),
                "",
            ),
            SourceState::Ready {
                width,
                height,
                refresh_hz,
            } => {
                let rate = refresh_hz.map_or_else(String::new, |hz| format!(" at {hz} Hz"));
                let button = if portal { "Choose Again…" } else { "" };
                let text = format!("Ready: {width} x {height}{rate}. {STAYS_HERE}");
                (ShareSourceState::Ready, text, button)
            }
            SourceState::Failed { message } => {
                let button = if portal { "Choose…" } else { "Try Again" };
                (ShareSourceState::Failed, message.clone(), button)
            }
        };
        self.source = state;
        self.source_text = text;
        self.source_button = button;
    }

    fn test(&mut self, setup: &ShareSetup) {
        match &setup.test {
            TestState::Needed => {
                self.test = ShareTest::Needed;
                self.test_text = "Test your connection to see which qualities it can carry.".into();
                self.test_detail = ABOUT_THE_TEST.into();
                self.test_button = "Test Connection".into();
            }
            TestState::Running {
                progress_pct,
                reached_kbps,
            } => {
                self.test = ShareTest::Running;
                self.test_progress = f32::from(*progress_pct) / 100.0;
                self.test_text = if *reached_kbps > 0 {
                    format!("Testing your connection: {} so far", mbps(*reached_kbps))
                } else {
                    "Testing your connection…".into()
                };
                self.test_detail = ABOUT_THE_TEST.into();
                self.test_button = "Cancel Test".into();
            }
            TestState::Ready {
                upload_kbps,
                age_secs,
                ..
            } => {
                self.test = ShareTest::Ready;
                self.test_text = format!("Upload speed: {}", mbps(*upload_kbps));
                self.test_detail = format!("Tested {}.", ago(*age_secs));
                self.test_button = "Test Again".into();
            }
            TestState::Failed {
                reason,
                retry_after_secs,
            } => {
                self.test = ShareTest::Failed;
                self.test_text = reason.message().into();
                self.test_detail = ABOUT_THE_TEST.into();
                self.test_blocked = *retry_after_secs > 0;
                self.test_button = if self.test_blocked {
                    format!("Try Again in {retry_after_secs} s")
                } else {
                    "Try Again".into()
                };
            }
        }
    }

    fn quality(&mut self, setup: &ShareSetup) {
        let ready = matches!(setup.test, TestState::Ready { .. })
            && matches!(setup.source, SourceState::Ready { .. });
        if !ready {
            return;
        }
        self.limit_text = limit_text(setup.limit, setup.choices.is_empty()).into();
        self.quality_shown = !setup.choices.is_empty() || !self.limit_text.is_empty();
        self.fits_without_sound = setup.limit == Some(QualityLimit::TooSlowWithSound);
        self.resolutions = setup.resolutions();
        let Some(choice) = setup.selected_choice() else {
            return;
        };
        let Quality { resolution, fps } = choice.quality;
        self.resolution = self.resolutions.iter().position(|&r| r == resolution);
        self.frame_rates = setup.frame_rates(resolution);
        self.frame_rate = self.frame_rates.iter().position(|&f| f == fps);
        self.output_size = output_size(choice);
        let encoder = setup.encoder.as_deref();
        let encoder = encoder.map_or_else(String::new, |name| format!(" with {name}"));
        self.details = format!("Sends {}{encoder}.", mbps(choice.video_kbps));
    }

    pub fn show(self, ui: &AppWindow) {
        let sd = ui.global::<ShareDialogState>();
        sd.set_source_state(self.source);
        sd.set_source_text(self.source_text.into());
        sd.set_source_button(self.source_button.into());
        sd.set_test(self.test);
        sd.set_test_progress(self.test_progress);
        sd.set_test_text(self.test_text.into());
        sd.set_test_detail(self.test_detail.into());
        sd.set_test_button(self.test_button.into());
        sd.set_test_blocked(self.test_blocked);
        let labels = self.resolutions.iter().map(|r| r.label().to_string());
        set_labels(sd.get_resolutions(), labels, |m| sd.set_resolutions(m));
        sd.set_resolution_index(index(self.resolution));
        let labels = self.frame_rates.iter().map(|fps| format!("{fps} fps"));
        set_labels(sd.get_frame_rates(), labels, |m| sd.set_frame_rates(m));
        sd.set_frame_rate_index(index(self.frame_rate));
        sd.set_output_size(self.output_size.into());
        sd.set_limit_text(self.limit_text.into());
        sd.set_fits_without_sound(self.fits_without_sound);
        sd.set_details(self.details.into());
        sd.set_can_start(self.can_start);
        // Last, so that a section never appears with the values of before.
        sd.set_quality_shown(self.quality_shown);
    }
}

/// Keep the model while the labels are the same, or buttons would change under the pointer.
fn set_labels(
    current: ModelRc<SharedString>,
    labels: impl Iterator<Item = String>,
    set: impl FnOnce(ModelRc<SharedString>),
) {
    use slint::Model;
    let labels: Vec<SharedString> = labels.map(Into::into).collect();
    if !current.iter().eq(labels.iter().cloned()) {
        set(ModelRc::new(VecModel::from(labels)));
    }
}

pub fn index(i: Option<usize>) -> i32 {
    i.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)
}

/// The rate to go on with when the user picks `resolution`: the present one, or else the next
/// lower one there is.
pub fn quality_at(setup: &ShareSetup, resolution: Resolution) -> Option<Quality> {
    let rates = setup.frame_rates(resolution);
    let present = setup.selected.map_or(u8::MAX, |q| q.fps);
    let fps = rates
        .iter()
        .rev()
        .find(|&&fps| fps <= present)
        .or_else(|| rates.first())?;
    Some(Quality::new(resolution, *fps))
}

fn limit_text(limit: Option<QualityLimit>, nothing_left: bool) -> &'static str {
    match (limit, nothing_left) {
        (Some(QualityLimit::UploadTooSlow), true) => {
            "Your upload is too slow to share a screen, even at the lowest quality."
        }
        (Some(QualityLimit::UploadTooSlow), false) => "Higher settings need a faster upload.",
        (Some(QualityLimit::TooSlowWithSound), _) => {
            "Your upload is too slow for a screen share with sound. It is fast enough without."
        }
        (Some(QualityLimit::ServerCap), true) => {
            "The limit of this server is too low to share a screen."
        }
        (Some(QualityLimit::ServerCap), false) => {
            "This server limits the quality of screen shares."
        }
        (Some(QualityLimit::Device), true) => {
            "This computer is too slow to share its screen, even at the lowest quality."
        }
        (Some(QualityLimit::Device), false) => {
            "This computer is not fast enough for higher settings."
        }
        (Some(QualityLimit::Source), true) => "This source has no picture to share.",
        (Some(QualityLimit::Source), false) => {
            "Higher settings would not look better with this source."
        }
        (None, true) => "No quality fits. Test the connection again.",
        (None, false) => "",
    }
}

/// Only worth a word when the picture does not have the size that the resolution stands for.
fn output_size(choice: &QualityChoice) -> String {
    if choice.quality.resolution.size() == (choice.width, choice.height) {
        return String::new();
    }
    format!(
        "Others get a picture of {} x {} pixels.",
        choice.width, choice.height
    )
}

fn mbps(kbps: u32) -> String {
    let mbps = f64::from(kbps) / 1000.0;
    if mbps < 10.0 {
        format!("{mbps:.1} Mbps")
    } else {
        format!("{mbps:.0} Mbps")
    }
}

fn ago(secs: u64) -> String {
    let count = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match secs / 60 {
        0 => "just now".into(),
        minutes @ 1..60 => count(minutes, "minute"),
        minutes @ 60..1440 => count(minutes / 60, "hour"),
        minutes => count(minutes / 1440, "day"),
    }
}

#[cfg(test)]
pub mod tests {
    use mumina_client_core::Resolution::{P720, P1080, P1440, P2160};
    use mumina_client_core::TestFailure;

    use super::*;

    const PORTAL: Option<ScreenSourceKind> = Some(ScreenSourceKind::Portal);
    const MONITOR: Option<ScreenSourceKind> = Some(ScreenSourceKind::Monitor);

    /// A tested connection, a chosen 21:9 screen, and `pairs` to choose from.
    pub fn ready(pairs: &[(Resolution, u8)]) -> ShareSetup {
        let choice = |&(resolution, fps): &(Resolution, u8)| {
            let height = resolution.size().0 / 43 * 18;
            QualityChoice {
                quality: Quality::new(resolution, fps),
                width: resolution.size().0,
                height,
                video_kbps: 8_000,
            }
        };
        ShareSetup {
            open: true,
            test: TestState::Ready {
                upload_kbps: 24_300,
                age_secs: 7_300,
                reused: true,
            },
            source: SourceState::Ready {
                width: 3440,
                height: 1440,
                refresh_hz: Some(144),
            },
            sound: true,
            choices: pairs.iter().map(choice).collect(),
            selected: pairs.first().map(|&(r, fps)| Quality::new(r, fps)),
            limit: None,
            encoder: Some("h264_vaapi".into()),
        }
    }

    #[test]
    fn qualities_wait_for_both_the_test_and_the_source() {
        let whole = ready(&[(P1080, 60)]);
        assert!(View::of(&whole, MONITOR).quality_shown);
        for part in [
            ShareSetup {
                test: TestState::Needed,
                ..whole.clone()
            },
            ShareSetup {
                source: SourceState::NeedsPicking,
                ..whole.clone()
            },
        ] {
            let view = View::of(&part, PORTAL);
            assert!(!view.quality_shown && !view.can_start, "{view:?}");
            assert!(view.resolutions.is_empty() && view.details.is_empty());
        }
    }

    #[test]
    fn only_rates_of_the_chosen_resolution_are_offered() {
        let mut setup = ready(&[
            (P1440, 60),
            (P1440, 30),
            (P1080, 120),
            (P1080, 60),
            (P720, 15),
        ]);
        let view = View::of(&setup, MONITOR);
        assert_eq!(view.resolutions, [P720, P1080, P1440]);
        assert_eq!(view.resolution, Some(2));
        assert_eq!((view.frame_rates, view.frame_rate), (vec![30, 60], Some(1)));

        // Another resolution keeps the rate, or takes the next lower one, or what there is.
        assert_eq!(quality_at(&setup, P1080), Some(Quality::new(P1080, 60)));
        assert_eq!(quality_at(&setup, P720), Some(Quality::new(P720, 15)));
        setup.selected = Some(Quality::new(P720, 15));
        assert_eq!(quality_at(&setup, P1440), Some(Quality::new(P1440, 30)));
        assert_eq!(quality_at(&setup, P2160), None);
    }

    #[test]
    fn the_real_size_is_told_when_it_is_not_the_usual_one() {
        let mut setup = ready(&[(P1080, 60)]);
        let size = View::of(&setup, MONITOR).output_size;
        assert!(size.contains("1920 x 792"), "{size}");
        setup.choices[0].height = 1080;
        assert_eq!(View::of(&setup, MONITOR).output_size, "");
    }

    #[test]
    fn a_slow_upload_with_sound_offers_to_leave_the_sound_out() {
        let mut setup = ready(&[]);
        setup.limit = Some(QualityLimit::TooSlowWithSound);
        let view = View::of(&setup, MONITOR);
        assert!(view.quality_shown && view.fits_without_sound && !view.can_start);
        setup.limit = Some(QualityLimit::UploadTooSlow);
        let view = View::of(&setup, MONITOR);
        assert!(view.quality_shown && !view.fits_without_sound);
        assert!(view.limit_text.contains("too slow"));
    }

    #[test]
    fn a_failed_test_says_why_and_when_to_try_again() {
        let mut setup = ready(&[]);
        setup.test = TestState::Failed {
            reason: TestFailure::ServerBusy,
            retry_after_secs: 12,
        };
        let view = View::of(&setup, MONITOR);
        assert_eq!(view.test_text, TestFailure::ServerBusy.message());
        assert!(view.test_blocked);
        assert_eq!(view.test_button, "Try Again in 12 s");
        setup.test = TestState::Failed {
            reason: TestFailure::Unstable,
            retry_after_secs: 0,
        };
        let view = View::of(&setup, MONITOR);
        assert!(!view.test_blocked);
        assert_eq!(view.test_button, "Try Again");
    }

    #[test]
    fn only_a_source_of_the_desktop_picker_has_to_be_chosen_there() {
        let mut setup = ready(&[]);
        assert_eq!(View::of(&setup, PORTAL).source_button, "Choose Again…");
        assert_eq!(View::of(&setup, MONITOR).source_button, "");
        setup.source = SourceState::NeedsPicking;
        let view = View::of(&setup, PORTAL);
        assert_eq!(view.source_button, "Choose…");
        assert!(view.source_text.contains(STAYS_HERE));
        setup.source = SourceState::Failed {
            message: "No encoder.".into(),
        };
        let view = View::of(&setup, MONITOR);
        assert_eq!(
            (view.source_text.as_str(), view.source_button),
            ("No encoder.", "Try Again")
        );
    }

    #[test]
    fn ages_are_easy_to_read() {
        assert_eq!(ago(59), "just now");
        assert_eq!(ago(60), "1 minute ago");
        assert_eq!(ago(3_599), "59 minutes ago");
        assert_eq!(ago(7_300), "2 hours ago");
        assert_eq!(ago(90_000), "1 day ago");
        assert_eq!(mbps(4_250), "4.2 Mbps");
        assert_eq!(mbps(24_300), "24 Mbps");
    }
}
