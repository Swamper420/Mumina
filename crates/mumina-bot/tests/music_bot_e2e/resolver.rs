use super::*;
pub(super) struct MockResolver {
    tracks: HashMap<String, (ResolvedTrack, Vec<u8>)>,
    pub(super) resolve_calls: AtomicUsize,
    pub(super) download_calls: AtomicUsize,
    pub(super) search_calls: AtomicUsize,
    pub(super) playlist_calls: AtomicUsize,
}

impl MockResolver {
    pub(super) fn new() -> Self {
        let mut tracks = HashMap::new();
        tracks.insert(
            "https://www.youtube.com/watch?v=aaaaaaaaaaa".into(),
            (
                ResolvedTrack {
                    canonical_key: "youtube:aaaaaaaaaaa".into(),
                    source_url: "https://www.youtube.com/watch?v=aaaaaaaaaaa".into(),
                    title: "Alpha Track".into(),
                    uploader: Some("Alpha Artist".into()),
                    duration_ms: Some(5_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(440.0, 0.0, 5.0),
            ),
        );
        tracks.insert(
            "https://www.youtube.com/watch?v=bbbbbbbbbbb".into(),
            (
                ResolvedTrack {
                    canonical_key: "youtube:bbbbbbbbbbb".into(),
                    source_url: "https://www.youtube.com/watch?v=bbbbbbbbbbb".into(),
                    title: "Synthwave Chill".into(),
                    uploader: Some("Retro Artist".into()),
                    duration_ms: Some(4_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(0.0, 660.0, 4.0),
            ),
        );
        tracks.insert(
            "https://soundcloud.com/dj/track-2".into(),
            (
                ResolvedTrack {
                    canonical_key: "soundcloud:track-2".into(),
                    source_url: "https://soundcloud.com/dj/track-2".into(),
                    title: "Playlist Song Two".into(),
                    uploader: Some("DJ Mix".into()),
                    duration_ms: Some(3_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(520.0, 520.0, 3.0),
            ),
        );
        tracks.insert(
            "https://soundcloud.com/dj/track-3".into(),
            (
                ResolvedTrack {
                    canonical_key: "soundcloud:track-3".into(),
                    source_url: "https://soundcloud.com/dj/track-3".into(),
                    title: "Playlist Song Three".into(),
                    uploader: Some("DJ Mix".into()),
                    duration_ms: Some(3_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(330.0, 660.0, 3.0),
            ),
        );
        Self {
            tracks,
            resolve_calls: AtomicUsize::new(0),
            download_calls: AtomicUsize::new(0),
            search_calls: AtomicUsize::new(0),
            playlist_calls: AtomicUsize::new(0),
        }
    }
}

fn roadtrip() -> ResolvedRelease {
    ResolvedRelease {
        title: "Roadtrip Mix".into(),
        url: "https://www.youtube.com/playlist?list=PLroadtrip".into(),
        thumbnail_url: Some(
            "https://yt3.googleusercontent.com/roadtrip-cover=w544-h544-l90-rj".into(),
        ),
        info: MusicReleaseInfo {
            kind: Some(MusicReleaseKind::Ep),
            year: Some(1999),
        },
        artist: None,
    }
}

impl MediaResolver for MockResolver {
    fn version(&self) -> BoxFuture<'_, Result<Option<String>, String>> {
        Box::pin(async { Ok(Some("2020.01.01".into())) })
    }

    fn resolve_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            self.resolve_calls.fetch_add(1, Ordering::SeqCst);
            let canonical = if url.contains("aaaaaaaaaaa") {
                "https://www.youtube.com/watch?v=aaaaaaaaaaa"
            } else {
                url
            };
            self.tracks
                .get(canonical)
                .map(|(t, _)| t.clone())
                .ok_or_else(|| format!("unknown url: {url}"))
        })
    }

    fn search_youtube<'a>(
        &'a self,
        _keywords: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.tracks["https://www.youtube.com/watch?v=bbbbbbbbbbb"]
                .0
                .clone())
        })
    }

    fn search_youtube_many<'a>(
        &'a self,
        _keywords: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async move {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            let all = vec![
                self.tracks["https://www.youtube.com/watch?v=bbbbbbbbbbb"]
                    .0
                    .clone(),
                self.tracks["https://www.youtube.com/watch?v=aaaaaaaaaaa"]
                    .0
                    .clone(),
            ];
            Ok(all.into_iter().take(limit).collect())
        })
    }

    fn resolve_playlist<'a>(
        &'a self,
        _url: &'a str,
        offset: usize,
        _max_items: usize,
    ) -> BoxFuture<'a, Result<ResolvedPlaylist, String>> {
        Box::pin(async move {
            self.playlist_calls.fetch_add(1, Ordering::SeqCst);
            let all = vec![
                self.tracks["https://www.youtube.com/watch?v=aaaaaaaaaaa"]
                    .0
                    .clone(),
                self.tracks["https://soundcloud.com/dj/track-2"].0.clone(),
                self.tracks["https://soundcloud.com/dj/track-3"].0.clone(),
            ];
            let start = offset.saturating_sub(1);
            let entries = all.into_iter().skip(start).collect::<Vec<_>>();
            Ok(ResolvedPlaylist {
                title: Some("Roadtrip Mix".into()),
                entries,
            })
        })
    }

    fn search_songs<'a>(
        &'a self,
        _query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async move {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            let songs = ["https://www.youtube.com/watch?v=aaaaaaaaaaa"];
            let songs = songs.iter().map(|url| self.tracks[*url].0.clone());
            Ok(songs.take(limit).collect())
        })
    }

    fn search_albums<'a>(
        &'a self,
        _query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedRelease>, String>> {
        Box::pin(async move {
            let album = ResolvedRelease {
                artist: Some("Mock Artist".into()),
                ..roadtrip()
            };
            Ok([album].into_iter().take(limit).collect())
        })
    }

    fn search_channels<'a>(
        &'a self,
        _query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedChannel>, String>> {
        Box::pin(async move {
            let channels = vec![ResolvedChannel {
                id: "UC_mock_artist".into(),
                name: "Mock Artist".into(),
                url: "https://www.youtube.com/channel/UC_mock_artist".into(),
                description: Some("125K monthly audience".into()),
                thumbnail_url: None,
            }];
            Ok(channels.into_iter().take(limit).collect())
        })
    }

    fn resolve_channel_releases<'a>(
        &'a self,
        _channel_url: &'a str,
        max_releases: usize,
    ) -> BoxFuture<'a, Result<ResolvedChannelReleases, String>> {
        Box::pin(async move {
            Ok(ResolvedChannelReleases {
                channel_name: "Mock Artist".into(),
                picture_url: Some("https://127.0.0.1:1/picture.jpg".into()),
                releases: [roadtrip()].into_iter().take(max_releases).collect(),
            })
        })
    }

    fn download_audio<'a>(
        &'a self,
        url: &'a str,
        tmp_dir: &'a Path,
        stem: &'a str,
    ) -> BoxFuture<'a, Result<DownloadedMedia, String>> {
        Box::pin(async move {
            self.download_calls.fetch_add(1, Ordering::SeqCst);
            let (_, bytes) = self
                .tracks
                .get(url)
                .ok_or_else(|| format!("cannot download {url}"))?;
            let audio_path = tmp_dir.join(format!("{stem}.wav"));
            std::fs::write(&audio_path, bytes).map_err(|e| e.to_string())?;
            let thumb_path = tmp_dir.join(format!("{stem}.jpg"));
            std::fs::write(&thumb_path, synthetic_cover_jpeg(800, 450))
                .map_err(|e| e.to_string())?;
            Ok(DownloadedMedia {
                audio_path,
                thumbnail_path: Some(thumb_path),
            })
        })
    }
}
