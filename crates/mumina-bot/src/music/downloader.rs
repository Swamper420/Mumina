//! Async SQLite cache wrapper (`spawn_blocking`) and coalesced background track downloader.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::{Mutex, broadcast};
use tracing::info;

use crate::BotError;
use crate::audio_file::{measure_track_loudness_db, probe_file_duration_ms};
use crate::music::cache::{CacheStats, CachedTrack, MusicCache, NewCachedTrack, safe_file_stem};
use crate::music::playlist::TrackEntry;
use crate::music::ytdlp::MediaResolver;

/// Async-friendly wrapper around the synchronous SQLite [`MusicCache`] (all calls run on
/// `spawn_blocking`, never blocking Tokio workers).
#[derive(Clone)]
pub struct AsyncMusicCache {
    inner: Arc<std::sync::Mutex<MusicCache>>,
    tmp_dir: PathBuf,
}

impl AsyncMusicCache {
    pub fn open(root_dir: &Path, max_cache_bytes: Option<u64>) -> Result<Self, BotError> {
        let cache = MusicCache::open(root_dir, max_cache_bytes)?;
        let tmp_dir = cache.tmp_dir().to_path_buf();
        Ok(Self {
            inner: Arc::new(std::sync::Mutex::new(cache)),
            tmp_dir,
        })
    }

    #[must_use]
    pub fn tmp_dir(&self) -> &Path {
        &self.tmp_dir
    }

    pub(super) async fn run<F, T>(&self, f: F) -> Result<T, BotError>
    where
        F: FnOnce(&MusicCache) -> Result<T, BotError> + Send + 'static,
        T: Send + 'static,
    {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let guard = inner
                .lock()
                .map_err(|_| BotError::Task("music cache lock poisoned".into()))?;
            f(&guard)
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))?
    }

    pub(super) async fn set_limit(
        &self,
        limit: Option<u64>,
        protected: Vec<String>,
    ) -> Result<(), BotError> {
        self.run(move |c| c.set_limit(limit, &protected)).await
    }

    pub async fn lookup_by_url(&self, url: String) -> Result<Option<CachedTrack>, BotError> {
        self.run(move |c| c.lookup_by_url(&url)).await
    }

    pub async fn lookup_by_key(&self, key: String) -> Result<Option<CachedTrack>, BotError> {
        self.run(move |c| c.lookup_by_key(&key)).await
    }

    pub async fn lookup_by_id(&self, id: i64) -> Result<Option<CachedTrack>, BotError> {
        self.run(move |c| c.lookup_by_id(id)).await
    }

    pub async fn lookup_many_keys(
        &self,
        keys: Vec<String>,
    ) -> Result<HashMap<String, CachedTrack>, BotError> {
        self.run(move |c| {
            let mut found = HashMap::new();
            for key in keys {
                if let Some(t) = c.lookup_by_key(&key)? {
                    found.insert(key, t);
                }
            }
            Ok(found)
        })
        .await
    }

    pub async fn store_downloaded(
        &self,
        meta: NewCachedTrack,
        tmp_path: PathBuf,
        thumb_tmp_path: Option<PathBuf>,
        protected_keys: Vec<String>,
    ) -> Result<CachedTrack, BotError> {
        self.run(move |c| {
            c.store_downloaded(&meta, &tmp_path, thumb_tmp_path.as_deref(), &protected_keys)
        })
        .await
    }

    pub async fn update_track_enrichment(
        &self,
        canonical_key: String,
        thumb_tmp_path: Option<PathBuf>,
        gain_db: Option<f32>,
    ) -> Result<Option<CachedTrack>, BotError> {
        self.run(move |c| {
            c.update_track_enrichment(&canonical_key, thumb_tmp_path.as_deref(), gain_db)
        })
        .await
    }

    pub async fn record_url_alias(&self, url: String, key: String) -> Result<(), BotError> {
        self.run(move |c| c.record_url_alias(&url, &key)).await
    }

    pub async fn record_play(&self, key: String) -> Result<(), BotError> {
        self.run(move |c| c.record_play(&key)).await
    }

    pub async fn search(
        &self,
        query: Option<String>,
        limit: usize,
    ) -> Result<Vec<CachedTrack>, BotError> {
        self.run(move |c| c.search(query.as_deref(), limit)).await
    }

    pub async fn stats(&self) -> Result<CacheStats, BotError> {
        self.run(MusicCache::stats).await
    }

    pub async fn get_state(&self, key: String) -> Result<Option<String>, BotError> {
        self.run(move |c| c.get_state(&key)).await
    }

    pub async fn set_state(&self, key: String, value: String) -> Result<(), BotError> {
        self.run(move |c| c.set_state(&key, &value)).await
    }

    pub async fn load_preview_thumb(
        &self,
        key: String,
        max_px: u16,
    ) -> Result<Option<Vec<u8>>, BotError> {
        self.run(move |c| c.load_preview_thumb(&key, max_px)).await
    }

    pub async fn store_preview_thumb(
        &self,
        key: String,
        max_px: u16,
        jpeg: Vec<u8>,
    ) -> Result<(), BotError> {
        self.run(move |c| c.store_preview_thumb(&key, max_px, &jpeg))
            .await
    }
}

type DownloadOutcome = Result<CachedTrack, String>;

/// Downloads tracks into [`AsyncMusicCache`] while coalescing concurrent requests for the same
/// canonical key (e.g. a background pre-fetch and an immediate `!skip`).
pub(crate) struct TrackDownloader {
    cache: AsyncMusicCache,
    resolver: Arc<dyn MediaResolver>,
    inflight: Mutex<HashMap<String, broadcast::Sender<DownloadOutcome>>>,
    nonce: AtomicU64,
}

impl TrackDownloader {
    pub(crate) fn new(cache: AsyncMusicCache, resolver: Arc<dyn MediaResolver>) -> Self {
        Self {
            cache,
            resolver,
            inflight: Mutex::new(HashMap::new()),
            nonce: AtomicU64::new(1),
        }
    }

    pub(crate) async fn ensure_cached(
        &self,
        entry: &TrackEntry,
        protected_keys: Vec<String>,
    ) -> Result<CachedTrack, String> {
        let key = entry
            .canonical_key
            .clone()
            .unwrap_or_else(|| entry.source_url.clone());

        if let Ok(Some(hit)) = self.cache.lookup_by_key(key.clone()).await {
            return Ok(hit);
        }

        let mut rx_opt = None;
        {
            let mut inflight = self.inflight.lock().await;
            if let Some(tx) = inflight.get(&key) {
                rx_opt = Some(tx.subscribe());
            } else {
                let (tx, _) = broadcast::channel::<DownloadOutcome>(1);
                inflight.insert(key.clone(), tx);
            }
        }

        if let Some(mut rx) = rx_opt {
            return rx
                .recv()
                .await
                .map_err(|_| "download was cancelled".to_string())?;
        }

        let result = self.download_and_store(entry, &key, protected_keys).await;
        if let Some(tx) = self.inflight.lock().await.remove(&key) {
            let _ = tx.send(result.clone());
        }
        result
    }

    async fn download_and_store(
        &self,
        entry: &TrackEntry,
        canonical_key: &str,
        protected_keys: Vec<String>,
    ) -> Result<CachedTrack, String> {
        let n = self.nonce.fetch_add(1, Ordering::Relaxed);
        let stem = format!("{}_{n}", safe_file_stem(canonical_key));
        let tmp_dir = self.cache.tmp_dir().to_path_buf();
        let downloaded = self
            .resolver
            .download_audio(&entry.source_url, &tmp_dir, &stem)
            .await?;

        let probe_path = downloaded.audio_path.clone();
        let need_duration = entry.duration_ms.is_none();
        let (probed_duration, gain_db) = tokio::task::spawn_blocking(move || {
            let dur = if need_duration {
                probe_file_duration_ms(&probe_path)
            } else {
                None
            };
            let gain = measure_track_loudness_db(&probe_path);
            (dur, gain)
        })
        .await
        .unwrap_or((None, None));
        let duration_ms = entry.duration_ms.or(probed_duration);

        let meta = NewCachedTrack {
            canonical_key: canonical_key.to_string(),
            source_url: entry.source_url.clone(),
            requested_url: entry.requested_url.clone(),
            title: entry.title.clone(),
            uploader: entry.uploader.clone(),
            duration_ms,
            gain_db,
        };
        let saved = self
            .cache
            .store_downloaded(
                meta,
                downloaded.audio_path,
                downloaded.thumbnail_path,
                protected_keys,
            )
            .await
            .map_err(|e| e.to_string())?;
        info!(
            key = %saved.canonical_key,
            title = %saved.title,
            bytes = saved.file_size_bytes,
            gain_db = ?saved.gain_db,
            has_thumb = saved.thumb_path.is_some(),
            "saved song to local cache"
        );
        Ok(saved)
    }

    /// Backfill loudness measurement and/or thumbnail for a track that was cached before those
    /// fields existed.
    pub(crate) async fn backfill_enrichment(
        &self,
        entry: &TrackEntry,
        need_gain: bool,
        need_thumb: bool,
    ) -> Option<CachedTrack> {
        let key = entry.canonical_key.as_ref()?;
        let path = entry.local_path.as_ref()?;
        let gain_db = if need_gain {
            let p = path.clone();
            tokio::task::spawn_blocking(move || measure_track_loudness_db(&p))
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        let thumb_tmp = if need_thumb
            && (entry.source_url.starts_with("http://") || entry.source_url.starts_with("https://"))
        {
            let n = self.nonce.fetch_add(1, Ordering::Relaxed);
            let stem = format!("thumb_{}_{n}", safe_file_stem(key));
            let tmp_dir = self.cache.tmp_dir().to_path_buf();
            self.resolver
                .download_thumbnail(&entry.source_url, &tmp_dir, &stem)
                .await
        } else {
            None
        };
        if gain_db.is_none() && thumb_tmp.is_none() {
            return None;
        }
        self.cache
            .update_track_enrichment(key.clone(), thumb_tmp, gain_db)
            .await
            .ok()
            .flatten()
    }
}
