//! Which sound, if any, chat activity makes. Kept calm: one sound per message at most, and
//! pauses between sounds in a busy channel.
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use mumina_audio::SoundCue;
use mumina_protocol::{PublicKeyBytes, Reaction};

use crate::chat::ChatMessageView;

/// Between sounds for messages; mentions always sound.
const MESSAGE_PAUSE: Duration = Duration::from_secs(1);
const REACTION_PAUSE: Duration = Duration::from_secs(2);
/// My newest messages whose reactions are followed.
const FOLLOWED: usize = 512;

/// Who reacted to a message with what.
type Reactions = HashSet<(String, PublicKeyBytes)>;

#[derive(Default)]
pub(super) struct ChatCues {
    /// My recent messages with their reactions, by id.
    mine: BTreeMap<i64, Reactions>,
    last_message: Option<Instant>,
    last_reaction: Option<Instant>,
}

impl ChatCues {
    /// Forget everything: another server has other messages.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Follow my messages of a history page.
    pub(super) fn seen(&mut self, messages: &[ChatMessageView]) {
        for m in messages.iter().filter(|m| m.is_own) {
            self.mine.insert(m.id, reactions(&m.reactions));
        }
        while self.mine.len() > FOLLOWED {
            self.mine.pop_first();
        }
    }

    /// The sound of a new message. `on` tells which cues the user wants to hear.
    pub(super) fn message(
        &mut self,
        message: &ChatMessageView,
        now: Instant,
        on: impl Fn(SoundCue) -> bool,
    ) -> Option<SoundCue> {
        self.seen(std::slice::from_ref(message));
        if message.is_own {
            return None;
        }
        let to_me = message.mentioned
            || message
                .reply
                .as_ref()
                .is_some_and(|r| self.mine.contains_key(&r.id));
        let cue = [
            to_me.then_some(SoundCue::Mentioned),
            (!message.attachments.is_empty()).then_some(SoundCue::FileShared),
            Some(SoundCue::MessageReceived),
        ]
        .into_iter()
        .flatten()
        .find(|cue| on(*cue))?;
        if cue != SoundCue::Mentioned && !rested(self.last_message, now, MESSAGE_PAUSE) {
            return None;
        }
        self.last_message = Some(now);
        Some(cue)
    }

    /// The sound of a message's reactions having become `now_there`.
    pub(super) fn reacted(
        &mut self,
        message_id: i64,
        now_there: &[Reaction],
        me: &PublicKeyBytes,
        now: Instant,
    ) -> Option<SoundCue> {
        let known = self.mine.get_mut(&message_id)?;
        let next = reactions(now_there);
        let added = next.difference(known).any(|(_, user)| user != me);
        *known = next;
        if !added || !rested(self.last_reaction, now, REACTION_PAUSE) {
            return None;
        }
        self.last_reaction = Some(now);
        Some(SoundCue::ReactionReceived)
    }
}

fn reactions(list: &[Reaction]) -> Reactions {
    list.iter()
        .flat_map(|r| r.users.iter().map(|u| (r.emoji.clone(), *u)))
        .collect()
}

fn rested(last: Option<Instant>, now: Instant, pause: Duration) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= pause)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::ReplyPreview;

    const ME: PublicKeyBytes = [1; 32];
    const OTHER: PublicKeyBytes = [2; 32];

    fn message(id: i64, own: bool) -> ChatMessageView {
        ChatMessageView {
            sender_pubkey: if own { ME } else { OTHER },
            mentioned: false,
            mentions: vec![],
            reactions: vec![],
            reply: None,
            pinned: false,
            id,
            channel_id: 1,
            sender_pubkey_fingerprint: String::new(),
            sender_nickname: String::new(),
            is_own: own,
            created_at_unix_ms: 0,
            edited_at_unix_ms: None,
            deleted_at_unix_ms: None,
            body: "hi".into(),
            attachments: vec![],
        }
    }

    fn reaction(users: &[PublicKeyBytes]) -> Vec<Reaction> {
        vec![Reaction {
            emoji: "tada".into(),
            users: users.to_vec(),
            names: Vec::new(),
        }]
    }

    #[test]
    fn messages_sound_once_a_second_and_mentions_always() {
        let mut cues = ChatCues::default();
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let all = |_| true;
        assert_eq!(cues.message(&message(1, true), at(0), all), None);
        assert_eq!(
            cues.message(&message(2, false), at(0), all),
            Some(SoundCue::MessageReceived)
        );
        assert_eq!(cues.message(&message(3, false), at(900), all), None);
        let mut ping = message(4, false);
        ping.mentioned = true;
        assert_eq!(cues.message(&ping, at(950), all), Some(SoundCue::Mentioned));
        let mut reply = message(5, false);
        let to = |id| {
            Some(ReplyPreview {
                id,
                author: String::new(),
                excerpt: None,
            })
        };
        reply.reply = to(1);
        assert_eq!(
            cues.message(&reply, at(990), all),
            Some(SoundCue::Mentioned)
        );
        reply.reply = to(2);
        assert_eq!(cues.message(&reply, at(1_000), all), None);
        // What is switched off falls back to a plainer sound, or none.
        let no_mentions = |c| c == SoundCue::MessageReceived;
        assert_eq!(
            cues.message(&ping, at(9_000), no_mentions),
            Some(SoundCue::MessageReceived)
        );
        assert_eq!(cues.message(&ping, at(20_000), |_| false), None);
    }

    #[test]
    fn only_new_reactions_of_others_to_my_messages_sound() {
        let mut cues = ChatCues::default();
        let t = Instant::now();
        let at = |secs| t + Duration::from_secs(secs);
        let mut old = message(7, true);
        old.reactions = reaction(&[OTHER]);
        cues.seen(&[old, message(8, false)]);
        let mut hear =
            |id, users: &[PublicKeyBytes], secs| cues.reacted(id, &reaction(users), &ME, at(secs));
        assert_eq!(hear(8, &[OTHER], 0), None, "not my message");
        assert_eq!(hear(7, &[OTHER], 0), None, "it was there already");
        assert_eq!(hear(7, &[OTHER, ME], 0), None, "my own");
        assert_eq!(hear(7, &[ME], 0), None, "taken away");
        let yes = Some(SoundCue::ReactionReceived);
        assert_eq!(hear(7, &[ME, OTHER], 5), yes);
        assert_eq!(hear(7, &[ME, OTHER, [3; 32]], 6), None, "too soon");
        assert_eq!(hear(7, &[ME, OTHER, [3; 32], [4; 32]], 8), yes);
    }

    #[test]
    fn it_follows_a_bounded_number_of_messages() {
        let mut cues = ChatCues::default();
        cues.seen(&(0..2_000).map(|id| message(id, true)).collect::<Vec<_>>());
        assert_eq!(cues.mine.len(), FOLLOWED);
        assert!(cues.mine.contains_key(&1_999));
    }
}
