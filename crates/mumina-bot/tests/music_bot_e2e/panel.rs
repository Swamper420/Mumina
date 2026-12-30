use super::*;
async fn wait_panel(
    panels: &BotPanels,
    bot: SessionId,
    what: &str,
    pred: impl Fn(&MusicPanel) -> bool,
) -> MusicPanel {
    let mut revision = panels.revision();
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if let Some(live) = panels.panel(bot) {
                let BotPanel::Music(music) = live.panel;
                if pred(&music) {
                    return music;
                }
            }
            revision.changed().await.expect("panel stream open");
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for the panel to show {what}"))
}

async fn ask(panels: &BotPanels, bot: SessionId, request: MusicRequest) -> BotPanelResponse {
    panels
        .request(
            bot,
            BotPanelRequest::Music(request),
            Duration::from_secs(10),
        )
        .await
        .expect("the bot answers")
}

fn done_text(response: BotPanelResponse) -> String {
    match response {
        BotPanelResponse::Done { message } => message.unwrap_or_default(),
        other => panic!("expected Done, got {other:?}"),
    }
}

fn titles(panel: &MusicPanel) -> Vec<&str> {
    panel.queue.iter().map(|t| t.title.as_str()).collect()
}

#[tokio::test]
async fn music_player_panel_controls_queue_playlists_and_history_e2e() {
    let server = TestServer::start("panel-srv").await;
    let (human, human_dir) = connect_human(&server, "panel-human", "PanelUser").await;

    let bot_dir = temp_dir("panel-bot");
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    let resolver = Arc::new(MockResolver::new());
    let core = Arc::new(
        MusicBotCore::new(
            MusicEngineConfig {
                prefetch_next: false,
                announce_tracks: false,
                ..MusicEngineConfig::default()
            },
            cache,
            Arc::clone(&resolver) as _,
        )
        .await,
    );
    let mut cfg = BotConfig::new_music("", "PanelBot", bot_dir.clone());
    cfg.invite_uri = Some(server.bot_invite().await);
    let bot = Arc::new(Bot::connect(cfg).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_id = bot.session_id();
    let engine = core.attach(Arc::clone(&bot), 1).await;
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

    // The bot publishes an idle player as soon as it is attached.
    let panels = human.open_bot_panels().await.expect("open panels");
    let idle = wait_panel(&panels, bot_id, "an idle player", |p| {
        p.status == MusicStatus::Stopped
    })
    .await;
    let warned = wait_panel(&panels, bot_id, "an old yt-dlp", |p| p.warning.is_some()).await;
    let warning = warned.warning.expect("warning");
    assert!(warning.starts_with("yt-dlp is "), "{warning}");
    assert!(idle.queue.is_empty());
    assert_eq!(idle.volume_pct, 50);
    assert_eq!(idle.command_prefix, "!");

    // A link starts playing at once when the bot is idle.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                sources: vec![MusicSource::Link {
                    url: "https://youtu.be/aaaaaaaaaaa".into(),
                }],
                placement: MusicPlacement::End,
                shuffle: false,
                ask_duplicates: true,
            },
        )
        .await,
    );
    assert_eq!(reply, "Playing \"Alpha Track\".");
    let playing = wait_panel(&panels, bot_id, "Alpha Track playing", |p| {
        p.status == MusicStatus::Playing && p.current.as_ref().is_some_and(|t| t.has_thumbnail)
    })
    .await;
    let alpha = playing.current.expect("current");
    assert_eq!(alpha.title, "Alpha Track");
    assert_eq!(alpha.artist.as_deref(), Some("Alpha Artist"));
    assert_eq!(
        alpha.requested_by, "PanelUser",
        "the server vouches for the sender"
    );
    assert_eq!(alpha.key, "youtube:aaaaaaaaaaa");

    // A search result goes right after the current song.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                sources: vec![MusicSource::Search {
                    query: "chill synthwave".into(),
                }],
                placement: MusicPlacement::Next,
                shuffle: false,
                ask_duplicates: true,
            },
        )
        .await,
    );
    assert!(reply.contains("Synthwave Chill"), "{reply}");
    wait_panel(&panels, bot_id, "two queued songs", |p| p.queue_total == 2).await;

    // Cover art comes back as a JPEG.
    match ask(
        &panels,
        bot_id,
        MusicRequest::Thumbnail {
            key: alpha.key.clone(),
            max_px: 96,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg }) => {
            assert_eq!(key, alpha.key);
            assert_eq!(&jpeg[..2], &[0xff, 0xd8], "JPEG magic");
        }
        other => panic!("expected a thumbnail, got {other:?}"),
    }

    // Transport and volume, reflected in the panel.
    done_text(ask(&panels, bot_id, MusicRequest::Pause).await);
    wait_panel(&panels, bot_id, "paused", |p| {
        p.status == MusicStatus::Paused
    })
    .await;
    done_text(ask(&panels, bot_id, MusicRequest::SetVolume { pct: 30 }).await);
    done_text(ask(&panels, bot_id, MusicRequest::SetRepeat(MusicRepeat::All)).await);
    let before = wait_panel(&panels, bot_id, "volume 30 and repeat all", |p| {
        p.volume_pct == 30 && p.repeat == MusicRepeat::All
    })
    .await;

    // Reorder: the current song keeps playing while it moves.
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::MoveQueued {
                entry_ids: vec![before.queue_ids[1]],
                revision: before.queue_revision,
                before: 0,
            },
        )
        .await,
    );
    let moved = wait_panel(&panels, bot_id, "Synthwave first", |p| {
        titles(p) == ["Synthwave Chill", "Alpha Track"]
    })
    .await;
    assert_eq!(moved.current_index, Some(1));
    assert_eq!(moved.queue_ids[0], before.queue_ids[1]);
    let page = ask(
        &panels,
        bot_id,
        MusicRequest::QueuePage {
            revision: moved.queue_revision,
            offset: 1,
            limit: 1,
        },
    )
    .await;
    assert!(
        matches!(page,BotPanelResponse::Music(MusicResponse::QueuePage{tracks,..}) if tracks.len()==1 && tracks[0].title=="Alpha Track")
    );
    let stale = panels
        .request(
            bot_id,
            BotPanelRequest::Music(MusicRequest::RemoveQueued {
                entry_ids: vec![before.queue_ids[0]],
                revision: before.queue_revision,
            }),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        matches!(stale,Err(ClientError::BotPanel(message)) if message.contains("Queue changed"))
    );

    // YouTube search returns multiple results and marks cached tracks.
    let search = async |music| {
        let request = MusicRequest::Search {
            query: "synthwave".into(),
            limit: 5,
            music,
        };
        match ask(&panels, bot_id, request).await {
            BotPanelResponse::Music(MusicResponse::SearchResults {
                query,
                tracks,
                artists,
                albums,
            }) => {
                assert_eq!(query, "synthwave");
                (tracks, artists, albums)
            }
            other => panic!("expected search results, got {other:?}"),
        }
    };
    let (found, artists, albums) = search(false).await;
    assert!(artists.is_empty() && albums.is_empty(), "videos only");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].title, "Synthwave Chill");
    assert_eq!(found[1].title, "Alpha Track");
    assert!(found[1].cached);

    // YouTube Music has songs, artists and albums.
    let (songs, artists, albums) = search(true).await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].title, "Alpha Track");
    assert_eq!(artists[0].name, "Mock Artist");
    assert_eq!(albums[0].title, "Roadtrip Mix");
    assert_eq!(albums[0].artist.as_deref(), Some("Mock Artist"));
    assert_eq!(albums[0].release.kind, Some(MusicReleaseKind::Ep));
    assert!(albums[0].has_thumbnail);

    // Save the queue as a playlist.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::CreatePlaylist {
                name: "Favourites".into(),
                from_queue: true,
                kind: MusicPlaylistKind::Playlist,
                artist: None,
            },
        )
        .await,
    );
    assert_eq!(reply, "Saved 2 songs as \"Favourites\".");
    let lists = match ask(&panels, bot_id, MusicRequest::Playlists).await {
        BotPanelResponse::Music(MusicResponse::Playlists(lists)) => lists,
        other => panic!("expected playlists, got {other:?}"),
    };
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].name, "Favourites");
    assert_eq!(lists[0].track_count, 2);
    assert_eq!(lists[0].created_by, "PanelUser");
    let duplicate = panels
        .request(
            bot_id,
            BotPanelRequest::Music(MusicRequest::CreatePlaylist {
                name: "favourites".into(),
                from_queue: false,
                kind: MusicPlaylistKind::Playlist,
                artist: None,
            }),
            Duration::from_secs(10),
        )
        .await;
    assert!(
        matches!(&duplicate, Err(ClientError::BotPanel(msg)) if msg.contains("already exists")),
        "{duplicate:?}"
    );

    // Artist channel search, release listing, and one-step playlist creation from a release link.
    let channels = match ask(
        &panels,
        bot_id,
        MusicRequest::SearchChannels {
            query: "Mock Artist".into(),
            limit: 5,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Channels { channels, .. }) => channels,
        other => panic!("expected channels, got {other:?}"),
    };
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].name, "Mock Artist");

    let (ch_name, releases) = match ask(
        &panels,
        bot_id,
        MusicRequest::ChannelReleases {
            channel_url: channels[0].url.clone(),
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::ChannelReleases {
            channel_name,
            releases,
        }) => (channel_name, releases),
        other => panic!("expected releases, got {other:?}"),
    };
    assert_eq!(ch_name, "Mock Artist");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].title, "Roadtrip Mix");

    let imported = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::CreatePlaylistFromLink {
                name: "Mock Artist - Roadtrip Mix".into(),
                url: releases[0].url.clone(),
                kind: MusicPlaylistKind::Album,
                artist: Some(ch_name.clone()),
                release: releases[0].release,
            },
        )
        .await,
    );
    assert_eq!(imported, "Saved 3 songs as \"Mock Artist - Roadtrip Mix\".");

    // Albums stay apart from handmade playlists, and have covers before anything was played.
    let lists = match ask(&panels, bot_id, MusicRequest::Playlists).await {
        BotPanelResponse::Music(MusicResponse::Playlists(lists)) => lists,
        other => panic!("expected playlists, got {other:?}"),
    };
    let album = &lists[1];
    assert_eq!(album.kind, MusicPlaylistKind::Album);
    assert_eq!(album.artist.as_deref(), Some("Mock Artist"));
    assert_eq!(album.title(), "Roadtrip Mix");
    assert_eq!(album.release.kind, Some(MusicReleaseKind::Ep));
    assert_eq!(album.release.year, Some(1999));
    assert_eq!(album.artist_key.as_deref(), Some("artist:mockartist"));
    assert_eq!(lists[0].artist_key, None);
    assert_eq!(lists[0].kind, MusicPlaylistKind::Playlist);
    assert!(!lists[0].cover_keys.is_empty());
    let cover = format!("album:{}:roadtripcove", album.id);
    assert_eq!(album.cover_keys, [cover], "the album's own cover");

    // The album is there now, so a check finds nothing; without it, it is new again.
    let missing = async || match ask(
        &panels,
        bot_id,
        MusicRequest::NewReleases {
            artist: "mock artist".into(),
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::ChannelReleases { releases, .. }) => releases,
        other => panic!("expected releases, got {other:?}"),
    };
    assert!(missing().await.is_empty());
    let album_id = album.id;
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::RenamePlaylist {
                playlist_id: album_id,
                name: "Renamed".into(),
            },
        )
        .await,
    );
    assert!(missing().await.is_empty(), "known by its link");
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::SetPlaylistKind {
                playlist_id: album_id,
                kind: MusicPlaylistKind::Playlist,
                artist: None,
                release: MusicReleaseInfo::default(),
            },
        )
        .await,
    );
    assert_eq!(missing().await.len(), 1);

    // Adding what is already coming up asks first, and nothing is added until answered.
    let again = |shuffle| MusicRequest::Enqueue {
        sources: vec![MusicSource::Playlist {
            playlist_id: album_id,
        }],
        placement: MusicPlacement::End,
        shuffle,
        ask_duplicates: true,
    };
    let held = async || match ask(&panels, bot_id, again(true)).await {
        BotPanelResponse::Music(MusicResponse::Duplicates {
            ticket,
            duplicates,
            total,
            titles,
        }) => {
            assert_eq!((duplicates, total), (1, 3));
            assert_eq!(titles, ["Alpha Track"]);
            ticket
        }
        other => panic!("expected a question, got {other:?}"),
    };
    let ticket = held().await;
    let answer = |ticket, choice| MusicRequest::ResolveDuplicates { ticket, choice };
    assert_eq!(
        done_text(ask(&panels, bot_id, answer(ticket, MusicDuplicates::Skip)).await),
        "Added 2 songs to the queue."
    );
    let grown = wait_panel(&panels, bot_id, "only the new songs", |p| {
        p.queue_total == 4
    })
    .await;
    let stale = panels
        .request(
            bot_id,
            BotPanelRequest::Music(answer(ticket, MusicDuplicates::AddAll)),
            Duration::from_secs(5),
        )
        .await;
    assert!(stale.is_err(), "a question is answered once");
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::RemoveQueued {
                entry_ids: grown.queue_ids[2..].to_vec(),
                revision: grown.queue_revision,
            },
        )
        .await,
    );
    let moved = wait_panel(&panels, bot_id, "two songs again", |p| p.queue_total == 2).await;

    // History and library list what played and what is saved.
    match ask(
        &panels,
        bot_id,
        MusicRequest::History {
            offset: 0,
            limit: 50,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::History { entries, total }) => {
            assert_eq!(total, 1);
            assert_eq!(entries[0].track.title, "Alpha Track");
            assert!(entries[0].track.cached);
            assert_eq!(entries[0].track.requested_by, "PanelUser");
        }
        other => panic!("expected history, got {other:?}"),
    }
    let library_id = match ask(
        &panels,
        bot_id,
        MusicRequest::Library {
            query: "alpha".into(),
            sort: MusicLibrarySort::MostPlayed,
            offset: 0,
            limit: 50,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Library { entries, total, .. }) => {
            assert_eq!(total, 1);
            assert_eq!(entries[0].play_count, 1);
            entries[0].id
        }
        other => panic!("expected library, got {other:?}"),
    };

    // A saved song downloads in pieces, byte for byte.
    let copy_path = bot_dir.join("alpha-copy");
    let progress = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&progress);
    let observer = TransferObserver {
        on_progress: Some(Arc::new(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        })),
        ..TransferObserver::default()
    };
    let copy = panels
        .download_song_file(bot_id, &alpha.key, &copy_path, &observer)
        .await
        .expect("download the saved song");
    let original = stereo_tone_wav(440.0, 0.0, 5.0);
    assert_eq!(copy.file_name, "Alpha Artist - Alpha Track.wav");
    assert_eq!(copy.byte_len, original.len() as u64);
    assert!(
        std::fs::read(&copy_path).expect("read the copy") == original,
        "the copy matches the bot's file"
    );
    assert!(
        progress.load(Ordering::SeqCst) >= 2,
        "a song larger than one chunk reports progress per chunk"
    );
    let missing = panels
        .download_song_file(bot_id, "youtube:notsaved000", &copy_path, &observer)
        .await;
    assert!(
        matches!(&missing, Err(ClientError::BotPanel(msg)) if msg.contains("not saved")),
        "{missing:?}"
    );

    // Clear, then play the saved playlist and a library song "now".
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::ClearQueue {
                scope: MusicClear::All,
                revision: moved.queue_revision,
            },
        )
        .await,
    );
    let empty = wait_panel(&panels, bot_id, "an empty queue", |p| p.queue_total == 0).await;
    assert_eq!(empty.undo.as_deref(), Some("2 songs"));
    let reply = done_text(ask(&panels, bot_id, MusicRequest::UndoQueue).await);
    assert_eq!(reply, "Brought back 2 songs.");
    let back = wait_panel(&panels, bot_id, "the queue back", |p| p.queue_total == 2).await;
    assert_eq!(titles(&back), ["Synthwave Chill", "Alpha Track"]);
    assert_eq!((back.current_index, back.undo), (Some(1), None));
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::ClearQueue {
                scope: MusicClear::All,
                revision: back.queue_revision,
            },
        )
        .await,
    );
    wait_panel(&panels, bot_id, "an empty queue", |p| {
        p.queue_total == 0 && p.status == MusicStatus::Stopped
    })
    .await;
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                sources: vec![MusicSource::Playlist {
                    playlist_id: lists[0].id,
                }],
                placement: MusicPlacement::End,
                shuffle: false,
                ask_duplicates: true,
            },
        )
        .await,
    );
    assert_eq!(reply, "Playing 2 songs.");
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                sources: vec![MusicSource::Library {
                    track_id: library_id,
                }],
                placement: MusicPlacement::Now,
                shuffle: false,
                ask_duplicates: true,
            },
        )
        .await,
    );
    let now = wait_panel(&panels, bot_id, "Alpha playing now", |p| {
        p.queue_total == 3 && p.current_index == Some(1) && p.status == MusicStatus::Playing
    })
    .await;
    assert_eq!(
        titles(&now),
        ["Synthwave Chill", "Alpha Track", "Alpha Track"]
    );
    assert_eq!(
        resolver.download_calls.load(Ordering::SeqCst),
        2,
        "saved songs replay from the cache"
    );

    // Requests to sessions without a panel fail cleanly, and people cannot publish panels.
    let human_id = human.session_id();
    let refused = panels
        .request(
            human_id,
            BotPanelRequest::Music(MusicRequest::Pause),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        matches!(refused, Err(ClientError::BotPanel(_))),
        "{refused:?}"
    );
    panels
        .publish(BotPanel::Music(MusicPanel::default()))
        .await
        .expect("frame sent");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(panels.panel(human_id).is_none(), "only bots publish panels");

    // The panel disappears when the bot leaves.
    pump_task.abort();
    drop(engine);
    if let Ok(bot) = Arc::try_unwrap(bot) {
        bot.disconnect().await;
    }
    let mut revision = panels.revision();
    tokio::time::timeout(Duration::from_secs(8), async {
        while panels.panel(bot_id).is_some() {
            revision.changed().await.expect("panel stream open");
        }
    })
    .await
    .expect("the bot's panel is removed when it disconnects");

    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}

#[tokio::test]
async fn the_queue_survives_a_bot_restart() {
    let server = TestServer::start("restart-srv").await;
    let (human, human_dir) = connect_human(&server, "restart-human", "Listener").await;
    let bot_dir = temp_dir("restart-bot");
    let resolver = Arc::new(MockResolver::new());
    let start = async |invite: Option<String>| {
        let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
        let config = MusicEngineConfig {
            prefetch_next: false,
            announce_tracks: false,
            ..MusicEngineConfig::default()
        };
        let core = Arc::new(MusicBotCore::new(config, cache, Arc::clone(&resolver) as _).await);
        let server_link = format!(
            "mumina://127.0.0.1:{}#{}",
            server.port,
            mumina_crypto::format_cert_fingerprint(&server.fingerprint)
        );
        let mut cfg = BotConfig::new_music(&server_link, "RestartBot", bot_dir.clone());
        cfg.invite_uri = invite;
        let bot = Arc::new(Bot::connect(cfg).await.expect("bot connect"));
        bot.join_channel(Some(1)).await.expect("bot join");
        let engine = core.attach(Arc::clone(&bot), 1).await;
        let pump_bot = Arc::clone(&bot);
        let pump = tokio::spawn(async move {
            while let Some(ev) = pump_bot.next_event().await {
                engine.handle_event(ev).await;
            }
        });
        (bot, core, pump)
    };
    let panels = human.open_bot_panels().await.expect("open panels");

    let (bot, core, pump) = start(Some(server.bot_invite().await)).await;
    let id = bot.session_id();
    wait_panel(&panels, id, "an idle player", |p| p.queue.is_empty()).await;
    let enqueue = MusicRequest::Enqueue {
        sources: vec![MusicSource::Link {
            url: "https://www.youtube.com/playlist?list=PLroadtrip".into(),
        }],
        placement: MusicPlacement::End,
        shuffle: false,
        ask_duplicates: false,
    };
    done_text(ask(&panels, id, enqueue).await);
    done_text(ask(&panels, id, MusicRequest::Next).await);
    let before = wait_panel(&panels, id, "the second song", |p| {
        p.current_index == Some(1) && p.status == MusicStatus::Playing
    })
    .await;
    assert_eq!(before.queue_total, 3);
    // Killed without a goodbye: only what the background task stored is left.
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    pump.abort();
    let _ = pump.await;
    drop((bot, core));

    let (bot, core, pump) = start(None).await;
    let id = bot.session_id();
    let after = wait_panel(&panels, id, "the restored queue", |p| p.queue_total == 3).await;
    assert_eq!(after.status, MusicStatus::Stopped, "waits for someone");
    assert_eq!(after.current_index, Some(1));
    assert_eq!(titles(&after), titles(&before));
    assert_eq!(after.queue[0].requested_by, "Listener");
    done_text(ask(&panels, id, MusicRequest::Resume).await);
    let playing = wait_panel(&panels, id, "the same song playing", |p| {
        p.status == MusicStatus::Playing && p.current_index == Some(1)
    })
    .await;

    // A cleared queue stays cleared, also when stored on the way out.
    let clear = MusicRequest::ClearQueue {
        scope: MusicClear::All,
        revision: playing.queue_revision,
    };
    done_text(ask(&panels, id, clear).await);
    core.save_queue().await.expect("save");
    pump.abort();
    let _ = pump.await;
    drop((bot, core));
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    assert!(cache.load_queue().await.expect("load").songs.is_empty());

    drop(panels);
    drop(human);
    server.stop().await;
    let _ = std::fs::remove_dir_all(human_dir);
    let _ = std::fs::remove_dir_all(bot_dir);
}
