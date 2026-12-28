//! Redacted diagnostic bundle generation and log-tail helpers.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use mumina_audio::{AudioDeviceInventory, DenoiserStatus};
use mumina_protocol::ChannelId;
use serde::{Deserialize, Serialize};

use crate::controller::VoiceTelemetry;
use crate::hotkeys::HotkeyBackendStatus;
use crate::models::ModelInstallStatus;
use crate::{ClientError, ClientSettings, ConnectionState};

/// Metadata returned when exporting a redacted diagnostic bundle to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticBundleInfo {
    pub path: String,
    pub byte_len: u64,
    pub created_at_unix_ms: i64,
}

/// Complete redacted diagnostic snapshot for troubleshooting without exposing secrets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticBundle {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub created_at_unix_ms: i64,
    pub identity_fingerprint: String,
    pub connection: ConnectionState,
    pub server_name: Option<String>,
    pub current_channel_id: Option<ChannelId>,
    pub denoiser_status: DenoiserStatus,
    pub hotkey_status: HotkeyBackendStatus,
    pub devices: AudioDeviceInventory,
    pub models: Vec<ModelInstallStatus>,
    pub settings: ClientSettings,
    pub telemetry: VoiceTelemetry,
    pub recent_logs: Vec<String>,
}

/// Read up to the last `max_lines` from `log_file`, redacting any accidental key material.
#[must_use]
pub fn read_log_tail(log_file: &Path, max_lines: usize) -> Vec<String> {
    if max_lines == 0 || !log_file.is_file() {
        return Vec::new();
    }
    let Ok(raw) = fs::read_to_string(log_file) else {
        return Vec::new();
    };
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..]
        .iter()
        .map(|line| redact_sensitive_line(line))
        .collect()
}

/// What comes before a secret: an exported identity, and the invite or code of a link.
const SECRET_PREFIXES: [&str; 3] = ["mumina-id-v1:", "?invite=", "?pair="];

fn redact_sensitive_line(line: &str) -> String {
    let mut out = line.to_string();
    for prefix in SECRET_PREFIXES {
        let mut from = 0;
        while let Some(found) = out[from..].find(prefix) {
            let start = from + found + prefix.len();
            let len = out[start..]
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                .count();
            out.replace_range(start..start + len, "[REDACTED]");
            from = start + "[REDACTED]".len();
        }
    }
    out
}

#[must_use]
pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Write a pretty-printed JSON diagnostic bundle into `dest_dir` and return its file info.
pub fn write_diagnostic_bundle(
    dest_dir: &Path,
    bundle: &DiagnosticBundle,
) -> Result<DiagnosticBundleInfo, ClientError> {
    fs::create_dir_all(dest_dir)?;
    let filename = format!("mumina-diagnostics-{}.json", bundle.created_at_unix_ms);
    let path = dest_dir.join(filename);
    let bytes = serde_json::to_vec_pretty(bundle)
        .map_err(|e| ClientError::InvalidInput(format!("serialize diagnostics: {e}")))?;
    fs::write(&path, &bytes)?;
    Ok(DiagnosticBundleInfo {
        path: path.display().to_string(),
        byte_len: bytes.len() as u64,
        created_at_unix_ms: bundle.created_at_unix_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_sensitive_line_strips_identity_hex() {
        let sample = "WARN auth failed key=mumina-id-v1:0123456789abcdef0123456789abcdef done";
        let redacted = redact_sensitive_line(sample);
        assert!(!redacted.contains("0123456789abcdef"));
        assert!(redacted.contains("mumina-id-v1:[REDACTED]"));
    }

    #[test]
    fn redact_sensitive_line_strips_link_secrets() {
        let sample = "open mumina://a:1?invite=c0ffee#sha256:ab and mumina://b:2?pair=K7M9-P4X2";
        assert_eq!(
            redact_sensitive_line(sample),
            "open mumina://a:1?invite=[REDACTED]#sha256:ab and mumina://b:2?pair=[REDACTED]"
        );
    }
}
