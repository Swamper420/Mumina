//! Signatures made by `tauri signer sign` (the release workflow's signer) with a throwaway key.
//! Only the public key is kept as a fixture.

use std::path::PathBuf;

use mumina_update::Verifier;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("fixture")
}

fn test_verifier() -> Verifier {
    Verifier::from_tauri_pubkey(&read("test.key.pub")).expect("test key parses")
}

#[test]
fn accepts_a_tauri_signature() {
    test_verifier()
        .verify_file(
            &fixture("payload.bin"),
            &read("payload.bin.sig"),
            "payload.bin",
        )
        .expect("valid signature");
}

#[test]
fn rejects_tampered_data() {
    let dir = std::env::temp_dir().join(format!("mumina-update-sig-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tampered = dir.join("payload.bin");
    let mut data = std::fs::read(fixture("payload.bin")).unwrap();
    data[0] ^= 1;
    std::fs::write(&tampered, data).unwrap();
    let result = test_verifier().verify_file(&tampered, &read("payload.bin.sig"), "payload.bin");
    std::fs::remove_dir_all(&dir).ok();
    assert!(result.is_err(), "tampered data must fail");
}

#[test]
fn rejects_a_signature_for_another_file_name() {
    let err = test_verifier()
        .verify_file(
            &fixture("payload.bin"),
            &read("payload.bin.sig"),
            "mumina-server-linux-x86_64.tar.gz",
        )
        .expect_err("wrong file name must fail");
    assert!(err.to_string().contains("different file"), "{err}");
}

#[test]
fn rejects_a_signature_from_another_key() {
    // The real release key did not sign the fixture.
    assert!(
        Verifier::release()
            .unwrap()
            .verify_file(
                &fixture("payload.bin"),
                &read("payload.bin.sig"),
                "payload.bin"
            )
            .is_err()
    );
}

#[test]
fn rejects_garbage() {
    let v = test_verifier();
    assert!(
        v.verify_file(&fixture("payload.bin"), "not base64!", "payload.bin")
            .is_err()
    );
    assert!(Verifier::from_tauri_pubkey("bm90IGEga2V5").is_err());
}

#[test]
fn release_key_matches_the_desktop_updater_key() {
    if option_env!("MUMINA_UPDATE_PUBKEY").is_some_and(|k| !k.is_empty()) {
        return;
    }
    let conf = include_str!("../../../apps/desktop/src-tauri/tauri.conf.json");
    let json: serde_json::Value = serde_json::from_str(conf).unwrap();
    assert_eq!(
        json["plugins"]["updater"]["pubkey"].as_str(),
        Some(mumina_update::RELEASE_PUBKEY),
        "keep RELEASE_PUBKEY in step with the desktop updater key"
    );
}
