//! Takes hidden data out of photos and videos on their way to the server: the location above
//! all. See `mumina_photo::metadata` for what goes and what stays.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use mumina_photo::metadata;
use tempfile::TempDir;

use crate::{ClientError, scratch};

/// Larger pictures don't exist; a file that claims to be one isn't read into memory.
const MAX_PICTURE_BYTES: u64 = 256 * 1024 * 1024;

/// The file to upload: the original, or a copy that is deleted when this is dropped.
pub(crate) struct CleanFile {
    path: PathBuf,
    _copy: Option<TempDir>,
}

impl CleanFile {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub(crate) async fn clean_bytes(bytes: Vec<u8>, enabled: bool) -> Result<Vec<u8>, ClientError> {
    if !enabled {
        return Ok(bytes);
    }
    blocking(move || {
        if is_song(&bytes) {
            return Ok(bytes);
        }
        metadata::clean_picture(&bytes)
            .map(|opt| opt.unwrap_or(bytes))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    })
    .await
}

pub(crate) async fn clean_file(path: &Path, enabled: bool) -> Result<CleanFile, ClientError> {
    let path = path.to_owned();
    if !enabled {
        return Ok(CleanFile { path, _copy: None });
    }
    blocking(move || {
        let copy = clean_copy(&path)?;
        Ok(match copy {
            Some((dir, path)) => CleanFile {
                path,
                _copy: Some(dir),
            },
            None => CleanFile { path, _copy: None },
        })
    })
    .await
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, ClientError> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| ClientError::MediaError(e.to_string()))?
        .map_err(|e| ClientError::MediaError(format!("Couldn't remove its hidden data: {e}")))
}

/// Music has the same container as videos, and its "hidden data" is the title and the cover.
fn is_song(start: &[u8]) -> bool {
    start.get(4..8) == Some(b"ftyp") && start.get(8..11).is_some_and(|b| b == b"M4A" || b == b"M4B")
}

/// A copy with the same name and date, if there is something to remove.
fn clean_copy(path: &Path) -> io::Result<Option<(TempDir, PathBuf)>> {
    let mut file = File::open(path)?;
    let mut start = Vec::new();
    file.by_ref().take(16).read_to_end(&mut start)?;
    let name = path.file_name().unwrap_or_default();
    let modified = file.metadata()?.modified().ok();
    let in_boxes = matches!(start.get(4..8), Some(b"ftyp" | b"moov" | b"wide" | b"mdat"));
    if in_boxes && !is_song(&start) {
        let patches = match metadata::hidden_ranges(&mut file) {
            Ok(patches) if !patches.is_empty() => patches,
            Ok(_) => return Ok(None),
            Err(e) => return Err(e),
        };
        let dir = scratch::folder()?;
        let copy = dir.path().join(name);
        fs::copy(path, &copy)?;
        // A read-only original makes a read-only copy.
        let mut rights = fs::metadata(&copy)?.permissions();
        #[allow(clippy::permissions_set_readonly_false)] // our own copy, deleted after the upload
        if rights.readonly() {
            rights.set_readonly(false);
            fs::set_permissions(&copy, rights)?;
        }
        let mut out = File::options().read(true).write(true).open(&copy)?;
        metadata::apply_patches(&mut out, &patches)?;
        keep_date(&out, modified);
        return Ok(Some((dir, copy)));
    }
    let picture = start.starts_with(&[0xff, 0xd8, 0xff])
        || start.starts_with(b"\x89PNG")
        || start.starts_with(b"RIFF");
    if !picture || file.metadata()?.len() > MAX_PICTURE_BYTES {
        return Ok(None);
    }
    let bytes = fs::read(path)?;
    let clean = match metadata::clean_picture(&bytes) {
        Ok(Some(clean)) => clean,
        Ok(None) => return Ok(None),
        Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, e.to_string())),
    };
    let dir = scratch::folder()?;
    let copy = dir.path().join(name);
    fs::write(&copy, clean)?;
    keep_date(&File::options().write(true).open(&copy)?, modified);
    Ok(Some((dir, copy)))
}

/// The Files page shows when a file was last changed.
fn keep_date(copy: &File, modified: Option<std::time::SystemTime>) {
    if let Some(modified) = modified {
        let _ = copy.set_modified(modified);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest PNG structure with a comment in it.
    fn commented_png() -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [
            (b"IHDR", &[0u8; 13][..]),
            (b"tEXt", b"at home"),
            (b"IEND", b""),
        ] {
            png.extend((data.len() as u32).to_be_bytes());
            png.extend(kind);
            png.extend(data);
            png.extend([0; 4]);
        }
        png
    }

    #[tokio::test]
    async fn the_copy_keeps_name_and_date_and_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("holiday.png");
        fs::write(&path, commented_png()).unwrap();
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(date)
            .unwrap();

        let clean = clean_file(&path, true).await.unwrap();
        assert_ne!(clean.path(), path);
        assert_eq!(clean.path().file_name(), path.file_name());
        assert_eq!(clean.path().metadata().unwrap().modified().unwrap(), date);
        let sent = fs::read(clean.path()).unwrap();
        assert!(!sent.windows(7).any(|w| w == b"at home"));
        let copy = clean.path().to_owned();
        drop(clean);
        assert!(!copy.exists());
        assert_eq!(
            fs::read(&path).unwrap(),
            commented_png(),
            "the original stays"
        );

        let off = clean_file(&path, false).await.unwrap();
        assert_eq!(off.path(), path);
        assert_eq!(clean_bytes(commented_png(), true).await.unwrap(), sent);
        assert_eq!(
            clean_bytes(commented_png(), false).await.unwrap(),
            commented_png()
        );
    }

    #[tokio::test]
    async fn other_files_and_songs_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let song =
            b"\0\0\0\x14ftypM4A \0\0\0\0mp42\0\0\0\x20moov\0\0\0\x18udta\0\0\0\x10\xa9xyzsomewher";
        for (name, bytes) in [("a.txt", &b"text"[..]), ("b.m4a", song)] {
            let path = dir.path().join(name);
            fs::write(&path, bytes).unwrap();
            assert_eq!(clean_file(&path, true).await.unwrap().path(), path);
        }
        // A truncated/damaged recognized image fails closed instead of uploading unstripped bytes.
        let bad_jpg = dir.path().join("c.jpg");
        fs::write(&bad_jpg, b"\xff\xd8\xff").unwrap();
        assert!(clean_file(&bad_jpg, true).await.is_err());
        assert!(clean_bytes(b"\xff\xd8\xff".to_vec(), true).await.is_err());
        // The same boxes in a video name a place.
        let video = [&song[..8], b"isom", &song[12..]].concat();
        let path = dir.path().join("d.mp4");
        fs::write(&path, video).unwrap();
        assert_ne!(clean_file(&path, true).await.unwrap().path(), path);
    }
}
