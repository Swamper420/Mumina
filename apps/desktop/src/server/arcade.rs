//! Settings → Server → Arcade: the games in the server's arcade folder. Adding, switching and
//! removing them counts at once.

use std::rc::Rc;

use mumina_protocol::{AdminReply, AdminRequest, ArcadeGame};

use super::{Action, act, amount, ask, begin, done, failed, request, state};
use crate::app::ServerPresenter;
use crate::ui_util::sync_model_prop;
use crate::{InstalledGame, ServerPage};

/// Nothing larger is a game (`MAX_PACKED_BYTES`, with room to spare).
const MOST_BYTES: u64 = 1 << 30;

pub fn install(app: &Rc<ServerPresenter>) {
    let st = state(app);
    let a = Rc::clone(app);
    st.on_add_game(move || add(&a));
    let a = Rc::clone(app);
    st.on_switch_game(move |id, on| {
        let id = id.to_string();
        act(&a, AdminRequest::SwitchGame { id, on });
    });
    let a = Rc::clone(app);
    st.on_ask_remove_game(move |id| {
        use slint::Model as _;
        let games = state(&a).get_games();
        let game = games.iter().find(|game| game.id == id);
        if let Some(game) = game {
            ask(&a, Action::RemoveGame(id.into(), game.name.into()));
        }
    });
}

pub fn load(app: &Rc<ServerPresenter>) {
    request(app, AdminRequest::Arcade, |app, reply| match reply {
        Ok(AdminReply::Arcade(games)) => show(app, &games),
        Ok(_) => {}
        Err(e) => failed(app, &e),
    });
}

fn add(app: &Rc<ServerPresenter>) {
    let turn = app.model.borrow().turn;
    app.spawn(
        async {
            let path = crate::dialogs::pick_file("A game for the arcade (.mgame)").await?;
            let file = read(&path).await;
            // The picker's own copy.
            #[cfg(target_os = "android")]
            let _ = tokio::fs::remove_file(&path).await;
            Some(file)
        },
        move |app, file| {
            if app.model.borrow().turn != turn || state(app).get_page() != ServerPage::Arcade {
                return;
            }
            match file {
                Some(Ok(file)) => upload(app, file),
                Some(Err(e)) => state(app).set_error(e.into()),
                None => {}
            }
        },
    );
}

async fn read(path: &std::path::Path) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncReadExt as _;
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err("This file is too large for a game.".into());
    }
    Ok(bytes)
}

fn upload(app: &Rc<ServerPresenter>, file: Vec<u8>) {
    begin(app);
    state(app).set_message("Sending the game…".into());
    let turn = app.model.borrow().turn;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.install_game(file).await },
        move |app, reply| {
            if app.model.borrow().turn == turn {
                done(app, reply);
            }
        },
    );
}

fn show(app: &ServerPresenter, games: &[ArcadeGame]) {
    let st = state(app);
    let rows = games.iter().map(row).collect();
    sync_model_prop(st.get_games(), |model| st.set_games(model), rows);
    st.set_games_ready(true);
}

pub fn row(game: &ArcadeGame) -> InstalledGame {
    let name = if game.name.is_empty() {
        &game.file
    } else {
        &game.name
    };
    let mut parts = Vec::new();
    if !game.version.is_empty() {
        parts.push(format!("Version {}", game.version));
    }
    if !game.author.is_empty() {
        parts.push(format!("by {}", game.author));
    }
    match game.players {
        0 => {}
        1 => parts.push("1 player now".into()),
        n => parts.push(format!("{n} players now")),
    }
    if game.saved_bytes > 0 {
        parts.push(format!("{} saved", amount::show(game.saved_bytes)));
    }
    let mut detail = parts.join(" \u{B7} ");
    if let Some(problem) = &game.problem {
        detail = format!("Can't be played: {problem}");
    }
    InstalledGame {
        id: game.id.as_str().into(),
        name: name.as_str().into(),
        detail: detail.into(),
        on: game.on,
    }
}
