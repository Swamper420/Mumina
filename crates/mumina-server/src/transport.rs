//! Transport-agnostic connection and stream wrappers shared by native QUIC and the optional
//! WebTransport / WebSocket gateway (`feature = "web"`).
//!
//! Invariant: strictly audio-blind — datagrams and streams are forwarded without decoding.

use std::net::IpAddr;
use std::time::Duration;

use bytes::Bytes;
use mumina_net::{
    STREAM_PRIORITY_SHARE_AUDIO, STREAM_PRIORITY_VIDEO, quinn, read_cbor_frame, read_stream_kind,
    write_cbor_frame, write_stream_kind,
};
#[cfg(feature = "web")]
use mumina_protocol::{MAX_FRAME_BYTES, decode_cbor_payload};
use mumina_protocol::{ProtocolError, StreamKind, UPLOAD_CANCELLED, encode_cbor_frame};
use serde::{Serialize, de::DeserializeOwned};
#[cfg(feature = "web")]
use tokio::io::AsyncReadExt;
use tokio::io::{AsyncWrite, AsyncWriteExt};
#[cfg(feature = "web")]
use tokio::sync::mpsc;

use crate::video_relay::VIDEO_STREAM_RESTART_CODE;

/// How long a peer may take no bytes at all before its connection is given up.
const WRITE_STALL: Duration = Duration::from_secs(15);
/// The longest one frame may take, so that a peer trickling bytes cannot hold a writer. The
/// largest frame (1 MiB) needs about 9 KB/s.
const FRAME_LIMIT: Duration = Duration::from_secs(120);

/// Write `frame` in pieces, each within `stall` and all of them within `total`.
async fn write_paced<W: AsyncWrite + Unpin>(
    out: &mut W,
    frame: &[u8],
    stall: Duration,
    total: Duration,
) -> std::io::Result<()> {
    let write = async {
        for piece in frame.chunks(16 * 1024) {
            tokio::time::timeout(stall, out.write_all(piece)).await??;
        }
        Ok::<(), std::io::Error>(())
    };
    tokio::time::timeout(total, write).await?
}

/// Whole frames of a `VideoTrack` or `ShareAudio` stream for a web client. The channel is short, so
/// that a slow client backs up into the queues of the relay, where stale frames are dropped.
#[cfg(feature = "web")]
pub struct WebMedia {
    pub kind: StreamKind,
    pub frames: mpsc::Receiver<Bytes>,
}

/// Handle for a web-gateway peer (WebSocket or WebTransport).
#[cfg(feature = "web")]
#[derive(Clone)]
pub struct WebPeerConn {
    remote_ip: IpAddr,
    remote_display: String,
    /// Outbound voice datagram queue (bounded to ~80 ms; drops stale frames on backpressure).
    voice_tx: mpsc::Sender<Bytes>,
    /// Hands the gateway a new server->watcher stream of screen-share frames.
    media_open_tx: mpsc::Sender<WebMedia>,
    /// Signals connection close with a human-readable reason.
    close_tx: mpsc::Sender<String>,
}

#[cfg(feature = "web")]
impl WebPeerConn {
    #[must_use]
    pub fn new(
        remote_ip: IpAddr,
        remote_display: String,
        voice_tx: mpsc::Sender<Bytes>,
        media_open_tx: mpsc::Sender<WebMedia>,
        close_tx: mpsc::Sender<String>,
    ) -> Self {
        Self {
            remote_ip,
            remote_display,
            voice_tx,
            media_open_tx,
            close_tx,
        }
    }
}

/// A connected client transport: native QUIC or (with `feature = "web"`) the web gateway.
#[derive(Clone)]
pub enum PeerConn {
    Quic(quinn::Connection),
    #[cfg(feature = "web")]
    Web(WebPeerConn),
}

impl PeerConn {
    #[must_use]
    pub fn remote_ip(&self) -> IpAddr {
        match self {
            Self::Quic(conn) => conn.remote_address().ip(),
            #[cfg(feature = "web")]
            Self::Web(web) => web.remote_ip,
        }
    }

    #[must_use]
    pub fn remote_addr_display(&self) -> String {
        match self {
            Self::Quic(conn) => conn.remote_address().to_string(),
            #[cfg(feature = "web")]
            Self::Web(web) => web.remote_display.clone(),
        }
    }

    /// Forward an already-encoded `VoiceDatagram` without blocking.
    /// Drops the packet if the peer's send buffer / queue is full.
    pub fn send_datagram(&self, encoded: Bytes) -> Result<(), String> {
        match self {
            Self::Quic(conn) => conn.send_datagram(encoded).map_err(|e| e.to_string()),
            #[cfg(feature = "web")]
            Self::Web(web) => web.voice_tx.try_send(encoded).map_err(|e| e.to_string()),
        }
    }

    /// Close the connection with a short reason string.
    pub fn close(&self, reason: &[u8]) {
        match self {
            Self::Quic(conn) => conn.close(0u32.into(), reason),
            #[cfg(feature = "web")]
            Self::Web(web) => {
                let text = String::from_utf8_lossy(reason).into_owned();
                let _ = web.close_tx.try_send(text);
            }
        }
    }

    /// Wait briefly for a graceful close (used after `AuthErr`).
    pub async fn wait_closed(&self, timeout: Duration) {
        match self {
            Self::Quic(conn) => {
                let _ = tokio::time::timeout(timeout, conn.closed()).await;
            }
            #[cfg(feature = "web")]
            Self::Web(_) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }

    /// Open a server->watcher stream for the pictures or the sound of a screen share.
    pub async fn open_media_sink(&self, kind: StreamKind) -> Option<MediaSink> {
        match self {
            Self::Quic(conn) => {
                let mut send = conn.open_uni().await.ok()?;
                let _ = send.set_priority(media_priority(kind));
                write_stream_kind(&mut send, kind).await.ok()?;
                Some(MediaSink::Quic(send))
            }
            #[cfg(feature = "web")]
            Self::Web(web) => {
                let (tx, frames) = mpsc::channel(1);
                let media = WebMedia { kind, frames };
                web.media_open_tx.send(media).await.ok()?;
                Some(MediaSink::Web(tx))
            }
        }
    }
}

/// Sound goes ahead of pictures.
pub(crate) const fn media_priority(kind: StreamKind) -> i32 {
    match kind {
        StreamKind::ShareAudio => STREAM_PRIORITY_SHARE_AUDIO,
        _ => STREAM_PRIORITY_VIDEO,
    }
}

/// Server -> watcher writer of screen-share frames.
pub enum MediaSink {
    Quic(quinn::SendStream),
    #[cfg(feature = "web")]
    Web(mpsc::Sender<Bytes>),
}

impl MediaSink {
    pub async fn send_frame(&mut self, encoded: Bytes) -> bool {
        match self {
            Self::Quic(send) => send.write_all(&encoded).await.is_ok(),
            #[cfg(feature = "web")]
            Self::Web(tx) => tx.send(encoded).await.is_ok(),
        }
    }

    /// End the stream and throw away what has not arrived yet.
    pub fn abandon(self) {
        match self {
            Self::Quic(mut send) => {
                let _ = send.reset(quinn::VarInt::from_u32(VIDEO_STREAM_RESTART_CODE));
            }
            // The gateway sees the end of the channel.
            #[cfg(feature = "web")]
            Self::Web(_) => {}
        }
    }
}

/// Write half of a logical bidirectional stream (`Control`, `Chat`, `Files`, `BotPanel`, media).
pub enum PeerSend {
    Quic(quinn::SendStream),
    #[cfg(feature = "web")]
    Duplex(tokio::io::WriteHalf<tokio::io::DuplexStream>),
}

impl PeerSend {
    pub fn set_priority(&self, priority: i32) {
        match self {
            Self::Quic(send) => {
                let _ = send.set_priority(priority);
            }
            #[cfg(feature = "web")]
            Self::Duplex(_) => {}
        }
    }

    pub fn into_quic(self) -> Option<quinn::SendStream> {
        match self {
            Self::Quic(s) => Some(s),
            #[cfg(feature = "web")]
            Self::Duplex(_) => None,
        }
    }

    pub async fn write_all(&mut self, buf: &[u8]) -> Result<(), std::io::Error> {
        match self {
            Self::Quic(send) => send
                .write_all(buf)
                .await
                .map_err(|e| std::io::Error::other(e.to_string())),
            #[cfg(feature = "web")]
            Self::Duplex(w) => w.write_all(buf).await,
        }
    }

    pub async fn write_cbor_frame<T: Serialize>(&mut self, value: &T) -> Result<(), String> {
        match self {
            Self::Quic(send) => write_cbor_frame(send, value)
                .await
                .map_err(|e| e.to_string()),
            #[cfg(feature = "web")]
            Self::Duplex(w) => {
                let frame = encode_cbor_frame(value).map_err(|e| e.to_string())?;
                w.write_all(&frame).await.map_err(|e| e.to_string())
            }
        }
    }

    /// Write one frame from a session's writer task. Fails when the peer stops taking bytes, so
    /// the caller can close the connection.
    pub async fn write_frame_or_stall<T: Serialize>(&mut self, value: &T) -> Result<(), String> {
        let frame = encode_cbor_frame(value).map_err(|e| e.to_string())?;
        match self {
            Self::Quic(send) => write_paced(send, &frame, WRITE_STALL, FRAME_LIMIT).await,
            #[cfg(feature = "web")]
            Self::Duplex(w) => write_paced(w, &frame, WRITE_STALL, FRAME_LIMIT).await,
        }
        .map_err(|e| e.to_string())
    }

    pub async fn finish(&mut self) {
        match self {
            Self::Quic(send) => {
                let _ = send.finish();
            }
            #[cfg(feature = "web")]
            Self::Duplex(w) => {
                let _ = w.shutdown().await;
            }
        }
    }

    pub fn reset(&mut self, code: u32) {
        match self {
            Self::Quic(send) => {
                let _ = send.reset(code.into());
            }
            #[cfg(feature = "web")]
            Self::Duplex(_) => {}
        }
    }

    pub async fn wait_stopped(&mut self, timeout: Duration) {
        match self {
            Self::Quic(send) => {
                let _ = tokio::time::timeout(timeout, send.stopped()).await;
            }
            #[cfg(feature = "web")]
            Self::Duplex(_) => {}
        }
    }
}

/// Error returned when reading from a [`PeerRecv`] stream.
#[derive(Debug)]
pub enum StreamReadError {
    UploadCancelled,
    Protocol(ProtocolError),
    Other(String),
}

impl std::fmt::Display for StreamReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UploadCancelled => f.write_str("upload cancelled"),
            Self::Protocol(e) => write!(f, "{e}"),
            Self::Other(s) => f.write_str(s),
        }
    }
}

/// Read half of a logical bidirectional stream.
pub enum PeerRecv {
    Quic(quinn::RecvStream),
    #[cfg(feature = "web")]
    Duplex(tokio::io::ReadHalf<tokio::io::DuplexStream>),
}

impl PeerRecv {
    pub fn into_quic(self) -> Option<quinn::RecvStream> {
        match self {
            Self::Quic(r) => Some(r),
            #[cfg(feature = "web")]
            Self::Duplex(_) => None,
        }
    }

    #[allow(dead_code)]
    pub async fn read_stream_kind(&mut self) -> Result<StreamKind, StreamReadError> {
        match self {
            Self::Quic(recv) => read_stream_kind(recv)
                .await
                .map_err(|e| StreamReadError::Other(e.to_string())),
            #[cfg(feature = "web")]
            Self::Duplex(r) => {
                let mut byte = [0u8; 1];
                r.read_exact(&mut byte)
                    .await
                    .map_err(|e| StreamReadError::Other(e.to_string()))?;
                StreamKind::try_from(byte[0]).map_err(StreamReadError::Protocol)
            }
        }
    }

    pub async fn read_cbor_frame<T: DeserializeOwned>(
        &mut self,
    ) -> Result<Option<T>, StreamReadError> {
        match self {
            Self::Quic(recv) => match read_cbor_frame(recv).await {
                Ok(v) => Ok(v),
                Err(mumina_net::NetError::ReadExact(quinn::ReadExactError::ReadError(
                    quinn::ReadError::Reset(code),
                ))) if code == UPLOAD_CANCELLED.into() => Err(StreamReadError::UploadCancelled),
                Err(mumina_net::NetError::Protocol(p)) => Err(StreamReadError::Protocol(p)),
                Err(e) => Err(StreamReadError::Other(e.to_string())),
            },
            #[cfg(feature = "web")]
            Self::Duplex(r) => read_cbor_from_async(r).await,
        }
    }

    pub async fn read_exact_chunk(
        &mut self,
        target_len: usize,
    ) -> Result<Option<Vec<u8>>, StreamReadError> {
        match self {
            Self::Quic(recv) => {
                let mut buf = vec![0u8; target_len];
                let mut filled = 0;
                while filled < target_len {
                    match recv.read(&mut buf[filled..]).await {
                        Ok(Some(n)) => filled += n,
                        Ok(None) => return Ok(None),
                        Err(quinn::ReadError::Reset(code)) if code == UPLOAD_CANCELLED.into() => {
                            return Err(StreamReadError::UploadCancelled);
                        }
                        Err(e) => return Err(StreamReadError::Other(e.to_string())),
                    }
                }
                Ok(Some(buf))
            }
            #[cfg(feature = "web")]
            Self::Duplex(r) => {
                let mut buf = vec![0u8; target_len];
                let mut filled = 0;
                while filled < target_len {
                    match r.read(&mut buf[filled..]).await {
                        Ok(0) => return Ok(None),
                        Ok(n) => filled += n,
                        Err(e) => return Err(StreamReadError::Other(e.to_string())),
                    }
                }
                Ok(Some(buf))
            }
        }
    }
}

#[cfg(feature = "web")]
async fn read_cbor_from_async<R: AsyncReadExt + Unpin, T: DeserializeOwned>(
    r: &mut R,
) -> Result<Option<T>, StreamReadError> {
    let mut len_buf = [0u8; 4];
    let mut filled = 0;
    while filled < 4 {
        match r.read(&mut len_buf[filled..]).await {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => {
                return Err(StreamReadError::Other(
                    "unexpected EOF in frame length".into(),
                ));
            }
            Ok(n) => filled += n,
            Err(e) => return Err(StreamReadError::Other(e.to_string())),
        }
    }
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(StreamReadError::Protocol(ProtocolError::FrameTooLarge {
            size: len,
        }));
    }
    let mut payload = vec![0u8; len];
    r.read_exact(&mut payload)
        .await
        .map_err(|e| StreamReadError::Other(e.to_string()))?;
    let value = decode_cbor_payload(&payload).map_err(StreamReadError::Protocol)?;
    Ok(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(30);

    /// Reads `step` bytes every `pause` until the writer is gone. Returns how many arrived.
    async fn read_slowly(mut from: tokio::io::DuplexStream, step: usize, pause: Duration) -> usize {
        let mut buf = vec![0u8; step];
        let mut read = 0;
        loop {
            tokio::time::sleep(pause).await;
            match tokio::io::AsyncReadExt::read(&mut from, &mut buf).await {
                Ok(0) | Err(_) => return read,
                Ok(n) => read += n,
            }
        }
    }

    #[tokio::test]
    async fn a_slow_reader_gets_the_whole_frame_and_a_stalled_one_is_given_up() {
        let frame = vec![7u8; 128 * 1024];
        // Longer than the stall limit in total, but always moving.
        let (mut near, far) = tokio::io::duplex(16 * 1024);
        let reader = tokio::spawn(read_slowly(far, 16 * 1024, Duration::from_millis(100)));
        write_paced(&mut near, &frame, Duration::from_millis(600), LONG)
            .await
            .expect("a slow peer keeps its connection");
        drop(near);
        assert_eq!(reader.await.unwrap(), frame.len());

        let (mut near, _far) = tokio::io::duplex(16 * 1024);
        let stalled = write_paced(&mut near, &frame, Duration::from_millis(50), LONG).await;
        assert_eq!(stalled.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
    }

    #[tokio::test]
    async fn trickled_bytes_do_not_hold_a_writer_forever() {
        let (mut near, far) = tokio::io::duplex(1024);
        let reader = tokio::spawn(read_slowly(far, 1, Duration::from_millis(5)));
        let limit = Duration::from_millis(200);
        let result = write_paced(&mut near, &vec![7u8; 128 * 1024], LONG, limit).await;
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
        reader.abort();
    }
}
