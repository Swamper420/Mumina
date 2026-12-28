//! The saved word lists: their stream, and what a failure is called.
use mumina_draw::wire::DrawWordListResponse;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::AccountId;
use tracing::warn;

use crate::store::{GameError, GameStore};

pub(crate) async fn serve(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: &GameStore,
    account_id: AccountId,
    is_admin: bool,
) {
    let Ok(Some(request)) = read_cbor_frame(&mut recv).await else {
        return;
    };
    let response = store
        .draw_word_lists(request, account_id, is_admin)
        .await
        .unwrap_or_else(|err| DrawWordListResponse::Error(explain(err)));
    let _ = write_cbor_frame(&mut send, &response).await;
    let _ = send.finish();
}

pub(super) fn explain(err: GameError) -> String {
    match err {
        GameError::Store(message) => message,
        other => {
            warn!(error = %other, "Draw & Guess word list storage failed");
            "The server could not access its word lists.".into()
        }
    }
}
