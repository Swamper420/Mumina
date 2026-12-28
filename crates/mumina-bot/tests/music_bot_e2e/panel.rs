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
    assert!(idle.queue.is_empty());
    assert_eq!(idle.volume_pct, 50);
    assert_eq!(idle.command_prefix, "!");

    // A link starts playing at once when the bot is idle.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                source: MusicSource::Link {
                    url: "https://youtu.be/aaaaaaaaaaa".into(),
                },
                placement: MusicPlacement::End,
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
                source: MusicSource::Search {
                    query: "chill synthwave".into(),
                },
                placement: MusicPlacement::Next,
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
                entry_id: before.queue_ids[1],
                revision: before.queue_revision,
                to: 0,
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
    let found = match ask(
        &panels,
        bot_id,
        MusicRequest::Search {
            query: "synthwave".into(),
            limit: 5,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::SearchResults { query, tracks }) => {
            assert_eq!(query, "synthwave");
            tracks
        }
        other => panic!("expected search results, got {other:?}"),
    };
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].title, "Synthwave Chill");
    assert_eq!(found[1].title, "Alpha Track");
    assert!(found[1].cached);

    // Save the queue as a playlist.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::CreatePlaylist {
                name: "Favourites".into(),
                from_queue: true,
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
            },
        )
        .await,
    );
    assert_eq!(imported, "Saved 3 songs as \"Mock Artist - Roadtrip Mix\".");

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
                revision: moved.queue_revision,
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
                source: MusicSource::Playlist {
                    playlist_id: lists[0].id,
                },
                placement: MusicPlacement::End,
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
                source: MusicSource::Library {
                    track_id: library_id,
                },
                placement: MusicPlacement::Now,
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
