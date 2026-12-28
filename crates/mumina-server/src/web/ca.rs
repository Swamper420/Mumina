//! TLS certificate loading, auto-generated local Root CA for raw-IP deployments, and Apple
//! `.mobileconfig` profile generation for 1-tap iOS HTTPS/WSS/WebTransport trust.

use std::fs;
use std::net::IpAddr;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, SanType,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use crate::config::{ServerConfig, ServerError};

/// Loaded TLS material for the web gateway (HTTPS + WebTransport).
#[derive(Clone)]
pub struct WebTlsMaterial {
    /// End-entity cert chain (leaf first, followed by local CA if self-generated).
    pub cert_chain_der: Vec<Vec<u8>>,
    /// PKCS#8 DER private key for the leaf certificate.
    pub key_pkcs8_der: Vec<u8>,
    /// PEM-encoded local Root CA certificate (when auto-generated; `None` for custom certs).
    pub local_ca_pem: Option<String>,
    /// DER-encoded local Root CA certificate (for `.mobileconfig` embedding).
    pub local_ca_der: Option<Vec<u8>>,
}

impl WebTlsMaterial {
    /// Build a `rustls::ServerConfig` with HTTP/1.1 + HTTP/2 ALPN for HTTPS/WebSocket.
    pub fn build_https_rustls_config(&self) -> Result<rustls::ServerConfig, ServerError> {
        let certs: Vec<CertificateDer<'static>> = self
            .cert_chain_der
            .iter()
            .cloned()
            .map(CertificateDer::from)
            .collect();
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8_der.clone()));
        // Matches workspace `rustls` ring provider configuration (`mumina-net`).
        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
            .map_err(|e| ServerError::InvalidConfig(format!("web TLS config error: {e}")))?
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| ServerError::InvalidConfig(format!("web TLS cert/key error: {e}")))?;
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(cfg)
    }

    /// Build a `wtransport::Identity` for the HTTP/3 WebTransport server.
    pub fn build_wtransport_identity(&self) -> Result<wtransport::Identity, ServerError> {
        let certs: Vec<wtransport::tls::Certificate> = self
            .cert_chain_der
            .iter()
            .map(|der| {
                wtransport::tls::Certificate::from_der(der.clone()).map_err(|e| {
                    ServerError::InvalidConfig(format!("webtransport cert error: {e}"))
                })
            })
            .collect::<Result<_, _>>()?;
        let key = wtransport::tls::PrivateKey::from_der_pkcs8(self.key_pkcs8_der.clone());
        Ok(wtransport::Identity::new(
            wtransport::tls::CertificateChain::new(certs),
            key,
        ))
    }
}

/// Load custom TLS certs from `[web].tls_cert_path` / `tls_key_path`, or auto-generate and
/// persist a local Root CA (`mumina-ca.crt.pem`) + signed leaf cert in `data_dir`.
pub fn load_or_create_web_tls(config: &ServerConfig) -> Result<WebTlsMaterial, ServerError> {
    match (&config.web.tls_cert_path, &config.web.tls_key_path) {
        (Some(cert_path), Some(key_path)) => load_custom_tls(cert_path, key_path),
        (None, None) => load_or_create_local_ca(config),
        _ => Err(ServerError::InvalidConfig(
            "web.tls_cert_path and web.tls_key_path must both be set or both omitted".into(),
        )),
    }
}

fn load_custom_tls(cert_path: &Path, key_path: &Path) -> Result<WebTlsMaterial, ServerError> {
    let cert_raw = fs::read(cert_path)?;
    let key_raw = fs::read(key_path)?;
    let cert_chain_der = parse_certs_pem_or_der(&cert_raw)?;
    let key_pkcs8_der = parse_key_pem_or_der(&key_raw)?;
    Ok(WebTlsMaterial {
        cert_chain_der,
        key_pkcs8_der,
        local_ca_pem: None,
        local_ca_der: None,
    })
}

fn parse_certs_pem_or_der(raw: &[u8]) -> Result<Vec<Vec<u8>>, ServerError> {
    if raw.starts_with(b"-----BEGIN") {
        let text = std::str::from_utf8(raw)
            .map_err(|e| ServerError::InvalidConfig(format!("invalid PEM cert UTF-8: {e}")))?;
        let mut out = Vec::new();
        let mut in_block = false;
        let mut b64 = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("-----BEGIN CERTIFICATE-----") {
                in_block = true;
                b64.clear();
            } else if trimmed.starts_with("-----END CERTIFICATE-----") {
                in_block = false;
                let der = BASE64.decode(&b64).map_err(|e| {
                    ServerError::InvalidConfig(format!("invalid PEM cert base64: {e}"))
                })?;
                out.push(der);
            } else if in_block {
                b64.push_str(trimmed);
            }
        }
        if out.is_empty() {
            return Err(ServerError::InvalidConfig(
                "no CERTIFICATE blocks found in web TLS cert file".into(),
            ));
        }
        Ok(out)
    } else {
        Ok(vec![raw.to_vec()])
    }
}

fn parse_key_pem_or_der(raw: &[u8]) -> Result<Vec<u8>, ServerError> {
    if raw.starts_with(b"-----BEGIN") {
        let text = std::str::from_utf8(raw)
            .map_err(|e| ServerError::InvalidConfig(format!("invalid PEM key UTF-8: {e}")))?;
        let mut in_block = false;
        let mut b64 = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("-----BEGIN ") && trimmed.ends_with("PRIVATE KEY-----") {
                in_block = true;
                b64.clear();
            } else if trimmed.starts_with("-----END ") && trimmed.ends_with("PRIVATE KEY-----") {
                return BASE64.decode(&b64).map_err(|e| {
                    ServerError::InvalidConfig(format!("invalid PEM key base64: {e}"))
                });
            } else if in_block {
                b64.push_str(trimmed);
            }
        }
        Err(ServerError::InvalidConfig(
            "no PRIVATE KEY block found in web TLS key file".into(),
        ))
    } else {
        Ok(raw.to_vec())
    }
}

fn load_or_create_local_ca(config: &ServerConfig) -> Result<WebTlsMaterial, ServerError> {
    let ca_cert_path = config.data_dir.join("mumina-ca.crt.pem");
    let ca_key_path = config.data_dir.join("mumina-ca.key.pem");

    let mut ca_params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(
        DnType::CommonName,
        format!("{} Local Root CA", config.server_name),
    );
    dn.push(DnType::OrganizationName, "Mumina Self-Hosted");
    ca_params.distinguished_name = dn;
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];

    let (ca_pem, ca_der, ca_key) = if ca_cert_path.is_file() && ca_key_path.is_file() {
        let ca_pem = fs::read_to_string(&ca_cert_path)?;
        let ca_key_pem = fs::read_to_string(&ca_key_path)?;
        let ca_der = parse_certs_pem_or_der(ca_pem.as_bytes())?
            .into_iter()
            .next()
            .ok_or_else(|| ServerError::InvalidConfig("empty mumina-ca.crt.pem".into()))?;
        let ca_key = KeyPair::from_pem(&ca_key_pem)
            .map_err(|e| ServerError::InvalidConfig(format!("invalid mumina-ca.key.pem: {e}")))?;
        (ca_pem, ca_der, ca_key)
    } else {
        let ca_key = KeyPair::generate()
            .map_err(|e| ServerError::InvalidConfig(format!("CA keygen failed: {e}")))?;
        let ca_cert = ca_params
            .self_signed(&ca_key)
            .map_err(|e| ServerError::InvalidConfig(format!("CA self-sign failed: {e}")))?;
        let ca_pem = ca_cert.pem();
        let ca_der = ca_cert.der().to_vec();

        fs::create_dir_all(&config.data_dir)?;
        fs::write(&ca_cert_path, &ca_pem)?;
        fs::write(&ca_key_path, ca_key.serialize_pem())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&ca_key_path, fs::Permissions::from_mode(0o600))?;
        }
        (ca_pem, ca_der, ca_key)
    };

    // Always issue a fresh leaf cert signed by the persisted Root CA so SAN changes
    // (`public_host`, `web.listen_addr`) take effect cleanly on restart.
    let issuer = Issuer::new(ca_params, ca_key);

    let mut leaf_params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, config.server_name.clone());
    leaf_params.distinguished_name = dn;
    leaf_params.is_ca = IsCa::NoCa;
    leaf_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let mut sans = vec![
        SanType::DnsName("localhost".try_into().expect("valid DNS")),
        SanType::IpAddress(IpAddr::from([127, 0, 0, 1])),
        SanType::IpAddress(IpAddr::from([0u16, 0, 0, 0, 0, 0, 0, 1])),
    ];
    let listen_ip = config.web.listen_addr.ip();
    if !listen_ip.is_unspecified() && !listen_ip.is_loopback() {
        sans.push(SanType::IpAddress(listen_ip));
    }
    if let Some(host) = config.public_host.as_deref() {
        push_san(&mut sans, host);
    }
    if let Some(url) = config.web.public_url.as_deref()
        && let Some(host) = extract_url_host(url)
    {
        push_san(&mut sans, host);
    }
    leaf_params.subject_alt_names = sans;

    let leaf_key = KeyPair::generate()
        .map_err(|e| ServerError::InvalidConfig(format!("leaf keygen failed: {e}")))?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &issuer)
        .map_err(|e| ServerError::InvalidConfig(format!("leaf cert sign failed: {e}")))?;

    Ok(WebTlsMaterial {
        cert_chain_der: vec![leaf_cert.der().to_vec(), ca_der.clone()],
        key_pkcs8_der: leaf_key.serialize_der(),
        local_ca_pem: Some(ca_pem),
        local_ca_der: Some(ca_der),
    })
}

fn push_san(sans: &mut Vec<SanType>, raw: &str) {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.is_empty() {
        return;
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        let san = SanType::IpAddress(ip);
        if !sans.contains(&san) {
            sans.push(san);
        }
    } else if let Ok(dns) = trimmed.to_string().try_into() {
        let san = SanType::DnsName(dns);
        if !sans.contains(&san) {
            sans.push(san);
        }
    }
}

fn extract_url_host(url: &str) -> Option<&str> {
    let rest = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))?;
    let authority = rest.split('/').next()?;
    if authority.starts_with('[') {
        authority.split(']').next().map(|s| &s[1..])
    } else {
        authority.split(':').next()
    }
}

/// Build an Apple `.mobileconfig` XML configuration profile installing the server's local Root CA
/// on iOS/iPadOS/macOS in one tap.
#[must_use]
pub fn build_ios_mobileconfig(server_name: &str, ca_der: &[u8]) -> String {
    let safe_name = xml_escape(server_name);
    let cert_b64 = BASE64.encode(ca_der);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>PayloadContent</key>
    <array>
        <dict>
            <key>PayloadCertificateFileName</key>
            <string>mumina-ca.cer</string>
            <key>PayloadContent</key>
            <data>{cert_b64}</data>
            <key>PayloadDescription</key>
            <string>Trusts HTTPS, WebSocket, and WebTransport connections to {safe_name}.</string>
            <key>PayloadDisplayName</key>
            <string>{safe_name} Root CA</string>
            <key>PayloadIdentifier</key>
            <string>org.mumina.ca.root</string>
            <key>PayloadType</key>
            <string>com.apple.security.root</string>
            <key>PayloadUUID</key>
            <string>A1B2C3D4-E5F6-47A8-9B0C-1D2E3F4A5B6C</string>
            <key>PayloadVersion</key>
            <integer>1</integer>
        </dict>
    </array>
    <key>PayloadDescription</key>
    <string>Installs the self-hosted Root CA for {safe_name}. After installing, enable full trust under Settings &gt; General &gt; About &gt; Certificate Trust Settings.</string>
    <key>PayloadDisplayName</key>
    <string>{safe_name} (Mumina CA)</string>
    <key>PayloadIdentifier</key>
    <string>org.mumina.profile.ca</string>
    <key>PayloadRemovalDisallowed</key>
    <false/>
    <key>PayloadType</key>
    <string>Configuration</string>
    <key>PayloadUUID</key>
    <string>F1E2D3C4-B5A6-4987-8123-456789ABCDEF</string>
    <key>PayloadVersion</key>
    <integer>1</integer>
</dict>
</plist>
"#
    )
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
