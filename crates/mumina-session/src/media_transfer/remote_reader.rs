//! Seekable, bounded-RAM streaming reader over chunked media downloads.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    ChunkedDownloadRequest, ChunkedDownloadResponse, DEFAULT_TRANSFER_CHUNK_BYTES,
    DownloadChunkHeader, StreamKind,
};
use sha2::{Digest, Sha256};

use super::download::read_exact_from_recv;
use super::{STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS};
use crate::ClientError;

/// Outcome of probing a remote file for chunked streaming playback.
pub struct RemoteReaderInit {
    pub reader: RemoteMediaReader,
    pub size: u64,
    pub cancel: Arc<AtomicBool>,
}

/// Seekable `Read + Seek` stream backed by `StreamKind::MediaDownloadChunked` with an LRU block
/// cache (~16 MiB max RAM) so 5 GiB+ videos start playing and seeking instantaneously.
pub struct RemoteMediaReader {
    rt: tokio::runtime::Handle,
    conn: quinn::Connection,
    media_id: String,
    total_len: u64,
    pos: u64,
    cancel: Arc<AtomicBool>,
    stream: Option<(quinn::SendStream, quinn::RecvStream)>,
    /// LRU cache of `(block_index, plaintext_bytes)` ordered oldest -> newest.
    cache: VecDeque<(u64, Vec<u8>)>,
}

impl RemoteMediaReader {
    /// Open a streaming reader and fetch the first block to verify the first range and file size.
    pub(crate) async fn open(
        conn: quinn::Connection,
        media_id: String,
    ) -> Result<RemoteReaderInit, ClientError> {
        match Self::probe(conn.clone(), media_id.clone()).await {
            Err(ClientError::ChannelClosed | ClientError::Net(_))
                if conn.close_reason().is_none() =>
            {
                Self::probe(conn, media_id).await
            }
            result => result,
        }
    }
    async fn probe(
        conn: quinn::Connection,
        media_id: String,
    ) -> Result<RemoteReaderInit, ClientError> {
        let rt = tokio::runtime::Handle::current();
        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
        write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
        write_cbor_frame(
            &mut send,
            &ChunkedDownloadRequest {
                media_id: media_id.clone(),
                offset: 0,
                max_len: Some(STREAM_BLOCK_BYTES as u64),
                chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
            },
        )
        .await?;

        let resp = read_cbor_frame::<ChunkedDownloadResponse>(&mut recv)
            .await?
            .ok_or(ClientError::ChannelClosed)?;

        let (total_len, length) = match resp {
            ChunkedDownloadResponse::Ok {
                meta,
                offset,
                length,
                ..
            } => {
                if offset != 0
                    || length != meta.byte_len.min(STREAM_BLOCK_BYTES as u64)
                    || meta.media_id != media_id
                {
                    return Err(ClientError::MediaError(
                        "Invalid initial media range".into(),
                    ));
                }
                (meta.byte_len, length)
            }
            ChunkedDownloadResponse::Err { reason } => {
                return Err(ClientError::MediaError(reason));
            }
        };

        let first_block = read_range_chunks(&mut recv, 0, length).await?;
        let mut cache = VecDeque::with_capacity(STREAM_CACHE_BLOCKS);
        if !first_block.is_empty() {
            cache.push_back((0, first_block));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let reader = Self {
            rt,
            conn,
            media_id,
            total_len,
            pos: 0,
            cancel: Arc::clone(&cancel),
            stream: Some((send, recv)),
            cache,
        };
        Ok(RemoteReaderInit {
            reader,
            size: total_len,
            cancel,
        })
    }

    fn cache_get(&mut self, block_idx: u64) -> Option<&[u8]> {
        let pos = self.cache.iter().position(|(idx, _)| *idx == block_idx)?;
        if pos + 1 < self.cache.len()
            && let Some(entry) = self.cache.remove(pos)
        {
            self.cache.push_back(entry);
        }
        self.cache.back().map(|(_, data)| data.as_slice())
    }

    fn cache_put(&mut self, block_idx: u64, data: Vec<u8>) {
        if let Some(pos) = self.cache.iter().position(|(idx, _)| *idx == block_idx) {
            self.cache.remove(pos);
        }
        if self.cache.len() >= STREAM_CACHE_BLOCKS {
            self.cache.pop_front();
        }
        self.cache.push_back((block_idx, data));
    }

    fn ensure_block(&mut self, block_idx: u64) -> io::Result<()> {
        if self.cache_get(block_idx).is_some() {
            return Ok(());
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "media player closed",
            ));
        }

        let block_offset = block_idx * STREAM_BLOCK_BYTES as u64;
        if block_offset >= self.total_len {
            return Ok(());
        }

        // Fetch up to 2 blocks (1 MiB) at once when reading forward to keep QUIC round-trips low.
        let fetch_len = (self.total_len - block_offset).min((STREAM_BLOCK_BYTES * 2) as u64);

        let bytes = self.fetch_range_blocking(block_offset, fetch_len)?;
        for (i, slice) in bytes.chunks(STREAM_BLOCK_BYTES).enumerate() {
            self.cache_put(block_idx + i as u64, slice.to_vec());
        }
        Ok(())
    }

    fn fetch_range_blocking(&mut self, offset: u64, len: u64) -> io::Result<Vec<u8>> {
        let rt = self.rt.clone();
        let conn = self.conn.clone();
        let media_id = self.media_id.clone();
        let cancel = Arc::clone(&self.cancel);
        let mut stream = self.stream.take();

        let (result, next_stream) = rt.block_on(async move {
            for attempt in 0..2 {
                if cancel.load(Ordering::Relaxed) {
                    return (
                        Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "media player closed",
                        )),
                        None,
                    );
                }

                let (mut send, mut recv) = match stream.take() {
                    Some(pair) => pair,
                    None => match open_chunked_download_stream(&conn).await {
                        Ok(pair) => pair,
                        Err(err) => {
                            if attempt == 1 {
                                return (Err(io::Error::other(err.to_string())), None);
                            }
                            continue;
                        }
                    },
                };

                let req = ChunkedDownloadRequest {
                    media_id: media_id.clone(),
                    offset,
                    max_len: Some(len),
                    chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
                };
                if write_cbor_frame(&mut send, &req).await.is_err() {
                    if attempt == 1 {
                        return (
                            Err(io::Error::new(
                                io::ErrorKind::BrokenPipe,
                                "failed to send chunk request",
                            )),
                            None,
                        );
                    }
                    continue;
                }

                match read_cbor_frame::<ChunkedDownloadResponse>(&mut recv).await {
                    Ok(Some(ChunkedDownloadResponse::Ok {
                        offset: resp_off,
                        length,
                        ..
                    })) if resp_off == offset => {
                        match read_range_chunks(&mut recv, offset, length).await {
                            Ok(bytes) => return (Ok(bytes), Some((send, recv))),
                            Err(err) => {
                                if attempt == 1 {
                                    return (Err(io::Error::other(err.to_string())), None);
                                }
                            }
                        }
                    }
                    Ok(Some(ChunkedDownloadResponse::Err { reason })) => {
                        return (Err(io::Error::other(reason)), Some((send, recv)));
                    }
                    _ => {
                        if attempt == 1 {
                            return (
                                Err(io::Error::new(
                                    io::ErrorKind::UnexpectedEof,
                                    "chunked stream closed",
                                )),
                                None,
                            );
                        }
                    }
                }
            }
            (Err(io::Error::other("chunked read failed")), None)
        });

        self.stream = next_stream;
        result
    }
}

impl Read for RemoteMediaReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "media player closed",
            ));
        }
        if buf.is_empty() || self.pos >= self.total_len {
            return Ok(0);
        }
        let block_idx = self.pos / STREAM_BLOCK_BYTES as u64;
        let in_block = usize::try_from(self.pos % STREAM_BLOCK_BYTES as u64).unwrap_or(0);
        self.ensure_block(block_idx)?;
        let Some(block) = self.cache_get(block_idx) else {
            return Ok(0);
        };
        if in_block >= block.len() {
            return Ok(0);
        }
        let n = (block.len() - in_block).min(buf.len());
        buf[..n].copy_from_slice(&block[in_block..in_block + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for RemoteMediaReader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::Current(delta) => i128::from(self.pos) + i128::from(delta),
            SeekFrom::End(delta) => i128::from(self.total_len) + i128::from(delta),
        };
        if next < 0 || next > i128::from(self.total_len) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek out of bounds",
            ));
        }
        self.pos = u64::try_from(next).unwrap_or(0);
        Ok(self.pos)
    }
}

async fn open_chunked_download_stream(
    conn: &quinn::Connection,
) -> Result<(quinn::SendStream, quinn::RecvStream), ClientError> {
    let (mut send, recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
    write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
    Ok((send, recv))
}

async fn read_range_chunks(
    recv: &mut quinn::RecvStream,
    start_offset: u64,
    length: u64,
) -> Result<Vec<u8>, ClientError> {
    let mut out = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    let mut expected_offset = start_offset;
    let end_offset = start_offset + length;
    while expected_offset < end_offset {
        let header = read_cbor_frame::<DownloadChunkHeader>(recv)
            .await?
            .ok_or(ClientError::ChannelClosed)?;
        if header.offset != expected_offset
            || header.len == 0
            || expected_offset.saturating_add(u64::from(header.len)) > end_offset
        {
            return Err(ClientError::MediaError(
                "invalid chunk header in range download".into(),
            ));
        }
        let mut buf = vec![0u8; header.len as usize];
        read_exact_from_recv(recv, &mut buf).await?;
        let actual_sha: [u8; 32] = Sha256::digest(&buf).into();
        if actual_sha != header.chunk_sha256 {
            return Err(ClientError::MediaError(
                "range chunk SHA-256 verification failed".into(),
            ));
        }
        out.extend_from_slice(&buf);
        expected_offset += u64::from(header.len);
    }
    Ok(out)
}
