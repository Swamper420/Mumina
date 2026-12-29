use super::*;

fn album_lockup(id: &str, title: &str, badge: &str) -> Value {
    json!({
        "contentId": id,
        "contentType": "LOCKUP_CONTENT_TYPE_ALBUM",
        "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {
            "thumbnailViewModel": {
                "image": {"sources": [
                    {"url": format!("https://i9.ytimg.com/s_p/{id}/mqdefault.jpg"), "width": 180, "height": 180},
                    {"url": format!("https://i9.ytimg.com/s_p/{id}/sddefault.jpg"), "width": 640, "height": 640}
                ]},
                "overlays": [{"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [
                    {"thumbnailBadgeViewModel": {"text": badge}}
                ]}}]
            }
        }}},
        "metadata": {"lockupMetadataViewModel": {"title": {"content": title}}}
    })
}

fn home_page() -> Value {
    let panel = json!({"showEngagementPanelEndpoint": {"engagementPanel": {
        "engagementPanelSectionListRenderer": {"content": {"sectionListRenderer": {
            "contents": [{"itemSectionRenderer": {"contents": [{
                "continuationItemRenderer": {"continuationEndpoint": {
                    "continuationCommand": {"token": "TOKEN_ALBUMS"}
                }}
            }]}}]
        }}}
    }}});
    let albums_shelf = json!({"shelfRenderer": {
        "title": {"runs": [{"text": "Albums & Singles", "navigationEndpoint": panel}]},
        "content": {"horizontalListRenderer": {"items": [
            {"lockupViewModel": album_lockup("OLAK5uy_inferno", "Inferno", "18 songs")},
            {"lockupViewModel": album_lockup("OLAK5uy_geogaddi", "Geogaddi", "23 songs")},
            {"lockupViewModel": album_lockup("OLAK5uy_inferno", "Inferno", "18 songs")}
        ]}}
    }});
    let video = json!({
        "contentId": "dQw4w9WgXcQ",
        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "metadata": {"lockupMetadataViewModel": {"title": {"content": "A video"}}}
    });
    let videos_shelf = json!({"shelfRenderer": {
        "title": {"runs": [{"text": "Videos"}]},
        "endpoint": {"showEngagementPanelEndpoint": {
            "continuationCommand": {"token": "TOKEN_VIDEOS"}
        }},
        "content": {"horizontalListRenderer": {"items": [
            {"lockupViewModel": video},
            {"lockupViewModel": album_lockup("PLuserplaylist", "Fan playlist", "40 videos")}
        ]}}
    }});
    let sections = json!({"sectionListRenderer": {"contents": [
        {"itemSectionRenderer": {"contents": [albums_shelf]}},
        {"itemSectionRenderer": {"contents": [videos_shelf]}}
    ]}});
    json!({
        "metadata": {"channelMetadataRenderer": {"title": "Boards of Canada - Topic"}},
        "contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"selected": true, "content": sections}}
        ]}}
    })
}

#[test]
fn extracts_initial_data_from_both_script_forms() {
    let var_form = r#"<script>var ytInitialData = {"a":{"b":"};</script>"}};</script>"#;
    assert_eq!(
        extract_initial_data(var_form).unwrap()["a"]["b"],
        "};</script>"
    );
    let window_form = r#"window["ytInitialData"] = {"x": 1};"#;
    assert_eq!(extract_initial_data(window_form).unwrap()["x"], 1);
    assert!(extract_initial_data("ytInitialData is mentioned but never set").is_none());

    let html = r#"ytcfg.set({"INNERTUBE_CLIENT_VERSION":"2.20261216.00.00","X":"y"});"#;
    assert_eq!(
        extract_ytcfg_string(html, "INNERTUBE_CLIENT_VERSION").as_deref(),
        Some("2.20261216.00.00")
    );
    assert!(
        extract_ytcfg_string(
            r#""INNERTUBE_CLIENT_VERSION":"a b""#,
            "INNERTUBE_CLIENT_VERSION"
        )
        .is_none()
    );
}

#[test]
fn parses_topic_home_page_album_shelf_and_skips_other_items() {
    let home = parse_home_page_albums(&home_page());
    assert_eq!(
        home.channel_name.as_deref(),
        Some("Boards of Canada - Topic")
    );
    let titles: Vec<_> = home.releases.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Inferno", "Geogaddi"]);
    assert_eq!(
        home.releases[0].url,
        "https://www.youtube.com/playlist?list=OLAK5uy_inferno"
    );
    assert_eq!(home.releases[0].track_count, Some(18));
    assert_eq!(
        home.releases[1].thumbnail_url.as_deref(),
        Some("https://i9.ytimg.com/s_p/OLAK5uy_geogaddi/mqdefault.jpg")
    );
    // Only the shelf that holds albums contributes its "see all" continuation.
    assert_eq!(home.continuations, ["TOKEN_ALBUMS"]);
}

#[test]
fn parses_browse_continuation_grid_with_square_covers() {
    let resp = json!({
        "onResponseReceivedEndpoints": [{"appendContinuationItemsAction": {"continuationItems": [
            {"gridRenderer": {"items": [
                {"gridPlaylistRenderer": {
                    "playlistId": "OLAK5uy_harvest",
                    "title": {"runs": [{"text": "Tomorrow's Harvest"}]},
                    "videoCountText": {"runs": [{"text": "17"}, {"text": " videos"}]},
                    "thumbnail": {"thumbnails": [
                        {"url": "https://i.ytimg.com/vi/x/hqdefault.jpg", "width": 480, "height": 270}
                    ]},
                    "thumbnailRenderer": {"playlistCustomThumbnailRenderer": {"thumbnail": {"thumbnails": [
                        {"url": "https://i9.ytimg.com/s_p/OLAK5uy_harvest/mqdefault.jpg", "width": 180, "height": 180}
                    ]}}}
                }},
                {"gridPlaylistRenderer": {
                    "playlistId": "OLAK5uy_single",
                    "title": {"simpleText": "XYZ (Peel Session)"},
                    "videoCountShortText": {"simpleText": "1"}
                }},
                {"gridPlaylistRenderer": {
                    "playlistId": "PLnotanalbum",
                    "title": {"simpleText": "Someone's mix"}
                }}
            ]}},
            {"continuationItemRenderer": {"continuationEndpoint": {
                "continuationCommand": {"token": "TOKEN_PAGE_2"}
            }}}
        ]}}]
    });
    let (albums, next) = parse_browse_continuation(&resp);
    assert_eq!(albums.len(), 2);
    assert_eq!(albums[0].title, "Tomorrow's Harvest");
    assert_eq!(albums[0].track_count, Some(17));
    assert_eq!(
        albums[0].thumbnail_url.as_deref(),
        Some("https://i9.ytimg.com/s_p/OLAK5uy_harvest/mqdefault.jpg")
    );
    assert_eq!(albums[1].title, "XYZ (Peel Session)");
    assert_eq!(albums[1].track_count, Some(1));
    assert_eq!(albums[1].thumbnail_url, None);
    assert_eq!(next, ["TOKEN_PAGE_2"]);
}

#[test]
fn rewrites_channel_hosts_and_rejects_odd_playlist_ids() {
    assert_eq!(
        www_youtube_url("https://music.youtube.com/channel/UCabc/featured"),
        "https://www.youtube.com/channel/UCabc/featured"
    );
    assert_eq!(
        www_youtube_url("http://m.youtube.com/@artist/featured"),
        "https://www.youtube.com/@artist/featured"
    );
    assert_eq!(album_url("OLAK5uy_a&b"), None);
    assert_eq!(album_url("PL123"), None);
    assert_eq!(leading_number("1,024 videos"), Some(1024));
    assert_eq!(leading_number("songs"), None);
}

#[test]
fn reads_the_release_tab_grid_and_not_the_header() {
    let release = |id: &str, title: &str, count: &str| {
        json!({"richItemRenderer": {"content": {"playlistRenderer": {
            "playlistId": id,
            "title": {"simpleText": title},
            "videoCount": count,
            "thumbnails": [{"thumbnails": [
                {"url": "https://i.ytimg.com/vi/wide/hqdefault.jpg", "width": 480, "height": 270}
            ]}],
            "thumbnailRenderer": {"playlistCustomThumbnailRenderer": {"thumbnail": {"thumbnails": [
                {"url": format!("https://i9.ytimg.com/s_p/{id}/mqdefault.jpg"), "width": 180, "height": 180}
            ]}}}
        }}}})
    };
    let more = |token: &str| {
        json!({"continuationItemRenderer": {"continuationEndpoint": {
            "continuationCommand": {"token": token}
        }}})
    };
    let page = json!({
        "metadata": {"channelMetadataRenderer": {"title": "björk"}},
        "header": {"about": more("TOKEN_ABOUT")},
        "contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Home"}},
            {"tabRenderer": {"content": {"richGridRenderer": {"contents": [
                release("OLAK5uy_fossora", "Fossora", "13"),
                release("OLAK5uy_utopia", "Utopia", "14"),
                more("TOKEN_PAGE_2")
            ]}}}}
        ]}}
    });
    let found = parse_release_tab(&page);
    assert_eq!(found.channel_name.as_deref(), Some("björk"));
    assert_eq!(found.continuations, ["TOKEN_PAGE_2"]);
    let titles: Vec<_> = found.releases.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Fossora", "Utopia"]);
    assert_eq!(found.releases[0].track_count, Some(13));
    assert_eq!(
        found.releases[0].thumbnail_url.as_deref(),
        Some("https://i9.ytimg.com/s_p/OLAK5uy_fossora/mqdefault.jpg")
    );
    assert!(is_album_link(&found.releases[0].url));
    assert!(!is_album_link(
        "https://www.youtube.com/playlist?list=PLfan"
    ));
    // A channel without the tab.
    assert_eq!(parse_release_tab(&home_page()).releases, []);
}
