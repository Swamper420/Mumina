//! The thread of one viewer. It takes the newest decoded picture and hands it to the UI thread in
//! the form that the window can show best.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mumina_client_core::{
    DecodeTarget, DecodedPicture, DecodedPixelFormat, VideoPull, VideoPullMode, VideoSinkHub,
};

use crate::pixels::{Rgba, rgba_from_bytes};
use crate::video_gl::{Feed, Route, Shown, Support};

/// Largest picture anyone sends.
const LARGEST: (u16, u16) = (3840, 2160);
/// Sizes for the CPU to scale to: before the window has laid out the tile, and at most for our
/// own preview.
const FIRST: (u32, u32) = (1280, 720);
const PREVIEW: (u32, u32) = (1280, 720);
const PULL_FOR: Duration = Duration::from_millis(500);
/// The stream opens a moment after the request to watch.
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// How long to wait for the next picture before asking for one, when the last does not fit any
/// more. A still desktop sends none.
const PATIENCE: Duration = Duration::from_millis(300);

/// The newest picture that the CPU converted.
#[derive(Default)]
pub struct Newest(Mutex<Option<(Shown, Rgba)>>);

impl Newest {
    pub(crate) fn put(&self, shown: Shown, picture: Rgba) {
        let old = self.lock().replace((shown, picture));
        drop(old);
    }

    pub fn take(&self) -> Option<(Shown, Rgba)> {
        self.lock().take()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(Shown, Rgba)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Puller {
    pub hub: Arc<VideoSinkHub>,
    pub rt: tokio::runtime::Handle,
    pub presenter: u16,
    /// Our own share.
    pub preview: bool,
    pub feed: Arc<Feed>,
    pub support: Arc<Support>,
    pub newest: Arc<Newest>,
}

impl Puller {
    /// Runs until the feed is closed.
    pub fn spawn(self) -> std::io::Result<JoinHandle<()>> {
        std::thread::Builder::new()
            .name("mumina-video-ui".into())
            .spawn(move || self.run())
    }

    fn run(&self) {
        let mut after = 0;
        // The picture shown last, and the size that was wanted when it came.
        let mut last: Option<(u64, (u16, u16))> = None;
        let mut unfit = Unfit::default();
        while !self.feed.is_closed() {
            let route = self.feed.route(&self.support);
            if self.feed.take_repeat() {
                after = 0;
            }
            let target = self.target(route);
            let wanted = (target.max_width, target.max_height);
            let wait = if unfit.since.is_some() {
                PATIENCE
            } else {
                PULL_FOR
            };
            let mode = VideoPullMode::Decoded(target);
            let pulled = self.rt.block_on(async {
                tokio::select! {
                    pulled = self.hub.pull(self.presenter, mode, after, wait) => Some(pulled),
                    () = self.feed.nudged() => None,
                }
            });
            match pulled {
                Some(VideoPull::Decoded(frame)) => {
                    after = frame.counter;
                    let picture = &frame.picture;
                    let shown = Shown {
                        counter: frame.counter,
                        width: picture.width,
                        height: picture.height,
                    };
                    let repeated = last.filter(|(counter, _)| *counter == frame.counter);
                    let fits = self.show(route, shown, picture)
                        && !repeated.is_some_and(|(_, was)| {
                            route == Route::Rgba && too_small(shown, was, wanted)
                        });
                    if repeated.is_none() {
                        last = Some((frame.counter, wanted));
                    }
                    unfit.note(fits);
                }
                Some(VideoPull::Gone) => {
                    (after, last) = (0, None);
                    self.rt.block_on(async {
                        let _ = tokio::time::timeout(LOOK_AGAIN, self.feed.nudged()).await;
                    });
                }
                Some(VideoPull::Encoded(_) | VideoPull::Empty) | None => {}
            }
            if unfit.is_due((route, wanted)) {
                self.hub.request_keyframe(self.presenter);
            }
        }
    }

    fn target(&self, route: Route) -> DecodeTarget {
        let gpu = route != Route::Rgba;
        let (max_width, max_height) = if gpu {
            // The GPU scales.
            LARGEST
        } else {
            scaled_by_cpu(self.feed.tile(), self.preview)
        };
        DecodeTarget {
            format: if gpu {
                DecodedPixelFormat::Nv12
            } else {
                DecodedPixelFormat::Rgba
            },
            max_width,
            max_height,
            allow_gpu: route == Route::Surface,
        }
    }

    /// `false`: the picture was decoded for another route.
    fn show(&self, route: Route, shown: Shown, picture: &DecodedPicture) -> bool {
        match (route, &picture.surface, picture.format) {
            (Route::Surface, Some(surface), _) => self.feed.put_surface(shown, surface.clone()),
            (Route::Surface | Route::Bytes, None, DecodedPixelFormat::Nv12) => {
                if !is_whole_nv12(picture) {
                    self.feed.limit(Route::Rgba);
                } else if !self.feed.put_bytes(shown, &picture.data) {
                    // Show it when the window is back.
                    self.feed.repeat();
                }
            }
            (Route::Rgba, None, DecodedPixelFormat::Rgba) => {
                let (width, height) = (u32::from(shown.width), u32::from(shown.height));
                if let Some(pixels) = rgba_from_bytes(&picture.data, width, height) {
                    self.newest.put(shown, pixels);
                    self.feed.wake();
                }
            }
            _ => return false,
        }
        true
    }
}

fn is_whole_nv12(picture: &DecodedPicture) -> bool {
    let (width, height) = (usize::from(picture.width), usize::from(picture.height));
    width % 2 == 0 && height % 2 == 0 && picture.data.len() >= width * height * 3 / 2
}

/// The box to decode into when the window can only show finished pictures.
fn scaled_by_cpu(tile: (u32, u32), preview: bool) -> (u16, u16) {
    let (mut width, mut height) = if tile.0 == 0 || tile.1 == 0 {
        FIRST
    } else {
        tile
    };
    if preview {
        width = width.min(PREVIEW.0);
        height = height.min(PREVIEW.1);
    }
    let side = |v: u32, largest: u16| u16::try_from(v.max(16)).unwrap_or(largest).min(largest);
    (side(width, LARGEST.0), side(height, LARGEST.1))
}

/// Whether a picture that was scaled down to fit `was` leaves pixels away that `wanted` has room
/// for.
fn too_small(shown: Shown, was: (u16, u16), wanted: (u16, u16)) -> bool {
    let scaled = shown.width >= was.0 || shown.height >= was.1;
    scaled && wanted.0 > shown.width && wanted.1 > shown.height
}

/// A picture on the screen that does not fit how it is shown now.
#[derive(Default)]
struct Unfit {
    since: Option<Instant>,
    asked: Option<(Route, (u16, u16))>,
}

impl Unfit {
    fn note(&mut self, fits: bool) {
        if fits {
            *self = Self::default();
        } else if self.since.is_none() {
            self.since = Some(Instant::now());
        }
    }

    /// Time to ask for a new picture. Once for each way to show it.
    fn is_due(&mut self, way: (Route, (u16, u16))) -> bool {
        let waited = self.since.is_some_and(|since| since.elapsed() >= PATIENCE);
        if !waited || self.asked == Some(way) {
            return false;
        }
        self.asked = Some(way);
        self.since = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_only_makes_as_many_pixels_as_the_tile_has() {
        assert_eq!(scaled_by_cpu((0, 0), false), FIRST_U16);
        assert_eq!(scaled_by_cpu((400, 225), false), (400, 225));
        assert_eq!(scaled_by_cpu((2560, 1440), false), (2560, 1440));
        assert_eq!(scaled_by_cpu((2560, 1440), true), (1280, 720));
        assert_eq!(scaled_by_cpu((7680, 4320), false), LARGEST);
        assert_eq!(scaled_by_cpu((3, 100_000), false), (16, 2160));
    }

    const FIRST_U16: (u16, u16) = (1280, 720);

    #[test]
    fn a_still_picture_is_asked_for_again_when_its_tile_grows() {
        let shown = |width, height| Shown {
            counter: 1,
            width,
            height,
        };
        assert!(too_small(shown(400, 225), (400, 300), (1600, 900)));
        // The stream itself has no more pixels.
        assert!(!too_small(shown(640, 360), (1280, 720), (1920, 1080)));
        // Nothing to gain while one side is as large as the tile.
        assert!(!too_small(shown(400, 225), (400, 300), (400, 900)));
        assert!(!too_small(shown(400, 225), (400, 300), (200, 100)));
    }

    #[test]
    fn a_new_picture_is_asked_for_once() {
        let way = (Route::Rgba, (1600, 900));
        let mut unfit = Unfit::default();
        unfit.note(false);
        assert!(!unfit.is_due(way));
        std::thread::sleep(PATIENCE);
        assert!(unfit.is_due(way));
        unfit.note(false);
        std::thread::sleep(PATIENCE);
        assert!(!unfit.is_due(way));
        assert!(unfit.is_due((Route::Bytes, (3840, 2160))));
        unfit.note(true);
        unfit.note(false);
        std::thread::sleep(PATIENCE);
        assert!(unfit.is_due(way));
    }
}
