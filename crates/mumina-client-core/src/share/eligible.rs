//! Which qualities the dialog may offer: the pairs that upload, server, source and this computer
//! all allow.

use mumina_video::compute_scaled_dimensions;

use super::quality::{Quality, Resolution, required_bps, share_cap_bps};
use super::setup::{QualityChoice, QualityLimit};

/// The chosen source, as far as it limits the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: Option<u16>,
    /// What the capture backend can deliver.
    pub capture_fps: Option<u16>,
}

impl Source {
    /// Output size within `resolution`, never larger than the source.
    #[must_use]
    pub fn output(&self, resolution: Resolution) -> (u16, u16) {
        let (w, h) = resolution.size();
        // A portrait source gets a portrait box.
        let (w, h) = if self.height > self.width {
            (h, w)
        } else {
            (w, h)
        };
        compute_scaled_dimensions(self.width, self.height, w, h)
    }

    /// Whether the source has that many different pictures per second.
    fn has_rate(&self, fps: u8) -> bool {
        // 59.94 Hz is reported as 59 by some systems.
        let enough = |hz: u16| hz + 1 >= u16::from(fps);
        // Without a word about it, sixty is what every screen does.
        self.refresh_hz.map_or(fps <= 60, enough) && self.capture_fps.is_none_or(enough)
    }

    /// The pairs that make sense for this source, best first.
    #[must_use]
    pub fn pairs(&self) -> Vec<Quality> {
        if self.width == 0 || self.height == 0 {
            return Vec::new();
        }
        Quality::all()
            .into_iter()
            .filter(|q| self.has_rate(q.fps))
            // The next smaller box already holds the whole source.
            .filter(|q| {
                q.resolution
                    .lower()
                    .is_none_or(|smaller| self.output(smaller) != self.output(q.resolution))
            })
            .collect()
    }
}

/// Everything that decides about the list.
pub struct Facts<'a> {
    pub upload_bps: u64,
    pub server_cap_kbps: Option<u32>,
    pub sound: bool,
    pub source: Source,
    /// Whether this computer keeps up with a pair.
    pub device: &'a dyn Fn(Quality) -> bool,
}

/// The pairs to offer, best first, and what keeps the list short.
#[must_use]
pub fn choices(facts: &Facts<'_>) -> (Vec<QualityChoice>, Option<QualityLimit>) {
    let cap = share_cap_bps(facts.upload_bps, facts.server_cap_kbps);
    let fits = |q: Quality, sound| q.required_bps(sound).is_some_and(|need| need <= cap);
    let of_source = facts.source.pairs();
    let (on_device, too_slow_here): (Vec<Quality>, Vec<Quality>) =
        of_source.iter().copied().partition(|q| (facts.device)(*q));
    let offered: Vec<QualityChoice> = on_device
        .iter()
        .filter(|q| fits(**q, facts.sound))
        .map(|&quality| {
            let (width, height) = facts.source.output(quality.resolution);
            let bps = quality.video_bps().unwrap_or_default();
            QualityChoice {
                quality,
                width,
                height,
                video_kbps: u32::try_from(bps / 1_000).unwrap_or(u32::MAX),
            }
        })
        .collect();

    let server_decides = facts
        .server_cap_kbps
        .is_some_and(|_| cap < share_cap_bps(facts.upload_bps, None));
    let limit = if on_device.is_empty() {
        Some(if of_source.is_empty() {
            QualityLimit::Source
        } else {
            QualityLimit::Device
        })
    } else if offered.is_empty() {
        Some(
            if facts.sound && on_device.iter().any(|q| fits(*q, false)) {
                QualityLimit::TooSlowWithSound
            } else if server_decides {
                QualityLimit::ServerCap
            } else {
                QualityLimit::UploadTooSlow
            },
        )
    } else if too_slow_here.iter().any(|q| fits(*q, facts.sound)) {
        Some(QualityLimit::Device)
    } else if offered.len() < on_device.len() {
        // A slow upload explains itself: its speed is right above the list.
        server_decides.then_some(QualityLimit::ServerCap)
    } else if of_source.len() < Quality::all().len() && covers_more(cap, facts.sound, &of_source) {
        Some(QualityLimit::Source)
    } else {
        None
    };
    (offered, limit)
}

/// The budget would allow more than the best pair of the source.
fn covers_more(cap: u64, sound: bool, of_source: &[Quality]) -> bool {
    let best = of_source.iter().filter_map(|q| q.video_bps()).max();
    Quality::all()
        .into_iter()
        .filter_map(Quality::video_bps)
        .any(|bps| Some(bps) > best && required_bps(bps, sound) <= cap)
}

#[cfg(test)]
mod tests {
    use super::super::quality::Resolution::{P360, P480, P720, P1080, P1440, P2160};
    use super::*;

    const fn screen(width: u32, height: u32, hz: u16) -> Source {
        Source {
            width,
            height,
            refresh_hz: Some(hz),
            capture_fps: None,
        }
    }

    fn offer(
        upload_mbps: f64,
        cap: Option<u32>,
        sound: bool,
        source: Source,
    ) -> (Vec<Quality>, Option<QualityLimit>) {
        let (list, limit) = choices(&Facts {
            upload_bps: (upload_mbps * 1e6) as u64,
            server_cap_kbps: cap,
            sound,
            source,
            device: &|_| true,
        });
        (list.into_iter().map(|c| c.quality).collect(), limit)
    }

    const fn q(r: Resolution, fps: u8) -> Quality {
        Quality::new(r, fps)
    }

    #[test]
    fn upload_decides_on_a_large_fast_screen() {
        let screen = screen(3840, 2160, 144);
        let (all, limit) = offer(64.0, None, true, screen);
        assert_eq!(all, Quality::all());
        assert_eq!(limit, None);
        let (ten, limit) = offer(10.0, None, true, screen);
        assert_eq!(limit, None);
        assert!(ten.contains(&q(P1080, 30)) && ten.contains(&q(P720, 60)));
        assert!(!ten.contains(&q(P1080, 60)));
        assert!(offer(15.0, None, true, screen).0.contains(&q(P1080, 60)));
        let (none, limit) = offer(0.7, None, true, screen);
        assert!(none.is_empty());
        assert_eq!(limit, Some(QualityLimit::UploadTooSlow));
        let (_, limit) = offer(0.9, None, true, screen);
        assert_eq!(limit, Some(QualityLimit::TooSlowWithSound));
        assert_eq!(offer(0.9, None, false, screen).0, [q(P360, 15)]);
    }

    #[test]
    fn the_server_cap_shortens_the_list_and_says_so() {
        let screen = screen(3840, 2160, 144);
        let (list, limit) = offer(64.0, Some(9_000), true, screen);
        assert_eq!(limit, Some(QualityLimit::ServerCap));
        assert_eq!(list[0], q(P1440, 15));
        assert!(list.contains(&q(P1080, 60)) && !list.contains(&q(P1080, 120)));
        assert_eq!(offer(10.0, Some(9_000), true, screen).1, None);
    }

    #[test]
    fn a_source_is_never_enlarged_nor_offered_twice() {
        let (list, limit) = offer(64.0, None, true, screen(1920, 1080, 60));
        assert_eq!(list[0], q(P1080, 60));
        assert_eq!(limit, Some(QualityLimit::Source));
        // An odd size between two boxes: the larger one means "as it is".
        let window = screen(1000, 700, 60);
        let (list, _) = offer(64.0, None, true, window);
        assert_eq!(list[0].resolution, P720);
        assert_eq!(window.output(P720), (1000, 700));
        let tiny = offer(64.0, None, true, screen(320, 200, 60)).0;
        assert!(tiny.iter().all(|q| q.resolution == P360), "{tiny:?}");
        assert!(!offer(64.0, None, true, screen(3840, 2160, 59)).0.is_empty());
    }

    #[test]
    fn unusual_shapes_keep_their_proportions() {
        let wide = screen(3440, 1440, 100);
        let (w, h) = wide.output(P1080);
        assert_eq!(w, 1920);
        assert!((f64::from(w) / f64::from(h) - 3440.0 / 1440.0).abs() < 0.02);
        let tall = screen(1080, 1920, 60);
        assert_eq!(tall.output(P1080), (1080, 1920));
        assert_eq!(tall.output(P720), (720, 1280));
        assert_eq!(offer(64.0, None, true, tall).0[0], q(P1080, 60));
    }

    #[test]
    fn frame_rates_stop_at_screen_and_capture() {
        let has = |source, fps| {
            offer(64.0, None, true, source)
                .0
                .iter()
                .any(|q| q.fps == fps)
        };
        assert!(has(screen(2560, 1440, 120), 120));
        assert!(has(screen(2560, 1440, 119), 120), "119.88 Hz");
        assert!(!has(screen(2560, 1440, 75), 120));
        assert!(has(screen(2560, 1440, 59), 60));
        assert!(!has(screen(2560, 1440, 50), 60));
        let mut unknown = screen(2560, 1440, 0);
        unknown.refresh_hz = None;
        assert!(has(unknown, 60) && !has(unknown, 120));
        let mut slow = screen(2560, 1440, 144);
        slow.capture_fps = Some(30);
        assert!(has(slow, 30) && !has(slow, 60));
    }

    #[test]
    fn a_slow_computer_is_named_as_the_reason() {
        let with = |device: &dyn Fn(Quality) -> bool| {
            choices(&Facts {
                upload_bps: 64_000_000,
                server_cap_kbps: None,
                sound: false,
                source: screen(3840, 2160, 144),
                device,
            })
        };
        let (list, limit) = with(&|q| q.resolution <= P480);
        assert_eq!(list[0].quality.resolution, P480);
        assert_eq!(limit, Some(QualityLimit::Device));
        assert_eq!(with(&|_| false), (Vec::new(), Some(QualityLimit::Device)));
        let (all, _) = with(&|q| q.resolution < P2160 || q.fps < 60);
        assert_eq!(all.len(), 20);
        assert_eq!(all[2].quality, q(P1440, 120));
    }
}
