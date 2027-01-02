//! Process bridge: drive a connected [`Bot`] from another program over line-delimited JSON.
//!
//! This is how bots written in other languages (for example the Python Mumina Butler, a fork of
//! Mumble-Butler) join Mumina without reimplementing QUIC, TOFU, Ed25519 auth or Opus. The
//! `mumina-bot-bridge` binary connects, then calls [`run_bridge`] with its stdin/stdout; the
//! parent writes [`BridgeCommand`]s and reads [`BridgeEvent`]s. Logs go to stderr only.
//!
//! The parent is trusted (it launched the bridge and owns its credentials); the bridge still
//! validates every command and reports malformed input as an `error` event instead of exiting.

mod protocol;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use mumina_protocol::{AccountId, ChannelId, ChatMessageDto, PeerInfo, SessionId};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{Semaphore, mpsc};
use tracing::{debug, warn};

pub use protocol::{
    BRIDGE_PROTOCOL_VERSION, BridgeAttachment, BridgeChannel, BridgeCommand, BridgeEvent,
    BridgePeer, decode_pcm_s16le_b64, encode_pcm_s16le_b64,
};

use crate::{Bot, BotError, BotEvent};

/// Events waiting to be written to the parent. Voice beyond this is dropped (real-time audio
/// is useless late); everything else waits.
const EVENT_QUEUE: usize = 512;
/// Ordered chat / channel commands waiting for the server.
const COMMAND_QUEUE: usize = 256;
/// Maximum length of a single command line read from stdin (2 MiB).
const MAX_COMMAND_LINE_BYTES: usize = 2 * 1024 * 1024;
/// Maximum concurrent `SendFile` upload tasks.
const MAX_CONCURRENT_UPLOADS: usize = 4;

/// Why [`run_bridge`] returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeExit {
    /// The parent sent `quit`.
    Quit,
    /// The parent closed the bridge's input.
    InputClosed,
    /// The parent stopped reading the bridge's output.
    OutputClosed,
    /// The server connection dropped (a `disconnected` event was written).
    Disconnected(String),
}

/// The connected sessions as the parent has been told about them: whose each is, and the voice
/// channel it is in.
#[derive(Default)]
struct Roster(BTreeMap<SessionId, (AccountId, Option<ChannelId>)>);

impl Roster {
    fn update(&mut self, peer: &PeerInfo) {
        let entry = (peer.account_id, peer.channel_id);
        self.0.insert(peer.session_id, entry);
    }

    /// A session of `account`: one in `channel_id` if there is any, else one in voice, else
    /// whichever connected first.
    fn session_of(&self, account: &AccountId, channel_id: ChannelId) -> Option<SessionId> {
        self.0
            .iter()
            .filter(|(_, (owner, _))| owner == account)
            .min_by_key(|(_, (_, channel))| (*channel != Some(channel_id), channel.is_none()))
            .map(|(session_id, _)| *session_id)
    }
}

/// Write one event as a JSON line and flush it.
pub async fn write_event<W: AsyncWrite + Unpin>(
    out: &mut W,
    event: &BridgeEvent,
) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(event).map_err(std::io::Error::other)?;
    line.push(b'\n');
    out.write_all(&line).await?;
    out.flush().await
}

/// The `ready` event describing the bot's current state.
pub async fn ready_event(bot: &Bot) -> BridgeEvent {
    BridgeEvent::Ready {
        protocol: BRIDGE_PROTOCOL_VERSION,
        session_id: bot.session_id(),
        account_id: hex::encode(bot.account_id()),
        nickname: bot.nickname().to_string(),
        server_name: bot.server_name().to_string(),
        identity_fingerprint: bot.identity_fingerprint().to_string(),
        channel_id: bot.current_channel().await,
        channels: bot.channels().await.into_iter().map(Into::into).collect(),
        peers: bot.peers().await.into_iter().map(Into::into).collect(),
    }
}

/// Serve `bot` to the parent: write `ready`, then forward events to `output` and execute
/// commands read from `input` until the parent quits or the connection drops.
pub async fn run_bridge<R, W>(bot: Arc<Bot>, input: R, output: W) -> Result<BridgeExit, BotError>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (events, events_rx) = mpsc::channel::<BridgeEvent>(EVENT_QUEUE);
    let writer = tokio::spawn(write_events(output, events_rx));

    let mut roster = Roster::default();
    for peer in bot.peers().await {
        roster.update(&peer);
    }
    let exit = if events.send(ready_event(&bot).await).await.is_err() {
        BridgeExit::OutputClosed
    } else {
        let (commands, commands_rx) = mpsc::channel::<BridgeCommand>(COMMAND_QUEUE);
        let worker = tokio::spawn(run_ordered_commands(
            Arc::clone(&bot),
            commands_rx,
            events.clone(),
        ));
        let exit = serve(&bot, input, &events, &commands, &mut roster).await;
        drop(commands);
        worker.abort();
        // Wait for the abort so the worker's `Arc<Bot>` is gone before the caller disconnects.
        let _ = worker.await;
        exit?
    };

    // Let the writer drain (so `disconnected` reaches the parent), then stop.
    drop(events);
    let _ = writer.await;
    Ok(exit)
}

async fn read_line_capped<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<Option<Result<String, String>>> {
    let mut buf = Vec::new();
    let mut too_long = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if buf.is_empty() && !too_long {
                return Ok(None);
            }
            break;
        }
        let (consume_len, found_newline) = match available.iter().position(|&b| b == b'\n') {
            Some(pos) => (pos + 1, true),
            None => (available.len(), false),
        };
        if !too_long {
            let payload_len = if found_newline {
                consume_len - 1
            } else {
                consume_len
            };
            if buf.len().saturating_add(payload_len) > max_bytes {
                too_long = true;
                buf.clear();
            } else {
                buf.extend_from_slice(&available[..payload_len]);
            }
        }
        reader.consume(consume_len);
        if found_newline {
            break;
        }
    }
    if too_long {
        return Ok(Some(Err(format!(
            "command line exceeds {max_bytes} bytes limit"
        ))));
    }
    if buf.ends_with(b"\r") {
        buf.pop();
    }
    Ok(Some(String::from_utf8(buf).map_err(|e| {
        format!("command line is not valid UTF-8: {e}")
    })))
}

async fn serve<R: AsyncBufRead + Unpin>(
    bot: &Arc<Bot>,
    mut input: R,
    events: &mpsc::Sender<BridgeEvent>,
    commands: &mpsc::Sender<BridgeCommand>,
    roster: &mut Roster,
) -> Result<BridgeExit, BotError> {
    let upload_slots = Arc::new(Semaphore::new(MAX_CONCURRENT_UPLOADS));
    loop {
        tokio::select! {
            event = bot.next_event() => {
                let Some(event) = event else {
                    return Ok(BridgeExit::Disconnected("event stream ended".into()));
                };
                if let BotEvent::Disconnected { reason } = event {
                    let _ = events.send(BridgeEvent::Disconnected { reason: reason.clone() }).await;
                    return Ok(BridgeExit::Disconnected(reason));
                }
                if let BotEvent::Voice(chunk) = event {
                    // Never let a slow parent back up decoding: drop late voice.
                    if events.try_send(BridgeEvent::Voice {
                        session_id: chunk.session_id,
                        channel_id: chunk.channel_id,
                        seq: chunk.seq,
                        pcm: encode_pcm_s16le_b64(&chunk.samples),
                    }).is_err() && events.is_closed() {
                        return Ok(BridgeExit::OutputClosed);
                    }
                    continue;
                }
                if let Some(out) = map_event(bot, event, roster).await
                    && events.send(out).await.is_err()
                {
                    return Ok(BridgeExit::OutputClosed);
                }
            }
            line = read_line_capped(&mut input, MAX_COMMAND_LINE_BYTES) => {
                let Some(line) = line? else {
                    return Ok(BridgeExit::InputClosed);
                };
                let line = match line {
                    Ok(line) => line,
                    Err(message) => {
                        if events.send(BridgeEvent::Error { message }).await.is_err() {
                            return Ok(BridgeExit::OutputClosed);
                        }
                        continue;
                    }
                };
                if line.trim().is_empty() {
                    continue;
                }
                let command = match serde_json::from_str::<BridgeCommand>(&line) {
                    Ok(command) => command,
                    Err(err) => {
                        let message = format!("invalid command: {err}");
                        if events.send(BridgeEvent::Error { message }).await.is_err() {
                            return Ok(BridgeExit::OutputClosed);
                        }
                        continue;
                    }
                };
                match command {
                    BridgeCommand::Quit => return Ok(BridgeExit::Quit),
                    // Speech control is immediate: never queued behind chat or uploads.
                    BridgeCommand::Speak { pcm } => match decode_pcm_s16le_b64(&pcm) {
                        Ok(samples) => bot.speak(samples),
                        Err(message) => {
                            let _ = events.send(BridgeEvent::Error { message }).await;
                        }
                    },
                    BridgeCommand::StopSpeaking => bot.stop_speaking(),
                    // Uploads can take seconds; run them beside the ordered queue, bounded.
                    cmd @ BridgeCommand::SendFile { .. } => {
                        let Ok(permit) = Arc::clone(&upload_slots).try_acquire_owned() else {
                            let message = format!(
                                "too many concurrent file uploads (max {MAX_CONCURRENT_UPLOADS})"
                            );
                            if events.send(BridgeEvent::Error { message }).await.is_err() {
                                return Ok(BridgeExit::OutputClosed);
                            }
                            continue;
                        };
                        let bot = Arc::clone(bot);
                        let events = events.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            execute(&bot, cmd, &events).await;
                        });
                    }
                    cmd => {
                        if commands.send(cmd).await.is_err() {
                            return Err(BotError::Task("command worker stopped".into()));
                        }
                    }
                }
            }
        }
    }
}

async fn write_events<W: AsyncWrite + Unpin>(mut out: W, mut rx: mpsc::Receiver<BridgeEvent>) {
    while let Some(event) = rx.recv().await {
        if let Err(err) = write_event(&mut out, &event).await {
            debug!(error = %err, "bridge output closed");
            return;
        }
    }
}

/// Runs chat, channel and voice-state commands one at a time, in the order they arrived.
async fn run_ordered_commands(
    bot: Arc<Bot>,
    mut rx: mpsc::Receiver<BridgeCommand>,
    events: mpsc::Sender<BridgeEvent>,
) {
    while let Some(cmd) = rx.recv().await {
        execute(&bot, cmd, &events).await;
    }
}

async fn execute(bot: &Bot, cmd: BridgeCommand, events: &mpsc::Sender<BridgeEvent>) {
    let (id, result) = match cmd {
        BridgeCommand::SendMessage {
            id,
            body,
            channel_id,
        } => {
            let result = match channel_id {
                Some(ch) => bot.send_message_to(ch, body).await,
                None => bot.send_message(body).await,
            };
            (id, result.map_err(|e| e.to_string()))
        }
        BridgeCommand::SendFile {
            id,
            path,
            caption,
            channel_id,
        } => {
            let channel = match channel_id {
                Some(ch) => Some(ch),
                None => bot.current_channel().await,
            };
            let result = match channel {
                Some(ch) => bot
                    .send_file(ch, Path::new(&path), caption)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                None => Err(BotError::NotInChannel.to_string()),
            };
            (id, result)
        }
        BridgeCommand::JoinChannel { id, channel } => {
            let result = match bot.find_channel(&channel).await {
                Some(found) => bot
                    .join_channel(Some(found.id))
                    .await
                    .map_err(|e| e.to_string()),
                None => Err(format!("no channel named '{channel}'")),
            };
            (id, result)
        }
        BridgeCommand::SetVoiceState {
            id,
            muted,
            deafened,
        } => (
            id,
            bot.set_voice_state(muted, deafened)
                .await
                .map_err(|e| e.to_string()),
        ),
        BridgeCommand::Speak { .. } | BridgeCommand::StopSpeaking | BridgeCommand::Quit => {
            return;
        }
    };
    let report = match (id, result) {
        (Some(id), result) => BridgeEvent::Result {
            id,
            ok: result.is_ok(),
            error: result.err(),
        },
        (None, Err(message)) => BridgeEvent::Error { message },
        (None, Ok(())) => return,
    };
    if let BridgeEvent::Error { message } = &report {
        warn!(%message, "bridge command failed");
    }
    let _ = events.send(report).await;
}

/// Translate an SDK event; `None` for events the bridge protocol does not carry
/// (edits, deletions, watch parties, music tracks).
async fn map_event(bot: &Bot, event: BotEvent, roster: &mut Roster) -> Option<BridgeEvent> {
    Some(match event {
        BotEvent::Chat(msg) => chat_event(bot, msg, roster),
        BotEvent::PeerJoined(peer) => {
            roster.update(&peer);
            BridgeEvent::PeerJoined { peer: peer.into() }
        }
        BotEvent::PeerUpdated(peer) => {
            roster.update(&peer);
            BridgeEvent::PeerUpdated { peer: peer.into() }
        }
        BotEvent::PeerLeft { session_id } => {
            roster.0.remove(&session_id);
            BridgeEvent::PeerLeft { session_id }
        }
        BotEvent::ChannelsChanged => BridgeEvent::Channels {
            channels: bot.channels().await.into_iter().map(Into::into).collect(),
        },
        BotEvent::VoiceEnded { session_id } => BridgeEvent::VoiceEnded { session_id },
        BotEvent::Error(message) => BridgeEvent::Error { message },
        BotEvent::ChatEdited(_)
        | BotEvent::ChatDeleted { .. }
        | BotEvent::WatchPartyUpdated(_)
        | BotEvent::WatchPartyEnded { .. }
        | BotEvent::TrackFinished { .. }
        | BotEvent::TrackError { .. }
        | BotEvent::Voice(_)
        | BotEvent::PanelRequest(_)
        | BotEvent::Disconnected { .. } => return None,
    })
}

fn chat_event(bot: &Bot, msg: ChatMessageDto, roster: &Roster) -> BridgeEvent {
    BridgeEvent::Chat {
        message_id: msg.id,
        channel_id: msg.channel_id,
        sender_account: hex::encode(msg.sender_pubkey),
        sender_session: roster.session_of(&msg.sender_pubkey, msg.channel_id),
        sender_nickname: msg.sender_nickname,
        is_own: msg.sender_pubkey == bot.account_id(),
        body: msg.body,
        attachment: msg.attachments.into_iter().next().map(Into::into),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sender_with_several_devices_is_found_in_the_channel() {
        const ANN: AccountId = [1; 32];
        const BO: AccountId = [2; 32];
        let mut roster = Roster(BTreeMap::from([
            (4, (ANN, None)),
            (5, (ANN, Some(2))),
            (6, (ANN, Some(1))),
            (7, (BO, None)),
        ]));
        assert_eq!(roster.session_of(&ANN, 1), Some(6));
        assert_eq!(roster.session_of(&ANN, 3), Some(5));
        roster.0.remove(&6);
        roster.0.remove(&5);
        assert_eq!(roster.session_of(&ANN, 1), Some(4));
        assert_eq!(roster.session_of(&BO, 1), Some(7));
        assert_eq!(roster.session_of(&[3; 32], 1), None);
    }
}
