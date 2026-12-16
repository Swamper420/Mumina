use super::{ServerError, ServerStore};
use mumina_protocol::{ChannelId, ChatMessageDto, HistoryQuery, search::match_token};

impl ServerStore {
    pub async fn history_page(
        &self,
        channel: ChannelId,
        query: HistoryQuery,
        limit: u16,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        // Even a full page of maximum-length bodies must fit in one CBOR frame.
        let limit = limit.clamp(1, 32);
        match query {
            HistoryQuery::Pinned(id) => self.history_slice(channel, id, false, limit, true).await,
            HistoryQuery::Before(id) => self.fetch_history(channel, id, limit).await,
            HistoryQuery::After(id) => {
                self.history_slice(channel, Some(id), true, limit, false)
                    .await
            }
            HistoryQuery::Around(id) => {
                let older = limit / 2;
                let (mut messages, more) = if older == 0 {
                    (vec![], false)
                } else {
                    self.fetch_history(channel, Some(id), older).await?
                };
                let (next, _) = self
                    .history_slice(
                        channel,
                        Some(id.saturating_sub(1)),
                        true,
                        limit - older,
                        false,
                    )
                    .await?;
                messages.extend(next);
                Ok((messages, more))
            }
            HistoryQuery::Search { query, mut before } => {
                if query.trim().is_empty() || query.len() > 256 {
                    return Err(ServerError::Store("Search needs 1–256 bytes".into()));
                }
                let tokens = std::sync::Arc::new(
                    query
                        .to_lowercase()
                        .split_whitespace()
                        .map(|t| t.chars().collect::<Vec<_>>())
                        .collect::<Vec<_>>(),
                );
                let mut hits = Vec::new();
                loop {
                    // Release SQLite between batches. Only matching rows leave the server.
                    let (batch, more) = self.fetch_history(channel, before, 100).await?;
                    before = batch.first().map(|m| m.id);
                    let words = tokens.clone();
                    let matching = tokio::task::spawn_blocking(move || {
                        batch
                            .into_iter()
                            .rev()
                            .filter(|m| {
                                m.deleted_at_unix_ms.is_none()
                                    && words.iter().all(|w| {
                                        match_token(&m.body, w).is_some()
                                            || match_token(&m.sender_nickname, w).is_some()
                                            || m.attachments
                                                .iter()
                                                .any(|a| match_token(&a.filename, w).is_some())
                                    })
                            })
                            .collect::<Vec<_>>()
                    })
                    .await
                    .map_err(|e| ServerError::Store(e.to_string()))?;
                    hits.extend(matching);
                    if !more || hits.len() > usize::from(limit) {
                        let more = hits.len() > usize::from(limit);
                        hits.truncate(usize::from(limit));
                        hits.reverse();
                        return Ok((hits, more));
                    }
                }
            }
        }
    }
}
