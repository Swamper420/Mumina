//! Creating patches (release workflow only).

use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use qbsdiff::Bsdiff;

use crate::format::{encode, map};
use crate::layout::Layout;
use crate::{DeltaError, FORMAT, FileId, Header, Release, Result, apply};

static CHECK_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write a patch from `old` to `new` to `out` and return its size.
///
/// The patch is applied once and its result compared, so a patch that was written works.
pub fn create(old_path: &Path, new_path: &Path, out: &Path, release: &Release) -> Result<u64> {
    let old = map(old_path)?;
    let new = map(new_path)?;
    let mut header = Header {
        format: FORMAT,
        release: release.clone(),
        old: FileId::of(&old),
        new: FileId::of(&new),
        layout: None,
    };
    let bsdiff = match Layout::plan(&old, &new)? {
        Some(plan) => {
            header.layout = Some(plan.layout);
            diff(&plan.source, &plan.target)?
        }
        None => diff(&old, &new)?,
    };
    let patch = encode(&header, &bsdiff)?;
    std::fs::write(out, &patch).map_err(|e| DeltaError::io(out, e))?;

    // `apply` compares the SHA-256 of the result with that of `new`.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = CHECK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let check_name = format!(
        "{}.check-{}-{nanos}-{seq}",
        out.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    );
    let check = out.with_file_name(check_name);
    let checked = apply(out, old_path, &check, release);
    let _ = std::fs::remove_file(&check);
    if let Err(e) = checked {
        let _ = std::fs::remove_file(out);
        return Err(e);
    }
    Ok(patch.len() as u64)
}

fn diff(old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
    let mut patch = Vec::new();
    Bsdiff::new(old, new)
        .compare(Cursor::new(&mut patch))
        .map_err(|e| DeltaError::Invalid(format!("bsdiff: {e}")))?;
    Ok(patch)
}
