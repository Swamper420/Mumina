use mumina_client_core::ChatMessageView;
use mumina_protocol::search::match_token;
/// Ids of the (non-deleted) messages matching every token of `query`, in message order.
#[must_use]
pub fn search_messages(messages: &[ChatMessageView], query: &str) -> Vec<i64> {
    let tokens: Vec<Vec<char>> = query
        .to_lowercase()
        .split_whitespace()
        .map(|t| t.chars().collect())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    messages
        .iter()
        .filter(|m| m.deleted_at_unix_ms.is_none())
        .filter(|m| {
            tokens.iter().all(|token| {
                match_token(&m.body, token).is_some()
                    || match_token(&m.sender_nickname, token).is_some()
                    || m.attachments
                        .iter()
                        .any(|a| match_token(&a.filename, token).is_some())
            })
        })
        .map(|m| m.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::AttachmentMetaDto;
    use mumina_protocol::search::within_one_edit;

    fn msg(id: i64, nick: &str, body: &str, file: Option<&str>) -> ChatMessageView {
        ChatMessageView {
            sender_pubkey: [0; 32],
            mentioned: false,
            mentions: vec![],
            reactions: vec![],
            reply: None,
            pinned: false,
            id,
            channel_id: 1,
            sender_pubkey_fingerprint: String::new(),
            sender_nickname: nick.into(),
            is_own: false,
            created_at_unix_ms: 0,
            edited_at_unix_ms: None,
            deleted_at_unix_ms: None,
            body: body.into(),
            attachments: file
                .map(|f| AttachmentMetaDto {
                    details: Default::default(),
                    media_id: "m".into(),
                    filename: f.into(),
                    mime_type: "image/png".into(),
                    byte_len: 1,
                })
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn matches_substrings_subsequences_and_typos() {
        let msgs = vec![
            msg(1, "alice", "check out this video", None),
            msg(2, "bob", "lunch at noon?", None),
            msg(3, "carol", "", Some("holiday_photo.png")),
        ];
        assert_eq!(search_messages(&msgs, "video"), vec![1]);
        assert_eq!(search_messages(&msgs, "vidoe"), vec![1]); // adjacent transposition
        assert_eq!(search_messages(&msgs, "bob noon"), vec![2]); // author + body
        assert_eq!(search_messages(&msgs, "hldy"), vec![3]); // subsequence in filename
        assert!(search_messages(&msgs, "zebra").is_empty());
        assert!(search_messages(&msgs, "   ").is_empty());
    }

    #[test]
    fn skips_deleted_messages() {
        let mut m = msg(1, "alice", "secret plans", None);
        m.deleted_at_unix_ms = Some(5);
        assert!(search_messages(&[m], "secret").is_empty());
    }

    #[test]
    fn one_edit_bounds() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert!(within_one_edit(&c("video"), &c("vidoe")));
        assert!(within_one_edit(&c("video"), &c("vide")));
        assert!(!within_one_edit(&c("video"), &c("vdeo1")));
    }
}
