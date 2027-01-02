//! QUIC transport helpers, self-signed certificate generation, framing, and TOFU certificate pinning.

pub mod framing;
pub mod probe;

use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::{cert_fingerprint_sha256, format_cert_fingerprint};
use mumina_protocol::{ALPN_PROTOCOL, ProtocolError};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use thiserror::Error;

pub use quinn;

pub use framing::{
    bind_client_endpoint_for, bind_server_endpoint, peer_cert_fingerprint, read_cbor_frame,
    read_cbor_frame_within, read_stream_kind, read_video_frame, read_video_header,
    read_video_payload, read_voice_bind, recv_voice_datagram, send_voice_datagram,
    skip_video_payload, write_cbor_frame, write_stream_kind, write_video_frame, write_voice_bind,
};

pub use probe::{PROBE_ABORT_CODE, ProbeRecordReader, ProbeReplyReader, ProbeWriter, open_probe};

/// QUIC stream priority tiers (higher values are scheduled first when a connection is congested).
pub const STREAM_PRIORITY_CONTROL: i32 = 10;
pub const STREAM_PRIORITY_CHAT: i32 = 0;
/// Sound of a screen share: ahead of its pictures, behind control messages.
pub const STREAM_PRIORITY_SHARE_AUDIO: i32 = 0;
pub const STREAM_PRIORITY_VIDEO: i32 = -1;
pub const STREAM_PRIORITY_BULK: i32 = -10;

/// Default single UDP port used for Mumina QUIC transport.
pub const DEFAULT_PORT: u16 = 7474;

/// Default client QUIC keepalive interval (seconds).
pub const DEFAULT_KEEPALIVE_SECS: u16 = 2;

/// Server-side QUIC keepalive interval (seconds).
pub const SERVER_KEEPALIVE_SECS: u64 = 2;

/// Server-side QUIC max idle timeout (seconds) so force-killed clients that never send
/// `CONNECTION_CLOSE` are evicted promptly instead of lingering for tens of seconds.
pub const SERVER_MAX_IDLE_TIMEOUT_SECS: u64 = 6;

#[derive(Debug, Error)]
pub enum NetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("TLS certificate generation failed: {0}")]
    CertGen(String),
    #[error("TLS configuration error: {0}")]
    TlsConfig(String),
    #[error("QUIC configuration error: {0}")]
    QuicConfig(String),
    #[error("QUIC connect error: {0}")]
    Connect(#[from] quinn::ConnectError),
    #[error("QUIC connection error: {0}")]
    Connection(#[from] quinn::ConnectionError),
    #[error("QUIC stream write error: {0}")]
    Write(#[from] quinn::WriteError),
    #[error("QUIC stream read error: {0}")]
    ReadExact(#[from] quinn::ReadExactError),
    #[error("QUIC datagram send error: {0}")]
    SendDatagram(#[from] quinn::SendDatagramError),
    #[error("peer certificate missing from TLS session")]
    MissingPeerCert,
}

/// Generated self-signed server certificate + private key + SHA-256 TOFU fingerprint.
pub struct GeneratedServerCert {
    pub cert_der: Vec<u8>,
    pub key_pkcs8_der: Vec<u8>,
    pub fingerprint_sha256: [u8; 32],
    pub fingerprint_display: String,
}

impl Drop for GeneratedServerCert {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.key_pkcs8_der.zeroize();
    }
}

/// Generate a self-signed certificate suitable for raw-IP TOFU self-hosting.
pub fn generate_self_signed_cert(
    subject_alt_names: Vec<String>,
) -> Result<GeneratedServerCert, NetError> {
    let cert = rcgen::generate_simple_self_signed(subject_alt_names)
        .map_err(|e| NetError::CertGen(e.to_string()))?;
    let cert_der = cert.cert.der().to_vec();
    let key_pkcs8_der = cert.signing_key.serialize_der();
    let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
    let fingerprint_display = format_cert_fingerprint(&fingerprint_sha256);

    Ok(GeneratedServerCert {
        cert_der,
        key_pkcs8_der,
        fingerprint_sha256,
        fingerprint_display,
    })
}

/// Build a `quinn::ServerConfig` with TLS 1.3, Mumina ALPN, and datagrams enabled.
pub fn build_server_config(
    cert_der: Vec<u8>,
    key_pkcs8_der: Vec<u8>,
) -> Result<quinn::ServerConfig, NetError> {
    let provider = tls_crypto_provider();
    let mut tls_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| NetError::TlsConfig(e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert_der)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pkcs8_der)),
        )
        .map_err(|e| NetError::TlsConfig(e.to_string()))?;
    tls_config.alpn_protocols = vec![ALPN_PROTOCOL.to_vec()];

    let quic_tls =
        QuicServerConfig::try_from(tls_config).map_err(|e| NetError::QuicConfig(e.to_string()))?;
    let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_tls));
    server_config.transport_config(Arc::new(server_transport_config()));
    Ok(server_config)
}

/// Policy callback deciding whether a server's SHA-256 certificate fingerprint is trusted.
pub trait TofuPolicy: Send + Sync + std::fmt::Debug {
    fn verify_fingerprint(&self, fingerprint_sha256: &[u8; 32]) -> bool;
}

/// Strict pinned-fingerprint verifier (rejects any mismatch).
#[derive(Debug)]
pub struct PinnedFingerprintPolicy {
    pub expected_sha256: [u8; 32],
}

impl TofuPolicy for PinnedFingerprintPolicy {
    fn verify_fingerprint(&self, fingerprint_sha256: &[u8; 32]) -> bool {
        self.expected_sha256 == *fingerprint_sha256
    }
}

/// TOFU verifier that records the observed server certificate fingerprint for interactive
/// first-use confirmation or mismatch reporting before any auth credentials are sent.
#[derive(Debug)]
pub struct TofuProbePolicy {
    expected: Option<[u8; 32]>,
    observed: std::sync::Mutex<Option<[u8; 32]>>,
}

impl TofuProbePolicy {
    /// Reject after capturing the server certificate fingerprint (for unpinned first-connect prompt).
    #[must_use]
    pub fn probe() -> Self {
        Self {
            expected: None,
            observed: std::sync::Mutex::new(None),
        }
    }

    /// Verify against an expected pinned fingerprint while recording any observed mismatch.
    #[must_use]
    pub fn pinned(expected: [u8; 32]) -> Self {
        Self {
            expected: Some(expected),
            observed: std::sync::Mutex::new(None),
        }
    }

    #[must_use]
    pub fn observed(&self) -> Option<[u8; 32]> {
        self.observed.lock().ok().and_then(|g| *g)
    }
}

impl TofuPolicy for TofuProbePolicy {
    fn verify_fingerprint(&self, fingerprint_sha256: &[u8; 32]) -> bool {
        if let Ok(mut guard) = self.observed.lock() {
            *guard = Some(*fingerprint_sha256);
        }
        self.expected == Some(*fingerprint_sha256)
    }
}

/// `rustls` verifier implementing Trust-On-First-Use (TOFU) certificate fingerprint pinning.
#[derive(Debug)]
pub struct TofuCertVerifier {
    policy: Arc<dyn TofuPolicy>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl TofuCertVerifier {
    #[must_use]
    pub fn new(policy: Arc<dyn TofuPolicy>) -> Self {
        Self {
            policy,
            provider: tls_crypto_provider(),
        }
    }
}

impl ServerCertVerifier for TofuCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let fp = cert_fingerprint_sha256(end_entity.as_ref());
        if self.policy.verify_fingerprint(&fp) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(format!(
                "TOFU certificate fingerprint mismatch: {}",
                format_cert_fingerprint(&fp)
            )))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Client-side QUIC transport tuning options wired from `ClientSettings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientTransportOptions {
    pub keepalive_secs: u16,
    pub max_datagram_bytes: u16,
}

impl Default for ClientTransportOptions {
    fn default() -> Self {
        Self {
            keepalive_secs: DEFAULT_KEEPALIVE_SECS,
            max_datagram_bytes: 1200,
        }
    }
}

/// Build a `quinn::ClientConfig` enforcing TLS 1.3 + TOFU fingerprint pinning + datagrams.
pub fn build_tofu_client_config(
    policy: Arc<dyn TofuPolicy>,
) -> Result<quinn::ClientConfig, NetError> {
    build_tofu_client_config_with_options(policy, ClientTransportOptions::default())
}

/// Build a `quinn::ClientConfig` with explicit keepalive and datagram MTU options.
pub fn build_tofu_client_config_with_options(
    policy: Arc<dyn TofuPolicy>,
    options: ClientTransportOptions,
) -> Result<quinn::ClientConfig, NetError> {
    build_client_config_with_transport(policy, client_transport_config(options))
}

/// Build a `quinn::ClientConfig` tuned specifically for a dedicated audio-only QUIC connection:
/// BBR congestion control, tight datagram send buffer so stale voice is never queued into
/// bufferbloat, and minimal stream flow-control windows (only carries the 18-byte `VoiceBind`).
pub fn build_voice_client_config_with_options(
    policy: Arc<dyn TofuPolicy>,
    options: ClientTransportOptions,
) -> Result<quinn::ClientConfig, NetError> {
    build_client_config_with_transport(policy, voice_client_transport_config(options))
}

fn build_client_config_with_transport(
    policy: Arc<dyn TofuPolicy>,
    transport: quinn::TransportConfig,
) -> Result<quinn::ClientConfig, NetError> {
    let provider = tls_crypto_provider();
    let mut tls_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| NetError::TlsConfig(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(TofuCertVerifier::new(policy)))
        .with_no_client_auth();
    tls_config.alpn_protocols = vec![ALPN_PROTOCOL.to_vec()];

    let quic_tls =
        QuicClientConfig::try_from(tls_config).map_err(|e| NetError::QuicConfig(e.to_string()))?;
    let mut client_config = quinn::ClientConfig::new(Arc::new(quic_tls));
    client_config.transport_config(Arc::new(transport));
    Ok(client_config)
}

fn tls_crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    // Justification: `ring` builds cleanly on Linux & Windows without requiring NASM/Perl
    // toolchains for `aws-lc-rs`. Revisit if post-quantum TLS key exchange is needed later.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    Arc::new(provider)
}

fn server_transport_config() -> quinn::TransportConfig {
    let mut transport = quinn::TransportConfig::default();
    transport.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    transport.keep_alive_interval(Some(Duration::from_secs(SERVER_KEEPALIVE_SECS)));
    if let Ok(timeout) = Duration::from_secs(SERVER_MAX_IDLE_TIMEOUT_SECS).try_into() {
        transport.max_idle_timeout(Some(timeout));
    }
    transport.initial_mtu(1200);
    transport.datagram_receive_buffer_size(Some(64 * 1024));
    // Bounded so congested downlinks drop stale voice instead of delivering multi-second queues.
    transport.datagram_send_buffer_size(16 * 1024);
    transport.stream_receive_window((4 * 1024 * 1024u32).into());
    transport.receive_window((16 * 1024 * 1024u32).into());
    transport.send_window(8 * 1024 * 1024);
    transport.max_concurrent_bidi_streams(64u32.into());
    transport.max_concurrent_uni_streams(64u32.into());
    transport
}

fn client_transport_config(options: ClientTransportOptions) -> quinn::TransportConfig {
    let keepalive = u64::from(options.keepalive_secs.clamp(2, 60));
    let idle_secs = keepalive
        .saturating_mul(3)
        .max(SERVER_MAX_IDLE_TIMEOUT_SECS);
    let mut transport = quinn::TransportConfig::default();
    transport.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    transport.keep_alive_interval(Some(Duration::from_secs(keepalive)));
    if let Ok(timeout) = Duration::from_secs(idle_secs).try_into() {
        transport.max_idle_timeout(Some(timeout));
    }
    // QUIC RFC 9000 requires initial_mtu >= 1200; app-layer cap handles smaller limits.
    transport.initial_mtu(options.max_datagram_bytes.clamp(1200, 1450));
    transport.datagram_receive_buffer_size(Some(64 * 1024));
    transport.datagram_send_buffer_size(8 * 1024);
    // Generous stream flow-control windows for smooth 720p/1080p screen-share VideoTrack streams.
    transport.stream_receive_window((4 * 1024 * 1024u32).into());
    transport.receive_window((16 * 1024 * 1024u32).into());
    transport.send_window(8 * 1024 * 1024);
    transport
}

fn voice_client_transport_config(options: ClientTransportOptions) -> quinn::TransportConfig {
    // Tighter liveness than the main connection so a silently blackholed NAT/Wi-Fi mapping fails
    // over to the main QUIC connection within ~3 s instead of 6 s (QUIC negotiates min of peers).
    const VOICE_KEEPALIVE_SECS: u64 = 1;
    const VOICE_IDLE_TIMEOUT_SECS: u64 = 3;
    let mut transport = quinn::TransportConfig::default();
    transport.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    transport.keep_alive_interval(Some(Duration::from_secs(VOICE_KEEPALIVE_SECS)));
    if let Ok(timeout) = Duration::from_secs(VOICE_IDLE_TIMEOUT_SECS).try_into() {
        transport.max_idle_timeout(Some(timeout));
    }
    transport.initial_mtu(options.max_datagram_bytes.clamp(1200, 1450));
    transport.datagram_receive_buffer_size(Some(64 * 1024));
    transport.datagram_send_buffer_size(8 * 1024);
    // Voice-only connection carries only the tiny `StreamKind::VoiceBind` handshake stream.
    transport.stream_receive_window((64 * 1024u32).into());
    transport.receive_window((128 * 1024u32).into());
    transport.send_window(64 * 1024);
    transport
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use mumina_protocol::{
        ControlMessage, PROTOCOL_VERSION, StreamKind, VoiceDatagram, VoiceFlags,
    };
    use std::net::SocketAddr;

    #[test]
    fn cert_gen_and_quic_configs_build() {
        let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("gen cert");
        assert!(cert.fingerprint_display.starts_with("sha256:"));

        let _server = build_server_config(cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("server config");
        let policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: cert.fingerprint_sha256,
        });
        let _client = build_tofu_client_config(policy).expect("client config");
    }

    #[tokio::test]
    async fn quic_tofu_cbor_and_datagram_round_trip() {
        let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("gen cert");
        let expected_fp = cert.fingerprint_sha256;
        let server_cfg = build_server_config(cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("server cfg");
        let server_ep =
            bind_server_endpoint(SocketAddr::from(([127, 0, 0, 1], 0)), server_cfg).expect("bind");
        let server_addr = server_ep.local_addr().expect("local_addr");

        let server_task = tokio::spawn(async move {
            // First client has wrong TOFU pin so handshake fails on accept; second succeeds.
            let conn = loop {
                let incoming = server_ep.accept().await.expect("incoming");
                if let Ok(conn) = incoming.await {
                    break conn;
                }
            };
            let (mut send, mut recv) = conn.accept_bi().await.expect("accept_bi");
            let kind = read_stream_kind(&mut recv).await.expect("stream kind");
            assert_eq!(kind, StreamKind::Control);

            let hello = ControlMessage::ServerHello {
                protocol_version: PROTOCOL_VERSION,
                server_name: "Test".to_string(),
                nonce: [5u8; 32],
                max_upload_bytes: 1024,
            };
            write_cbor_frame(&mut send, &hello)
                .await
                .expect("write hello");

            let dgram = recv_voice_datagram(&conn).await.expect("recv dgram");
            assert_eq!(dgram.seq, 7);
            send_voice_datagram(&conn, &dgram).expect("echo dgram");

            let next: Option<ControlMessage> = read_cbor_frame(&mut recv).await.expect("eof");
            assert!(next.is_none());
            send.finish().expect("server finish");
            conn.closed().await;
        });

        // Wrong TOFU fingerprint must fail handshake.
        let wrong_policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: [0xff; 32],
        });
        let wrong_cfg = build_tofu_client_config(wrong_policy).expect("wrong cfg");
        let wrong_ep = bind_client_endpoint_for(server_addr, wrong_cfg).expect("wrong ep");
        let wrong_res = wrong_ep
            .connect(server_addr, "localhost")
            .expect("connect")
            .await;
        assert!(wrong_res.is_err());

        // Matching TOFU fingerprint must succeed.
        let good_policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: expected_fp,
        });
        let good_cfg = build_tofu_client_config(good_policy).expect("good cfg");
        let good_ep = bind_client_endpoint_for(server_addr, good_cfg).expect("good ep");
        let conn = good_ep
            .connect(server_addr, "localhost")
            .expect("connect")
            .await
            .expect("handshake");

        assert_eq!(peer_cert_fingerprint(&conn).expect("fp"), expected_fp);

        let (mut send, mut recv) = conn.open_bi().await.expect("open_bi");
        write_stream_kind(&mut send, StreamKind::Control)
            .await
            .expect("write kind");
        let hello: ControlMessage = read_cbor_frame(&mut recv)
            .await
            .expect("read hello")
            .expect("some hello");
        assert!(matches!(hello, ControlMessage::ServerHello { .. }));

        let dgram = VoiceDatagram {
            generation: 1,
            version: PROTOCOL_VERSION,
            flags: VoiceFlags::NONE,
            channel_id: 1,
            sender_id: 0,
            seq: 7,
            timestamp: 960,
            opus_payload: Bytes::from_static(&[1, 2, 3, 4]),
        };
        send_voice_datagram(&conn, &dgram).expect("send dgram");
        let echoed = recv_voice_datagram(&conn).await.expect("recv echo");
        assert_eq!(echoed, dgram);

        send.finish().expect("finish send");
        let server_eof: Option<ControlMessage> =
            read_cbor_frame(&mut recv).await.expect("client eof");
        assert!(server_eof.is_none());
        conn.close(0u32.into(), b"done");
        good_ep.wait_idle().await;
        server_task.await.expect("server task");
    }

    #[test]
    fn tofu_probe_policy_captures_observed_fingerprint() {
        let actual = [0x12u8; 32];
        let other = [0x34u8; 32];

        let probe = TofuProbePolicy::probe();
        assert!(!probe.verify_fingerprint(&actual));
        assert_eq!(probe.observed(), Some(actual));

        let pinned_ok = TofuProbePolicy::pinned(actual);
        assert!(pinned_ok.verify_fingerprint(&actual));
        assert_eq!(pinned_ok.observed(), Some(actual));

        let pinned_bad = TofuProbePolicy::pinned(other);
        assert!(!pinned_bad.verify_fingerprint(&actual));
        assert_eq!(pinned_bad.observed(), Some(actual));
    }

    #[test]
    fn client_transport_options_build_for_boundaries() {
        for (ka, mtu) in [(2, 512), (10, 1200), (60, 1450)] {
            let policy = Arc::new(PinnedFingerprintPolicy {
                expected_sha256: [0x55; 32],
            });
            let cfg = build_tofu_client_config_with_options(
                policy,
                ClientTransportOptions {
                    keepalive_secs: ka,
                    max_datagram_bytes: mtu,
                },
            );
            assert!(
                cfg.is_ok(),
                "expected config to build for ka={ka}, mtu={mtu}"
            );
        }
    }

    #[tokio::test]
    async fn quic_video_track_uni_stream_round_trip() {
        use mumina_protocol::{VideoCodec, VideoFlags, VideoFrame};

        let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("gen cert");
        let expected_fp = cert.fingerprint_sha256;
        let server_cfg = build_server_config(cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("server cfg");
        let server_ep =
            bind_server_endpoint(SocketAddr::from(([127, 0, 0, 1], 0)), server_cfg).expect("bind");
        let server_addr = server_ep.local_addr().expect("local_addr");

        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
        let server_task = tokio::spawn(async move {
            let conn = server_ep
                .accept()
                .await
                .expect("incoming")
                .await
                .expect("conn");
            let mut recv = conn.accept_uni().await.expect("accept_uni");
            let kind = read_stream_kind(&mut recv).await.expect("kind");
            assert_eq!(kind, StreamKind::VideoTrack);
            let f1 = read_video_frame(&mut recv)
                .await
                .expect("read f1")
                .expect("some f1");
            assert_eq!(f1.seq, 1);
            assert_eq!(f1.width, 1280);
            assert_eq!(f1.height, 720);
            assert!(f1.flags.contains(VideoFlags::KEYFRAME));
            let eof = read_video_frame(&mut recv).await.expect("read eof");
            assert!(eof.is_none());
            let _ = done_tx.send(());
            conn.closed().await;
        });

        let policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: expected_fp,
        });
        let client_cfg = build_tofu_client_config(policy).expect("client cfg");
        let client_ep = bind_client_endpoint_for(server_addr, client_cfg).expect("client ep");
        let conn = client_ep
            .connect(server_addr, "localhost")
            .expect("connect")
            .await
            .expect("handshake");

        let mut send = conn.open_uni().await.expect("open_uni");
        write_stream_kind(&mut send, StreamKind::VideoTrack)
            .await
            .expect("write kind");
        let frame = VideoFrame {
            version: PROTOCOL_VERSION,
            codec: VideoCodec::H264,
            generation: 1,
            format_rev: 0,
            flags: VideoFlags::KEYFRAME,
            channel_id: 1,
            sender_id: 0,
            seq: 1,
            width: 1280,
            height: 720,
            timestamp_us: 500_000,
            payload: Bytes::from_static(&[0xff, 0xd8, 0xaa, 0xbb, 0xff, 0xd9]),
        };
        write_video_frame(&mut send, &frame)
            .await
            .expect("write frame");
        send.finish().expect("finish");
        done_rx.await.expect("server read video frame");
        conn.close(0u32.into(), b"done");
        client_ep.wait_idle().await;
        server_task.await.expect("server task");
    }
}
