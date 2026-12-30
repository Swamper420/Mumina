//! The patch container.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use memmap2::Mmap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::layout::Layout;
use crate::{DeltaError, MAX_FILE_BYTES, Result};

pub const MAGIC: &[u8; 8] = b"MUMDELTA";
/// Version of the container and header. Clients refuse other versions and download the full file.
pub const FORMAT: u32 = 1;

const MAX_HEADER_BYTES: u64 = 16 * 1024 * 1024;

/// Which update a patch is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// `latest.json` platform key, such as `linux-x86_64`.
    pub platform: String,
    pub from: String,
    pub to: String,
}

impl std::fmt::Display for Release {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} to {}", self.platform, self.from, self.to)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileId {
    pub size: u64,
    /// SHA-256, lower-case hex.
    pub sha256: String,
}

impl FileId {
    #[must_use]
    pub fn of(data: &[u8]) -> Self {
        Self {
            size: data.len() as u64,
            sha256: hex::encode(Sha256::digest(data)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Header {
    pub format: u32,
    pub release: Release,
    pub old: FileId,
    pub new: FileId,
    /// Set when the bsdiff patch is between unpacked contents instead of the files themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
}

/// Serialize a patch file.
pub(crate) fn encode(header: &Header, bsdiff: &[u8]) -> Result<Vec<u8>> {
    let invalid = |e: &dyn std::fmt::Display| DeltaError::Invalid(format!("header: {e}"));
    let json = serde_json::to_vec(header).map_err(|e| invalid(&e))?;
    let mut deflate = DeflateEncoder::new(Vec::new(), Compression::best());
    deflate.write_all(&json).map_err(|e| invalid(&e))?;
    let packed = deflate.finish().map_err(|e| invalid(&e))?;
    let len = u32::try_from(packed.len()).map_err(|e| invalid(&e))?;
    let mut out = Vec::with_capacity(MAGIC.len() + 4 + packed.len() + bsdiff.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&packed);
    out.extend_from_slice(bsdiff);
    Ok(out)
}

/// Split a patch file into its header and the bsdiff patch.
pub(crate) fn decode(patch: &[u8]) -> Result<(Header, &[u8])> {
    let bad = |what: &str| DeltaError::Invalid(what.to_owned());
    let rest = patch
        .strip_prefix(MAGIC.as_slice())
        .ok_or_else(|| bad("not a Mumina patch"))?;
    let (len, rest) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| bad("truncated"))?;
    let len = u32::from_le_bytes(*len) as usize;
    let (packed, bsdiff) = rest.split_at_checked(len).ok_or_else(|| bad("truncated"))?;
    let mut json = Vec::new();
    DeflateDecoder::new(packed)
        .take(MAX_HEADER_BYTES + 1)
        .read_to_end(&mut json)
        .map_err(|e| DeltaError::Invalid(format!("header: {e}")))?;
    if json.len() as u64 > MAX_HEADER_BYTES {
        return Err(bad("header is too large"));
    }

    // Read the version on its own first: the rest of a newer header may not parse.
    #[derive(Deserialize)]
    struct Version {
        format: u32,
    }
    let parse = |e: serde_json::Error| DeltaError::Invalid(format!("header: {e}"));
    let version: Version = serde_json::from_slice(&json).map_err(parse)?;
    if version.format != FORMAT {
        return Err(DeltaError::Unsupported(format!(
            "patch format {}",
            version.format
        )));
    }
    let header: Header = serde_json::from_slice(&json).map_err(parse)?;
    if header.old.size > MAX_FILE_BYTES || header.new.size > MAX_FILE_BYTES {
        return Err(bad("file sizes are too large"));
    }
    Ok((header, bsdiff))
}

/// Map a file for reading, so that phones need not hold a whole APK in memory.
pub(crate) fn map(path: &Path) -> Result<Mmap> {
    let file = File::open(path).map_err(|e| DeltaError::io(path, e))?;
    // SAFETY: installed release files are replaced by renaming, never written in place, and the
    // map only lives while a patch is created or applied. Changed bytes would fail the hash check.
    #[allow(unsafe_code)]
    unsafe { Mmap::map(&file) }.map_err(|e| DeltaError::io(path, e))
}
