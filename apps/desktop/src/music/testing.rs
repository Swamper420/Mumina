//! A music bot for UI tests: it answers the player's requests from made-up songs, with made-up
//! covers, in the test's thread. No server, sockets or sound.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_client_core::{BotPanelView, BotPanelsStatus, ClientController};
use mumina_protocol::{
    BotPanel, BotPanelResponse, MusicChannel, MusicDuplicates, MusicHistoryEntry,
    MusicLibraryEntry, MusicPanel, MusicPlacement, MusicPlaylistItem, MusicPlaylistKind,
    MusicPlaylistSummary, MusicRelease, MusicReleaseInfo, MusicReleaseKind, MusicRequest,
    MusicResponse, MusicStatus, MusicTrack,
};

use super::window;
use crate::app::{MainPresenter, MusicPresenter};
use crate::{AppWindow, MusicWindow};

type Done = Box<dyn FnOnce(&Rc<MusicPresenter>, Result<BotPanelResponse, String>)>;

/// Requests waiting for the test to answer them.
#[derive(Default)]
pub struct FakeBot {
    on: Cell<bool>,
    pending: RefCell<VecDeque<(MusicRequest, Done)>>,
}

impl FakeBot {
    pub fn is_on(&self) -> bool {
        self.on.get()
    }

    pub fn takes(&self, _bot: u16, _request: &MusicRequest) -> bool {
        self.is_on()
    }

    pub fn asked(&self, request: MusicRequest, done: Done) {
        self.pending.borrow_mut().push_back((request, done));
    }
}

const BOT: u16 = 7;

/// The player over a bot with songs, playlists and albums.
pub struct Player {
    pub main: Rc<MainPresenter>,
    app: Rc<MusicPresenter>,
    rt: tokio::runtime::Runtime,
    dir: std::path::PathBuf,
    pub panel: MusicPanel,
    /// Details of every queued song, by entry id.
    pub songs: Vec<MusicTrack>,
    pub lists: Vec<(MusicPlaylistSummary, Vec<MusicTrack>)>,
    pub library: Vec<MusicTrack>,
    /// What "New releases" finds.
    pub releases: Vec<MusicRelease>,
    /// (duplicates, total) the bot asks about next.
    pub duplicates: Option<(u32, u32)>,
    /// Every request but thumbnails, in order.
    pub log: Vec<MusicRequest>,
    pub covers: usize,
}

const WORDS: [&str; 16] = [
    "Midnight", "Harbor", "Glass", "Echo", "Paper", "Lanterns", "Northern", "Tides", "Velvet",
    "Static", "Golden", "Hour", "Winter", "Signals", "Hollow", "Rivers",
];
pub const ARTISTS: [&str; 6] = [
    "Aurora Lane",
    "The Quiet Engines",
    "Sable & Finch",
    "Kite Parade",
    "Marlowe",
    "Oslo Static",
];

pub fn song(n: usize) -> MusicTrack {
    let (a, b) = (WORDS[n % 16], WORDS[(n / 16 + n * 5 + 1) % 16]);
    let title = match n % 7 {
        3 => format!("{a} {b} (Live at the Old Observatory, Extended Anniversary Version)"),
        5 => a.to_string(),
        _ => format!("{a} {b}"),
    };
    MusicTrack {
        key: format!("song-{n}"),
        title,
        artist: Some(ARTISTS[n % 6].into()),
        duration_ms: Some(150_000 + (n as u64 * 7919) % 200_000),
        url: Some(format!("https://example.com/watch/{n}")),
        requested_by: ["Alice", "Bob", "Maya"][n % 3].into(),
        cached: n % 3 != 1,
        has_thumbnail: n % 11 != 4,
    }
}

/// Artists as YouTube Music has them.
fn artists_online() -> Vec<MusicChannel> {
    let artist = |(n, name): (usize, &&str)| MusicChannel {
        id: format!("UC{n}"),
        name: (*name).into(),
        url: format!("https://example.com/channel/UC{n}"),
        subscribers: None,
        description: (n != 3).then(|| format!("{}.4M monthly audience", 9 - n)),
        has_thumbnail: n != 2,
    };
    ARTISTS.iter().enumerate().map(artist).collect()
}

fn albums_online() -> Vec<MusicRelease> {
    use MusicReleaseKind::{Album, Ep, Single};
    (0..10)
        .map(|n| MusicRelease {
            title: song(n * 3).title,
            url: format!("https://example.com/album/{n}"),
            track_count: None,
            has_thumbnail: true,
            release: MusicReleaseInfo {
                kind: Some([Album, Album, Ep, Single][n % 4]),
                year: Some(2020 - n as u16),
            },
            artist: Some(ARTISTS[n % 2].into()),
        })
        .collect()
}

impl Player {
    /// A bot with `queued` songs, playing the one at `current`; its player is not open yet.
    pub fn new(queued: usize, current: usize) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mumina-music-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let main = {
            let _in = rt.enter();
            let ctrl = Arc::new(ClientController::open_in_dir(&dir).unwrap());
            let filter = tracing_subscriber::EnvFilter::new("off");
            let log = tracing_subscriber::reload::Layer::new(filter).1;
            MainPresenter::new(AppWindow::new().unwrap(), rt.handle().clone(), ctrl, log)
        };
        let app = Rc::clone(&main.model.music);
        app.model.bot.on.set(true);
        super::install(&app);
        let mut player = Self {
            main,
            app,
            rt,
            dir,
            panel: MusicPanel {
                status: MusicStatus::Playing,
                position_ms: 83_000,
                volume_pct: 60,
                queue_revision: 1,
                library_count: 214,
                library_bytes: 1_900_000_000,
                library_limit_bytes: Some(5_000_000_000),
                ..MusicPanel::default()
            },
            songs: (0..queued).map(song).collect(),
            lists: Vec::new(),
            library: (0..214).map(song).collect(),
            releases: Vec::new(),
            duplicates: None,
            log: Vec::new(),
            covers: 0,
        };
        player.panel.queue_ids = (0..queued as u64).map(|i| i + 1000).collect();
        player.play(current);
        player
    }

    /// Handmade playlists, and albums by several artists.
    pub fn with_lists(mut self) -> Self {
        for (i, name) in [
            "Friday night",
            "Slow mornings",
            "Road trip 2026",
            "Focus",
            "Songs Maya keeps putting on at every single party",
            "Rainy",
            "Workout",
            "Dinner",
            "Game soundtracks",
            "Covers",
        ]
        .into_iter()
        .enumerate()
        {
            self.add_list(
                name,
                MusicPlaylistKind::Playlist,
                None,
                i * 13 + [0, 1, 25][i % 3],
                i,
            );
        }
        for (a, artist) in ARTISTS.into_iter().enumerate() {
            for album in 0..=(a * 2) {
                let title = format!("{artist} - {}", song(a * 16 + album * 3).title);
                self.add_list(
                    &title,
                    MusicPlaylistKind::Album,
                    Some(artist),
                    // Now and then an EP or a single.
                    [11, 11, 5, 11, 2, 1][(a + album) % 6],
                    a * 40 + album,
                );
            }
        }
        self
    }

    pub fn add_list(
        &mut self,
        name: &str,
        kind: MusicPlaylistKind,
        artist: Option<&str>,
        songs: usize,
        seed: usize,
    ) -> i64 {
        let songs: Vec<_> = (0..songs).map(|i| song(seed * 31 + i)).collect();
        let id = self.lists.len() as i64 + 1;
        let summary = MusicPlaylistSummary {
            id,
            name: name.into(),
            created_by: "Alice".into(),
            track_count: songs.len() as u32,
            total_duration_ms: songs.iter().filter_map(|t| t.duration_ms).sum(),
            updated_at_unix_ms: super::rows::now_ms() - id * 86_400_000,
            kind,
            artist: artist.map(Into::into),
            cover_keys: songs.iter().take(4).map(|t| t.key.clone()).collect(),
            release: MusicReleaseInfo {
                kind: None,
                year: artist.map(|_| 1990 + (seed * 7 % 35) as u16),
            },
            // One artist has no picture.
            artist_key: artist
                .filter(|a| *a != ARTISTS[2])
                .map(|a| format!("artist:{a}")),
        };
        self.lists.push((summary, songs));
        id
    }

    /// Open the player in the main window and answer everything it asks.
    pub fn open(&mut self) {
        self.publish();
        window::open_for(&self.app, Some(BOT));
        self.answer();
    }

    /// The player's own window, over the same state.
    pub fn open_window(&mut self) -> MusicWindow {
        self.open();
        let own = window::detach_for_test(&self.app);
        self.answer();
        own
    }

    /// Rows of `list` on screen.
    pub fn on_screen(&self, list: usize) -> std::ops::Range<usize> {
        window::on_screen(&self.app, list)
    }

    pub fn play(&mut self, at: usize) {
        self.panel.current_index = u32::try_from(at).ok().filter(|_| at < self.songs.len());
        self.panel.current = self.songs.get(at).cloned();
    }

    /// Change the queue as the bot would: ids in their new order.
    pub fn requeue(&mut self, change: impl FnOnce(&mut Vec<(u64, MusicTrack)>)) {
        let mut all: Vec<_> = std::mem::take(&mut self.panel.queue_ids)
            .into_iter()
            .zip(std::mem::take(&mut self.songs))
            .collect();
        let playing = self
            .panel
            .current_index
            .and_then(|i| all.get(i as usize).map(|(id, _)| *id));
        change(&mut all);
        (self.panel.queue_ids, self.songs) = all.into_iter().unzip();
        let at = self
            .panel
            .queue_ids
            .iter()
            .position(|id| Some(*id) == playing);
        self.play(at.unwrap_or(usize::MAX));
        self.panel.queue_revision += 1;
    }

    pub fn publish(&mut self) {
        self.panel.queue = self.songs.iter().take(16).cloned().collect();
        self.panel.queue_total = self.songs.len() as u32;
        self.panel.remaining_ms = Some(self.songs.iter().filter_map(|t| t.duration_ms).sum());
        {
            let mut local = self.app.model.local.borrow_mut();
            local.session = Some(1);
            local.status = Some(BotPanelsStatus::Ready);
            local.read_at = Some(Instant::now());
            local.panels = vec![BotPanelView {
                bot_session_id: BOT,
                bot_nickname: "Jukebox".into(),
                channel_id: None,
                panel: BotPanel::Music(self.panel.clone()),
                age: Duration::ZERO,
            }];
        }
        super::render(&self.app);
    }

    /// Answer every request, and those the answers lead to.
    pub fn answer(&mut self) {
        loop {
            let next = self.app.model.bot.pending.borrow_mut().pop_front();
            let Some((request, done)) = next else {
                return;
            };
            let response = self.respond(&request);
            if matches!(request, MusicRequest::Thumbnail { .. }) {
                self.covers += 1;
            } else {
                self.log.push(request);
            }
            done(&self.app, Ok(response));
        }
    }

    /// Requests since the last call, without the ones that only read.
    pub fn sent(&mut self) -> Vec<MusicRequest> {
        self.answer();
        let mut log = std::mem::take(&mut self.log);
        log.retain(|r| {
            !matches!(
                r,
                MusicRequest::QueuePage { .. }
                    | MusicRequest::Playlists
                    | MusicRequest::PlaylistItems { .. }
                    | MusicRequest::Library { .. }
                    | MusicRequest::History { .. }
            )
        });
        log
    }

    fn respond(&mut self, request: &MusicRequest) -> BotPanelResponse {
        let page = |offset: u32, limit: u16, len: usize| {
            let from = (offset as usize).min(len);
            from..(from + limit as usize).min(len)
        };
        BotPanelResponse::Music(match request {
            MusicRequest::QueuePage {
                revision,
                offset,
                limit,
            } => MusicResponse::QueuePage {
                revision: *revision,
                offset: *offset,
                tracks: self.songs[page(*offset, *limit, self.songs.len())].to_vec(),
            },
            MusicRequest::Thumbnail { key, max_px } => MusicResponse::Thumbnail {
                key: key.clone(),
                jpeg: cover(key, *max_px),
            },
            MusicRequest::Playlists => {
                MusicResponse::Playlists(self.lists.iter().map(|(p, _)| p.clone()).collect())
            }
            MusicRequest::PlaylistItems {
                playlist_id,
                offset,
                limit,
            } => {
                let songs = &self.lists[(*playlist_id - 1) as usize].1;
                let page = page(*offset, *limit, songs.len());
                MusicResponse::PlaylistItems {
                    playlist_id: *playlist_id,
                    offset: *offset,
                    total: songs.len() as u32,
                    items: page
                        .map(|i| MusicPlaylistItem {
                            id: playlist_id * 100_000 + i as i64,
                            track: songs[i].clone(),
                        })
                        .collect(),
                }
            }
            MusicRequest::Library {
                query,
                offset,
                limit,
                ..
            } => {
                let query = query.to_lowercase();
                let found: Vec<_> = self
                    .library
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| super::rows::matches(t, &query))
                    .collect();
                MusicResponse::Library {
                    total: found.len() as u32,
                    total_bytes: 1_900_000_000,
                    entries: found[page(*offset, *limit, found.len())]
                        .iter()
                        .map(|(i, t)| MusicLibraryEntry {
                            id: *i as i64 + 1,
                            track: (*t).clone(),
                            play_count: *i as u64 % 9,
                            size_bytes: 6_000_000,
                            last_played_unix_ms: 0,
                        })
                        .collect(),
                }
            }
            MusicRequest::History { offset, limit } => MusicResponse::History {
                total: self.library.len() as u32,
                entries: page(*offset, *limit, self.library.len())
                    .map(|i| MusicHistoryEntry {
                        id: i as i64 + 1,
                        track: self.library[i].clone(),
                        played_at_unix_ms: super::rows::now_ms() - i as i64 * 400_000,
                    })
                    .collect(),
            },
            MusicRequest::Search { query, music, .. } => MusicResponse::SearchResults {
                query: query.clone(),
                tracks: (300..310).map(song).collect(),
                artists: if *music { artists_online() } else { Vec::new() },
                albums: if *music { albums_online() } else { Vec::new() },
            },
            MusicRequest::SearchChannels { query, .. } => MusicResponse::Channels {
                query: query.clone(),
                channels: artists_online(),
            },
            MusicRequest::ChannelReleases { .. } => MusicResponse::ChannelReleases {
                channel_name: ARTISTS[0].into(),
                releases: albums_online(),
            },
            MusicRequest::NewReleases { artist } => MusicResponse::ChannelReleases {
                channel_name: format!("{artist} - Topic"),
                releases: self.releases.clone(),
            },
            MusicRequest::Enqueue {
                placement,
                ask_duplicates: true,
                ..
            } if *placement != MusicPlacement::Now && self.duplicates.is_some() => self.held(),
            MusicRequest::AddToPlaylist {
                ask_duplicates: true,
                ..
            } if self.duplicates.is_some() => self.held(),
            MusicRequest::ResolveDuplicates { choice, .. } => {
                let message = match choice {
                    MusicDuplicates::Skip => "Added the new songs.",
                    MusicDuplicates::AddAll => "Added all songs.",
                };
                return BotPanelResponse::Done {
                    message: Some(message.into()),
                };
            }
            MusicRequest::RemoveQueued { entry_ids, .. } => {
                return BotPanelResponse::Done {
                    message: Some(format!("Removed {} songs.", entry_ids.len())),
                };
            }
            _ => return BotPanelResponse::Done { message: None },
        })
    }

    fn held(&mut self) -> MusicResponse {
        let (duplicates, total) = self.duplicates.take().expect("duplicates");
        MusicResponse::Duplicates {
            ticket: 42,
            duplicates,
            total,
            titles: (0..duplicates.min(5) as usize)
                .map(|n| song(n).title)
                .collect(),
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _in = self.rt.enter();
        window::close(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// An abstract cover: two soft shapes over a gradient, always the same for a key.
fn cover(key: &str, px: u16) -> Vec<u8> {
    let hash = key.bytes().fold(2_166_136_261_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0x5bd1_e995);
    let part = |shift: u32| ((hash >> shift) & 0xff) as f32 / 255.0;
    let colour = |hue: f32, value: f32| {
        let c = slint::Color::from_hsva(hue * 360.0, 0.62, value, 1.0);
        [c.red(), c.green(), c.blue()].map(f32::from)
    };
    let size = u32::from(px);
    let (from, to) = (colour(part(0), 0.75), colour(part(0) + 0.15, 0.2));
    let (sun, bar) = (colour(part(8), 0.95), colour(part(16), 0.55));
    let image = image::RgbImage::from_fn(size, size, |x, y| {
        let (x, y) = (x as f32 / size as f32, y as f32 / size as f32);
        let mut c: [f32; 3] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * y);
        if (x - 0.25 - part(4) * 0.5).hypot(y - 0.2 - part(12) * 0.4) < 0.16 + part(20) * 0.16 {
            c = sun;
        }
        if (x + y * part(6) * 2.0).fract() < 0.18 && y > 0.5 {
            c = bar;
        }
        image::Rgb(c.map(|v| v.clamp(0.0, 255.0) as u8))
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .expect("encode cover");
    out.into_inner()
}
