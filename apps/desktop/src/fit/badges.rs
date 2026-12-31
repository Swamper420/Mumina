//! The coloured badges behind the names of the member list and the chat.
use super::*;

const NAME: &str = "Maximiliana Featherstonehaugh-Wo";

fn person(id: i32, name: &str) -> TreeRow {
    TreeRow {
        kind: 1,
        session_id: id,
        name: name.into(),
        in_voice: true,
        local_volume: 100,
        ..TreeRow::default()
    }
}

fn everything(name: &str) -> Vec<TreeRow> {
    let is = |change: fn(&mut TreeRow)| {
        let mut row = person(1, name);
        change(&mut row);
        row
    };
    vec![
        is(|_| ()),
        is(|r| (r.is_admin, r.is_superuser) = (true, true)),
        is(|r| r.is_admin = true),
        is(|r| r.is_bot = true),
        is(|r| r.server_muted = true),
        is(|r| r.self_muted = true),
        is(|r| r.self_deafened = true),
        is(|r| r.local_muted = true),
        is(|r| r.sharing = true),
        is(|r| (r.sharing, r.watching) = (true, true)),
    ]
}

fn member_list(touch: bool, name: &str, (width, height): (u32, u32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_ready(true);
    store.set_connected(true);

    // Each of them looks different, also from someone without a badge.
    let mut seen = Vec::new();
    for row in everything("Sam") {
        store.set_tree(model([row]));
        let shot = screen.shot(&format!("{name}-one"), width, height);
        assert!(!seen.contains(&shot), "badge {} shows nothing", seen.len());
        seen.push(shot);
    }

    let mut rows = everything("Sam");
    // Whatever a name shares its row with, there is room for all of it.
    rows.push(TreeRow {
        is_admin: true,
        is_superuser: true,
        server_muted: true,
        self_muted: true,
        self_deafened: true,
        local_muted: true,
        sharing: true,
        local_volume: 65,
        ..person(2, NAME)
    });
    rows.push(TreeRow {
        channel_id: 1,
        name: "Living room".into(),
        party: "first-swim.mp4".into(),
        count: 4,
        ..TreeRow::default()
    });
    store.set_tree(model(rows));
    store.set_messages(model([ChatRow {
        id: "1".into(),
        author: "MusicBot".into(),
        nickname: "MusicBot".into(),
        time: "20:11".into(),
        body: "Playing now".into(),
        rich: crate::links::styled("Playing now"),
        header: true,
        bot: true,
        pinned: true,
        mentioned: true,
        invite: SharedString::new(),
        ..ChatRow::default()
    }]));
    screen.shot(name, width, height);
}

#[test]
fn badges_on_the_desktop() {
    member_list(false, "badges", (760, 500));
}

#[test]
fn badges_on_a_phone() {
    member_list(true, "badges-phone", (390, 760));
}
