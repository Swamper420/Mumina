//! Each chat stream gets one cancellable search. Other requests, including
//! post acknowledgements, continue on the normal reader loop.
use super::{ServerStore, mpsc};
use mumina_protocol::{ChannelId, ChatFrame, HistoryQuery};

pub(super) struct HistoryRequest {
    pub request_id: u64,
    pub channel_id: ChannelId,
    pub query: HistoryQuery,
    pub limit: u16,
}

impl HistoryRequest {
    pub async fn reply(self, store: &ServerStore, superseded: impl Fn() -> bool) -> ChatFrame {
        let Self {
            request_id,
            channel_id,
            query,
            limit,
        } = self;
        match store
            .history_page_until(channel_id, query, limit, superseded)
            .await
        {
            Ok((messages, has_more)) => ChatFrame::HistoryPage {
                request_id,
                channel_id,
                messages,
                has_more,
            },
            Err(e) => ChatFrame::Error {
                request_id: Some(request_id),
                message: e.to_string(),
            },
        }
    }
}

pub(super) async fn run(
    store: ServerStore,
    tx: mpsc::Sender<ChatFrame>,
    mut rx: mpsc::Receiver<HistoryRequest>,
) {
    while let Some(request) = rx.recv().await {
        let reply = request
            .reply(&store, || !rx.is_empty() || rx.is_closed())
            .await;
        if tx.send(reply).await.is_err() {
            break;
        }
    }
}
