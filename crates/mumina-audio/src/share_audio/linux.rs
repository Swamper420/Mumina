//! Linux share audio through PipeWire's command-line tools (no libpipewire link dependency,
//! like the Wayland screen capture):
//!
//! - `pw-dump` lists the graph: applications playing sound and their output ports.
//! - `pw-record --target 0` creates an unlinked capture node and writes raw `f32` stereo to
//!   stdout.
//! - `pw-link` connects every output stream of the chosen application to that node. A linker
//!   thread re-checks once a second, so streams the app opens later (next video, new game
//!   level) are picked up. The app keeps playing through the speakers as before.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use super::{
    SHARE_AUDIO_CHANNELS, SHARE_AUDIO_RATE_HZ, ShareAudioApp, ShareAudioCapture, ShareAudioMode,
    ShareAudioSupport,
};
use crate::AudioError;

const TOOLS: [&str; 3] = ["pw-record", "pw-dump", "pw-link"];
const RELINK_INTERVAL: Duration = Duration::from_secs(1);
/// Raw byte chunks buffered between the reader thread and the encoder (~1.3 s at 20 ms).
const CHUNK_QUEUE: usize = 64;

fn tool_on_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
}

pub(super) fn support() -> ShareAudioSupport {
    let missing: Vec<&str> = TOOLS.into_iter().filter(|t| !tool_on_path(t)).collect();
    ShareAudioSupport {
        mode: ShareAudioMode::Application,
        available: missing.is_empty(),
        reason: (!missing.is_empty()).then(|| {
            format!(
                "sharing sound needs PipeWire's {} (usually in the pipewire / pipewire-bin package)",
                missing.join(", ")
            )
        }),
    }
}

/// One `pw-dump` snapshot reduced to what the linker needs.
#[derive(Default)]
struct Graph {
    /// node id -> props
    nodes: HashMap<u64, serde_json::Map<String, Value>>,
    /// (port id, node id, is_output, audio.channel)
    ports: Vec<(u64, u64, bool, String)>,
    /// (output port, input port)
    links: HashSet<(u64, u64)>,
}

fn prop_str<'a>(props: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    props
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn prop_u64(props: &serde_json::Map<String, Value>, key: &str) -> Option<u64> {
    match props.get(key)? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn parse_graph(dump: &[u8]) -> Graph {
    let mut graph = Graph::default();
    let Ok(Value::Array(objects)) = serde_json::from_slice::<Value>(dump) else {
        return graph;
    };
    for obj in &objects {
        let (Some(id), Some(kind)) = (
            obj.get("id").and_then(Value::as_u64),
            obj.get("type").and_then(Value::as_str),
        ) else {
            continue;
        };
        let info = obj.get("info");
        let props = info.and_then(|i| i.get("props")).and_then(Value::as_object);
        match kind {
            "PipeWire:Interface:Node" => {
                if let Some(props) = props {
                    graph.nodes.insert(id, props.clone());
                }
            }
            "PipeWire:Interface:Port" => {
                let (Some(info), Some(props)) = (info, props) else {
                    continue;
                };
                let Some(node_id) = prop_u64(props, "node.id") else {
                    continue;
                };
                let output = info.get("direction").and_then(Value::as_str) == Some("output");
                let channel = prop_str(props, "audio.channel").unwrap_or("").to_string();
                graph.ports.push((id, node_id, output, channel));
            }
            "PipeWire:Interface:Link" => {
                if let Some(info) = info
                    && let (Some(out), Some(inp)) = (
                        info.get("output-port-id").and_then(Value::as_u64),
                        info.get("input-port-id").and_then(Value::as_u64),
                    )
                {
                    graph.links.insert((out, inp));
                }
            }
            _ => {}
        }
    }
    graph
}

fn dump_graph() -> Option<Graph> {
    let out = Command::new("pw-dump")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| parse_graph(&out.stdout))
}

/// Stable app key: survives the app closing and reopening its stream.
fn app_key(props: &serde_json::Map<String, Value>) -> Option<String> {
    prop_str(props, "application.process.binary")
        .or_else(|| prop_str(props, "application.name"))
        .or_else(|| prop_str(props, "node.name"))
        .map(str::to_string)
}

/// An application output stream that is not Mumina's own.
fn is_foreign_app_stream(props: &serde_json::Map<String, Value>) -> bool {
    if prop_str(props, "media.class") != Some("Stream/Output/Audio") {
        return false;
    }
    if prop_u64(props, "application.process.id") == Some(u64::from(std::process::id())) {
        return false;
    }
    !prop_str(props, "node.name").is_some_and(|n| n.starts_with("mumina-"))
}

fn apps_in(graph: &Graph) -> Vec<ShareAudioApp> {
    let mut apps: BTreeMap<String, String> = BTreeMap::new();
    for props in graph.nodes.values() {
        if !is_foreign_app_stream(props) {
            continue;
        }
        let Some(id) = app_key(props) else { continue };
        let name = prop_str(props, "application.name")
            .unwrap_or(&id)
            .to_string();
        apps.entry(id).or_insert(name);
    }
    let mut list: Vec<ShareAudioApp> = apps
        .into_iter()
        .map(|(id, name)| ShareAudioApp { id, name })
        .collect();
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

pub(super) fn list_apps() -> Vec<ShareAudioApp> {
    if !support().available {
        return Vec::new();
    }
    dump_graph().map(|g| apps_in(&g)).unwrap_or_default()
}

/// Which capture channels an app output channel feeds (`FL`=0, `FR`=1).
fn capture_channels(channel: &str) -> &'static [usize] {
    match channel {
        "FL" | "RL" | "SL" | "FLC" | "RLC" => &[0],
        "FR" | "RR" | "SR" | "FRC" | "RRC" => &[1],
        "MONO" | "FC" | "" => &[0, 1],
        _ => &[], // LFE and exotic layouts
    }
}

/// `(app output port, capture input port)` pairs that should exist but do not yet.
fn missing_links(graph: &Graph, app_id: &str, capture_node_name: &str) -> Vec<(u64, u64)> {
    let Some(capture_node) = graph
        .nodes
        .iter()
        .find(|(_, p)| prop_str(p, "node.name") == Some(capture_node_name))
        .map(|(&id, _)| id)
    else {
        return Vec::new();
    };
    let mut inputs = [None, None];
    for (port, node, output, channel) in &graph.ports {
        if *node == capture_node && !*output {
            match channel.as_str() {
                "FL" => inputs[0] = Some(*port),
                "FR" => inputs[1] = Some(*port),
                _ => {}
            }
        }
    }
    let app_nodes: HashSet<u64> = graph
        .nodes
        .iter()
        .filter(|(_, p)| is_foreign_app_stream(p) && app_key(p).as_deref() == Some(app_id))
        .map(|(&id, _)| id)
        .collect();
    let mut missing = Vec::new();
    for (port, node, output, channel) in &graph.ports {
        if !*output || !app_nodes.contains(node) {
            continue;
        }
        for &ch in capture_channels(channel) {
            if let Some(input) = inputs[ch]
                && !graph.links.contains(&(*port, input))
            {
                missing.push((*port, input));
            }
        }
    }
    missing
}

fn link_app(app_id: &str, capture_node_name: &str) {
    let Some(graph) = dump_graph() else { return };
    for (out, inp) in missing_links(&graph, app_id, capture_node_name) {
        let _ = Command::new("pw-link")
            .arg(out.to_string())
            .arg(inp.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Captures one application's sound via `pw-record` + `pw-link`.
pub(super) struct AppCapture {
    child: Child,
    chunks: Receiver<Vec<f32>>,
    stop: Arc<AtomicBool>,
    app_id: String,
}

impl AppCapture {
    pub(super) fn open(app_id: &str) -> Result<Self, AudioError> {
        let status = support();
        if !status.available {
            return Err(AudioError::Capture(status.reason.unwrap_or_default()));
        }
        if app_id.trim().is_empty() {
            return Err(AudioError::Capture(
                "choose an application to share sound from".into(),
            ));
        }
        let node_name = format!("mumina-share-audio-{}", std::process::id());
        let props = format!(
            "{{ node.name = \"{node_name}\" node.description = \"Mumina screen-share audio\" node.dont-reconnect = true }}"
        );
        let mut child = Command::new("pw-record")
            .args(["--target", "0", "--raw", "--format", "f32"])
            .args(["--rate", &SHARE_AUDIO_RATE_HZ.to_string()])
            .args(["--channels", &SHARE_AUDIO_CHANNELS.to_string()])
            .args(["--latency", "20ms", "-P", &props, "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| AudioError::Capture(format!("failed to start pw-record: {e}")))?;
        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            return Err(AudioError::Capture("pw-record has no stdout".into()));
        };

        let (tx, chunks) = sync_channel::<Vec<f32>>(CHUNK_QUEUE);
        thread::Builder::new()
            .name("mumina-share-audio-read".into())
            .spawn(move || {
                let mut buf = vec![0u8; 16 * 1024];
                let mut carry: Vec<u8> = Vec::with_capacity(4);
                loop {
                    let n = match stdout.read(&mut buf) {
                        Ok(0) | Err(_) => break, // pw-record exited
                        Ok(n) => n,
                    };
                    carry.extend_from_slice(&buf[..n]);
                    let (words, _) = carry.as_chunks::<4>();
                    let samples: Vec<f32> = words.iter().map(|b| f32::from_le_bytes(*b)).collect();
                    carry.drain(..samples.len() * 4);
                    // A stalled consumer loses audio rather than growing memory.
                    if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) =
                        tx.try_send(samples)
                    {
                        break;
                    }
                }
            })
            .map_err(|e| AudioError::Capture(format!("failed to spawn reader thread: {e}")))?;

        let stop = Arc::new(AtomicBool::new(false));
        let link_stop = Arc::clone(&stop);
        let link_app_id = app_id.to_string();
        thread::Builder::new()
            .name("mumina-share-audio-link".into())
            .spawn(move || {
                while !link_stop.load(Ordering::Acquire) {
                    link_app(&link_app_id, &node_name);
                    let mut slept = Duration::ZERO;
                    while slept < RELINK_INTERVAL && !link_stop.load(Ordering::Acquire) {
                        thread::sleep(Duration::from_millis(100));
                        slept += Duration::from_millis(100);
                    }
                }
            })
            .map_err(|e| AudioError::Capture(format!("failed to spawn linker thread: {e}")))?;

        Ok(Self {
            child,
            chunks,
            stop,
            app_id: app_id.to_string(),
        })
    }
}

impl ShareAudioCapture for AppCapture {
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError> {
        let before = out.len();
        match self.chunks.recv_timeout(timeout) {
            Ok(chunk) => out.extend_from_slice(&chunk),
            Err(RecvTimeoutError::Timeout) => return Ok(0),
            Err(RecvTimeoutError::Disconnected) => {
                return Err(AudioError::Capture("pw-record stopped".into()));
            }
        }
        while let Ok(chunk) = self.chunks.try_recv() {
            out.extend_from_slice(&chunk);
        }
        Ok(out.len() - before)
    }

    fn describe(&self) -> String {
        format!("PipeWire application '{}'", self.app_id)
    }
}

impl Drop for AppCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Our node disappears with the process, taking its links with it.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = r#"[
      {"id": 40, "type": "PipeWire:Interface:Node", "info": {"props": {
        "media.class": "Stream/Output/Audio", "node.name": "Firefox",
        "application.name": "Firefox", "application.process.binary": "firefox",
        "application.process.id": 4242}}},
      {"id": 41, "type": "PipeWire:Interface:Node", "info": {"props": {
        "media.class": "Stream/Output/Audio", "node.name": "Firefox",
        "application.name": "Firefox", "application.process.binary": "firefox"}}},
      {"id": 50, "type": "PipeWire:Interface:Node", "info": {"props": {
        "media.class": "Stream/Output/Audio", "node.name": "game",
        "application.name": "Some Game", "application.process.binary": "game.x86_64"}}},
      {"id": 60, "type": "PipeWire:Interface:Node", "info": {"props": {
        "media.class": "Stream/Input/Audio", "node.name": "mumina-share-audio-1"}}},
      {"id": 70, "type": "PipeWire:Interface:Node", "info": {"props": {
        "media.class": "Audio/Sink", "node.name": "speakers"}}},
      {"id": 401, "type": "PipeWire:Interface:Port", "info": {"direction": "output", "props": {"node.id": 40, "audio.channel": "FL"}}},
      {"id": 402, "type": "PipeWire:Interface:Port", "info": {"direction": "output", "props": {"node.id": 40, "audio.channel": "FR"}}},
      {"id": 411, "type": "PipeWire:Interface:Port", "info": {"direction": "output", "props": {"node.id": 41, "audio.channel": "MONO"}}},
      {"id": 501, "type": "PipeWire:Interface:Port", "info": {"direction": "output", "props": {"node.id": 50, "audio.channel": "FL"}}},
      {"id": 601, "type": "PipeWire:Interface:Port", "info": {"direction": "input", "props": {"node.id": 60, "audio.channel": "FL"}}},
      {"id": 602, "type": "PipeWire:Interface:Port", "info": {"direction": "input", "props": {"node.id": 60, "audio.channel": "FR"}}},
      {"id": 900, "type": "PipeWire:Interface:Link", "info": {"output-port-id": 401, "input-port-id": 601}}
    ]"#;

    #[test]
    fn lists_each_app_once_and_skips_non_app_nodes() {
        let graph = parse_graph(DUMP.as_bytes());
        let apps = apps_in(&graph);
        assert_eq!(
            apps,
            vec![
                ShareAudioApp {
                    id: "firefox".into(),
                    name: "Firefox".into()
                },
                ShareAudioApp {
                    id: "game.x86_64".into(),
                    name: "Some Game".into()
                },
            ]
        );
    }

    #[test]
    fn links_every_stream_of_the_app_without_duplicates() {
        let graph = parse_graph(DUMP.as_bytes());
        let mut missing = missing_links(&graph, "firefox", "mumina-share-audio-1");
        missing.sort_unstable();
        // 401->601 already exists; FR goes to FR; the mono stream feeds both inputs.
        assert_eq!(missing, vec![(402, 602), (411, 601), (411, 602)]);
        assert!(missing_links(&graph, "firefox", "no-such-node").is_empty());
        assert_eq!(
            missing_links(&graph, "game.x86_64", "mumina-share-audio-1"),
            vec![(501, 601)]
        );
    }

    /// Needs a running PipeWire session (`cargo test -- --ignored real_pipewire`): plays a tone
    /// with `pw-play`, captures only that app and checks the sound arrives.
    #[test]
    #[ignore = "needs a live PipeWire session"]
    fn real_pipewire_app_capture() {
        let dir = std::env::temp_dir().join(format!("mumina-pw-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let wav = dir.join("tone.wav");
        let rate = 48_000u32;
        let frames = rate * 4;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + frames * 4).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(frames * 4).to_le_bytes());
        for i in 0..frames {
            let v =
                ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 8000.0) as i16;
            bytes.extend_from_slice(&v.to_le_bytes());
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(&wav, bytes).expect("wav");
        let mut player = Command::new("pw-play")
            .args(["--volume", "0.05"])
            .arg(&wav)
            .spawn()
            .expect("pw-play");
        thread::sleep(Duration::from_millis(500));
        assert!(
            list_apps().iter().any(|a| a.id == "pw-play"),
            "{:?}",
            list_apps()
        );

        let mut cap = AppCapture::open("pw-play").expect("open capture");
        let mut pcm = Vec::new();
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(2) {
            cap.read(&mut pcm, Duration::from_millis(100))
                .expect("read");
        }
        let _ = player.kill();
        let _ = player.wait();
        let _ = std::fs::remove_dir_all(&dir);
        let tail = &pcm[pcm.len().saturating_sub(48_000)..];
        let rms = (tail.iter().map(|s| s * s).sum::<f32>() / tail.len().max(1) as f32).sqrt();
        assert!(pcm.len() > 48_000, "only {} samples", pcm.len());
        assert!(rms > 0.002, "captured rms {rms}");
    }

    #[test]
    fn garbage_dump_yields_empty_graph() {
        assert!(apps_in(&parse_graph(b"not json")).is_empty());
    }
}
