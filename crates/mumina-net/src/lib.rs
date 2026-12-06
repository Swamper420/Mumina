//! QUIC transport helpers, self-signed certificate generation, and TOFU certificate pinning.

use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::{cert_fingerprint_sha256, format_cert_fingerprint};
use mumina_protocol::ALPN_PROTOCOL;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use thiserror::Error;

/// Default single UDP port used for Mumina QUIC transport.
pub const DEFAULT_PORT: u16 = 7474;

#[derive(Debug, Error)]
pub enum NetError {
    #[error("TLS certificate generation failed: {0}")]
    CertGen(String),
    #[error("TLS configuration error: {0}")]
    TlsConfig(String),
    #[error("QUIC configuration error: {0}")]
    QuicConfig(String),
}

/// Generated self-signed server certificate + private key + SHA-256 TOFU fingerprint.
pub struct GeneratedServerCert {
    pub cert_der: Vec<u8>,
    pub key_pkcs8_der: Vec<u8>,
    pub fingerprint_sha256: [u8; 32],
    pub fingerprint_display: String,
}

/// Generate a self-signed certificate suitable for raw-IP TOFU self-hosting.
pub fn generate_self_signed_cert(
    subject_alt_names: Vec<String>,
) -> Result<GeneratedServerCert, NetError> {
    let cert = rcgen::generate_simple_self_signed(subject_alt_names)
        .map_err(|e| NetError::CertGen(e.to_string()))?;
    let cert_der = cert.cert.der().to_vec();
    let key_pkcs8_der = cert.key_pair.serialize_der();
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

    let quic_tls = QuicServerConfig::try_from(tls_config)
        .map_err(|e| NetError::QuicConfig(e.to_string()))?;
    let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_tls));
    server_config.transport_config(Arc::new(default_transport_config()));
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

/// Build a `quinn::ClientConfig` enforcing TLS 1.3 + TOFU fingerprint pinning + datagrams.
pub fn build_tofu_client_config(
    policy: Arc<dyn TofuPolicy>,
) -> Result<quinn::ClientConfig, NetError> {
    let provider = tls_crypto_provider();
    let mut tls_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| NetError::TlsConfig(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(TofuCertVerifier::new(policy)))
        .with_no_client_auth();
    tls_config.alpn_protocols = vec![ALPN_PROTOCOL.to_vec()];

    let quic_tls = QuicClientConfig::try_from(tls_config)
        .map_err(|e| NetError::QuicConfig(e.to_string()))?;
    let mut client_config = quinn::ClientConfig::new(Arc::new(quic_tls));
    client_config.transport_config(Arc::new(default_transport_config()));
    Ok(client_config)
}

fn tls_crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    // Justification: `ring` builds cleanly on Linux & Windows without requiring NASM/Perl
    // toolchains for `aws-lc-rs`. Revisit if post-quantum TLS key exchange is needed later.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    Arc::new(provider)
}

fn default_transport_config() -> quinn::TransportConfig {
    let mut transport = quinn::TransportConfig::default();
    transport.keep_alive_interval(Some(Duration::from_secs(10)));
    if let Ok(timeout) = Duration::from_secs(30).try_into() {
        transport.max_idle_timeout(Some(timeout));
    }
    transport.datagram_receive_buffer_size(Some(64 * 1024));
    transport
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cert_gen_and_quic_configs_build() {
        let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("gen cert");
        assert!(cert.fingerprint_display.starts_with("sha256:"));

        let _server =
            build_server_config(cert.cert_der, cert.key_pkcs8_der).expect("server config");
        let policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: cert.fingerprint_sha256,
        });
        let _client = build_tofu_client_config(policy).expect("client config");
    }
}
