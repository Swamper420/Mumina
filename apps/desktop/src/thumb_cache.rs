//! On-disk cache of server-provided video/image previews (the raw JPEGs), shared by the chat
//! and the Files browser so a preview is fetched once per server, not once per app run.
//! Cache misses never trigger original downloads.
use crate::pixels::{self, Rgba};
use mumina_client_core::ClientController;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
fn location(server: &str, id: &str) -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();
    (server, id).hash(&mut hash);
    Some(
        crate::ui_util::app_project_dirs()?
            .cache_dir()
            .join("files")
            .join(format!("{:016x}.jpg", hash.finish())),
    )
}
fn trim(dir: &Path, limit: u64) -> std::io::Result<()> {
    let mut files = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "jpg")
            && let Ok(meta) = entry.metadata()
        {
            total += meta.len();
            files.push((meta.modified().ok(), meta.len(), path));
        }
    }
    files.sort_unstable();
    for (_, size, path) in files {
        if total <= limit {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
    Ok(())
}
/// Cache key for the connected server (empty while disconnected).
#[must_use]
pub fn server_key(snap: &mumina_client_core::ClientSnapshot) -> String {
    match &snap.connection {
        mumina_client_core::ConnectionState::Connected { server, .. } => server.clone(),
        _ => String::new(),
    }
}

/// The preview of media `id`, fitted into `max_w`x`max_h`: from disk when cached, else
/// downloaded from the server and cached.
pub async fn preview(
    ctrl: &ClientController,
    server: &str,
    id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<Rgba, String> {
    let path = location(server, id);
    if let Some(p) = path.clone()
        && let Ok(Some(image)) = tokio::task::spawn_blocking(move || {
            if fs::metadata(&p).ok()?.len() > 2 * 1024 * 1024 {
                return None;
            }
            pixels::decode_image(&fs::read(p).ok()?, max_w, max_h).ok()
        })
        .await
    {
        return Ok(image);
    }
    let bytes = ctrl
        .download_video_thumbnail(id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Preview unavailable")?;
    tokio::task::spawn_blocking(move || {
        let image = pixels::decode_image(&bytes, max_w, max_h)?;
        if let Some(path) = path
            && let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
            && fs::write(&path, bytes).is_ok()
        {
            let _ = trim(dir, MAX_BYTES);
        }
        Ok(image)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_and_server_isolation() {
        assert_ne!(location("one", "id"), location("two", "id"));
        let dir = std::env::temp_dir().join(format!("mumina-preview-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in ["a.jpg", "b.jpg", "keep.txt"] {
            fs::write(dir.join(name), b"123").unwrap();
        }
        trim(&dir, 3).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(dir.join("keep.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
