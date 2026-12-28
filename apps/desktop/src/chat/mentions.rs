//! `@username` completion in the composer. Candidates are the server's online accounts, then
//! recent senders in the open channel. Picking one inserts `@username ` and registers an explicit
//! mention tag, so the server pings that account whatever its display name is.

use super::*;
use mumina_protocol::Mention;
use slint::{ModelRc, VecModel};

use crate::MentionItem;

/// Rows shown at most.
const MAX_SUGGESTIONS: usize = 6;
/// Longest query still completed (names are short; longer text is not a mention).
const MAX_QUERY_CHARS: usize = 32;

struct Candidate {
    /// What is inserted after the `@`, and whom it means.
    tag: Mention,
    display_name: String,
    /// `tag` has a username, not just the display name of an old message.
    has_username: bool,
    fingerprint: String,
    online: bool,
}

pub(super) fn install(app: &Rc<ChatPresenter>) {
    let a = app.clone();
    app.store()
        .on_insert_mention(move |index| insert(&a, index));
}

/// The `@query` being typed at the end of `text`: the byte offset of `@` and the query.
/// Like the server, an `@` only starts a mention at the start, after whitespace or an opening
/// bracket (so e-mail addresses never complete).
fn trailing_query(text: &str) -> Option<(usize, &str)> {
    let at = text.rfind('@')?;
    if text[..at]
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace() && !"([{<".contains(c))
    {
        return None;
    }
    let query = &text[at + 1..];
    if query.chars().count() > MAX_QUERY_CHARS || query.chars().any(char::is_whitespace) {
        return None;
    }
    Some((at, query))
}

/// Online people first, then the channel's recent senders (newest first), one per account and
/// never ourselves, whatever other devices we use.
fn gather(st: &Conversation) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Some(snap) = &st.snap {
        seen.extend(snap.account.as_ref().map(|a| a.account_id));
        for p in &snap.peers {
            if !seen.insert(p.pubkey) {
                continue;
            }
            out.push(Candidate {
                tag: Mention {
                    nickname: p.username.clone(),
                    pubkey: p.pubkey,
                },
                display_name: p.nickname.clone(),
                has_username: true,
                fingerprint: p.pubkey_fingerprint.clone(),
                online: true,
            });
        }
    }
    let chat = &st.chat;
    if let Some(log) = chat.selected.and_then(|ch| chat.logs.get(&ch)) {
        for m in log.messages.iter().rev() {
            if m.is_own || !seen.insert(m.sender_pubkey) {
                continue;
            }
            let username = chat.usernames.get(&m.sender_pubkey);
            out.push(Candidate {
                tag: Mention {
                    nickname: username.unwrap_or(&m.sender_nickname).clone(),
                    pubkey: m.sender_pubkey,
                },
                display_name: m.sender_nickname.clone(),
                has_username: username.is_some(),
                fingerprint: m.sender_pubkey_fingerprint.clone(),
                online: false,
            });
        }
    }
    out
}

/// Names starting with `query` before names containing it, online before offline; otherwise
/// the gathered order is kept.
fn rank(candidates: Vec<Candidate>, query: &str) -> Vec<Candidate> {
    let query = query.to_lowercase();
    let mut scored: Vec<(u8, Candidate)> = candidates
        .into_iter()
        .filter_map(|c| {
            let names = [c.tag.nickname.to_lowercase(), c.display_name.to_lowercase()];
            let score = if names.iter().any(|n| n.starts_with(&query)) {
                0
            } else if names.iter().any(|n| n.contains(&query)) {
                2
            } else {
                return None;
            };
            Some((score + u8::from(!c.online), c))
        })
        .collect();
    scored.sort_by_key(|(score, _)| *score);
    scored
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, c)| c)
        .collect()
}

/// Refresh the suggestions for the composer `text`.
pub(super) fn update(app: &ChatPresenter, text: &str) {
    let found = {
        let st = app.conversation();
        match trailing_query(text) {
            Some((_, query)) if st.chat.selected.is_some() => rank(gather(&st), query),
            _ => Vec::new(),
        }
    };
    let items: Vec<MentionItem> = {
        let st = app.conversation();
        found
            .iter()
            .map(|c| MentionItem {
                username: if c.has_username {
                    c.tag.nickname.clone().into()
                } else {
                    slint::SharedString::new()
                },
                nickname: c.display_name.clone().into(),
                avatar: st
                    .chat
                    .avatars
                    .get(&c.fingerprint)
                    .cloned()
                    .unwrap_or_default(),
                online: c.online,
            })
            .collect()
    };
    app.conversation_mut().chat.mention_choices = found.into_iter().map(|c| c.tag).collect();
    let store = app.store();
    store.set_mention_index(0);
    store.set_mention_autocomplete(if items.is_empty() {
        ModelRc::default()
    } else {
        ModelRc::new(VecModel::from(items))
    });
}

pub(super) fn clear(app: &ChatPresenter) {
    app.conversation_mut().chat.mention_choices.clear();
    app.store().set_mention_autocomplete(ModelRc::default());
}

fn insert(app: &Rc<ChatPresenter>, index: i32) {
    let tag = usize::try_from(index)
        .ok()
        .and_then(|i| app.conversation().chat.mention_choices.get(i).cloned());
    let Some(tag) = tag else { return };
    let store = app.store();
    let current = store.get_composer().to_string();
    let Some((at, _)) = trailing_query(&current) else {
        clear(app);
        return;
    };
    let next = format!("{}@{} ", &current[..at], tag.nickname);
    delivery::remember(app, tag);
    store.set_composer(next.clone().into());
    store.set_composer_focus(store.get_composer_focus().wrapping_add(1));
    super::on_composer_edited(app, &next);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(name: &str, key: u8, online: bool) -> Candidate {
        Candidate {
            tag: Mention {
                nickname: name.into(),
                pubkey: [key; 32],
            },
            display_name: name.into(),
            has_username: true,
            fingerprint: String::new(),
            online,
        }
    }

    fn names(list: &[Candidate]) -> Vec<&str> {
        list.iter().map(|c| c.tag.nickname.as_str()).collect()
    }

    #[test]
    fn only_a_trailing_tag_is_completed() {
        assert_eq!(trailing_query("@"), Some((0, "")));
        assert_eq!(trailing_query("hi @Al"), Some((3, "Al")));
        assert_eq!(trailing_query("(@bo"), Some((1, "bo")));
        assert_eq!(trailing_query("héllo @Zoë"), Some((7, "Zoë")));
        assert_eq!(trailing_query("mail me@home"), None);
        assert_eq!(trailing_query("@alice hello"), None);
        assert_eq!(trailing_query("@alice "), None);
        assert_eq!(trailing_query("no tag"), None);
        assert_eq!(trailing_query(&format!("@{}", "a".repeat(33))), None);
    }

    #[test]
    fn prefix_and_online_matches_come_first() {
        let list = vec![
            cand("Malice", 1, true),
            cand("alex", 2, false),
            cand("Alice", 3, true),
            cand("Bob", 4, true),
            cand("alba", 5, true),
        ];
        assert_eq!(
            names(&rank(list, "AL")),
            ["Alice", "alba", "alex", "Malice"]
        );
    }

    #[test]
    fn display_names_find_people_too() {
        let mut terry = cand("tr0y", 1, true);
        terry.display_name = "Terry".into();
        let found = rank(vec![terry, cand("Bob", 2, true)], "ter");
        assert_eq!(
            names(&found),
            ["tr0y"],
            "the username is what gets inserted"
        );
    }

    #[test]
    fn an_empty_query_lists_everyone_up_to_the_limit() {
        let list: Vec<_> = (0..10)
            .map(|i| cand(&format!("u{i}"), i, i % 2 == 0))
            .collect();
        let ranked = rank(list, "");
        assert_eq!(ranked.len(), MAX_SUGGESTIONS);
        assert!(ranked[..5].iter().all(|c| c.online));
        assert!(rank(vec![cand("Bob", 1, true)], "zed").is_empty());
    }
}
