//! QUIC stream framing, datagram helpers, peer certificate extraction, and endpoint binding.

use std::net::SocketAddr;

use bytes::{Bytes, BytesMut};
use mumina_crypto::cert_fingerprint_sha256;
use mumina_protocol::{
    MAX_FRAME_BYTES, ProtocolError, SessionId, StreamKind, VIDEO_FRAME_HEADER_LEN,
    VOICE_BIND_PAYLOAD_LEN, VideoFrame, VideoFrameHeader, VoiceDatagram, decode_cbor_payload,
    encode_cbor_frame,
};
use rustls::pki_types::CertificateDer;
use serde::{Serialize, de::DeserializeOwned};
use zeroize::Zeroize;

use crate::NetError;

const CBOR_INITIAL_CAP: usize = 16 * 1024;
const VIDEO_INITIAL_CAP: usize = 64 * 1024;

/// Extract the SHA-256 fingerprint of the peer's leaf X.509 certificate from a `quinn::Connection`.
pub fn peer_cert_fingerprint(conn: &quinn::Connection) -> Result<[u8; 32], NetError> {
    let identity = conn.peer_identity().ok_or(NetError::MissingPeerCert)?;
    let certs = identity
        .downcast::<Vec<CertificateDer<'static>>>()
        .map_err(|_| NetError::MissingPeerCert)?;
    let leaf = certs.first().ok_or(NetError::MissingPeerCert)?;
    Ok(cert_fingerprint_sha256(leaf.as_ref()))
}

/// Write the 1-byte `StreamKind` tag at the start of a QUIC stream.
pub async fn write_stream_kind(
    send: &mut quinn::SendStream,
    kind: StreamKind,
) -> Result<(), NetError> {
    send.write_all(&[kind.as_u8()]).await?;
    Ok(())
}

/// Read and validate the 1-byte `StreamKind` tag at the start of a QUIC stream.
pub async fn read_stream_kind(recv: &mut quinn::RecvStream) -> Result<StreamKind, NetError> {
    let mut byte = [0u8; 1];
    recv.read_exact(&mut byte).await?;
    Ok(StreamKind::try_from(byte[0])?)
}

/// Serialize and write a length-prefixed CBOR frame onto a QUIC stream.
pub async fn write_cbor_frame<T: Serialize>(
    send: &mut quinn::SendStream,
    value: &T,
) -> Result<(), NetError> {
    let frame = encode_cbor_frame(value)?;
    send.write_all(&frame).await?;
    Ok(())
}

/// Read and deserialize a length-prefixed CBOR frame from a QUIC stream.
/// Returns `Ok(None)` on a clean EOF at a frame boundary.
pub async fn read_cbor_frame<T: DeserializeOwned>(
    recv: &mut quinn::RecvStream,
) -> Result<Option<T>, NetError> {
    read_cbor_frame_within(recv, MAX_FRAME_BYTES).await
}

/// [`read_cbor_frame`] for a message that is never longer than `max_len`. A larger claim is
/// refused before anything is allocated for it.
pub async fn read_cbor_frame_within<T: DeserializeOwned>(
    recv: &mut quinn::RecvStream,
    max_len: usize,
) -> Result<Option<T>, NetError> {
    let mut len_buf = [0u8; 4];
    match recv.read_exact(&mut len_buf).await {
        Ok(()) => {}
        Err(quinn::ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(e) => return Err(NetError::ReadExact(e)),
    }

    let len = u32::from_be_bytes(len_buf) as usize;
    if len > max_len.min(MAX_FRAME_BYTES) {
        return Err(NetError::Protocol(ProtocolError::FrameTooLarge {
            size: len,
        }));
    }

    let mut payload = Vec::with_capacity(len.min(CBOR_INITIAL_CAP));
    drain_payload(recv, len, |piece| {
        payload.extend_from_slice(piece);
    })
    .await?;
    let value = decode_cbor_payload(&payload)?;
    Ok(Some(value))
}

/// Write a `StreamKind::VoiceBind` binding request (`session_id` + 16-byte token).
pub async fn write_voice_bind(
    send: &mut quinn::SendStream,
    session_id: SessionId,
    token: &[u8; 16],
) -> Result<(), NetError> {
    let mut buf = [0u8; 1 + VOICE_BIND_PAYLOAD_LEN];
    buf[0] = StreamKind::VoiceBind.as_u8();
    buf[1..3].copy_from_slice(&session_id.to_be_bytes());
    buf[3..19].copy_from_slice(token);
    send.write_all(&buf).await?;
    Ok(())
}

/// Read the body of a `StreamKind::VoiceBind` stream (after `StreamKind` has already been read).
pub async fn read_voice_bind(
    recv: &mut quinn::RecvStream,
) -> Result<(SessionId, [u8; 16]), NetError> {
    let mut buf = [0u8; VOICE_BIND_PAYLOAD_LEN];
    recv.read_exact(&mut buf).await?;
    let session_id = u16::from_be_bytes([buf[0], buf[1]]);
    let mut token = [0u8; 16];
    token.copy_from_slice(&buf[2..18]);
    buf.zeroize();
    Ok((session_id, token))
}

/// Encode and send a `VoiceDatagram` over QUIC unreliable datagrams.
pub fn send_voice_datagram(
    conn: &quinn::Connection,
    datagram: &VoiceDatagram,
) -> Result<(), NetError> {
    conn.send_datagram(datagram.encode())?;
    Ok(())
}

/// Receive and decode a `VoiceDatagram` from QUIC unreliable datagrams.
pub async fn recv_voice_datagram(conn: &quinn::Connection) -> Result<VoiceDatagram, NetError> {
    let raw = conn.read_datagram().await?;
    Ok(VoiceDatagram::decode(raw)?)
}

/// Encode and write a binary `VideoFrame` onto a `VideoTrack` or `ShareAudio` QUIC stream.
pub async fn write_video_frame(
    send: &mut quinn::SendStream,
    frame: &VideoFrame,
) -> Result<(), NetError> {
    let encoded = frame.encode()?;
    send.write_all(&encoded).await?;
    Ok(())
}

/// Read and decode a binary `VideoFrame` from a `VideoTrack` or `ShareAudio` QUIC stream.
/// Returns `Ok(None)` on a clean EOF at a frame boundary.
pub async fn read_video_frame(
    recv: &mut quinn::RecvStream,
) -> Result<Option<VideoFrame>, NetError> {
    let Some(header) = read_video_header(recv).await? else {
        return Ok(None);
    };
    let len = header.payload_len as usize;
    let mut payload = Vec::with_capacity(len.min(VIDEO_INITIAL_CAP));
    drain_payload(recv, len, |piece| {
        payload.extend_from_slice(piece);
    })
    .await?;

    Ok(Some(VideoFrame::from_parts(header, Bytes::from(payload))))
}

/// Read only the header of the next `VideoFrame`, to judge it before taking its payload with
/// [`read_video_payload`] or throwing it away with [`skip_video_payload`].
pub async fn read_video_header(
    recv: &mut quinn::RecvStream,
) -> Result<Option<VideoFrameHeader>, NetError> {
    let mut raw = [0u8; VIDEO_FRAME_HEADER_LEN];
    match recv.read_exact(&mut raw).await {
        Ok(()) => Ok(Some(VideoFrameHeader::decode(&raw)?)),
        Err(quinn::ReadExactError::FinishedEarly(0)) => Ok(None),
        Err(e) => Err(NetError::ReadExact(e)),
    }
}

/// Read the payload behind `header` and return the whole frame, encoded with `header` as it is
/// now. `arrived` hears of every piece as it comes in.
pub async fn read_video_payload(
    recv: &mut quinn::RecvStream,
    header: &VideoFrameHeader,
    mut arrived: impl FnMut(usize),
) -> Result<Bytes, NetError> {
    let len = header.payload_len as usize;
    let mut frame = BytesMut::with_capacity(
        VIDEO_FRAME_HEADER_LEN
            .saturating_add(len)
            .min(VIDEO_INITIAL_CAP),
    );
    frame.extend_from_slice(&header.encode());
    drain_payload(recv, len, |piece| {
        frame.extend_from_slice(piece);
        arrived(piece.len());
    })
    .await?;
    Ok(frame.freeze())
}

/// Throw away the payload behind `header` as it arrives. `arrived` hears of every piece.
pub async fn skip_video_payload(
    recv: &mut quinn::RecvStream,
    header: &VideoFrameHeader,
    mut arrived: impl FnMut(usize),
) -> Result<(), NetError> {
    drain_payload(recv, header.payload_len as usize, |piece| {
        arrived(piece.len())
    })
    .await
}

async fn drain_payload(
    recv: &mut quinn::RecvStream,
    len: usize,
    mut take: impl FnMut(&[u8]),
) -> Result<(), NetError> {
    let mut left = len;
    while left > 0 {
        match recv.read_chunk(left, true).await {
            Ok(Some(chunk)) => {
                take(&chunk.bytes);
                left -= chunk.bytes.len();
            }
            Ok(None) => return Err(quinn::ReadExactError::FinishedEarly(len - left).into()),
            Err(e) => return Err(quinn::ReadExactError::ReadError(e).into()),
        }
    }
    Ok(())
}

/// Bind a QUIC server endpoint on `addr` with the provided `ServerConfig`.
pub fn bind_server_endpoint(
    addr: SocketAddr,
    server_config: quinn::ServerConfig,
) -> Result<quinn::Endpoint, NetError> {
    Ok(quinn::Endpoint::server(server_config, addr)?)
}

/// Bind a QUIC client endpoint matching the IP family of `remote_addr` (`0.0.0.0:0` or `[::]:0`).
pub fn bind_client_endpoint_for(
    remote_addr: SocketAddr,
    client_config: quinn::ClientConfig,
) -> Result<quinn::Endpoint, NetError> {
    let bind_addr: SocketAddr = if remote_addr.is_ipv4() {
        SocketAddr::from(([0, 0, 0, 0], 0))
    } else {
        SocketAddr::from(([0u16; 8], 0))
    };
    let mut endpoint = quinn::Endpoint::client(bind_addr)?;
    endpoint.set_default_client_config(client_config);
    Ok(endpoint)
}
