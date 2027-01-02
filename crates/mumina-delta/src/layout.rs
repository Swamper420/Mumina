//! Patches between the *unpacked* contents of two AppImages.
//!
//! An AppImage is a small runtime followed by a squashfs image whose 128 KiB blocks are zstd
//! frames. A one-line change to the client alters every compressed block behind it, so a direct
//! patch is about ten times larger than one between the unpacked blocks. A [`Layout`] tells the
//! client which old blocks to unpack before patching, and how to pack the result again:
//!
//! - blocks that did not change are copied from the old file, still compressed;
//! - changed blocks are patched unpacked and compressed again;
//! - blocks whose compressed bytes this zstd cannot reproduce travel in the patch as they are.
//!
//! Reproducing blocks needs the zstd release that packed the AppImage, which is why release CI
//! builds its own `mksquashfs` (`apps/desktop/packaging/linux/build-mksquashfs.sh`) and the
//! workspace pins `zstd-sys`. With another one the patch is larger, but still correct.

use std::io::Write;

use serde::{Deserialize, Serialize};

#[cfg(not(target_os = "linux"))]
use crate::Result;

/// `mksquashfs`'s default zstd level.
#[cfg(target_os = "linux")]
const LEVEL: i32 = 15;

/// Largest unpacked frame (squashfs blocks are at most 1 MiB).
#[cfg(target_os = "linux")]
const MAX_FRAME: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    /// zstd release that reproduces the frames, such as `1.5.7`.
    zstd: String,
    level: i32,
    /// Parts of the old file that make up the source of the bsdiff patch.
    source: Vec<Segment>,
    /// How the new file is put together.
    target: Vec<Op>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Segment {
    /// Bytes `(offset, length)` as they are.
    Bytes(u64, u64),
    /// The zstd frame at `(offset, length)`, unpacked to the third number of bytes.
    Frame(u64, u64, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Op {
    /// Copy `(offset, length)` from the old file.
    Copy(u64, u64),
    /// Take this many bytes from the patched data.
    Bytes(u64),
    /// Take this many bytes from the patched data and compress them.
    Frame(u32),
}

/// A layout with the two sides of its bsdiff patch.
pub(crate) struct Plan {
    pub layout: Layout,
    pub source: Vec<u8>,
    pub target: Vec<u8>,
}

impl Layout {
    /// Bytes the bsdiff patch has to produce.
    pub(crate) fn target_len(&self) -> crate::Result<u64> {
        self.target.iter().try_fold(0u64, |sum, op| {
            let add = match *op {
                Op::Copy(..) => 0,
                Op::Bytes(n) => n,
                Op::Frame(n) => {
                    #[cfg(target_os = "linux")]
                    if n as usize > MAX_FRAME {
                        return Err(crate::DeltaError::Invalid(
                            "frame exceeds maximum size".into(),
                        ));
                    }
                    u64::from(n)
                }
            };
            let next = sum
                .checked_add(add)
                .ok_or_else(|| crate::DeltaError::Invalid("target length overflow".into()))?;
            if next > crate::MAX_FILE_BYTES {
                return Err(crate::DeltaError::Invalid("target is too large".into()));
            }
            Ok(next)
        })
    }
}

#[cfg(not(target_os = "linux"))]
impl Layout {
    pub(crate) fn plan(_: &[u8], _: &[u8]) -> Result<Option<Plan>> {
        Ok(None)
    }

    pub(crate) fn unpack_source(&self, _: &[u8]) -> Result<Vec<u8>> {
        Err(crate::DeltaError::Unsupported("AppImage patch".into()))
    }

    pub(crate) fn pack_target(&self, _: &[u8], _: &[u8], _: &mut impl Write) -> Result<()> {
        Err(crate::DeltaError::Unsupported("AppImage patch".into()))
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;

    use zstd::{bulk, zstd_safe};

    use super::{LEVEL, Layout, MAX_FRAME, Op, Plan, Segment, Write};
    use crate::{DeltaError, MAX_FILE_BYTES, Result};

    const FRAME_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
    /// Frames compressed before they are written, which bounds the memory they take.
    const BATCH: usize = 256;

    /// A zstd frame inside a file, and its content.
    struct Frame {
        at: usize,
        len: usize,
        raw: Vec<u8>,
    }

    impl Layout {
        /// The layout from `old` to `new` with the source and target of the bsdiff patch, or
        /// `None` when either is no AppImage.
        pub(crate) fn plan(old: &[u8], new: &[u8]) -> Result<Option<Plan>> {
            if !is_appimage(old) || !is_appimage(new) {
                return Ok(None);
            }
            let old_frames = frames(old);
            let new_frames = frames(new);
            let known: HashMap<&[u8], usize> = old_frames
                .iter()
                .enumerate()
                .map(|(i, f)| (&old[f.at..f.at + f.len], i))
                .collect();
            let reproducible = parallel(&new_frames, |f| {
                known.contains_key(&new[f.at..f.at + f.len])
                    || bulk::compress(&f.raw, LEVEL).is_ok_and(|c| c == new[f.at..f.at + f.len])
            });

            let mut target = Vec::new();
            let mut target_data = Vec::new();
            let mut copied = vec![false; old_frames.len()];
            let mut end = 0;
            for (frame, reproducible) in new_frames.iter().zip(reproducible) {
                let packed = &new[frame.at..frame.at + frame.len];
                let between = &new[end..frame.at];
                target_data.extend_from_slice(between);
                push_op(&mut target, Op::Bytes(between.len() as u64));
                if let Some(&i) = known.get(packed) {
                    copied[i] = true;
                    let from = &old_frames[i];
                    push_op(&mut target, Op::Copy(from.at as u64, from.len as u64));
                } else if reproducible {
                    target_data.extend_from_slice(&frame.raw);
                    // At most MAX_FRAME.
                    target.push(Op::Frame(frame.raw.len() as u32));
                } else {
                    target_data.extend_from_slice(packed);
                    push_op(&mut target, Op::Bytes(packed.len() as u64));
                }
                end = frame.at + frame.len;
            }
            target_data.extend_from_slice(&new[end..]);
            push_op(&mut target, Op::Bytes((new.len() - end) as u64));

            let mut source = Vec::new();
            let mut end = 0;
            for (frame, copied) in old_frames.iter().zip(copied) {
                if frame.at > end {
                    source.push(Segment::Bytes(end as u64, (frame.at - end) as u64));
                }
                if !copied {
                    let (at, len) = (frame.at as u64, frame.len as u64);
                    source.push(Segment::Frame(at, len, frame.raw.len() as u32));
                }
                end = frame.at + frame.len;
            }
            if old.len() > end {
                source.push(Segment::Bytes(end as u64, (old.len() - end) as u64));
            }

            let layout = Self {
                zstd: zstd_safe::version_string().to_owned(),
                level: LEVEL,
                source,
                target,
            };
            let source_data = layout.unpack_source(old)?;
            Ok(Some(Plan {
                layout,
                source: source_data,
                target: target_data,
            }))
        }

        /// The old file's part of the bsdiff patch.
        pub(crate) fn unpack_source(&self, old: &[u8]) -> Result<Vec<u8>> {
            // Checked here, before any work, though only packing depends on it.
            if self.zstd != zstd_safe::version_string() {
                return Err(DeltaError::Unsupported(format!(
                    "it needs zstd {}, this is {}",
                    self.zstd,
                    zstd_safe::version_string()
                )));
            }
            let mut out = Vec::new();
            for segment in &self.source {
                match *segment {
                    Segment::Bytes(at, len) => {
                        let bytes = slice(old, at, len)?;
                        let next = (out.len() as u64)
                            .checked_add(bytes.len() as u64)
                            .ok_or_else(|| invalid("source is too large"))?;
                        if next > MAX_FILE_BYTES {
                            return Err(invalid("source is too large"));
                        }
                        out.extend_from_slice(bytes);
                    }
                    Segment::Frame(at, len, raw) => {
                        let raw = raw as usize;
                        if raw > MAX_FRAME {
                            return Err(invalid("bad source block"));
                        }
                        let next = (out.len() as u64)
                            .checked_add(raw as u64)
                            .ok_or_else(|| invalid("source is too large"))?;
                        if next > MAX_FILE_BYTES {
                            return Err(invalid("source is too large"));
                        }
                        let data = bulk::decompress(slice(old, at, len)?, raw)
                            .ok()
                            .filter(|data| data.len() == raw)
                            .ok_or_else(|| invalid("bad source block"))?;
                        out.extend_from_slice(&data);
                    }
                }
            }
            Ok(out)
        }

        /// Write the new file from the old one and the patched data.
        pub(crate) fn pack_target(
            &self,
            old: &[u8],
            target: &[u8],
            out: &mut impl Write,
        ) -> Result<()> {
            let write = |e| DeltaError::Invalid(format!("cannot write the new file: {e}"));
            if !(1..=22).contains(&self.level) {
                return Err(invalid("invalid zstd compression level"));
            }
            let level = self.level;
            let mut rest = target;
            for ops in self.target.chunks(BATCH) {
                // The bytes of each operation, and whether they have to be compressed.
                let mut parts = Vec::with_capacity(ops.len());
                for op in ops {
                    let (len, pack) = match *op {
                        Op::Copy(at, len) => {
                            parts.push((slice(old, at, len)?, false));
                            continue;
                        }
                        Op::Bytes(len) => (len, false),
                        Op::Frame(len) => {
                            if len as usize > MAX_FRAME {
                                return Err(invalid("frame exceeds maximum size"));
                            }
                            (u64::from(len), true)
                        }
                    };
                    let len = usize::try_from(len).map_err(|_| invalid("bad layout"))?;
                    let (part, tail) = rest
                        .split_at_checked(len)
                        .ok_or_else(|| invalid("bad layout"))?;
                    parts.push((part, pack));
                    rest = tail;
                }
                let packed = parallel(&parts, |&(part, pack)| {
                    pack.then(|| bulk::compress(part, level))
                });
                for ((part, _), packed) in parts.iter().zip(packed) {
                    match packed {
                        None => out.write_all(part).map_err(write)?,
                        Some(packed) => out.write_all(&packed.map_err(write)?).map_err(write)?,
                    }
                }
            }
            Ok(())
        }
    }

    fn invalid(what: &str) -> DeltaError {
        DeltaError::Invalid(what.to_owned())
    }

    fn slice(data: &[u8], at: u64, len: u64) -> Result<&[u8]> {
        let range = || {
            let at = usize::try_from(at).ok()?;
            data.get(at..at.checked_add(usize::try_from(len).ok()?)?)
        };
        range().ok_or_else(|| invalid("block outside the old file"))
    }

    /// An ELF file with the AppImage type 2 marker.
    fn is_appimage(data: &[u8]) -> bool {
        data.starts_with(b"\x7fELF") && data.get(8..11) == Some(b"AI\x02".as_slice())
    }

    /// All zstd frames in `data`, in order. The magic number can also turn up by chance: only
    /// what unpacks is a frame.
    fn frames(data: &[u8]) -> Vec<Frame> {
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(next) = data[at..].windows(4).position(|w| w == FRAME_MAGIC) {
            at += next;
            let frame = zstd_safe::find_frame_compressed_size(&data[at..])
                .ok()
                .and_then(|len| {
                    let raw = bulk::decompress(&data[at..at + len], MAX_FRAME).ok()?;
                    Some(Frame { at, len, raw })
                });
            match frame {
                Some(frame) => {
                    at += frame.len;
                    found.push(frame);
                }
                None => at += 1,
            }
        }
        found
    }

    /// Append an operation, joining it with the one before where possible.
    fn push_op(ops: &mut Vec<Op>, op: Op) {
        match (ops.last_mut(), op) {
            (_, Op::Bytes(0)) => {}
            (Some(Op::Bytes(len)), Op::Bytes(more)) => *len += more,
            (Some(Op::Copy(at, len)), Op::Copy(next, more)) if *at + *len == next => *len += more,
            _ => ops.push(op),
        }
    }

    /// Map `items` on a few threads, keeping their order.
    fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
        std::thread::scope(|scope| {
            // Deal the items out like cards, because hard blocks are often neighbours.
            let mut hands: Vec<Vec<(&T, &mut Option<R>)>> =
                (0..threads).map(|_| Vec::new()).collect();
            for (i, pair) in items.iter().zip(&mut results).enumerate() {
                hands[i % threads].push(pair);
            }
            for hand in hands {
                let f = &f;
                scope.spawn(move || {
                    for (item, result) in hand {
                        *result = Some(f(item));
                    }
                });
            }
        });
        // The scope has joined every thread, and passes on their panics.
        results.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_FILE_BYTES;

    #[test]
    fn target_len_rejects_overflow_and_oversized_frames() {
        let overflow = Layout {
            zstd: String::new(),
            level: 3,
            source: Vec::new(),
            target: vec![Op::Bytes(u64::MAX), Op::Bytes(1)],
        };
        assert!(overflow.target_len().is_err());

        let too_big = Layout {
            zstd: String::new(),
            level: 3,
            source: Vec::new(),
            target: vec![Op::Bytes(MAX_FILE_BYTES + 1)],
        };
        assert!(too_big.target_len().is_err());

        #[cfg(target_os = "linux")]
        {
            let bad_frame = Layout {
                zstd: String::new(),
                level: 3,
                source: Vec::new(),
                target: vec![Op::Frame((MAX_FRAME + 1) as u32)],
            };
            assert!(bad_frame.target_len().is_err());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pack_target_rejects_invalid_zstd_level() {
        for bad_level in [0, -1, 23, 99] {
            let layout = Layout {
                zstd: String::new(),
                level: bad_level,
                source: Vec::new(),
                target: vec![Op::Bytes(4)],
            };
            let mut out = Vec::new();
            assert!(
                layout.pack_target(&[], b"abcd", &mut out).is_err(),
                "level {bad_level}"
            );
        }
    }
}
