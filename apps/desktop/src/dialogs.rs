//! OS file pickers: `rfd` on the desktop, the Storage Access Framework on Android (the picked
//! documents are copied into the app cache first, so callers always get plain local paths).

use std::path::PathBuf;

/// Let the user choose one file to open.
pub async fn pick_file(title: &'static str) -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let _ = title;
        crate::android::pick_files(false).await.into_iter().next()
    }
    #[cfg(not(target_os = "android"))]
    tokio::task::spawn_blocking(move || rfd::FileDialog::new().set_title(title).pick_file())
        .await
        .ok()
        .flatten()
}

/// Let the user choose any number of files to open.
pub async fn pick_files(title: &'static str) -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let _ = title;
        crate::android::pick_files(true).await
    }
    #[cfg(not(target_os = "android"))]
    tokio::task::spawn_blocking(move || rfd::FileDialog::new().set_title(title).pick_files())
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Let the user choose a folder. Android's picker hands over single documents only.
pub async fn pick_folder(title: &'static str) -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let _ = title;
        None
    }
    #[cfg(not(target_os = "android"))]
    tokio::task::spawn_blocking(move || rfd::FileDialog::new().set_title(title).pick_folder())
        .await
        .ok()
        .flatten()
}
