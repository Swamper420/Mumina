//! Live checks of artist release discovery against real YouTube. They need network access and
//! `yt-dlp` in PATH, so they only run on request:
//!
//! ```text
//! cargo test -p mumina-bot --test youtube_live -- --ignored --nocapture
//! ```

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
