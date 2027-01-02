//! Client updates from a local web server, with files signed by a throwaway key.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::{KeyAlgorithm, KeyPair};
use mumina_delta::{Release, create, patch_file_name};
use mumina_update::Verifier;
use mumina_update::client::{Patched, Place, Prepared, Progress, parse_manifest};
use mumina_update::release::Http;
use semver::Version;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PLATFORM: &str = "android-aarch64";
const ASSET: &str = "Mumina_2.0.0_android.apk";

/// A published release: files by name, the manifest, and which files were fetched.
struct Site {
    dir: PathBuf,
    base: String,
    keys: KeyPair,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    fetched: Arc<Mutex<Vec<String>>>,
    old: Vec<u8>,
    new: Vec<u8>,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn contents(changed: bool) -> Vec<u8> {
    let mut data: Vec<u8> = (0..60_000u32).flat_map(|i| (i * i).to_le_bytes()).collect();
    if changed {
        data[1_000] ^= 1;
        data.extend_from_slice(b"new code");
    }
    data
}

impl Site {
    async fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-client-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let fetched: Arc<Mutex<Vec<String>>> = Arc::default();
        let (served, log) = (Arc::clone(&files), Arc::clone(&fetched));
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                let request = String::from_utf8(request).unwrap();
                let name = request.split(' ').nth(1).unwrap()[1..].to_owned();
                let body = served.lock().unwrap().get(&name).cloned();
                log.lock().unwrap().push(name);
                let (status, body) = match body {
                    Some(body) => ("200 OK", body),
                    None => ("404 Not Found", Vec::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                stream.write_all(&body).await.unwrap();
            }
        });
        let site = Self {
            dir,
            base,
            keys: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(),
            files,
            fetched,
            old: contents(false),
            new: contents(true),
        };
        std::fs::write(site.dir.join("installed"), &site.old).unwrap();
        site.publish(ASSET, site.new.clone());
        site
    }

    fn publish(&self, name: &str, data: Vec<u8>) {
        self.files.lock().unwrap().insert(name.to_owned(), data);
    }

    /// Like `tauri signer sign`.
    fn sign(&self, name: &str, data: &[u8]) -> String {
        let comment = format!("timestamp:1\tfile:{name}");
        let signature = minisign::sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            data,
            Some(&comment),
            None,
        );
        STANDARD.encode(signature.unwrap().into_string())
    }

    fn patch(&self) -> (String, Vec<u8>) {
        let release = Release {
            platform: PLATFORM.into(),
            from: "1.0.0".into(),
            to: "2.0.0".into(),
        };
        let (new, out) = (self.dir.join("new"), self.dir.join("patch"));
        std::fs::write(&new, &self.new).unwrap();
        create(&self.dir.join("installed"), &new, &out, &release).unwrap();
        let data = std::fs::read(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        (patch_file_name(&release), data)
    }

    /// `latest.json` with the full file `asset` and a patch signed as `signed`.
    fn manifest(&self, asset: &str, name: &str, signed: &[u8]) -> String {
        let base = &self.base;
        serde_json::json!({
            "version": "2.0.0",
            "notes": "Notes",
            "platforms": { PLATFORM: {
                "signature": self.sign(asset, &self.new),
                "url": format!("{base}/{asset}"),
                "size": self.new.len(),
                "deltas": [
                    { "from": "0.9.0", "url": format!("{base}/other"), "size": 1, "signature": "" },
                    { "from": "1.0.0", "url": format!("{base}/{name}"), "size": signed.len(),
                      "signature": self.sign(name, signed) },
                ],
            }},
        })
        .to_string()
    }

    fn place(&self, patched: Patched) -> Place {
        Place {
            installed: Some(self.dir.join("installed")),
            downloads: self.dir.clone(),
            prefix: ".",
            patched,
        }
    }

    async fn update(&self, json: &str, current: &str, place: &Place) -> Result<Prepared, String> {
        let current = Version::parse(current).unwrap();
        let release = parse_manifest(json, &current, Some(PLATFORM))
            .map_err(|e| e.to_string())?
            .expect("newer");
        let key = STANDARD.encode(self.keys.pk.to_box().unwrap().into_string());
        let verifier = Arc::new(Verifier::from_tauri_pubkey(&key).unwrap());
        release
            .prepare(
                &Http::for_loopback_test().unwrap(),
                &verifier,
                place,
                |_| {},
            )
            .await
            .map_err(|e| e.to_string())
    }

    fn fetched(&self) -> Vec<String> {
        std::mem::take(&mut self.fetched.lock().unwrap())
    }

    /// Files in the download folder other than the installed one.
    fn leftovers(&self) -> Vec<String> {
        std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with('.'))
            .collect()
    }
}

#[tokio::test]
async fn a_patch_replaces_the_full_download() {
    let site = Site::new("patch").await;
    let (name, patch) = site.patch();
    site.publish(&name, patch.clone());
    let json = site.manifest(ASSET, &name, &patch);

    let place = site.place(Patched::Asset);
    let prepared = site.update(&json, "1.0.0", &place).await.unwrap();
    let file = site.dir.join(format!(".{ASSET}"));
    assert_eq!(prepared, Prepared::Asset(file.clone()));
    assert_eq!(std::fs::read(&file).unwrap(), site.new);
    assert_eq!(site.fetched(), [name.as_str()]);
    assert_eq!(site.leftovers(), [format!(".{ASSET}")]);

    // Windows: the patch makes the program, not the installer.
    let program = site.dir.join("Mumina.exe.new");
    let place = site.place(Patched::Program(program.clone()));
    let prepared = site.update(&json, "1.0.0", &place).await.unwrap();
    assert_eq!(prepared, Prepared::Program(program.clone()));
    assert_eq!(std::fs::read(&program).unwrap(), site.new);
    assert_eq!(site.fetched(), [name]);
}

#[tokio::test]
async fn the_full_file_is_the_fallback() {
    let site = Site::new("fallback").await;
    let (name, patch) = site.patch();
    let json = site.manifest(ASSET, &name, &patch);
    let place = site.place(Patched::Asset);
    let file = site.dir.join(format!(".{ASSET}"));
    let check = |prepared: Result<Prepared, String>, fetched: &[&str]| {
        assert_eq!(prepared.unwrap(), Prepared::Asset(file.clone()));
        assert_eq!(std::fs::read(&file).unwrap(), site.new);
        assert_eq!(site.fetched(), fetched);
        assert_eq!(site.leftovers(), [format!(".{ASSET}")]);
        std::fs::remove_file(&file).unwrap();
    };

    // The patch is gone, because a newer release came out in between.
    check(site.update(&json, "1.0.0", &place).await, &[&name, ASSET]);

    // It does not have the signed contents.
    let mut bad = patch.clone();
    *bad.last_mut().unwrap() ^= 1;
    site.publish(&name, bad.clone());
    check(site.update(&json, "1.0.0", &place).await, &[&name, ASSET]);

    // It is signed, but broken.
    let signed_bad = site.manifest(ASSET, &name, &bad[..bad.len() / 2]);
    site.publish(&name, bad[..bad.len() / 2].to_vec());
    check(
        site.update(&signed_bad, "1.0.0", &place).await,
        &[&name, ASSET],
    );

    // The installed file is not the released one.
    site.publish(&name, patch.clone());
    std::fs::write(site.dir.join("installed"), b"my own build").unwrap();
    check(site.update(&json, "1.0.0", &place).await, &[&name, ASSET]);

    // No patch for this version, or nothing to patch.
    check(site.update(&json, "1.5.0", &place).await, &[ASSET]);
    let nothing = Place {
        installed: None,
        ..place.clone()
    };
    check(site.update(&json, "1.0.0", &nothing).await, &[ASSET]);
}

#[tokio::test]
async fn a_bad_full_file_is_refused() {
    let site = Site::new("refuse").await;
    let place = site.place(Patched::Asset);
    let json = site.manifest(ASSET, "none", b"");
    site.publish(ASSET, site.old.clone());
    let err = site.update(&json, "1.5.0", &place).await.unwrap_err();
    assert!(err.contains("signature"), "{err}");
    assert!(site.leftovers().is_empty());

    // Properly signed, but an older release under a new version number.
    let older = "Mumina_1.4.0_android.apk";
    site.publish(older, site.new.clone());
    let json = site.manifest(older, "none", b"");
    let err = site.update(&json, "1.5.0", &place).await.unwrap_err();
    assert!(err.contains("not a file of v2.0.0"), "{err}");
}

#[tokio::test]
async fn progress_and_size_are_those_of_the_patch() {
    let site = Site::new("progress").await;
    let (name, patch) = site.patch();
    site.publish(&name, patch.clone());
    let json = site.manifest(ASSET, &name, &patch);
    let release = |current: &str| {
        parse_manifest(&json, &Version::parse(current).unwrap(), Some(PLATFORM))
            .unwrap()
            .unwrap()
    };
    assert_eq!(release("1.0.0").download_size(), Some(patch.len() as u64));
    assert_eq!(
        release("1.5.0").download_size(),
        Some(site.new.len() as u64)
    );

    let key = STANDARD.encode(site.keys.pk.to_box().unwrap().into_string());
    let verifier = Arc::new(Verifier::from_tauri_pubkey(&key).unwrap());
    let seen = Mutex::new(Vec::new());
    release("1.0.0")
        .prepare(
            &Http::for_loopback_test().unwrap(),
            &verifier,
            &site.place(Patched::Asset),
            |p| seen.lock().unwrap().push(p),
        )
        .await
        .unwrap();
    let seen = seen.into_inner().unwrap();
    let total = Some(patch.len() as u64);
    assert!(matches!(seen[0], Progress::Downloading { total: t, .. } if t == total));
    assert_eq!(
        seen[seen.len() - 2..],
        [Progress::Patching, Progress::Verifying]
    );
}

#[test]
fn manifests() {
    let parse = |json: &str, platform| {
        parse_manifest(json, &Version::new(10, 1, 1), platform).map_err(|e| e.to_string())
    };
    // As published up to v10.1.1: without sizes and patches.
    let json = r#"{"version":"v11.0.0","notes":"Big release","platforms":{
        "linux-x86_64":{"signature":"sig","url":"https://example.org/x/Mumina_11.0.0_amd64.AppImage"}}}"#;
    let release = parse(json, Some("linux-x86_64")).unwrap().expect("newer");
    assert_eq!(release.version, Version::new(11, 0, 0));
    assert_eq!(release.notes.as_deref(), Some("Big release"));
    assert!(release.is_installable());
    assert_eq!(release.download_size(), None);
    assert!(!parse(json, None).unwrap().unwrap().is_installable());
    assert!(
        !parse(json, Some("windows-x86_64"))
            .unwrap()
            .unwrap()
            .is_installable()
    );
    assert!(
        parse(r#"{"version":"10.1.1","platforms":{}}"#, None)
            .unwrap()
            .is_none()
    );
    assert!(parse("{", None).is_err());
}

#[tokio::test]
async fn verified_manifest_uses_release_source_urls() {
    let site = Site::new("source").await;
    let key = STANDARD.encode(site.keys.pk.to_box().unwrap().into_string());
    let verifier = Arc::new(Verifier::from_tauri_pubkey(&key).unwrap());
    let sig = site.sign(ASSET, &site.new);
    // Point the manifest URL at a bogus host; `with_source` must ignore it and fetch from `site.base`.
    let json = serde_json::json!({
        "version": "2.0.0",
        "platforms": {
            PLATFORM: {
                "signature": sig,
                "url": format!("http://127.0.0.1:1/{ASSET}"),
                "size": site.new.len(),
            }
        }
    })
    .to_string();
    let manifest_sig = site.sign("latest.json", json.as_bytes());
    verifier
        .verify_bytes(json.as_bytes(), &manifest_sig, "latest.json")
        .expect("manifest signature verifies");
    assert!(
        verifier
            .verify_bytes(b"tampered", &manifest_sig, "latest.json")
            .is_err()
    );
    let source = mumina_update::ReleaseSource::from_base_url(&site.base);
    site.publish(&format!("download/v2.0.0/{ASSET}"), site.new.clone());
    let release = parse_manifest(&json, &Version::new(1, 0, 0), Some(PLATFORM))
        .unwrap()
        .unwrap()
        .with_source(source);
    let place = Place {
        installed: Some(site.dir.join("installed")),
        downloads: site.dir.clone(),
        prefix: "",
        patched: Patched::Asset,
    };
    let prepared = release
        .download(
            &Http::for_loopback_test().unwrap(),
            &verifier,
            &place,
            |_| {},
        )
        .await
        .expect("download from release source succeeds");
    assert_eq!(prepared, Prepared::Asset(site.dir.join(ASSET)));
    assert_eq!(
        *site.fetched.lock().unwrap(),
        vec![format!("download/v2.0.0/{ASSET}")]
    );
}
