//! Live checks of YouTube Music. They need network access (and the last one `yt-dlp` in PATH), so
//! they only run on request:
//!
//! ```text
//! cargo test -p mumina-bot --test youtube_live -- --ignored --nocapture
//! ```

use mumina_bot::music::library::same_artist;
use mumina_bot::music::{MediaResolver, ResolvedChannelReleases, YtDlpConfig, YtDlpResolver};

fn resolver() -> YtDlpResolver {
    YtDlpResolver::new(YtDlpConfig::default())
}

async fn releases_of(channel_url: &str) -> ResolvedChannelReleases {
    let found = resolver()
        .resolve_channel_releases(channel_url, 500)
        .await
        .unwrap_or_else(|e| panic!("{channel_url}: {e}"));
    println!("{} ({} releases)", found.channel_name, found.releases.len());
    for r in &found.releases {
        assert!(r.url.contains("list=OLAK5uy_"), "no release: {}", r.url);
    }
    found
}

#[tokio::test]
#[ignore = "needs network access"]
async fn every_kind_of_channel_link_leads_to_the_artist() {
    for (link, name) in [
        // The artist's own page, YouTube's generated channel, their official one, and its name.
        (
            "https://music.youtube.com/channel/UCRr1xG_2WIDs18a6cIiCxeA",
            "Daft Punk",
        ),
        (
            "https://www.youtube.com/channel/UCidyEq0ZC6rcqZmwKt_g_2g",
            "Boards of Canada",
        ),
        (
            "https://www.youtube.com/channel/UC_kRDKYrUlrbtrSiyu5Tflg",
            "Daft Punk",
        ),
        ("https://www.youtube.com/@daftpunk/videos", "Daft Punk"),
        // One album only.
        (
            "https://www.youtube.com/channel/UC0t443TB8q5XvHOWTBESHgQ",
            "Pizza Enrico",
        ),
    ] {
        let found = releases_of(link).await;
        assert_eq!(found.channel_name, name);
        assert!(!found.releases.is_empty(), "{link}");
    }
}

/// Finding an artist by name, as "check for new releases" does.
#[tokio::test]
#[ignore = "needs network access"]
async fn artists_have_a_picture_and_releases_with_covers() {
    for (artist, at_least) in [
        ("Daft Punk", 30),
        ("Björk", 120),
        ("Queen", 30),
        ("Boards of Canada", 10),
    ] {
        let found = resolver().search_channels(artist, 10).await;
        let found = found.expect("search");
        let same = found.iter().find(|c| same_artist(&c.name, artist));
        let channel = same.expect("the artist");
        println!("{} ({:?})", channel.url, channel.description);
        assert!(channel.thumbnail_url.is_some(), "{artist}");
        let found = releases_of(&channel.url).await;
        assert!(found.releases.len() >= at_least, "{artist}");
        assert!(found.picture_url.is_some(), "{artist}");
        for r in &found.releases {
            assert!(r.thumbnail_url.is_some(), "no cover: {}", r.title);
            assert!(r.info.is_complete(), "no kind or year: {}", r.title);
        }
    }
}

#[tokio::test]
#[ignore = "needs network access and yt-dlp"]
async fn what_a_search_finds_can_be_played() {
    let resolver = resolver();
    let (songs, albums) = tokio::join!(
        resolver.search_songs("daft punk one more time", 10),
        resolver.search_albums("daft punk discovery", 10),
    );
    let songs = songs.expect("songs");
    for s in &songs {
        println!("{:?} {} {:?}", s.uploader, s.title, s.duration_ms);
        assert!(s.duration_ms.is_some() && s.uploader.is_some() && s.thumbnail_url.is_some());
    }
    assert_eq!(songs[0].uploader.as_deref(), Some("Daft Punk"));
    let albums = albums.expect("albums");
    let album = &albums[0];
    println!("{album:?}");
    assert_eq!(album.artist.as_deref(), Some("Daft Punk"));
    assert!(album.info.is_complete() && album.thumbnail_url.is_some());

    let (played, listed) = tokio::join!(
        resolver.resolve_url(&songs[0].source_url),
        resolver.resolve_playlist(&album.url, 1, 100),
    );
    let played = played.expect("song");
    assert_eq!(played.canonical_key, songs[0].canonical_key);
    let listed = listed.expect("album").entries;
    println!("{} songs, first {:?}", listed.len(), listed[0]);
    assert!(listed.len() >= 10);
}
