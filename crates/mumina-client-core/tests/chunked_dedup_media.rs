//! End-to-end tests for 5 GiB / 100 GiB server defaults, SHA-256 content deduplication
//! (zero extra disk space + ref-counted deletion), chunked uploads & downloads with progress,
//! and streaming range playback over `StreamKind::MediaDownloadChunked`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use mumina_client_core::{
    ClientController, ConnectRequest, ConnectResult, DecodedPixelFormat, MediaFramePull,
    MediaPlayerCommand, TransferControl, TransferObserver, TransferPhase, TransferProgress,
    media_playback_status,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-chunked-{tag}-{}", std::process::id()))
}

async fn connect(ctrl: &ClientController, port: u16, password: &str, fingerprint: &str) {
    let res = ctrl
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(fingerprint.to_string()),
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("connect");
    assert!(matches!(res, ConnectResult::Connected { .. }));
}

#[test]
fn server_defaults_are_5gib_upload_and_100gib_storage() {
    let cfg = ServerConfig::default_with_data_dir(PathBuf::from("/tmp/mumina"), "hash".into());
    assert_eq!(cfg.max_upload_bytes, 5 * 1024 * 1024 * 1024);
    assert_eq!(cfg.max_media_storage_bytes, 100 * 1024 * 1024 * 1024);
}

#[tokio::test]
async fn chunked_upload_download_and_sha256_deduplication_end_to_end() {
    let password = "chunked-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let cli_dir = temp_dir("client");
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }

    // 1.3 MiB payload spans multiple 512 KiB wire chunks and 64 KiB AEAD blocks.
    let payload: Vec<u8> = (0u8..=251)
        .cycle()
        .take(1_350_000)
        .enumerate()
        .map(|(i, b)| b.wrapping_add((i / 257) as u8))
        .collect();

    // Set storage quota to 1.5x payload so a second *unique* upload would fail,
    // proving deduplication consumes 0 extra quota bytes!
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    cfg.max_upload_bytes = 5 * 1024 * 1024;
    cfg.max_media_storage_bytes = (payload.len() as u64) + 200_000;

    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ctrl = ClientController::open_in_dir(&cli_dir).expect("open client");
    connect(&ctrl, port, password, &cert_fp).await;

    let file1 = cli_dir.join("clip_a.bin");
    let file2 = cli_dir.join("clip_b_copy.bin");
    std::fs::write(&file1, &payload).expect("write file1");
    std::fs::write(&file2, &payload).expect("write file2");

    // First upload: streams chunks and reports Hashing + Uploading progress.
    let events1 = Arc::new(Mutex::new(Vec::<TransferProgress>::new()));
    let ev1_cb = Arc::clone(&events1);
    let obs1 = TransferObserver {
        control: None,
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            ev1_cb.lock().expect("lock").push(p);
        })),
    };
    let out1 = ctrl
        .upload_to_library_with_progress(1, &file1, &obs1)
        .await
        .expect("first upload");
    assert!(!out1.deduplicated);
    assert_eq!(out1.meta.byte_len, payload.len() as u64);
    {
        let log = events1.lock().expect("lock");
        assert!(log.iter().any(|p| p.phase == TransferPhase::Hashing));
        assert!(log.iter().any(|p| p.phase == TransferPhase::Uploading));
        assert_eq!(log.last().map(|p| p.bytes_done), Some(payload.len() as u64));
    }

    let enc_count = || -> usize {
        std::fs::read_dir(srv_dir.join("media"))
            .expect("read media dir")
            .filter_map(Result::ok)
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext == "enc")
            })
            .count()
    };
    assert_eq!(enc_count(), 1, "exactly one encrypted blob on disk");

    // Second upload of identical bytes under a different name & channel:
    // MUST deduplicate immediately and fit inside the tight 1.5x storage quota!
    let events2 = Arc::new(Mutex::new(Vec::<TransferProgress>::new()));
    let ev2_cb = Arc::clone(&events2);
    let obs2 = TransferObserver {
        control: None,
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            ev2_cb.lock().expect("lock").push(p);
        })),
    };
    let out2 = ctrl
        .upload_to_library_with_progress(2, &file2, &obs2)
        .await
        .expect("deduplicated upload");
    assert!(out2.deduplicated, "second identical file must deduplicate");
    assert_ne!(out1.meta.media_id, out2.meta.media_id);
    assert_eq!(enc_count(), 1, "still only one encrypted blob on disk");
    assert!(
        events2
            .lock()
            .expect("lock")
            .iter()
            .any(|p| p.phase == TransferPhase::Deduplicated)
    );

    // Chunked download with progress reporting for the deduplicated second media_id.
    let dl_events = Arc::new(Mutex::new(Vec::<TransferProgress>::new()));
    let dl_cb = Arc::clone(&dl_events);
    let dl_obs = TransferObserver {
        control: None,
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            dl_cb.lock().expect("lock").push(p);
        })),
    };
    let saved = ctrl
        .save_media_to_downloads_with_progress(&out2.meta.media_id, &dl_obs)
        .await
        .expect("chunked download");
    assert_eq!(saved.byte_len, payload.len() as u64);
    let downloaded_bytes = std::fs::read(&saved.path).expect("read downloaded");
    assert_eq!(downloaded_bytes, payload);
    assert!(
        dl_events
            .lock()
            .expect("lock")
            .iter()
            .any(|p| p.phase == TransferPhase::Downloading && p.bytes_done == payload.len() as u64)
    );

    // Removing the first library file must KEEP the shared blob alive for the second file.
    ctrl.remove_shared_file(out1.meta.media_id.clone())
        .await
        .expect("remove first");
    assert_eq!(enc_count(), 1, "shared blob kept while second ref lives");

    let saved_after = ctrl
        .save_media_to_downloads(&out2.meta.media_id)
        .await
        .expect("second file still downloadable");
    assert_eq!(std::fs::read(&saved_after.path).expect("read"), payload);

    // Removing the last referencing file frees the physical `.enc` blob from disk.
    ctrl.remove_shared_file(out2.meta.media_id.clone())
        .await
        .expect("remove second");
    assert_eq!(enc_count(), 0, "blob removed once last ref is gone");

    // Now a fresh unique file fits within the quota again!
    let mut unique = payload.clone();
    unique[0] ^= 0xFF;
    let file3 = cli_dir.join("unique.bin");
    std::fs::write(&file3, &unique).expect("write unique");
    let out3 = ctrl
        .upload_to_library_with_progress(1, &file3, &TransferObserver::default())
        .await
        .expect("unique upload after quota freed");
    assert!(!out3.deduplicated);
    assert_eq!(enc_count(), 1);

    ctrl.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn streaming_media_player_plays_and_seeks_over_chunked_download() {
    if media_playback_status().is_err() {
        return;
    }
    let password = "stream-play-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("stream-server");
    let cli_dir = temp_dir("stream-client");
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ctrl = ClientController::open_in_dir(&cli_dir).expect("open client");
    connect(&ctrl, port, password, &cert_fp).await;

    // Synthesize a >700 KiB Y4M clip (160x120, 25 frames at 10 fps = 2.5 s) so it spans
    // multiple 512 KiB streaming blocks in RemoteMediaReader.
    let (w, h) = (160usize, 120usize);
    let mut y4m = format!("YUV4MPEG2 W{w} H{h} F10:1 Ip A1:1 C420jpeg\n").into_bytes();
    for i in 0..25u8 {
        y4m.extend_from_slice(b"FRAME\n");
        y4m.extend(std::iter::repeat_n(16 + i.saturating_mul(8), w * h));
        y4m.extend(std::iter::repeat_n(128u8, w * h / 2));
    }
    assert!(y4m.len() > 700_000);

    let meta = ctrl
        .upload_media_bytes(1, "clip.y4m".into(), "video/x-yuv4mpeg".into(), y4m)
        .await
        .expect("upload y4m");

    let info = ctrl
        .open_media_player(&meta.media_id, 160, 120, DecodedPixelFormat::Rgba, false)
        .await
        .expect("open streaming media player");
    assert!(info.has_video);
    assert_eq!((info.width, info.height), (160, 120));

    let pid = info.player_id;
    let first = tokio::task::spawn_blocking({
        let hub = ctrl.media_player_hub();
        move || hub.pull(pid, 0, std::time::Duration::from_secs(3))
    })
    .await
    .expect("pull task");
    let first_counter = match first {
        MediaFramePull::Frame(f) => {
            assert_eq!((f.width, f.height), (160, 120));
            f.counter
        }
        other => panic!("expected first decoded frame, got {other:?}"),
    };

    // Seek past the first 512 KiB block boundary to verify O(1) ranged chunk seeks.
    ctrl.media_player_control(pid, MediaPlayerCommand::Seek { position_ms: 1500 })
        .expect("seek");
    let after_seek = tokio::task::spawn_blocking({
        let hub = ctrl.media_player_hub();
        move || hub.pull(pid, first_counter, std::time::Duration::from_secs(3))
    })
    .await
    .expect("pull after seek");
    assert!(
        matches!(after_seek, MediaFramePull::Frame(_)),
        "expected frame after seek, got {after_seek:?}"
    );

    ctrl.close_media_player(pid);
    ctrl.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn pause_resume_and_speed_limiters_work_on_uploads_and_downloads() {
    let password = "limit-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("limit-server");
    let cli_dir = temp_dir("limit-client");
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ctrl = Arc::new(ClientController::open_in_dir(&cli_dir).expect("open client"));
    connect(&ctrl, port, password, &cert_fp).await;

    // Persist and apply 512 KiB/s upload and download limits.
    let snap = ctrl
        .set_transfer_speed_limits(512, 512)
        .await
        .expect("set limits");
    assert_eq!(snap.settings.upload_speed_limit_kib_s, 512);
    assert_eq!(snap.settings.download_speed_limit_kib_s, 512);

    // 256 KiB at 512 KiB/s should take ~500 ms (well above loopback ~1 ms).
    let payload: Vec<u8> = (0u8..=255).cycle().take(256 * 1024).collect();
    let src_path = cli_dir.join("paced.bin");
    std::fs::write(&src_path, &payload).expect("write");

    // Start upload paused, confirm it stays paused, then resume and verify pacing + integrity.
    let up_ctl = TransferControl::new();
    up_ctl.pause();
    let up_obs = TransferObserver {
        control: Some(Arc::clone(&up_ctl)),
        speed_limit_bps: None,
        on_progress: None,
    };
    let c_up = Arc::clone(&ctrl);
    let p_up = src_path.clone();
    let up_task = tokio::spawn(async move {
        c_up.upload_to_library_with_progress(1, &p_up, &up_obs)
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    assert!(!up_task.is_finished(), "paused upload must not finish");

    let t0 = std::time::Instant::now();
    up_ctl.resume();
    let out = up_task.await.expect("upload join").expect("upload resumed");
    assert!(
        t0.elapsed() >= std::time::Duration::from_millis(300),
        "upload speed limiter should pace 256 KiB at 512 KiB/s (elapsed {:?})",
        t0.elapsed()
    );

    // Start download paused, confirm it waits, then resume and verify pacing + byte-exact content.
    let dl_ctl = TransferControl::new();
    dl_ctl.pause();
    let dl_obs = TransferObserver {
        control: Some(Arc::clone(&dl_ctl)),
        speed_limit_bps: None,
        on_progress: None,
    };
    let c_dl = Arc::clone(&ctrl);
    let media_id = out.meta.media_id.clone();
    let dl_task = tokio::spawn(async move {
        c_dl.save_media_to_downloads_with_progress(&media_id, &dl_obs)
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    assert!(!dl_task.is_finished(), "paused download must not finish");

    let t1 = std::time::Instant::now();
    dl_ctl.resume();
    let saved = dl_task
        .await
        .expect("download join")
        .expect("download resumed");
    assert!(
        t1.elapsed() >= std::time::Duration::from_millis(300),
        "download speed limiter should pace 256 KiB at 512 KiB/s (elapsed {:?})",
        t1.elapsed()
    );
    assert_eq!(std::fs::read(&saved.path).expect("read"), payload);

    ctrl.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    for d in [&srv_dir, &cli_dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}
