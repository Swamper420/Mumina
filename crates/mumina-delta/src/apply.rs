//! Turning the installed file into the new release.

use std::fs::File;
use std::io::{self, BufWriter, Write};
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
    let size = std::fs::metadata(patch)
        .map_err(|e| DeltaError::io(patch, e))?
        .len();
    if size > MAX_FILE_BYTES {
        return Err(DeltaError::Invalid("too large".into()));
    }
    let patch = std::fs::read(patch).map_err(|e| DeltaError::io(patch, e))?;
    let (header, bsdiff) = decode(&patch)?;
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
                let source = layout.unpack_source(&old)?;
                let mut target = Vec::new();
                Bspatch::new(bsdiff)
                    .and_then(|p| {
                        let limited = Limited {
                            inner: &mut target,
                            left: layout.target_len(),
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
