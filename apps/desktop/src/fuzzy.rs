//! Chat fuzzy search: multi-token, typo-tolerant matching over message bodies, authors and
//! attachment filenames.
//!
//! Every whitespace-separated token in the query must match at least one field, through (best
//! first) an exact substring, a compact subsequence, or a word within one edit (including an
//! adjacent transposition such as "vidoe" for "video").

use mumina_client_core::ChatMessageView;

fn is_word_boundary(text: &[char], index: usize) -> bool {
    index == 0 || !text[index - 1].is_ascii_alphanumeric()
}

/// Damerau-Levenshtein distance bounded to at most one edit.
fn within_one_edit(a: &[char], b: &[char]) -> bool {
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 {
        return false;
    }
    if a == b {
        return true;
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < la && j < lb {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        if edits > 0 {
            return false;
        }
        edits += 1;
        if i + 1 < la && j + 1 < lb && a[i] == b[j + 1] && a[i + 1] == b[j] {
            i += 2;
            j += 2;
        } else if la > lb {
            i += 1;
        } else if lb > la {
            j += 1;
        } else {
            i += 1;
            j += 1;
        }
    }
    if i < la || j < lb {
        edits += 1;
    }
    edits <= 1
}

/// Score of the best match of one lowercased `token` in `text`, if any.
fn match_token(text: &str, token: &[char]) -> Option<i32> {
    if text.is_empty() || token.is_empty() {
        return None;
    }
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let n = token.len();
    let len_bonus = i32::try_from((n * 4).min(40)).unwrap_or(40);

    // Tier 1: exact substring (bonus at a word start).
    if let Some(idx) = lower.windows(n).position(|w| w == token) {
        let boundary = if is_word_boundary(&lower, idx) { 25 } else { 0 };
        return Some(120 + boundary + len_bonus);
    }

    // Tier 2: compact subsequence, preferring consecutive runs and word starts.
    if n >= 2 {
        let max_span = (n * 3).max(n + 10);
        let mut best = -1i32;
        for start in 0..lower.len() {
            if lower[start] != token[0] {
                continue;
            }
            let mut indices = vec![start];
            let mut ti = 1;
            let mut cursor = start + 1;
            while ti < n && cursor < lower.len() {
                if cursor - start > max_span {
                    break;
                }
                if lower[cursor] == token[ti] {
                    indices.push(cursor);
                    ti += 1;
                }
                cursor += 1;
            }
            if ti == n {
                let span = indices[indices.len() - 1] - start + 1;
                let mut consecutive = 0i32;
                let mut boundaries = i32::from(is_word_boundary(&lower, start));
                for k in 1..indices.len() {
                    if indices[k] == indices[k - 1] + 1 {
                        consecutive += 1;
                    } else if is_word_boundary(&lower, indices[k]) {
                        boundaries += 1;
                    }
                }
                let gap = i32::try_from(span - n).unwrap_or(i32::MAX / 4);
                let score = 55 + consecutive * 10 + boundaries * 8 - gap * 2;
                best = best.max(score);
            }
        }
        if best > 20 {
            return Some(best);
        }
    }

    // Tier 3: one-edit typo match on whole words or word prefixes (tokens of 4+ chars).
    if n >= 4 {
        let mut best: Option<i32> = None;
        let words = lower
            .split(|c| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty());
        for word in words {
            if word.len().abs_diff(n) <= 1 && within_one_edit(word, token) {
                best = Some(best.map_or(48, |b| b.max(48)));
            } else if word.len() > n && within_one_edit(&word[..n], token) {
                best = Some(best.map_or(38, |b| b.max(38)));
            }
        }
        return best;
    }
    None
}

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
                    || m.attachment
                        .as_ref()
                        .is_some_and(|a| match_token(&a.filename, token).is_some())
            })
        })
        .map(|m| m.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::AttachmentMetaDto;

    fn msg(id: i64, nick: &str, body: &str, file: Option<&str>) -> ChatMessageView {
        ChatMessageView {
            id,
            channel_id: 1,
            sender_pubkey_fingerprint: String::new(),
            sender_nickname: nick.into(),
            is_own: false,
            created_at_unix_ms: 0,
            edited_at_unix_ms: None,
            deleted_at_unix_ms: None,
            body: body.into(),
            attachment: file.map(|f| AttachmentMetaDto {
                media_id: "m".into(),
                filename: f.into(),
                mime_type: "image/png".into(),
                byte_len: 1,
            }),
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
