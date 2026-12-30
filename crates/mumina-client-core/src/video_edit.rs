//! The video editor without its window: what a video on this device can become, pictures for the
//! timeline, and the conversion in the background. The work itself is in `mumina_video::convert`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mumina_video::convert::{
    self, Codec, LINES, Plan, PlanError, Size, Source, VideoPlan, Wish, working_encoders,
};
use mumina_video::media::{MediaDecoder, MediaDecoderConfig, MediaItem};
use mumina_video::{DecodedPixelFormat, VideoError};
use tempfile::TempDir;
use tokio::sync::{Semaphore, watch};

use crate::{ClientError, scratch};

/// A video as the editor sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableVideo {
    pub path: PathBuf,
    pub source: Source,
    /// Bright colours are brought down to what every screen shows when it is converted.
    pub hdr: bool,
    /// What it is compressed with unless it has to play everywhere. `None`: this device can only
    /// cut.
    pub codec: Option<Codec>,
}

impl EditableVideo {
    /// Read what the file says and try this device's encoders. Blocking, and the first call takes
    /// a moment.
    pub fn inspect(path: &Path) -> Result<Self, String> {
        let bytes = path.metadata().map_err(|e| e.to_string())?.len();
        let (_, info) = open(path, 64, 64, true)?;
        let source = Source::new(&info, bytes)
            .ok_or("It has no picture, or does not say how long it is.")?;
        let codec = [convert::best_codec(false), Codec::H264]
            .into_iter()
            .find(|&codec| !working_encoders(codec, 1280, 720).is_empty());
        Ok(Self {
            path: path.to_owned(),
            hdr: info.hdr,
            source,
            codec,
        })
    }

    /// The sizes this video can fill, largest first: its own, then the usual ones below.
    #[must_use]
    pub fn sizes(&self) -> Vec<u16> {
        let largest = u16::try_from(self.source.lines()).map_or(LINES[0], |l| l.min(LINES[0]));
        let mut sizes = vec![largest];
        // A few lines less is the same picture.
        sizes.extend(LINES.into_iter().filter(|&l| l * 10 < largest * 9));
        sizes
    }

    pub fn plan(&self, wish: &Wish, compatible: bool) -> Result<Plan, PlanError> {
        convert::plan(&self.source, wish, self.codec_for(compatible))
    }

    fn codec_for(&self, compatible: bool) -> Codec {
        match self.codec {
            Some(codec) if !compatible => codec,
            _ => Codec::H264,
        }
    }

    /// Whether this is worth suggesting: it is large and could be much smaller.
    #[must_use]
    pub fn worth_shrinking(&self) -> bool {
        self.codec
            .is_some_and(|codec| convert::worth_shrinking(&self.source, codec))
    }

    /// Something is cut off or silenced, so the result counts even if it is not smaller.
    fn changes(&self, plan: &Plan) -> bool {
        plan.duration_ms < self.source.duration_ms
            || (plan.audio == convert::AudioPlan::None && self.source.audio_codec.is_some())
    }
}

/// A finished video, deleted when this is dropped.
#[derive(Debug)]
pub struct EditedVideo {
    pub path: PathBuf,
    pub bytes: u64,
    _folder: TempDir,
}

impl EditedVideo {
    /// Keep bytes that only exist in memory (a pasted video) as a file, so they can be edited.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Self, ClientError> {
        let folder = scratch::folder()?;
        let path = folder.path().join(crate::sanitize_download_filename(name));
        std::fs::write(&path, bytes)?;
        Ok(Self {
            path,
            bytes: bytes.len() as u64,
            _folder: folder,
        })
    }
}

/// Convert on a thread of its own, one video after the other: each keeps the encoder busy.
/// `progress` gets 0 to 1. `None`: the result would not have been smaller, and nothing else was
/// wanted of it, so the original is the better file.
pub async fn convert_video(
    video: EditableVideo,
    wish: Wish,
    compatible: bool,
    cancel: Arc<AtomicBool>,
    progress: watch::Sender<f32>,
) -> Result<Option<EditedVideo>, ClientError> {
    static ONE: Semaphore = Semaphore::const_new(1);
    let _turn = ONE
        .acquire()
        .await
        .map_err(|e| ClientError::MediaError(e.to_string()))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(ClientError::Cancelled);
    }
    tokio::task::spawn_blocking(move || {
        let plan = video
            .plan(&wish, compatible)
            .map_err(|e| ClientError::MediaError(e.to_string()))?;
        let folder = scratch::folder()?;
        let stem = video.path.file_stem().unwrap_or("video".as_ref());
        let mut path = folder.path().join(stem);
        // `with_extension` would cut a name like "4.7. lake" short.
        path.as_mut_os_string().push(".mp4");
        let codec = video.codec_for(compatible);
        let done = convert::convert(&video.path, &path, &plan, codec, &cancel, |at| {
            progress.send_if_modified(|last| {
                let moved = (at - *last).abs() >= 0.01;
                if moved {
                    *last = at;
                }
                moved
            });
        });
        let done = match done {
            Ok(done) => done,
            Err(VideoError::Cancelled) => return Err(ClientError::Cancelled),
            Err(e) => return Err(ClientError::MediaError(e.to_string())),
        };
        if done.bytes >= video.source.bytes && !video.changes(&plan) {
            return Ok(None);
        }
        Ok(Some(EditedVideo {
            path,
            bytes: done.bytes,
            _folder: folder,
        }))
    })
    .await
    .map_err(|e| ClientError::MediaError(format!("the conversion stopped: {e}")))?
}

/// `count` pictures spread over the video, each fitted into the box, as RGBA with their place in
/// the row. Blocking. Stops when `each` returns false.
pub fn video_strip(
    path: &Path,
    count: usize,
    (max_width, max_height): (u16, u16),
    mut each: impl FnMut(usize, u16, u16, Vec<u8>) -> bool,
) -> Result<(), String> {
    /// Rather a picture from a little earlier than a long wait.
    const PATIENCE: Duration = Duration::from_millis(250);
    let (mut decoder, info) = open(path, max_width, max_height, false)?;
    let duration = info.duration_ms.ok_or("unknown length")?;
    for i in 0..count {
        let at = duration * (2 * i as u64 + 1) / (2 * count.max(1) as u64);
        decoder.seek(at).map_err(|e| e.to_string())?;
        let began = Instant::now();
        let mut found = None;
        loop {
            match decoder.next_item() {
                Ok(MediaItem::Video {
                    pts_ms,
                    width,
                    height,
                    data,
                    ..
                }) => {
                    let late = began.elapsed() > PATIENCE;
                    let there = pts_ms >= i64::try_from(at).unwrap_or(i64::MAX);
                    if there || late || found.is_none() {
                        found = Some((width, height, data.to_vec()));
                    }
                    if there || late {
                        break;
                    }
                }
                Ok(MediaItem::Audio { .. }) => {}
                Ok(MediaItem::End) => break,
                Err(e) if found.is_none() => return Err(e.to_string()),
                Err(_) => break,
            }
        }
        if let Some((width, height, pixels)) = found
            && !each(i, width, height, pixels)
        {
            return Ok(());
        }
    }
    Ok(())
}

fn open(
    path: &Path,
    max_width: u16,
    max_height: u16,
    sound: bool,
) -> Result<(MediaDecoder, mumina_video::MediaInfo), String> {
    mumina_video::media_playback_status()?;
    let file = File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    let config = MediaDecoderConfig {
        // A phone's processor is too slow for the 4K its camera records.
        prefer_hardware: cfg!(target_os = "android"),
        allow_gpu: false,
        max_width: max_width.max(16),
        max_height: max_height.max(16),
        format: DecodedPixelFormat::Rgba,
        // Without a rate, the file looks silent.
        audio_rate: sound.then_some(48_000),
    };
    MediaDecoder::open_reader(file, size, &config).map_err(|e| e.to_string())
}

/// For the UI: a plan that converts loses its own keyframes, so it cuts exactly.
#[must_use]
pub fn cuts_exactly(plan: &Plan) -> bool {
    plan.video != VideoPlan::Keep || plan.start_ms == 0
}

/// The largest file someone may still want: "Fit under" counts in decimal megabytes like phones
/// and file managers do.
#[must_use]
pub fn under_mb(mb: u32) -> Size {
    Size::Under(u64::from(mb.max(1)) * 1_000_000)
}
