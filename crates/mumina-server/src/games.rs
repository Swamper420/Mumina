//! The server's side of the optional games (feature `games`, crate `mumina-games-server`).
//!
//! A game this server doesn't offer, because it was built without games or the `[games]` config
//! switches it off, answers each stream with a refusal the client can show.

use std::time::Duration;

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::StreamKind;
use serde::Serialize;
use serde::de::IgnoredAny;

#[cfg(not(feature = "games"))]
#[path = "games/absent.rs"]
mod imp;
#[cfg(feature = "games")]
#[path = "games/hosted.rs"]
mod imp;

pub(crate) use imp::{Games, StreamPeer, open_games};

/// How long a refused client may take to send its opening request.
const REFUSAL_TIMEOUT: Duration = Duration::from_secs(5);

/// How every game stream says no: each game's answer type has this variant.
#[derive(Serialize)]
enum Refusal {
    Error(String),
}

/// Serve a game stream, or refuse it when the game is not offered.
pub(crate) async fn serve_game_stream(
    games: &Games,
    kind: StreamKind,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    peer: StreamPeer,
) {
    if games.offers(kind) {
        games.serve(kind, send, recv, peer).await;
        return;
    }
    let game = match kind {
        StreamKind::Racing | StreamKind::TrackLibrary => "races",
        StreamKind::DrawGame | StreamKind::DrawWordLists => "Draw & Guess",
        StreamKind::Coop => "pet chickens",
        _ => return,
    };
    let answer = Refusal::Error(format!("This server doesn't offer {game}."));
    refuse(send, recv, &answer).await;
}

/// Wait for the opening request (clients send it before they listen), answer and hang up.
async fn refuse(mut send: quinn::SendStream, mut recv: quinn::RecvStream, answer: &Refusal) {
    let opening = read_cbor_frame::<IgnoredAny>(&mut recv);
    let opening = tokio::time::timeout(REFUSAL_TIMEOUT, opening).await;
    if matches!(opening, Ok(Ok(Some(_)))) {
        let _ = write_cbor_frame(&mut send, answer).await;
        let _ = send.finish();
    }
}
