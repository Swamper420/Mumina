//! Shared Files library: the server-wide list of files people share, carried on
//! `StreamKind::Files`.
//!
//! Uploads can publish directly. Existing chat attachments can also be added to the library. Both
//! are listed. Every file belongs to a channel. Library files can also be in one of the channel's
//! folders, which nest; files that were only posted in chat are in none.

use serde::{Deserialize, Serialize};

use crate::{AttachmentMetaDto, ChannelId, PublicKeyBytes};

/// Files per `FilesFrame::Listing` page (well inside `MAX_FRAME_BYTES` even with long names).
pub const FILES_LIST_PAGE: usize = 256;

/// Folders per `FilesFrame::Folders` page.
pub const FOLDERS_LIST_PAGE: usize = 512;

/// Files one `FilesFrame::MoveFiles` may name.
pub const MAX_FILES_PER_MOVE: usize = 1000;

/// Longest folder name, in characters.
pub const MAX_FOLDER_NAME_CHARS: usize = 80;

/// How deep folders nest inside a channel.
pub const MAX_FOLDER_DEPTH: usize = 12;

/// Folders a server keeps.
pub const MAX_FOLDERS: usize = 5000;

/// Identifies a folder on its server. Ids are never used twice.
pub type FolderId = i64;

/// Where library files and folders are: a channel's top level, or one of its folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FilesPlace {
    pub channel_id: ChannelId,
    pub folder_id: Option<FolderId>,
}

impl FilesPlace {
    #[must_use]
    pub const fn channel(channel_id: ChannelId) -> Self {
        Self {
            channel_id,
            folder_id: None,
        }
    }
}

/// One folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderDto {
    pub folder_id: FolderId,
    pub channel_id: ChannelId,
    /// The folder it is in (`None`: the channel's top level).
    pub parent_id: Option<FolderId>,
    pub name: String,
    pub creator_pubkey: PublicKeyBytes,
    pub creator_nickname: String,
    pub created_at_unix_ms: i64,
}

/// One listed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileDto {
    pub meta: AttachmentMetaDto,
    /// The channel the file belongs to.
    pub channel_id: ChannelId,
    /// The folder of that channel it is in (library files only).
    #[serde(default)]
    pub folder_id: Option<FolderId>,
    pub uploader_pubkey: PublicKeyBytes,
    /// Last nickname the server saw for the uploader.
    pub uploader_nickname: String,
    /// The uploader last connected as a bot.
    pub uploader_is_bot: bool,
    pub created_at_unix_ms: i64,
    /// Published to the library (not only attached to a chat message).
    pub in_library: bool,
    /// Newest live chat message carrying the file, if any.
    pub message_id: Option<i64>,
    /// The channel of that message (files can be moved to another channel).
    #[serde(default)]
    pub message_channel_id: Option<ChannelId>,
}

/// Frames on `StreamKind::Files`. Requests carry a `request_id`; the server answers each with
/// `Folders` and `Listing` pages (for `List`), `FolderCreated` (for `CreateFolder`), `Done`, or
/// `Error`. Change events are pushed to every open Files stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilesFrame {
    /// Client -> server: list everything (answered by `Folders` pages, then `Listing` pages with
    /// the files, newest first).
    List { request_id: u64 },
    /// Client -> server: publish an uploaded file (uploader or admin only).
    AddToLibrary { request_id: u64, media_id: String },
    /// Client -> server: rename a library file (uploader or admin only).
    Rename {
        request_id: u64,
        media_id: String,
        filename: String,
    },
    /// Client -> server: take a file out of the library (uploader or admin only). The file is
    /// deleted unless a chat message still carries it. With `from_chat` it is deleted from those
    /// messages too, and from chat when it was never in the library; messages with nothing else
    /// in them go with it.
    Remove {
        request_id: u64,
        media_id: String,
        /// Servers up to v10.0.0 ignore this.
        #[serde(default)]
        from_chat: bool,
    },
    /// Client -> server: make a folder. Names are unique within a place, ignoring case.
    CreateFolder {
        request_id: u64,
        place: FilesPlace,
        name: String,
    },
    /// Client -> server: rename a folder (creator or admin only).
    RenameFolder {
        request_id: u64,
        folder_id: FolderId,
        name: String,
    },
    /// Client -> server: move a folder and all that is in it (creator or admin only).
    MoveFolder {
        request_id: u64,
        folder_id: FolderId,
        to: FilesPlace,
    },
    /// Client -> server: delete a folder (creator or admin only). What is in it moves to the
    /// place the folder was in. With `delete_files`, the folders in it are deleted too, and so is
    /// every file the requester could remove; only the other files move.
    RemoveFolder {
        request_id: u64,
        folder_id: FolderId,
        delete_files: bool,
    },
    /// Client -> server: move files (uploader or admin only; all of them or none). Files that
    /// were only posted in chat join the library.
    MoveFiles {
        request_id: u64,
        media_ids: Vec<String>,
        to: FilesPlace,
    },

    /// Server -> client: some of the folders of a `List` answer; always before its `Listing`.
    Folders {
        request_id: u64,
        folders: Vec<FolderDto>,
    },
    /// Server -> client: the `CreateFolder` request succeeded.
    FolderCreated { request_id: u64, folder: FolderDto },
    /// Server -> client: one page of a `List` answer; `done` marks the last page.
    Listing {
        request_id: u64,
        files: Vec<SharedFileDto>,
        done: bool,
    },
    /// Server -> client: the request succeeded.
    Done { request_id: u64 },
    /// Server -> client: a file was added or changed.
    Upsert(SharedFileDto),
    /// Server -> client: a file is no longer listed.
    Removed { media_id: String },
    /// Server -> client: a folder was added or changed.
    FolderUpsert(FolderDto),
    /// Server -> client: changes were missed (or a channel went away); list again.
    Resync,
    /// Server -> client: a request failed (`request_id` set) or the stream hit an error.
    Error {
        request_id: Option<u64>,
        message: String,
    },
}

/// Whether `pubkey` may rename / move / remove `file`.
#[must_use]
pub fn can_manage_shared_file(
    file: &SharedFileDto,
    pubkey: &PublicKeyBytes,
    is_admin: bool,
) -> bool {
    is_admin || &file.uploader_pubkey == pubkey
}

/// Whether `pubkey` may rename / move / delete `folder`.
#[must_use]
pub fn can_manage_folder(folder: &FolderDto, pubkey: &PublicKeyBytes, is_admin: bool) -> bool {
    is_admin || &folder.creator_pubkey == pubkey
}

/// `raw` as a folder name, or `None` when nothing usable is left. Folder names also become
/// directory names when a folder is downloaded, so characters no file system takes are dropped.
#[must_use]
pub fn clean_folder_name(raw: &str) -> Option<String> {
    let kept: String = raw
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        .collect();
    let name: String = kept
        .trim()
        .trim_start_matches('.')
        .trim_start()
        .chars()
        .take(MAX_FOLDER_NAME_CHARS)
        .collect();
    // Windows drops trailing dots and spaces.
    let name = name.trim_end_matches(['.', ' ']);
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_cbor_payload, encode_cbor_frame};

    fn sample() -> SharedFileDto {
        SharedFileDto {
            meta: AttachmentMetaDto {
                details: Default::default(),
                media_id: "ab".repeat(16),
                filename: "song.flac".into(),
                mime_type: "audio/flac".into(),
                byte_len: 1234,
            },
            channel_id: 2,
            folder_id: Some(4),
            uploader_pubkey: [9u8; 32],
            uploader_nickname: "buh".into(),
            uploader_is_bot: false,
            created_at_unix_ms: 1_700_000_000_000,
            in_library: true,
            message_id: Some(7),
            message_channel_id: Some(1),
        }
    }

    fn folder() -> FolderDto {
        FolderDto {
            folder_id: 4,
            channel_id: 2,
            parent_id: Some(3),
            name: "Albums".into(),
            creator_pubkey: [9u8; 32],
            creator_nickname: "buh".into(),
            created_at_unix_ms: 1_700_000_000_000,
        }
    }

    #[test]
    fn files_frames_cbor_round_trip() {
        let frames = [
            FilesFrame::List { request_id: 1 },
            FilesFrame::AddToLibrary {
                request_id: 2,
                media_id: "cd".repeat(16),
            },
            FilesFrame::Rename {
                request_id: 3,
                media_id: "cd".repeat(16),
                filename: "new.txt".into(),
            },
            FilesFrame::Remove {
                request_id: 4,
                media_id: "cd".repeat(16),
                from_chat: true,
            },
            FilesFrame::CreateFolder {
                request_id: 5,
                place: FilesPlace::channel(2),
                name: "Albums".into(),
            },
            FilesFrame::RenameFolder {
                request_id: 6,
                folder_id: 4,
                name: "Records".into(),
            },
            FilesFrame::MoveFolder {
                request_id: 7,
                folder_id: 4,
                to: FilesPlace {
                    channel_id: 1,
                    folder_id: Some(8),
                },
            },
            FilesFrame::RemoveFolder {
                request_id: 8,
                folder_id: 4,
                delete_files: true,
            },
            FilesFrame::MoveFiles {
                request_id: 9,
                media_ids: vec!["cd".repeat(16)],
                to: FilesPlace::channel(1),
            },
            FilesFrame::Folders {
                request_id: 1,
                folders: vec![folder()],
            },
            FilesFrame::FolderCreated {
                request_id: 5,
                folder: folder(),
            },
            FilesFrame::FolderUpsert(folder()),
            FilesFrame::Listing {
                request_id: 1,
                files: vec![sample()],
                done: true,
            },
            FilesFrame::Done { request_id: 2 },
            FilesFrame::Upsert(sample()),
            FilesFrame::Removed {
                media_id: "ef".repeat(16),
            },
            FilesFrame::Resync,
            FilesFrame::Error {
                request_id: None,
                message: "nope".into(),
            },
        ];
        for frame in frames {
            let encoded = encode_cbor_frame(&frame).expect("encode");
            let decoded: FilesFrame = decode_cbor_payload(&encoded[4..]).expect("decode");
            assert_eq!(decoded, frame);
        }
    }

    #[test]
    fn a_full_listing_page_fits_in_one_frame() {
        let mut file = sample();
        file.meta.filename = "é".repeat(180);
        file.meta.mime_type = "x".repeat(128);
        file.uploader_nickname = "ü".repeat(64);
        let frame = FilesFrame::Listing {
            request_id: u64::MAX,
            files: vec![file; FILES_LIST_PAGE],
            done: false,
        };
        assert!(encode_cbor_frame(&frame).is_ok());

        let mut folder = folder();
        folder.name = "é".repeat(MAX_FOLDER_NAME_CHARS);
        folder.creator_nickname = "ü".repeat(64);
        let frame = FilesFrame::Folders {
            request_id: u64::MAX,
            folders: vec![folder; FOLDERS_LIST_PAGE],
        };
        assert!(encode_cbor_frame(&frame).is_ok());
        let frame = FilesFrame::MoveFiles {
            request_id: u64::MAX,
            media_ids: vec!["ab".repeat(16); MAX_FILES_PER_MOVE],
            to: FilesPlace::channel(1),
        };
        assert!(encode_cbor_frame(&frame).is_ok());
    }

    #[test]
    fn folder_names_are_safe_directory_names() {
        let clean = |raw| clean_folder_name(raw);
        assert_eq!(clean("  Holiday 2026 ").as_deref(), Some("Holiday 2026"));
        assert_eq!(clean("../a/b").as_deref(), Some("ab"));
        assert_eq!(clean("Mixes: \"best\"?").as_deref(), Some("Mixes best"));
        assert_eq!(clean("etc. . ").as_deref(), Some("etc"));
        assert_eq!(clean(" ..  "), None);
        assert_eq!(clean("\n/"), None);
        let long = clean(&"é".repeat(300)).expect("name");
        assert_eq!(long.chars().count(), MAX_FOLDER_NAME_CHARS);
    }

    #[test]
    fn only_the_uploader_or_an_admin_manages_a_file() {
        let file = sample();
        assert!(can_manage_shared_file(&file, &[9u8; 32], false));
        assert!(!can_manage_shared_file(&file, &[1u8; 32], false));
        assert!(can_manage_shared_file(&file, &[1u8; 32], true));
        assert!(can_manage_folder(&folder(), &[9u8; 32], false));
        assert!(!can_manage_folder(&folder(), &[1u8; 32], false));
    }
}
