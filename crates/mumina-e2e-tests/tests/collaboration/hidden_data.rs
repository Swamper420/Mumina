//! What a photo knows about where it was taken stays on the device that sends it.

use super::support::open_store;
use mumina_client_core::ClientController;
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

const SECRET: &[u8] = b"60.1699N 24.9384E";

/// A PNG's structure with a note in it.
fn photo() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [
        (b"IHDR", &[0u8; 13][..]),
        (b"tEXt", SECRET),
        (b"IDAT", b"the picture"),
        (b"IEND", b""),
    ] {
        png.extend((data.len() as u32).to_be_bytes());
        png.extend(kind);
        png.extend(data);
        png.extend([0; 4]);
    }
    png
}

fn tells(bytes: &[u8]) -> bool {
    bytes.windows(SECRET.len()).any(|w| w == SECRET)
}

#[tokio::test]
async fn the_server_never_sees_where_a_photo_was_taken() {
    let root = std::env::temp_dir().join(format!("mumina-hidden-{}", std::process::id()));
    let cert = generate_self_signed_cert(vec!["localhost".into()]).unwrap();
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let mut config = ServerConfig::default_with_data_dir(root.join("server"));
    config.listen_addr = ([127, 0, 0, 1], 0).into();
    let store = open_store(&config);
    let server =
        MuminaServer::bind(config, cert.cert_der.clone(), cert.key_pkcs8_der.clone()).unwrap();
    let addr = server.local_addr().unwrap();
    let (shutdown, shutdown_rx) = watch::channel(false);
    let task = tokio::spawn(server.run(shutdown_rx));

    let client = ClientController::open_in_dir(&root.join("client")).unwrap();
    super::connect(&client, &store, addr.port(), "Alice", &fingerprint).await;
    let path = root.join("home.png");
    std::fs::write(&path, photo()).unwrap();

    let mut settings = client.settings().await;
    assert!(settings.remove_hidden_data, "on by default");
    for removed in [true, false] {
        settings.remove_hidden_data = removed;
        client.update_settings(settings.clone()).await.unwrap();

        let pasted = client
            .upload_media_bytes(1, "home.png".into(), "image/png".into(), photo())
            .await
            .unwrap();
        let picked = client
            .upload_media_file(1, &path, Some("image/png".into()))
            .await
            .unwrap();
        for sent in [pasted, picked] {
            assert_eq!(sent.filename, "home.png");
            let arrived = client.download_media_bytes(&sent.media_id).await.unwrap();
            assert_eq!(tells(&arrived.bytes), !removed);
            assert!(arrived.bytes.windows(11).any(|w| w == b"the picture"));
        }
    }
    assert_eq!(std::fs::read(&path).unwrap(), photo(), "the original stays");

    client.disconnect().await;
    let _ = shutdown.send(true);
    let _ = task.await;
    let _ = std::fs::remove_dir_all(&root);
}
