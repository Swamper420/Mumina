//! Saved song files for listeners: the music panel's Download button reads a cached song's audio
//! file from the bot in `MAX_SONG_CHUNK` pieces (`MusicRequest::SongFile`).

use std::path::{Path, PathBuf};

use mumina_protocol::{BotPanelResponse, MAX_SONG_CHUNK, MusicResponse, clip_chars};
use tracing::debug;

use super::MusicBotEngine;
use super::panel::failed;

/// A saved song's file and the name a listener's copy gets.
struct SongFileSource {
    path: PathBuf,
    title: String,
    uploader: Option<String>,
}

/// "Artist - Title.ext", without characters file systems refuse (the client cleans it again).
fn song_file_name(title: &str, uploader: Option<&str>, path: &Path) -> String {
    let title = title.trim();
    let title = if title.is_empty() { "song" } else { title };
    let stem = match uploader.map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) if !title.to_lowercase().contains(&u.to_lowercase()) => format!("{u} - {title}"),
        _ => title.to_string(),
    };
    let stem: String = clip_chars(&stem, 150)
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{}.{ext}", stem.trim_end_matches('.')),
        _ => stem,
    }
}

/// Read up to `max_len` bytes of `path` from `offset`; returns the file's length too.
fn read_song_chunk(path: &Path, offset: u64, max_len: usize) -> std::io::Result<(u64, Vec<u8>)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let total = file.metadata()?.len();
    if offset >= total {
        return Ok((total, Vec::new()));
    }
    file.seek(SeekFrom::Start(offset))?;
    let want = usize::try_from(total - offset).map_or(max_len, |left| left.min(max_len));
    let mut bytes = Vec::with_capacity(want);
    file.take(want as u64).read_to_end(&mut bytes)?;
    Ok((total, bytes))
}

impl MusicBotEngine {
    /// A piece of the saved audio file of `key` (a queued song once downloaded, or a cached one).
    pub(super) async fn song_file(
        &self,
        key: String,
        offset: u64,
        max_len: u32,
    ) -> BotPanelResponse {
        let queued = {
            let st = self.core.state.lock().await;
            st.playlist
                .items()
                .iter()
                .find(|e| e.canonical_key.as_deref() == Some(key.as_str()) || e.source_url == key)
                .and_then(|e| {
                    e.local_path.clone().map(|path| SongFileSource {
                        path,
                        title: e.title.clone(),
                        uploader: e.uploader.clone(),
                    })
                })
        };
        let source = match queued {
            Some(s) => Some(s),
            None => self
                .core
                .cache
                .lookup_by_key(key.clone())
                .await
                .ok()
                .flatten()
                .map(|t| SongFileSource {
                    path: t.file_path,
                    title: t.title,
                    uploader: t.uploader,
                }),
        };
        let Some(source) = source else {
            return failed(
                "that song is not saved on the bot (it is saved the first time it plays)",
            );
        };
        let file_name = song_file_name(&source.title, source.uploader.as_deref(), &source.path);
        let max_len = usize::try_from(max_len.clamp(1, MAX_SONG_CHUNK)).unwrap_or(64 * 1024);
        let path = source.path;
        let read = tokio::task::spawn_blocking(move || read_song_chunk(&path, offset, max_len))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
        match read {
            Ok((total_bytes, bytes)) => BotPanelResponse::Music(MusicResponse::SongFile {
                key,
                file_name,
                total_bytes,
                offset,
                bytes,
            }),
            Err(err) => {
                debug!(error = %err, "could not read a saved song for a listener");
                failed("could not read that song's file on the bot (it may have been evicted)")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_file_names_read_well_and_are_safe() {
        let p = Path::new("tracks/youtube_abc.opus");
        assert_eq!(
            song_file_name("Song", Some("Artist"), p),
            "Artist - Song.opus"
        );
        assert_eq!(
            song_file_name("Artist - Song", Some("artist"), p),
            "Artist - Song.opus"
        );
        assert_eq!(song_file_name("a/b: c?", None, p), "a_b_ c_.opus");
        assert_eq!(song_file_name("  ", None, Path::new("x")), "song");
    }

    #[test]
    fn song_chunks_cover_the_file_exactly() {
        let dir = std::env::temp_dir().join(format!("mumina-song-chunk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("s.opus");
        let data: Vec<u8> = (0..=250u8).collect();
        std::fs::write(&path, &data).expect("write");
        let mut got = Vec::new();
        let mut offset = 0;
        loop {
            let (total, chunk) = read_song_chunk(&path, offset, 100).expect("read");
            assert_eq!(total, data.len() as u64);
            if chunk.is_empty() {
                break;
            }
            offset += chunk.len() as u64;
            got.extend(chunk);
        }
        assert_eq!(got, data);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
