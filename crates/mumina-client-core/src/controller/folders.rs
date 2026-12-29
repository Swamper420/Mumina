//! Folders of the Shared Files library: making, renaming, moving and deleting them, moving files
//! between them, and copying whole folders to and from this computer.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use mumina_protocol::{
    AccountId, ChannelId, FilesPlace, FolderDto, FolderId, can_manage_folder, clean_folder_name,
};
use serde::{Deserialize, Serialize};

use super::ClientController;
use crate::files::SharedFiles;
use crate::{ClientError, SavedMediaInfo};

/// Files one folder upload may add, so that picking a home directory by mistake stops early.
const MAX_FOLDER_UPLOAD: usize = 2000;

/// One folder as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFolderView {
    pub folder_id: FolderId,
    pub channel_id: ChannelId,
    /// The folder it is in (`None`: the channel's top level).
    pub parent_id: Option<FolderId>,
    pub name: String,
    pub creator_nickname: String,
    /// We may rename, move or delete it (creator or admin).
    pub can_manage: bool,
    pub created_at_unix_ms: i64,
}

impl SharedFolderView {
    pub(super) fn new(folder: FolderDto, own_account: &AccountId, is_admin: bool) -> Self {
        Self {
            can_manage: can_manage_folder(&folder, own_account, is_admin),
            folder_id: folder.folder_id,
            channel_id: folder.channel_id,
            parent_id: folder.parent_id,
            name: folder.name,
            creator_nickname: folder.creator_nickname,
            created_at_unix_ms: folder.created_at_unix_ms,
        }
    }
}

/// What `prepare_folder_upload` found and made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderUpload {
    /// Each file and where it goes.
    pub files: Vec<(PathBuf, FilesPlace)>,
    /// Empty files, which cannot be shared, and links, which are not followed.
    pub skipped: usize,
}

/// Files below a local folder, by the folder names that lead to them from its parent.
#[derive(Debug, Default, PartialEq, Eq)]
struct LocalTree {
    folders: BTreeMap<Vec<String>, Vec<PathBuf>>,
    skipped: usize,
}

/// Blocking. Hidden files and what file managers leave behind are not shared.
fn scan(root: &Path) -> Result<LocalTree, ClientError> {
    let folder_name = |path: &Path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        clean_folder_name(&name).unwrap_or_else(|| "Folder".into())
    };
    let mut tree = LocalTree::default();
    let mut count = 0;
    let mut open = vec![(root.to_path_buf(), vec![folder_name(root)])];
    while let Some((dir, names)) = open.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || ["Thumbs.db", "desktop.ini"].contains(&name.as_ref()) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                let mut names = names.clone();
                names.push(folder_name(&entry.path()));
                open.push((entry.path(), names));
            } else if kind.is_file() && entry.metadata()?.len() > 0 {
                count += 1;
                if count > MAX_FOLDER_UPLOAD {
                    return Err(ClientError::Files(format!(
                        "it has more than {MAX_FOLDER_UPLOAD} files"
                    )));
                }
                let files = tree.folders.entry(names.clone()).or_default();
                files.push(entry.path());
            } else {
                tree.skipped += 1;
            }
        }
    }
    for files in tree.folders.values_mut() {
        files.sort();
    }
    Ok(tree)
}

/// The folder called `name` in `place`, made if it does not exist.
async fn folder_in(
    files: &SharedFiles,
    place: FilesPlace,
    name: &str,
) -> Result<FilesPlace, ClientError> {
    let wanted = name.to_lowercase();
    let known = files.folders().into_iter().find(|f| {
        f.channel_id == place.channel_id
            && f.parent_id == place.folder_id
            && f.name.to_lowercase() == wanted
    });
    let folder = match known {
        Some(folder) => folder,
        None => files.create_folder(place, name.to_owned()).await?,
    };
    Ok(FilesPlace {
        channel_id: folder.channel_id,
        folder_id: Some(folder.folder_id),
    })
}

/// `names` below `dir`, each made safe to use as one directory name.
fn local_dir(dir: &Path, names: &[String]) -> PathBuf {
    let mut dir = dir.to_path_buf();
    for name in names.iter().filter_map(|name| clean_folder_name(name)) {
        // The server is not trusted to send plain names.
        let plain = Path::new(&name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if plain {
            dir.push(name);
        }
    }
    dir
}

impl ClientController {
    /// Make a folder; returns the place inside it.
    pub async fn create_shared_folder(
        &self,
        place: FilesPlace,
        name: String,
    ) -> Result<FilesPlace, ClientError> {
        let folder = self.library().await?.create_folder(place, name).await?;
        Ok(FilesPlace {
            channel_id: folder.channel_id,
            folder_id: Some(folder.folder_id),
        })
    }

    pub async fn rename_shared_folder(
        &self,
        folder_id: FolderId,
        name: String,
    ) -> Result<(), ClientError> {
        self.library().await?.rename_folder(folder_id, name).await
    }

    /// Move a folder with everything in it.
    pub async fn move_shared_folder(
        &self,
        folder_id: FolderId,
        to: FilesPlace,
    ) -> Result<(), ClientError> {
        self.library().await?.move_folder(folder_id, to).await
    }

    /// Delete a folder. What is in it moves up to where the folder was. With `delete_files`, its
    /// folders and the files we may remove are deleted, and only other people's files move.
    pub async fn remove_shared_folder(
        &self,
        folder_id: FolderId,
        delete_files: bool,
    ) -> Result<(), ClientError> {
        let files = self.library().await?;
        files.remove_folder(folder_id, delete_files).await
    }

    /// Move files. Those that were only posted in chat join the library.
    pub async fn move_shared_files(
        &self,
        media_ids: Vec<String>,
        to: FilesPlace,
    ) -> Result<(), ClientError> {
        self.library().await?.move_files(media_ids, to).await
    }

    /// Get ready to upload the local folder `dir` into `place`: find its files and make the same
    /// folders on the server. Folders that are already there are used.
    pub async fn prepare_folder_upload(
        &self,
        place: FilesPlace,
        dir: PathBuf,
    ) -> Result<FolderUpload, ClientError> {
        let files = self.library().await?;
        let tree = tokio::task::spawn_blocking(move || scan(&dir))
            .await
            .map_err(|e| ClientError::Files(e.to_string()))??;
        let mut places: BTreeMap<Vec<String>, FilesPlace> = BTreeMap::new();
        let mut upload = FolderUpload {
            files: Vec::new(),
            skipped: tree.skipped,
        };
        for (names, paths) in tree.folders {
            let mut at = place;
            for depth in 1..=names.len() {
                let path = &names[..depth];
                at = match places.get(path) {
                    Some(known) => *known,
                    None => {
                        let made = folder_in(&files, at, &names[depth - 1]).await?;
                        places.insert(path.to_vec(), made);
                        made
                    }
                };
            }
            upload.files.extend(paths.into_iter().map(|p| (p, at)));
        }
        Ok(upload)
    }

    /// Download a file into the folder `names` of the Downloads folder (empty: straight into it).
    pub async fn save_shared_file(
        &self,
        media_id: &str,
        names: &[String],
        observer: &crate::TransferObserver,
    ) -> Result<SavedMediaInfo, ClientError> {
        let downloads = self.state.read().await.transfers.downloads_dir.clone();
        let dir = local_dir(&downloads, names);
        tokio::fs::create_dir_all(&dir).await?;
        self.save_media_to(media_id, dir, observer).await
    }

    async fn library(&self) -> Result<Arc<SharedFiles>, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        self.shared_files_handle(&session).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_keeps_the_folders_and_leaves_out_what_is_not_shared() {
        let tmp = tempfile::tempdir().expect("dir");
        let root = tmp.path().join("Trip");
        std::fs::create_dir_all(root.join("Day 1/Raw")).expect("dirs");
        std::fs::create_dir_all(root.join("Empty")).expect("dirs");
        std::fs::create_dir_all(root.join(".git")).expect("dirs");
        for (path, text) in [
            ("b.txt", "b"),
            ("a.txt", "a"),
            ("nothing.txt", ""),
            (".hidden", "x"),
            ("Thumbs.db", "x"),
            (".git/config", "x"),
            ("Day 1/Raw/c.txt", "c"),
        ] {
            std::fs::write(root.join(path), text).expect("write");
        }
        let tree = scan(&root).expect("scan");
        let top = vec!["Trip".to_string()];
        let raw = ["Trip", "Day 1", "Raw"].map(String::from).to_vec();
        assert_eq!(tree.skipped, 1);
        assert_eq!(
            tree.folders,
            BTreeMap::from([
                (top, vec![root.join("a.txt"), root.join("b.txt")]),
                (raw, vec![root.join("Day 1/Raw/c.txt")]),
            ])
        );
        assert!(scan(&root.join("missing")).is_err());
    }

    #[test]
    fn folder_names_from_the_server_stay_below_downloads() {
        let names = ["..", "a/../../b", "Music", "/etc", "C:\\x"].map(String::from);
        let dir = local_dir(Path::new("downloads"), &names);
        let parts = ["a....b", "Music", "etc", "Cx"];
        assert_eq!(
            dir,
            parts
                .iter()
                .fold("downloads".into(), |d: PathBuf, p| d.join(p))
        );
    }
}
