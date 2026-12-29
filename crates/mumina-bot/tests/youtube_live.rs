//! Live checks of artist release discovery against real YouTube. They need network access and
//! `yt-dlp` in PATH, so they only run on request:
//!
//! ```text
//! cargo test -p mumina-bot --test youtube_live -- --ignored --nocapture
//! ```

use mumina_bot::music::library::same_artist;
use mumina_bot::music::youtube_topic::is_album_link;
use mumina_bot::music::{MediaResolver, YtDlpConfig, YtDlpResolver};

async fn releases_of(channel_url: &str) -> Vec<String> {
    let resolver = YtDlpResolver::new(YtDlpConfig::default());
    let found = resolver
        .resolve_channel_releases(channel_url, 50)
        .await
        .unwrap_or_else(|e| panic!("{channel_url}: {e}"));
    println!("{} ({} releases)", found.channel_name, found.releases.len());
    for rel in &found.releases {
        println!(
            "  {} [{:?} tracks] {} thumb={}",
            rel.title,
            rel.track_count,
            rel.url,
            rel.thumbnail_url.is_some()
        );
        assert!(rel.url.contains("list="), "not a playlist: {}", rel.url);
    }
    found.releases.into_iter().map(|r| r.title).collect()
}

#[tokio::test]
#[ignore = "needs network access and yt-dlp"]
async fn topic_channel_lists_its_albums() {
    // "Pizza Enrico - Topic": one album, no /releases or /playlists tab.
    let titles = releases_of("https://www.youtube.com/channel/UC0t443TB8q5XvHOWTBESHgQ").await;
    assert!(!titles.is_empty());
}

#[tokio::test]
#[ignore = "needs network access and yt-dlp"]
async fn topic_channel_lists_albums_beyond_the_home_shelf() {
    // "Boards of Canada - Topic": the home shelf shows 12 releases, the full list has more.
    let titles = releases_of("https://www.youtube.com/channel/UCidyEq0ZC6rcqZmwKt_g_2g").await;
    assert!(titles.len() > 12, "only {} releases", titles.len());
}

/// Finding an artist by name, as "check for new releases" does.
#[tokio::test]
#[ignore = "needs network access and yt-dlp"]
async fn artist_channels_list_releases_with_covers() {
    let resolver = YtDlpResolver::new(YtDlpConfig::default());
    for (artist, at_least) in [
        ("Daft Punk", 30),
        ("Björk", 120),
        ("Queen", 30),
        ("Boards of Canada", 10),
    ] {
        let mut channels = resolver.search_channels(artist, 10).await.expect("search");
        channels.retain(|c| same_artist(&c.name, artist));
        channels.sort_by_key(|c| std::cmp::Reverse(c.subscribers));
        let names: Vec<_> = channels.iter().map(|c| (&c.name, c.subscribers)).collect();
        println!("{artist}: {names:?}");
        let url = &channels.first().expect("a channel").url;
        let found = resolver
            .resolve_channel_releases(url, 500)
            .await
            .expect("releases");
        let covers = found.releases.iter().filter(|r| r.thumbnail_url.is_some());
        let counts = found.releases.iter().filter(|r| r.track_count.is_some());
        let (covers, counts) = (covers.count(), counts.count());
        println!(
            "  {} releases, {covers} covers, {counts} song counts",
            found.releases.len()
        );
        assert!(found.releases.len() >= at_least, "{artist}");
        assert_eq!(covers, found.releases.len(), "{artist} covers");
        assert!(found.releases.iter().all(|r| is_album_link(&r.url)));
    }
}
