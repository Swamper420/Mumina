//! Pure-Rust Minisign release signer matching `tauri signer sign` output.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::{SecretKey, SecretKeyBox};

use crate::{DeltaError, Result};

/// Decode a secret key supplied in any of the forms `TAURI_SIGNING_PRIVATE_KEY` accepts:
/// a path to a `.key` file, raw Minisign secret-box text, or base64-encoded secret-box text.
fn load_secret_key(key_input: &str, password: &str) -> Result<SecretKey> {
    let trimmed = key_input.trim();
    if trimmed.is_empty() {
        return Err(DeltaError::Invalid("signing private key is empty".into()));
    }
    let key_path = Path::new(trimmed);
    let key_text = if !trimmed.contains('\n') && key_path.is_file() {
        std::fs::read_to_string(key_path).map_err(|e| DeltaError::io(key_path, e))?
    } else if trimmed.starts_with("untrusted comment:") {
        trimmed.to_owned()
    } else {
        let decoded = STANDARD
            .decode(trimmed)
            .map_err(|e| DeltaError::Invalid(format!("signing key is not valid base64: {e}")))?;
        String::from_utf8(decoded)
            .map_err(|_| DeltaError::Invalid("decoded signing key is not valid UTF-8".into()))?
    };

    let sk_box = SecretKeyBox::from_string(&key_text)
        .map_err(|e| DeltaError::Invalid(format!("bad Minisign secret key: {e}")))?;
    let sk = match sk_box.into_unencrypted_secret_key() {
        Ok(sk) => sk,
        Err(_) => {
            let sk_box = SecretKeyBox::from_string(&key_text)
                .map_err(|e| DeltaError::Invalid(format!("bad Minisign secret key: {e}")))?;
            let pw = if password.is_empty() {
                None
            } else {
                Some(password.to_owned())
            };
            sk_box.into_secret_key(pw).map_err(|e| {
                DeltaError::Invalid(format!("failed to unlock Minisign secret key: {e}"))
            })?
        }
    };
    Ok(sk)
}

/// Sign `path` using the Minisign secret key in `key_input` (unlocked with `password`) and write
/// the base64-encoded `.sig` file next to it (`<path>.sig`), matching `tauri signer sign`.
pub fn sign_file(path: &Path, key_input: &str, password: &str) -> Result<String> {
    let sk = load_secret_key(key_input, password)?;
    let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
        DeltaError::Invalid(format!("file has no valid name: {}", path.display()))
    })?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let trusted_comment = format!("timestamp:{now}\tfile:{name}");

    let file = File::open(path).map_err(|e| DeltaError::io(path, e))?;
    let reader = BufReader::new(file);
    let sig_box = minisign::sign(None, &sk, reader, Some(&trusted_comment), None)
        .map_err(|e| DeltaError::Invalid(format!("signing failed for {name}: {e}")))?;
    let encoded = STANDARD.encode(sig_box.into_string());

    let mut sig_path = path.as_os_str().to_owned();
    sig_path.push(".sig");
    let sig_path = Path::new(&sig_path);
    std::fs::write(sig_path, format!("{encoded}\n")).map_err(|e| DeltaError::io(sig_path, e))?;
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use minisign::{KeyAlgorithm, KeyPair, PublicKeyBox, SignatureBox};
    use std::io::Cursor;

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mumina-sign-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn signs_with_unencrypted_base64_and_raw_key() {
        let dir = temp_dir("unenc");
        let payload = dir.join("artifact.tar.gz");
        let data = b"hello release artifact";
        std::fs::write(&payload, data).unwrap();

        let kp = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let sk_raw = kp.sk.to_box(None).unwrap().into_string();
        let sk_b64 = STANDARD.encode(&sk_raw);
        let pk_box = PublicKeyBox::from_string(&kp.pk.to_box().unwrap().into_string()).unwrap();
        let pk = pk_box.into_public_key().unwrap();

        for input in [sk_b64.as_str(), sk_raw.as_str()] {
            let encoded = sign_file(&payload, input, "").expect("sign succeeds");
            let sig_file = dir.join("artifact.tar.gz.sig");
            assert_eq!(std::fs::read_to_string(&sig_file).unwrap().trim(), encoded);

            let sig_text = String::from_utf8(STANDARD.decode(&encoded).unwrap()).unwrap();
            let sig_box = SignatureBox::from_string(&sig_text).unwrap();
            assert!(
                sig_box
                    .trusted_comment()
                    .unwrap()
                    .contains("file:artifact.tar.gz")
            );
            minisign::verify(&pk, &sig_box, Cursor::new(data), true, false, false)
                .expect("signature verifies");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn signs_with_password_encrypted_key_file() {
        let dir = temp_dir("enc");
        let payload = dir.join("Mumina_1.0.0_android.apk");
        let data = b"signed apk payload";
        std::fs::write(&payload, data).unwrap();

        let password = "correct horse battery staple";
        let kp = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(password.into()))
            .unwrap();
        let sk_path = dir.join("release.key");
        std::fs::write(&sk_path, kp.sk.to_box(None).unwrap().into_string()).unwrap();

        assert!(sign_file(&payload, sk_path.to_str().unwrap(), "wrong").is_err());

        let encoded = sign_file(&payload, sk_path.to_str().unwrap(), password).unwrap();
        let sig_text = String::from_utf8(STANDARD.decode(&encoded).unwrap()).unwrap();
        let sig_box = SignatureBox::from_string(&sig_text).unwrap();
        let pk = PublicKeyBox::from_string(&kp.pk.to_box().unwrap().into_string())
            .unwrap()
            .into_public_key()
            .unwrap();
        minisign::verify(&pk, &sig_box, Cursor::new(data), true, false, false)
            .expect("signature verifies");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
