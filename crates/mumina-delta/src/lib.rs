//! Binary patches between two releases of a Mumina client.
//!
//! A patch turns exactly one old file (the installed AppImage, APK or `Mumina.exe`) into exactly
//! one new file. The release workflow creates patches with the `mumina-delta` tool; the clients
//! apply them through `mumina-update`, which first checks the patch's Minisign signature.
//!
//! File layout: [`MAGIC`], the header length (`u32`, little endian), the deflated JSON
//! [`Header`], then a bsdiff 4 patch. For AppImages the bsdiff patch works on unpacked blocks,
//! see [`mod@layout`].

mod apply;
mod create;
mod format;
pub mod layout;
#[cfg(feature = "sign")]
pub mod sign;

pub use apply::apply;
pub use create::create;
pub use format::{FORMAT, FileId, Header, MAGIC, Release};

/// Largest file a patch may produce, and largest patch that is read.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum DeltaError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("patch is invalid: {0}")]
    Invalid(String),
    #[error("patch is for {found}, not {wanted}")]
    WrongRelease { found: String, wanted: String },
    #[error("the installed file is not the one this patch was made for")]
    WrongSource,
    #[error("the patched file is not the released one")]
    WrongResult,
    #[error("this build cannot apply the patch: {0}")]
    Unsupported(String),
}

impl DeltaError {
    pub(crate) fn io(path: impl Into<std::path::PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, DeltaError>;

/// File name of the patch for `release`, on the release page and in its signature.
#[must_use]
pub fn patch_file_name(release: &Release) -> String {
    format!(
        "Mumina_{}_to_{}_{}.mupatch",
        release.from, release.to, release.platform
    )
}
