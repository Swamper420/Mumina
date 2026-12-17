//! Server-wide prompt lists. Ownership follows the authenticated Ed25519 identity.

use std::collections::HashSet;
use std::sync::Arc;

use mumina_crypto::StorageKey;
use mumina_protocol::{
    DrawWordListDraft, DrawWordListRequest, DrawWordListResponse, DrawWordListSummary,
    DrawWordListVersion, MAX_DRAW_LIST_WORDS, PublicKeyBytes,
};
use rusqlite::{Connection, OptionalExtension, params};

use super::ServerStore;
use crate::config::ServerError;
use crate::draw_game::words::{clean_saved_word, compact};

const MAX_LISTS: u32 = 64;

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS draw_word_lists (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            owner BLOB NOT NULL,
            revision INTEGER NOT NULL DEFAULT 1,
            name TEXT NOT NULL,
            language TEXT NOT NULL,
            word_count INTEGER NOT NULL,
            words_nonce BLOB NOT NULL,
            words_ciphertext BLOB NOT NULL
        );",
    )
}

impl ServerStore {
    pub(crate) async fn draw_word_lists(
        &self,
        request: DrawWordListRequest,
        owner: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<DrawWordListResponse, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner.conn.lock().map_err(|_| database_unavailable())?;
            let tx = conn.transaction()?;
            let response = match request {
                DrawWordListRequest::Edit { id } => {
                    let list = editable_list(&tx, id, owner, is_admin)?;
                    let words = list.words(&inner.storage_key)?;
                    DrawWordListResponse::Draft {
                        version: list.version,
                        draft: DrawWordListDraft {
                            name: list.name,
                            language: list.language,
                            words,
                        },
                    }
                }
                DrawWordListRequest::List => catalog(&tx, owner, is_admin)?,
                DrawWordListRequest::Save { version, draft } => {
                    save(&tx, &inner.storage_key, owner, is_admin, version, draft)?;
                    catalog(&tx, owner, is_admin)?
                }
                DrawWordListRequest::Remove { version } => {
                    check_version(&tx, version, owner, is_admin)?;
                    tx.execute("DELETE FROM draw_word_lists WHERE id = ?1", [version.id])?;
                    catalog(&tx, owner, is_admin)?
                }
            };
            tx.commit()?;
            Ok(response)
        })
        .await
        .map_err(|_| database_unavailable())?
    }

    pub(crate) async fn draw_words_for_game(
        &self,
        id: u32,
    ) -> Result<Option<Vec<String>>, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner.conn.lock().map_err(|_| database_unavailable())?;
            stored_list(&conn, id)?
                .map(|list| list.words(&inner.storage_key))
                .transpose()
        })
        .await
        .map_err(|_| database_unavailable())?
    }
}

fn database_unavailable() -> ServerError {
    ServerError::Store("The server could not access its word lists.".into())
}

fn catalog(
    conn: &Connection,
    owner: PublicKeyBytes,
    is_admin: bool,
) -> Result<DrawWordListResponse, ServerError> {
    let mut stmt = conn.prepare(
        "SELECT id, revision, name, language, word_count, (owner = ?1 OR ?2)
         FROM draw_word_lists ORDER BY language COLLATE NOCASE, name COLLATE NOCASE, id",
    )?;
    let rows = stmt.query_map(params![owner.as_slice(), is_admin], |r| {
        Ok(DrawWordListSummary {
            version: DrawWordListVersion {
                id: r.get(0)?,
                revision: r.get(1)?,
            },
            name: r.get(2)?,
            language: r.get(3)?,
            word_count: r.get(4)?,
            can_edit: r.get(5)?,
        })
    })?;
    Ok(DrawWordListResponse::Catalog(
        rows.collect::<rusqlite::Result<_>>()?,
    ))
}

struct StoredList {
    version: DrawWordListVersion,
    owner: PublicKeyBytes,
    name: String,
    language: String,
    nonce: [u8; 24],
    ciphertext: Vec<u8>,
}

impl StoredList {
    fn words(&self, key: &StorageKey) -> Result<Vec<String>, ServerError> {
        let json = key.decrypt_draw_words(
            self.version.id,
            self.version.revision,
            &self.owner,
            &self.nonce,
            &self.ciphertext,
        )?;
        serde_json::from_slice(&json).map_err(|_| database_unavailable())
    }
}

fn stored_list(conn: &Connection, id: u32) -> Result<Option<StoredList>, ServerError> {
    Ok(conn
        .query_row(
            "SELECT revision, owner, name, language, words_nonce, words_ciphertext
         FROM draw_word_lists WHERE id = ?1",
            [id],
            |r| {
                Ok(StoredList {
                    version: DrawWordListVersion {
                        id,
                        revision: r.get(0)?,
                    },
                    owner: r.get(1)?,
                    name: r.get(2)?,
                    language: r.get(3)?,
                    nonce: r.get(4)?,
                    ciphertext: r.get(5)?,
                })
            },
        )
        .optional()?)
}

fn editable_list(
    conn: &Connection,
    id: u32,
    requester: PublicKeyBytes,
    is_admin: bool,
) -> Result<StoredList, ServerError> {
    let Some(list) = stored_list(conn, id)? else {
        return Err(ServerError::Store("This word list was removed.".into()));
    };
    if list.owner != requester && !is_admin {
        return Err(ServerError::Store(
            "Only the creator or a server admin can edit this word list.".into(),
        ));
    }
    Ok(list)
}

fn check_version(
    conn: &Connection,
    version: DrawWordListVersion,
    owner: PublicKeyBytes,
    is_admin: bool,
) -> Result<StoredList, ServerError> {
    let list = editable_list(conn, version.id, owner, is_admin)?;
    if list.version != version {
        return Err(ServerError::Store(
            "This list has changed. Reopen it before saving or removing it.".into(),
        ));
    }
    Ok(list)
}

fn save(
    conn: &Connection,
    key: &StorageKey,
    owner: PublicKeyBytes,
    is_admin: bool,
    version: Option<DrawWordListVersion>,
    draft: DrawWordListDraft,
) -> Result<(), ServerError> {
    let name = label(&draft.name, "Name", 48)?;
    let language = label(&draft.language, "Language", 32)?;
    if !(1..=MAX_DRAW_LIST_WORDS).contains(&draft.words.len()) {
        return Err(ServerError::Store(format!(
            "Enter 1 to {MAX_DRAW_LIST_WORDS} words."
        )));
    }
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    for (index, raw) in draft.words.iter().enumerate() {
        let word = clean_saved_word(raw).ok_or_else(|| ServerError::Store(format!(
            "Invalid word at entry {}. Use up to 32 letters or digits, spaces, hyphens or apostrophes.",
            index + 1
        )))?;
        if seen.insert(compact(&word)) {
            words.push(word);
        }
    }
    let json = serde_json::to_vec(&words).map_err(|_| database_unavailable())?;
    let (id, revision, owner) = if let Some(version) = version {
        let list = check_version(conn, version, owner, is_admin)?;
        let revision = version
            .revision
            .checked_add(1)
            .ok_or_else(database_unavailable)?;
        (version.id, revision, list.owner)
    } else {
        let count: u32 =
            conn.query_row("SELECT COUNT(*) FROM draw_word_lists", [], |r| r.get(0))?;
        if count >= MAX_LISTS {
            return Err(ServerError::Store(format!(
                "This server already has {MAX_LISTS} word lists."
            )));
        }
        conn.execute(
            "INSERT INTO draw_word_lists (owner, name, language, word_count, words_nonce, words_ciphertext)
             VALUES (?1, ?2, ?3, 0, X'', X'')",
            params![owner.as_slice(), name, language],
        )?;
        let id = u32::try_from(conn.last_insert_rowid()).map_err(|_| database_unavailable())?;
        (id, 1, owner)
    };
    let (nonce, ciphertext) = key.encrypt_draw_words(id, revision, &owner, &json)?;
    conn.execute(
        "UPDATE draw_word_lists
         SET name = ?1, language = ?2, word_count = ?3, words_nonce = ?4, words_ciphertext = ?5, revision = ?6
         WHERE id = ?7",
        params![name, language, words.len() as i64, nonce.as_slice(), ciphertext, revision, id],
    )?;
    Ok(())
}

fn label<'a>(raw: &'a str, field: &str, max_chars: usize) -> Result<&'a str, ServerError> {
    let value = raw.trim();
    if !(1..=max_chars).contains(&value.chars().count()) || value.chars().any(char::is_control) {
        return Err(ServerError::Store(format!(
            "{field} must have 1 to {max_chars} characters."
        )));
    }
    Ok(value)
}
