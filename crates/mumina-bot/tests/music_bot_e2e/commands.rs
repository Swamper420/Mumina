use super::*;
#[tokio::test]
async fn music_bot_commands_caching_and_stereo_playback_e2e() {
    let server = TestServer::start("music-srv").await;
    let (human, human_dir) = connect_human(&server, "music-human", "DJHuman").await;

    let bot_dir = temp_dir("music-bot");
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    let resolver = Arc::new(MockResolver::new());
    let core = Arc::new(
        MusicBotCore::new(
            MusicEngineConfig {
                prefix: "!".into(),
                default_volume_pct: 50,
                max_playlist_items: 50,
                prefetch_next: false, // deterministic download count assertions
                thumbnails: true,
                normalize_loudness: true,
                autostop_when_empty: true,
                announce_tracks: true,
            },
            cache,
            Arc::clone(&resolver) as _,
        )
        .await,
    );

    let mut cfg = BotConfig::new_music("", "MusicBot", bot_dir.clone());
    cfg.invite_uri = Some(server.bot_invite().await);

    let bot = Arc::new(Bot::connect(cfg).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_pk = bot.account_id();
    let engine = core.attach(Arc::clone(&bot), 1).await;

    // Pump bot events in the background just like the real binary.
    let pump_bot = Arc::clone(&bot);
    let pump_engine = engine.clone();
    let pump_task = tokio::spawn(async move {
        while let Some(ev) = pump_bot.next_event().await {
            if matches!(ev, BotEvent::Disconnected { .. }) {
                break;
            }
            pump_engine.handle_event(ev).await;
        }
    });

    // 1. !url adds Alpha Track, downloads once, caches locally (with 512px thumbnail & loudness
    //    gain), and starts stereo playback with thumbnail attached in chat.
    human
        .send_chat_message(1, "!url https://youtu.be/aaaaaaaaaaa".into(), None)
        .await
        .expect("send !url");
    let play_msg = wait_bot_message(&human, bot_pk, "Playing (#1/1): Alpha Track").await;
    assert!(play_msg.body.contains("Alpha Track"));
    let play_att = play_msg
        .attachments
        .first()
        .expect("Playing announcement should attach 512px thumbnail");
    assert_eq!(play_att.mime_type, "image/jpeg");
    assert_eq!(resolver.resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 1);

    // Verify loudness gain & cached thumbnail were persisted in SQLite.
    let cached_alpha = core
        .cache()
        .lookup_by_key("youtube:aaaaaaaaaaa".into())
        .await
        .expect("cache lookup")
        .expect("cached alpha");
    assert!(cached_alpha.gain_db.is_some());
    assert!(
        cached_alpha
            .thumb_path
            .as_ref()
            .is_some_and(|p| p.is_file())
    );

    // Verify stereo voice datagrams are actively arriving from the music bot.
    let dgram = tokio::time::timeout(Duration::from_secs(3), human.recv_voice_datagram())
        .await
        .expect("datagram timeout")
        .expect("datagram");
    let (primary, _) =
        mumina_protocol::decode_red_payload(dgram.flags, dgram.opus_payload).expect("red decode");
    assert_eq!(opus_packet_channels(&primary), Some(2));

    // 2. !now / !np displays current song and reuses the uploaded thumbnail media_id.
    human
        .send_chat_message(1, "!np".into(), None)
        .await
        .expect("send !np");
    let np_msg = wait_bot_message(&human, bot_pk, "Now playing (#1/1): Alpha Track").await;
    assert!(np_msg.body.contains("vol 50%"));
    assert_eq!(
        np_msg.attachments.first().map(|a| a.media_id.as_str()),
        Some(play_att.media_id.as_str()),
        "!np should reuse the uploaded thumbnail attachment instead of re-uploading"
    );

    // 3. !volume gets and updates volume immediately.
    human
        .send_chat_message(1, "!volume".into(), None)
        .await
        .expect("send !volume");
    wait_bot_reply(&human, bot_pk, "Volume: 50%").await;

    human
        .send_chat_message(1, "!volume 80".into(), None)
        .await
        .expect("send !volume 80");
    wait_bot_reply(&human, bot_pk, "Volume set to 80%.").await;
    assert_eq!(bot.volume_pct(), 80);

    // 4. !pause pauses, !p resumes.
    human
        .send_chat_message(1, "!pause".into(), None)
        .await
        .expect("send !pause");
    wait_bot_reply(&human, bot_pk, "Paused: Alpha Track").await;
    assert!(bot.is_paused());

    human
        .send_chat_message(1, "!p".into(), None)
        .await
        .expect("send !p");
    wait_bot_reply(&human, bot_pk, "Resumed: Alpha Track").await;
    assert!(!bot.is_paused());

    // 5. !yplay adds first YouTube search result to playlist (#2).
    human
        .send_chat_message(1, "!yplay synthwave chill".into(), None)
        .await
        .expect("send !yplay");
    wait_bot_reply(&human, bot_pk, "Queued #2: Synthwave Chill").await;
    assert_eq!(resolver.search_calls.load(Ordering::SeqCst), 1);

    // 6. !playlist with offset=2 adds items starting from #2 of the playlist (#3 and #4).
    human
        .send_chat_message(
            1,
            "!playlist https://youtube.com/playlist?list=PLTEST 2".into(),
            None,
        )
        .await
        .expect("send !playlist");
    let pl_reply = wait_bot_reply(&human, bot_pk, "Added 2 tracks from \"Roadtrip Mix\"").await;
    assert!(pl_reply.contains("starting at #2"));
    assert!(pl_reply.contains("queue #3-#4"));

    // 7. !queue shows all 4 playlist entries with current marker.
    human
        .send_chat_message(1, "!queue".into(), None)
        .await
        .expect("send !queue");
    let q_reply = wait_bot_reply(&human, bot_pk, "Playlist (4 tracks").await;
    assert!(q_reply.contains("▶ 1. Alpha Track"));
    assert!(q_reply.contains("2. Synthwave Chill"));
    assert!(q_reply.contains("3. Playlist Song Two"));
    assert!(q_reply.contains("4. Playlist Song Three"));

    // 8. !skip jumps to #2 (Synthwave Chill) and downloads it.
    human
        .send_chat_message(1, "!skip".into(), None)
        .await
        .expect("send !skip");
    wait_bot_reply(&human, bot_pk, "Playing (#2/4): Synthwave Chill").await;
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 2);

    // 9. !play 1 jumps back to #1 (Alpha Track) from local cache without re-downloading!
    human
        .send_chat_message(1, "!play 1".into(), None)
        .await
        .expect("send !play 1");
    let replay = wait_bot_reply(&human, bot_pk, "Playing (#1/4): Alpha Track").await;
    assert!(
        replay.contains("[saved]"),
        "replaying cached song must indicate local cache hit: {replay}"
    );
    assert_eq!(
        resolver.download_calls.load(Ordering::SeqCst),
        2,
        "must NOT re-download already cached song"
    );

    // 10. Requesting the same YouTube video via a different URL variant hits cache OFFLINE
    // (zero additional resolve_url or download_audio calls!).
    human
        .send_chat_message(
            1,
            "!url https://music.youtube.com/watch?v=aaaaaaaaaaa&t=30".into(),
            None,
        )
        .await
        .expect("send !url variant");
    let queued_cached = wait_bot_reply(&human, bot_pk, "Queued #5: Alpha Track").await;
    assert!(queued_cached.contains("[saved]"));
    assert_eq!(resolver.resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 2);

    // 11. !cache lists saved songs, and leaving the voice channel triggers auto-stop!
    human
        .send_chat_message(1, "!cache".into(), None)
        .await
        .expect("send !cache");
    let cache_reply = wait_bot_reply(&human, bot_pk, "Saved songs (2 total").await;
    assert!(cache_reply.contains("Alpha Track"));
    assert!(cache_reply.contains("Synthwave Chill"));

    // Last human leaves the voice channel -> bot automatically stops playback!
    human.join_channel(None).await.expect("human leave voice");
    wait_bot_reply(
        &human,
        bot_pk,
        "Everyone left the channel — stopped playback.",
    )
    .await;
    tokio::time::timeout(Duration::from_secs(2), async {
        while bot.is_speaking() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bot should stop speaking after empty-channel autostop");

    // Rejoin, resume with !play, and verify explicit !stop still works.
    human.join_channel(Some(1)).await.expect("human rejoin");
    human
        .send_chat_message(1, "!play".into(), None)
        .await
        .expect("send !play");
    wait_bot_reply(&human, bot_pk, "Playing (#1/5): Alpha Track").await;

    human
        .send_chat_message(1, "!stop".into(), None)
        .await
        .expect("send !stop");
    wait_bot_reply(&human, bot_pk, "Stopped playback.").await;

    // Words after !play are a song on YouTube Music. The queue was idle, so it starts at once.
    human
        .send_chat_message(1, "!play alpha track".into(), None)
        .await
        .expect("send !play");
    wait_bot_reply(&human, bot_pk, "#6").await;
    assert_eq!(resolver.search_calls.load(Ordering::SeqCst), 2);

    pump_task.abort();
    drop(engine);
    if let Ok(bot) = Arc::try_unwrap(bot) {
        bot.disconnect().await;
    }
    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}
