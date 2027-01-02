//! Turning the installed file into the new release.

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;

use qbsdiff::Bspatch;
use sha2::{Digest, Sha256};

use crate::format::{Release, decode, map};
use crate::{DeltaError, FileId, MAX_FILE_BYTES, Result};

/// Apply the patch file `patch` to `old` and write the result to `out`.
///
/// The patch must be for `release`, `old` must be the file it was made from, and the result must
/// have the size and SHA-256 the patch names; otherwise `out` is removed again. The caller has to
/// check the patch's signature first.
pub fn apply(patch: &Path, old: &Path, out: &Path, release: &Release) -> Result<()> {
    let mut patch_bytes = Vec::new();
    File::open(patch)
        .map_err(|e| DeltaError::io(patch, e))?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut patch_bytes)
        .map_err(|e| DeltaError::io(patch, e))?;
    if patch_bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(DeltaError::Invalid("too large".into()));
    }
    let (header, bsdiff) = decode(&patch_bytes)?;
    validate_bsdiff_header(bsdiff)?;
    if header.release != *release {
        return Err(DeltaError::WrongRelease {
            found: header.release.to_string(),
            wanted: release.to_string(),
        });
    }
    let old = map(old)?;
    if old.len() as u64 != header.old.size || FileId::of(&old) != header.old {
        return Err(DeltaError::WrongSource);
    }

    let result = (|| {
        let file = File::create(out).map_err(|e| DeltaError::io(out, e))?;
        let mut writer = Checked {
            inner: BufWriter::with_capacity(1024 * 1024, file),
            hash: Sha256::new(),
            left: header.new.size,
        };
        let patched = |e| DeltaError::Invalid(format!("cannot apply: {e}"));
        match &header.layout {
            None => {
                Bspatch::new(bsdiff)
                    .and_then(|p| p.apply(&old, &mut writer))
                    .map_err(patched)?;
            }
            Some(layout) => {
                let target_len = layout.target_len()?;
                let source = layout.unpack_source(&old)?;
                let mut target = Vec::new();
                Bspatch::new(bsdiff)
                    .and_then(|p| {
                        let limited = Limited {
                            inner: &mut target,
                            left: target_len,
                        };
                        p.apply(&source, limited)
                    })
                    .map_err(patched)?;
                drop(source);
                layout.pack_target(&old, &target, &mut writer)?;
            }
        }
        writer.flush().map_err(|e| DeltaError::io(out, e))?;
        if writer.left != 0 || hex::encode(writer.hash.finalize()) != header.new.sha256 {
            return Err(DeltaError::WrongResult);
        }
        writer
            .inner
            .get_ref()
            .sync_all()
            .map_err(|e| DeltaError::io(out, e))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(out);
    }
    result
}

/// Hashes what is written, and refuses more bytes than the new file has.
struct Checked<W> {
    inner: W,
    hash: Sha256,
    left: u64,
}

impl<W: Write> Write for Checked<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        take(&mut self.left, buf.len())?;
        self.inner.write_all(buf)?;
        self.hash.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

struct Limited<W> {
    inner: W,
    left: u64,
}

impl<W: Write> Write for Limited<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        take(&mut self.left, buf.len())?;
        self.inner.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn take(left: &mut u64, n: usize) -> io::Result<()> {
    *left = left
        .checked_sub(n as u64)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "result is too large"))?;
    Ok(())
}

/// Pre-validate the 32-byte `BSDIFF40` header before handing it to `qbsdiff`.
fn validate_bsdiff_header(bsdiff: &[u8]) -> Result<()> {
    let invalid = |msg: &str| DeltaError::Invalid(msg.to_owned());
    if bsdiff.len() < 32 || &bsdiff[..8] != b"BSDIFF40" {
        return Err(invalid("bad bsdiff4 header"));
    }
    let read_nonneg = |offset: usize| -> Result<u64> {
        let raw = u64::from_le_bytes(bsdiff[offset..offset + 8].try_into().expect("8 bytes"));
        if raw & (1u64 << 63) != 0 {
            return Err(invalid("negative bsdiff4 header length"));
        }
        Ok(raw)
    };
    let csize = read_nonneg(8)?;
    let dsize = read_nonneg(16)?;
    let newsize = read_nonneg(24)?;
    let total = 32u64
        .checked_add(csize)
        .and_then(|n| n.checked_add(dsize))
        .ok_or_else(|| invalid("bsdiff4 header length overflow"))?;
    if total > bsdiff.len() as u64 {
        return Err(invalid("bsdiff4 header exceeds patch size"));
    }
    if newsize > MAX_FILE_BYTES {
        return Err(invalid("bsdiff4 target size exceeds limit"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_malformed_bsdiff_headers() {
        assert!(validate_bsdiff_header(b"short").is_err());
        assert!(validate_bsdiff_header(&[0u8; 32]).is_err());

        let make = |csize: u64, dsize: u64, newsize: u64| {
            let mut hdr = vec![0u8; 32];
            hdr[..8].copy_from_slice(b"BSDIFF40");
            hdr[8..16].copy_from_slice(&csize.to_le_bytes());
            hdr[16..24].copy_from_slice(&dsize.to_le_bytes());
            hdr[24..32].copy_from_slice(&newsize.to_le_bytes());
            hdr
        };

        // Negative (MSB-set) values that previously wrapped in qbsdiff-1.4.4.
        assert!(validate_bsdiff_header(&make(u64::MAX, 0, 0)).is_err());
        assert!(validate_bsdiff_header(&make(0, 1u64 << 63, 0)).is_err());
        assert!(validate_bsdiff_header(&make(0, 0, 1u64 << 63)).is_err());
        // Sum exceeds buffer length.
        assert!(validate_bsdiff_header(&make(10, 0, 0)).is_err());
        // Target size exceeds MAX_FILE_BYTES.
        assert!(validate_bsdiff_header(&make(0, 0, MAX_FILE_BYTES + 1)).is_err());
        // Valid minimal header passes.
        assert!(validate_bsdiff_header(&make(0, 0, 0)).is_ok());
    }
}
