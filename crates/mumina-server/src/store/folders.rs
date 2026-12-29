//! Folders of the Shared Files library. Each belongs to a channel and may be inside another
//! folder of it. Their names are encrypted like file names.
//!
//! There are few enough folders to load the whole tree for each change, which keeps the rules
//! (unique names, no folder inside itself, depth) in plain code instead of SQL.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mumina_protocol::{
    ChannelId, FOLDERS_LIST_PAGE, FilesFrame, FilesPlace, FolderDto, FolderId, MAX_FILES_PER_MOVE,
    MAX_FOLDER_DEPTH, MAX_FOLDERS, PublicKeyBytes, UploadOptions, can_manage_folder,
    clean_folder_name,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::library::{
    check_manage, delete_blob_files, load_owner, notify_file, notify_resync, remove_row,
    same_file_ids,
};
use super::{ServerStore, ServerStoreInner, is_valid_media_id, unix_now_ms};
use crate::config::ServerError;

/// Moving more files than this makes clients list again instead of sending an event for each.
const MAX_MOVE_EVENTS: usize = 32;

pub(super) fn create_table(conn: &Connection) -> Result<(), ServerError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS folders (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             channel_id INTEGER NOT NULL,
             parent_id INTEGER,
             creator BLOB NOT NULL,
             name_nonce BLOB NOT NULL,
             name_ciphertext BLOB NOT NULL,
             created_at_ms INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_attachments_folder ON attachments (folder_id);",
    )?;
    Ok(())
}

fn refuse<T>(why: impl Into<String>) -> Result<T, ServerError> {
    Err(ServerError::Store(why.into()))
}

/// Every folder whose channel still exists.
struct Tree(HashMap<FolderId, FolderDto>);

impl Tree {
    fn load(inner: &ServerStoreInner, conn: &Connection) -> Result<Self, ServerError> {
        let mut stmt = conn.prepare(
            "SELECT f.id, f.channel_id, f.parent_id, f.creator, f.name_nonce, f.name_ciphertext,
                    f.created_at_ms, acc.display_name
             FROM folders f
             JOIN channels c ON c.id = f.channel_id
             LEFT JOIN accounts acc ON acc.account_id = f.creator",
        )?;
        let mut rows = stmt.query([])?;
        let mut folders = HashMap::new();
        while let Some(row) = rows.next()? {
            match read_folder(inner, row) {
                Ok(folder) => {
                    folders.insert(folder.folder_id, folder);
                }
                // One corrupt row must not hide the whole library.
                Err(err) => tracing::warn!(error = %err, "skipping unreadable folder"),
            }
        }
        // A folder whose parent could not be read is shown at the top.
        let known: HashSet<FolderId> = folders.keys().copied().collect();
        for folder in folders.values_mut() {
            folder.parent_id = folder.parent_id.filter(|id| known.contains(id));
        }
        Ok(Self(folders))
    }

    fn get(&self, id: FolderId) -> Result<&FolderDto, ServerError> {
        self.0
            .get(&id)
            .ok_or_else(|| ServerError::Store("this folder no longer exists".into()))
    }

    /// The folder, if `requester` may change it.
    fn managed(
        &self,
        id: FolderId,
        requester: &PublicKeyBytes,
        is_admin: bool,
    ) -> Result<&FolderDto, ServerError> {
        let folder = self.get(id)?;
        if can_manage_folder(folder, requester, is_admin) {
            Ok(folder)
        } else {
            refuse("only the folder's creator or an admin can change it")
        }
    }

    /// `place` with the channel its folder is really in.
    fn check_place(&self, conn: &Connection, place: FilesPlace) -> Result<FilesPlace, ServerError> {
        if let Some(id) = place.folder_id {
            return Ok(FilesPlace {
                channel_id: self.get(id)?.channel_id,
                folder_id: Some(id),
            });
        }
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM channels WHERE id = ?1)",
            params![i64::from(place.channel_id)],
            |r| r.get(0),
        )?;
        if exists {
            Ok(place)
        } else {
            refuse("this channel no longer exists")
        }
    }

    /// Folders from the top down to `folder_id` (0: the top level of a channel).
    fn depth(&self, mut folder_id: Option<FolderId>) -> usize {
        let mut depth = 0;
        while let Some(folder) = folder_id.and_then(|id| self.0.get(&id)) {
            depth += 1;
            folder_id = folder.parent_id;
            if depth > self.0.len() {
                break;
            }
        }
        depth
    }

    /// `id` and every folder in it.
    fn subtree(&self, id: FolderId) -> HashSet<FolderId> {
        let mut all = HashSet::from([id]);
        loop {
            let before = all.len();
            for folder in self.0.values() {
                if folder.parent_id.is_some_and(|p| all.contains(&p)) {
                    all.insert(folder.folder_id);
                }
            }
            if all.len() == before {
                return all;
            }
        }
    }

    fn name_taken(&self, place: FilesPlace, name: &str, except: &HashSet<FolderId>) -> bool {
        let name = name.to_lowercase();
        self.0.values().any(|f| {
            f.channel_id == place.channel_id
                && f.parent_id == place.folder_id
                && !except.contains(&f.folder_id)
                && f.name.to_lowercase() == name
        })
    }

    fn check_name(
        &self,
        place: FilesPlace,
        name: &str,
        except: Option<FolderId>,
    ) -> Result<(), ServerError> {
        if self.name_taken(place, name, &except.into_iter().collect()) {
            refuse(format!("there is already a folder named “{name}” here"))
        } else {
            Ok(())
        }
    }
}

fn read_folder(
    inner: &ServerStoreInner,
    row: &rusqlite::Row<'_>,
) -> Result<FolderDto, ServerError> {
    let corrupt = |what: &str| ServerError::Store(format!("corrupt folder {what}"));
    let folder_id: FolderId = row.get(0)?;
    let nonce: [u8; 24] = row
        .get::<_, Vec<u8>>(4)?
        .try_into()
        .map_err(|_| corrupt("nonce"))?;
    let name =
        inner
            .storage_key
            .decrypt_folder_name(folder_id, &nonce, &row.get::<_, Vec<u8>>(5)?)?;
    Ok(FolderDto {
        folder_id,
        channel_id: ChannelId::try_from(row.get::<_, i64>(1)?).map_err(|_| corrupt("channel"))?,
        parent_id: row.get(2)?,
        name: String::from_utf8(name).map_err(|_| corrupt("name"))?,
        creator_pubkey: row
            .get::<_, Vec<u8>>(3)?
            .try_into()
            .map_err(|_| corrupt("creator"))?,
        creator_nickname: row
            .get::<_, Option<String>>(7)?
            .unwrap_or_else(|| "unknown".to_string()),
        created_at_unix_ms: row.get(6)?,
    })
}

fn set_name(
    inner: &ServerStoreInner,
    tx: &Transaction<'_>,
    folder_id: FolderId,
    name: &str,
) -> Result<(), ServerError> {
    let (nonce, ciphertext) = inner.storage_key.encrypt_folder_name(folder_id, name)?;
    tx.execute(
        "UPDATE folders SET name_nonce = ?1, name_ciphertext = ?2 WHERE id = ?3",
        params![nonce.as_slice(), ciphertext, folder_id],
    )?;
    Ok(())
}

fn valid_name(raw: &str) -> Result<String, ServerError> {
    clean_folder_name(raw).ok_or_else(|| ServerError::Store("this is not a usable name".into()))
}

/// Where a finished upload goes. Its folder may have moved to another channel or been deleted
/// since the upload began.
pub(super) fn upload_place(
    conn: &Connection,
    channel_id: ChannelId,
    options: UploadOptions,
) -> Result<FilesPlace, ServerError> {
    let Some(folder_id) = options.folder_id.filter(|_| options.library) else {
        return Ok(FilesPlace::channel(channel_id));
    };
    let channel: Option<i64> = conn
        .query_row(
            "SELECT f.channel_id FROM folders f JOIN channels c ON c.id = f.channel_id
             WHERE f.id = ?1",
            params![folder_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match channel.and_then(|id| ChannelId::try_from(id).ok()) {
        Some(channel_id) => FilesPlace {
            channel_id,
            folder_id: Some(folder_id),
        },
        None => FilesPlace::channel(channel_id),
    })
}

impl ServerStore {
    /// Run `work` on the database, off the async threads.
    async fn folders_db<T: Send + 'static>(
        &self,
        work: impl FnOnce(&ServerStoreInner, &mut Connection) -> Result<T, ServerError> + Send + 'static,
    ) -> Result<T, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            work(&inner, &mut conn)
        })
        .await
        .map_err(|e| ServerError::Store(format!("folder task failed: {e}")))?
    }

    /// Every folder, in pages of `FOLDERS_LIST_PAGE`.
    pub async fn list_folders(&self) -> Result<Vec<Vec<FolderDto>>, ServerError> {
        self.folders_db(|inner, conn| {
            let mut folders: Vec<FolderDto> = Tree::load(inner, conn)?.0.into_values().collect();
            folders.sort_by_key(|f| f.folder_id);
            Ok(folders
                .chunks(FOLDERS_LIST_PAGE)
                .map(<[FolderDto]>::to_vec)
                .collect())
        })
        .await
    }

    pub async fn create_folder(
        &self,
        place: FilesPlace,
        name: String,
        requester: PublicKeyBytes,
    ) -> Result<FolderDto, ServerError> {
        self.folders_db(move |inner, conn| {
            let name = valid_name(&name)?;
            let tx = conn.transaction()?;
            let tree = Tree::load(inner, &tx)?;
            let place = tree.check_place(&tx, place)?;
            if tree.0.len() >= MAX_FOLDERS {
                return refuse("the server has too many folders");
            }
            if tree.depth(place.folder_id) >= MAX_FOLDER_DEPTH {
                return refuse("folders cannot be nested any deeper");
            }
            tree.check_name(place, &name, None)?;
            // The name is encrypted for the id, which exists only once the row does.
            tx.execute(
                "INSERT INTO folders (channel_id, parent_id, creator, name_nonce, name_ciphertext,
                                      created_at_ms)
                 VALUES (?1, ?2, ?3, x'', x'', ?4)",
                params![
                    i64::from(place.channel_id),
                    place.folder_id,
                    requester.as_slice(),
                    unix_now_ms()
                ],
            )?;
            let id = tx.last_insert_rowid();
            set_name(inner, &tx, id, &name)?;
            let folder = Tree::load(inner, &tx)?.get(id)?.clone();
            tx.commit()?;
            let _ = inner
                .library_tx
                .send(FilesFrame::FolderUpsert(folder.clone()));
            Ok(folder)
        })
        .await
    }

    pub async fn rename_folder(
        &self,
        folder_id: FolderId,
        name: String,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(), ServerError> {
        self.folders_db(move |inner, conn| {
            let name = valid_name(&name)?;
            let tx = conn.transaction()?;
            let tree = Tree::load(inner, &tx)?;
            let mut folder = tree.managed(folder_id, &requester, is_admin)?.clone();
            let place = FilesPlace {
                channel_id: folder.channel_id,
                folder_id: folder.parent_id,
            };
            tree.check_name(place, &name, Some(folder_id))?;
            set_name(inner, &tx, folder_id, &name)?;
            tx.commit()?;
            folder.name = name;
            let _ = inner.library_tx.send(FilesFrame::FolderUpsert(folder));
            Ok(())
        })
        .await
    }

    /// Move a folder with everything in it.
    pub async fn move_folder(
        &self,
        folder_id: FolderId,
        to: FilesPlace,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(), ServerError> {
        self.folders_db(move |inner, conn| {
            let tx = conn.transaction()?;
            let tree = Tree::load(inner, &tx)?;
            let folder = tree.managed(folder_id, &requester, is_admin)?;
            let to = tree.check_place(&tx, to)?;
            if to.channel_id == folder.channel_id && to.folder_id == folder.parent_id {
                return Ok(());
            }
            let moved = tree.subtree(folder_id);
            if to.folder_id.is_some_and(|id| moved.contains(&id)) {
                return refuse("a folder cannot be moved into itself");
            }
            tree.check_name(to, &folder.name, Some(folder_id))?;
            let top = tree.depth(folder.parent_id);
            let deepest = moved.iter().map(|id| tree.depth(Some(*id))).max();
            if tree.depth(to.folder_id) + deepest.unwrap_or(top) - top > MAX_FOLDER_DEPTH {
                return refuse("folders cannot be nested any deeper");
            }
            tx.execute(
                "UPDATE folders SET parent_id = ?1 WHERE id = ?2",
                params![to.folder_id, folder_id],
            )?;
            for id in &moved {
                let ids = params![i64::from(to.channel_id), id];
                tx.execute("UPDATE folders SET channel_id = ?1 WHERE id = ?2", ids)?;
                tx.execute(
                    "UPDATE attachments SET channel_id = ?1 WHERE folder_id = ?2",
                    ids,
                )?;
            }
            tx.commit()?;
            notify_resync(inner);
            Ok(())
        })
        .await
    }

    /// Delete a folder. What is in it moves up to the place it was in; with `delete_files` only
    /// the files `requester` may not remove do.
    pub async fn remove_folder(
        &self,
        folder_id: FolderId,
        delete_files: bool,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(), ServerError> {
        self.folders_db(move |inner, conn| {
            let tx = conn.transaction()?;
            let tree = Tree::load(inner, &tx)?;
            let folder = tree.managed(folder_id, &requester, is_admin)?;
            let up = FilesPlace {
                channel_id: folder.channel_id,
                folder_id: folder.parent_id,
            };
            let mut gone = HashSet::from([folder_id]);
            let mut blobs = Vec::new();
            if delete_files {
                gone = tree.subtree(folder_id);
                for id in &gone {
                    let mut stmt = tx.prepare(
                        "SELECT media_id FROM attachments
                         WHERE folder_id = ?1 AND library = 1 AND (?3 OR uploader_pubkey = ?2)",
                    )?;
                    let files = stmt
                        .query_map(params![id, requester.as_slice(), is_admin], |r| r.get(0))?
                        .collect::<Result<Vec<String>, _>>()?;
                    for media_id in files {
                        blobs.extend(remove_row(&tx, &media_id)?.1);
                    }
                }
            } else {
                // Folders that move up may meet others with their name there.
                let mut taken: HashSet<String> = tree
                    .0
                    .values()
                    .filter(|f| f.channel_id == up.channel_id && f.parent_id == up.folder_id)
                    .filter(|f| f.folder_id != folder_id)
                    .map(|f| f.name.to_lowercase())
                    .collect();
                for child in tree.0.values().filter(|f| f.parent_id == Some(folder_id)) {
                    let mut name = child.name.clone();
                    let mut n = 2;
                    while !taken.insert(name.to_lowercase()) {
                        name = format!("{} ({n})", child.name);
                        n += 1;
                    }
                    if name != child.name {
                        set_name(inner, &tx, child.folder_id, &name)?;
                    }
                    tx.execute(
                        "UPDATE folders SET parent_id = ?1 WHERE id = ?2",
                        params![up.folder_id, child.folder_id],
                    )?;
                }
            }
            for id in &gone {
                tx.execute(
                    "UPDATE attachments SET folder_id = ?1 WHERE folder_id = ?2",
                    params![up.folder_id, id],
                )?;
                tx.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
            }
            tx.commit()?;
            delete_blob_files(inner, &blobs);
            notify_resync(inner);
            Ok(())
        })
        .await
    }

    /// Move files to `to`. Files that were only posted in chat join the library there.
    pub async fn move_files(
        &self,
        media_ids: Vec<String>,
        to: FilesPlace,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(), ServerError> {
        if media_ids.len() > MAX_FILES_PER_MOVE || !media_ids.iter().all(|id| is_valid_media_id(id))
        {
            return refuse("invalid file list");
        }
        self.folders_db(move |inner, conn| {
            let tx = conn.transaction()?;
            let to = Tree::load(inner, &tx)?.check_place(&tx, to)?;
            for media_id in &media_ids {
                let (uploader, _) = load_owner(&tx, media_id)?;
                check_manage(&uploader, &requester, is_admin)?;
                for id in same_file_ids(&tx, media_id, &requester, is_admin)? {
                    tx.execute(
                        "UPDATE attachments SET library = 1, channel_id = ?1, folder_id = ?2
                         WHERE media_id = ?3",
                        params![i64::from(to.channel_id), to.folder_id, id],
                    )?;
                }
            }
            tx.commit()?;
            if media_ids.len() > MAX_MOVE_EVENTS {
                notify_resync(inner);
            } else {
                for media_id in &media_ids {
                    notify_file(inner, conn, media_id);
                }
            }
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
#[path = "folders_tests.rs"]
mod tests;
