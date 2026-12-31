//! What the Arcade page and its button show.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use mumina_arcade_client::Lobby;
use mumina_arcade_client::mumina_arcade::wire::{Activity, Game};
use mumina_arcade_client::mumina_arcade::{Permission, Rooms as Kind};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

use crate::app::ArcadePresenter;
use crate::ui_util::{sync_model, sync_model_prop};
use crate::{ArcadeGame, ArcadeRoom, ArcadeState, ServerState, Theme};

/// The rooms of each game. The rows keep their models, so that only rooms that changed are drawn
/// anew.
pub(super) type Rooms = HashMap<String, Rc<VecModel<ArcadeRoom>>>;

/// Larger icons are for nobody's good.
const MAX_ICON_SIDE: u32 = 512;

pub(super) fn show(app: &Rc<ArcadePresenter>) {
    let lobby = Arc::clone(&app.model.lobby.borrow());
    read_icons(app, &lobby);
    let touch = app.ui.global::<Theme>().get_touch();
    let playing: HashSet<String> = {
        let games = app.model.games.borrow();
        games.iter().map(|game| game.id.clone()).collect()
    };
    let page = app.ui.global::<ArcadeState>();
    let icons = app.model.icons.borrow();
    let mut rooms = app.model.rooms.borrow_mut();
    rooms.retain(|id, _| lobby.game(id).is_some());
    let rows = lobby.games.iter().map(|game| {
        let id = &game.manifest.id;
        let icon = icons.get(id).map(|(_, image)| image.clone());
        let model = rooms.entry(id.clone()).or_default();
        let open = lobby.activities.iter().filter(|(of, _)| of == id);
        sync_model(model, open.map(|(_, activity)| room(activity)).collect());
        ArcadeGame {
            rooms: ModelRc::from(Rc::clone(model)),
            playing: playing.contains(id),
            ..row(&lobby, game, icon, touch)
        }
    });
    sync_model_prop(
        page.get_games(),
        |model| page.set_games(model),
        rows.collect(),
    );
    page.set_known(lobby.known);
    page.set_manages(app.ui.global::<ServerState>().get_available());
    let channel = app.selected_channel().and_then(|id| {
        let snap = app.current()?;
        crate::ui_util::channel_name(&snap, id)
    });
    page.set_invite_channel(channel.unwrap_or_default().into());

    let open = lobby.activities.iter().filter(|(game, activity)| {
        activity.open && activity.players > 0 && !playing.contains(game)
    });
    let open = open.count();
    let store = app.store();
    store.set_arcade_open(i32::try_from(open).unwrap_or(i32::MAX));
    store.set_arcade_waiting(i32::try_from(lobby.waiting.len()).unwrap_or(i32::MAX));
    store.set_arcade_tip(tip(&lobby, open).into());
    store.set_game_open(!playing.is_empty());

    let invites = lobby.activities.iter();
    let invites = invites.map(|(game, activity)| format!("{game}:{}", activity.id));
    app.set_invites(invites.collect());
}

/// Decode the icons that are new.
fn read_icons(app: &ArcadePresenter, lobby: &Lobby) {
    let mut icons = app.model.icons.borrow_mut();
    icons.retain(|id, _| lobby.icons.contains_key(id));
    for (id, png) in &lobby.icons {
        if icons.get(id).is_some_and(|(old, _)| old == png) {
            continue;
        }
        if let Some(image) = decode_icon(png) {
            icons.insert(id.clone(), (Arc::clone(png), image));
        }
    }
}

fn decode_icon(png: &[u8]) -> Option<Image> {
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_ICON_SIDE);
    limits.max_image_height = Some(MAX_ICON_SIDE);
    reader.limits(limits);
    let icon = reader.decode().ok()?.into_rgba8();
    let (width, height) = icon.dimensions();
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(icon.as_raw(), width, height);
    Some(Image::from_rgba8(pixels))
}

fn row(lobby: &Lobby, game: &Game, icon: Option<Image>, touch: bool) -> ArcadeGame {
    let manifest = &game.manifest;
    let id = &manifest.id;
    let waiting = lobby.waiting.iter().filter(|(of, _)| of == id);
    let waiting: Vec<&str> = waiting.map(|(_, text)| text.as_str()).collect();
    ArcadeGame {
        id: id.as_str().into(),
        name: manifest.name.as_str().into(),
        summary: manifest.summary.as_str().into(),
        detail: detail(game).into(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        world: manifest.rooms == Kind::World,
        obstacle: Lobby::obstacle(game, touch).unwrap_or_default().into(),
        waiting: waiting.join("\n").into(),
        ..ArcadeGame::default()
    }
}

fn room(activity: &Activity) -> ArcadeRoom {
    ArcadeRoom {
        id: i32::try_from(activity.id).unwrap_or(-1),
        title: activity.title.as_str().into(),
        detail: activity.detail.as_str().into(),
        players: format!("{}/{}", activity.players, activity.max_players).into(),
        can_join: activity.open,
    }
}

fn detail(game: &Game) -> String {
    let manifest = &game.manifest;
    let mut parts = vec![format!("Version {}", manifest.version)];
    if !manifest.author.is_empty() {
        parts.push(format!("by {}", manifest.author));
    }
    if manifest.may(Permission::Presence) {
        parts.push("sees who is online".into());
    }
    if manifest.may(Permission::Microphone) {
        parts.push("can ask for your microphone".into());
    }
    parts.join(" \u{B7} ")
}

fn tip(lobby: &Lobby, open: usize) -> String {
    let mut lines = vec![match lobby.games.len() {
        0 => "Games on this server".into(),
        1 => "1 game on this server".into(),
        n => format!("{n} games on this server"),
    }];
    lines.extend(lobby.waiting.iter().map(|(_, text)| text.clone()));
    match open {
        0 => {}
        1 => lines.push("1 room is open".into()),
        n => lines.push(format!("{n} rooms are open")),
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_says_who_is_waiting() {
        let mut lobby = Lobby::default();
        assert_eq!(tip(&lobby, 0), "Games on this server");
        lobby.waiting = vec![("chickens".into(), "Alice challenges you".into())];
        assert_eq!(
            tip(&lobby, 2),
            "Games on this server\nAlice challenges you\n2 rooms are open"
        );
    }

    #[test]
    fn broken_icons_are_left_out() {
        assert!(decode_icon(b"\x89PNG\r\n\x1a\n").is_none());
    }
}
