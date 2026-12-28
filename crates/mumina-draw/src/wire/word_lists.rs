//! Persistent Draw & Guess word-list catalog and editor messages.

use serde::{Deserialize, Serialize};

pub const MAX_DRAW_LIST_WORDS: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawWordListVersion {
    pub id: u32,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawWordListSummary {
    pub version: DrawWordListVersion,
    pub name: String,
    pub language: String,
    pub word_count: u16,
    pub can_edit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawWordListDraft {
    pub name: String,
    pub language: String,
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawWordListRequest {
    List,
    Edit {
        id: u32,
    },
    Save {
        /// None creates a list. A stale revision must never overwrite a newer edit.
        version: Option<DrawWordListVersion>,
        draft: DrawWordListDraft,
    },
    Remove {
        version: DrawWordListVersion,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawWordListResponse {
    Catalog(Vec<DrawWordListSummary>),
    Draft {
        version: DrawWordListVersion,
        draft: DrawWordListDraft,
    },
    Error(String),
}
