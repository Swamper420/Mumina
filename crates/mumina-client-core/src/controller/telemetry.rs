//! Background PTT synchronization, speaking-edge detection, and voice/video telemetry ticker.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mumina_audio::MixerTelemetry;
use tokio::sync::{RwLock, broadcast};
use tokio::task::JoinHandle;

use super::screen_share::ActiveLocalShare;
use super::{ControllerEvent, ControllerState, VoiceTelemetry};
use crate::session::ClientSession;
use crate::video::{VideoSinkHub, VideoStreamTelemetry};

pub(super) fn spawn_telemetry_ticker(
    state: Arc<RwLock<ControllerState>>,
    session: Arc<ClientSession>,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_hub: Arc<VideoSinkHub>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(15));
        let mut tick_count: u32 = 0;
        let mut last_hotkey = state.read().await.voice.hotkey.status();
        let mut last_shortcuts = state.read().await.voice.shortcuts.status();
        let mut warned_size = false;
        let mut warned_transport = false;
        let mut prev_bw_at = Instant::now();
        let mut prev_quality_at = Instant::now();
        let mut prev_late_dropped: u64 = 0;
        let mut prev_packets_lost: u64 = 0;
        let mut prev_packets_total: u64 = 0;
        let mut prev_tx_bytes: u64 = 0;
        let mut prev_rx_bytes: u64 = 0;
        let mut prev_vtx_bytes: u64 = 0;
        let mut prev_vrx_bytes: u64 = 0;
        let mut prev_vframes: u64 = 0;
        let mut cached_tx_kbps: f32 = 0.0;
        let mut cached_rx_kbps: f32 = 0.0;
        let mut cached_video_tx_kbps: f32 = 0.0;
        let mut cached_video_rx_kbps: f32 = 0.0;
        let mut cached_video_fps: f32 = 0.0;
        let mut cached_video_streams: Vec<VideoStreamTelemetry> = Vec::new();

        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);

            let net_stats = session.network_stats();
            // One notice per cause per connection. Stats retain the totals.
            if !warned_size && net_stats.oversized_voice > 0 {
                warned_size = true;
                let _ = events_tx.send(ControllerEvent::VoiceWarning {
                    message: "Voice packets are too large. Lower the bitrate or frame \
                              duration in Audio settings."
                        .into(),
                });
            }
            if !warned_transport && net_stats.failed_voice > 0 {
                warned_transport = true;
                let _ = events_tx.send(ControllerEvent::VoiceWarning {
                    message:
                        "Voice packets could not be sent. Check the connection and Live Stats."
                            .into(),
                });
            }
            let actions;
            let (
                local_speaking,
                input_level_db,
                input_peak_db,
                pre_denoise_level_db,
                denoiser_inference_ms,
                loopback_active,
                speaking_senders,
                rtt_ms,
                mixer_telemetry,
                video_encode_ms,
                total_vframes,
                last_telemetry_arc,
                mut changed,
            ) = {
                let guard = state.read().await;
                if !guard
                    .session
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(s, &session))
                {
                    break;
                }
                actions = guard.voice.shortcuts.poll(
                    guard.voice.shortcuts_blocked.load(Ordering::Acquire),
                    guard.voice.shortcuts_typing.load(Ordering::Acquire),
                );
                let pressed = guard.voice.hotkey.is_pressed()
                    || guard.voice.manual_ptt.load(Ordering::Acquire);
                let effective_rtt = guard.rtt_ms.or(Some(net_stats.quic_rtt_ms));
                let video_encode_ms = guard.screen.local_share.as_ref().map_or((0.0, 0, 0), |l| {
                    (l.last_encode_ms(), l.target_kbps(), l.frames_dropped())
                });
                let total_vframes = guard
                    .screen
                    .local_share
                    .as_ref()
                    .map_or(0, ActiveLocalShare::frames_sent);
                if let Some(audio) = &guard.voice.audio {
                    audio.set_ptt_pressed(pressed);
                    let ls = audio.local_speaking();
                    let lvl = audio.input_level_db();
                    let peak = audio.input_peak_db();
                    let pre_lvl = audio.pre_denoise_level_db();
                    let inf_ms = audio.denoiser_inference_ms();
                    let ss = audio.speaking_senders();
                    let mixer = audio.mixer_telemetry();
                    let edge = ls != guard.voice.local_speaking
                        || ss != guard.voice.speaking_senders
                        || guard.device_changed()
                        || guard.voice.mute_untold;
                    (
                        ls,
                        lvl,
                        peak,
                        pre_lvl,
                        inf_ms,
                        guard.voice.loopback_active,
                        ss,
                        effective_rtt,
                        mixer,
                        video_encode_ms,
                        total_vframes,
                        Arc::clone(&guard.voice.last_telemetry),
                        edge,
                    )
                } else {
                    let edge = guard.voice.local_speaking
                        || !guard.voice.speaking_senders.is_empty()
                        || guard.voice.mute_untold;
                    (
                        false,
                        -100.0,
                        -100.0,
                        -100.0,
                        0.0,
                        guard.voice.loopback_active,
                        Vec::new(),
                        effective_rtt,
                        MixerTelemetry::default(),
                        video_encode_ms,
                        total_vframes,
                        Arc::clone(&guard.voice.last_telemetry),
                        edge,
                    )
                }
            };

            changed |= actions != super::shortcuts::Actions::default();
            if tick_count.is_multiple_of(60) {
                let shortcuts = state.read().await.voice.shortcuts.status();
                changed |= shortcuts != last_shortcuts;
                last_shortcuts = shortcuts;
                let status = state.read().await.voice.hotkey.status();
                changed |= status != last_hotkey;
                last_hotkey = status;
            }
            let now = Instant::now();
            let dt_secs = now.duration_since(prev_bw_at).as_secs_f32();
            if dt_secs >= 0.25 {
                let tx_delta = net_stats.voice_tx_bytes.saturating_sub(prev_tx_bytes);
                let rx_delta = net_stats.voice_rx_bytes.saturating_sub(prev_rx_bytes);
                let vtx_delta = net_stats.video_tx_bytes.saturating_sub(prev_vtx_bytes);
                let vrx_delta = net_stats.video_rx_bytes.saturating_sub(prev_vrx_bytes);
                let vf_delta = total_vframes.saturating_sub(prev_vframes);
                cached_tx_kbps = (tx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                cached_rx_kbps = (rx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                cached_video_tx_kbps = (vtx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                cached_video_rx_kbps = (vrx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                cached_video_streams = video_hub.telemetry();
                cached_video_fps = if total_vframes > 0 {
                    vf_delta as f32 / dt_secs
                } else {
                    cached_video_streams
                        .iter()
                        .filter(|s| !s.local_preview)
                        .map(|s| s.fps)
                        .fold(0.0, f32::max)
                };
                prev_tx_bytes = net_stats.voice_tx_bytes;
                prev_rx_bytes = net_stats.voice_rx_bytes;
                prev_vtx_bytes = net_stats.video_tx_bytes;
                prev_vrx_bytes = net_stats.video_rx_bytes;
                prev_vframes = total_vframes;
                prev_bw_at = now;
            }

            if changed {
                let mut guard = state.write().await;
                if !guard
                    .session
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(s, &session))
                {
                    break;
                }
                guard.apply_shortcut(actions);
                if !guard.voice.self_muted
                    && guard.voice.audio.as_ref().is_some_and(|a| a.listen_only())
                {
                    guard.voice.self_muted = true;
                    guard.voice.mute_untold = true;
                }
                if std::mem::take(&mut guard.voice.mute_untold) {
                    let _ = session
                        .set_voice_state(guard.voice.self_muted, guard.voice.self_deafened)
                        .await;
                }
                guard.voice.local_speaking = local_speaking;
                guard.voice.speaking_senders.clone_from(&speaking_senders);
                guard.device_change_told();
                let snap = guard.build_snapshot().await;
                drop(guard);
                let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
            }

            if changed || tick_count.is_multiple_of(4) {
                let active_talkers =
                    u16::from(local_speaking) + u16::try_from(speaking_senders.len()).unwrap_or(0);
                let (in_voice, drops, capture_overruns, playback_depth_ms, playback_underruns) = {
                    let guard = state.read().await;
                    let in_voice = guard.voice.current_channel_id.is_some();
                    let (d, co, pd, pu) = guard.voice.audio.as_ref().map_or((0, 0, 0, 0), |a| {
                        (
                            a.queue_drops(),
                            a.capture_overruns(),
                            a.playback_depth_ms(),
                            a.playback_underruns(),
                        )
                    });
                    (in_voice, d, co, pd, pu)
                };
                if in_voice {
                    let q_dt = now.duration_since(prev_quality_at).as_secs_f32();
                    if q_dt >= 2.0 {
                        let cur_lost = mixer_telemetry
                            .plc_frames
                            .saturating_sub(mixer_telemetry.waited_frames)
                            + mixer_telemetry.fec_recovered
                            + mixer_telemetry.red_recovered
                            + mixer_telemetry.late_dropped
                            + mixer_telemetry.overflow_dropped;
                        let cur_total = mixer_telemetry
                            .packets_popped
                            .saturating_sub(mixer_telemetry.red_recovered)
                            + cur_lost;
                        let d_lost = cur_lost.saturating_sub(prev_packets_lost);
                        let d_total = cur_total.saturating_sub(prev_packets_total);
                        let d_late = mixer_telemetry
                            .late_dropped
                            .saturating_sub(prev_late_dropped);
                        let loss_x10 = if d_total > 0 {
                            ((d_lost as f32 / d_total as f32) * 1000.0)
                                .round()
                                .clamp(0.0, 1000.0) as u16
                        } else {
                            0
                        };
                        let late_per_min =
                            ((d_late as f32 / q_dt) * 60.0).round().clamp(0.0, 6000.0) as u16;
                        session.send_voice_quality_report(loss_x10, late_per_min);
                        prev_packets_lost = cur_lost;
                        prev_packets_total = cur_total;
                        prev_late_dropped = mixer_telemetry.late_dropped;
                        prev_quality_at = now;
                    }
                }
                let telemetry = VoiceTelemetry {
                    oversized_voice: net_stats.oversized_voice,
                    failed_voice: net_stats.failed_voice,
                    voice_queue_drops: net_stats.dropped_voice + u64::from(drops),
                    capture_overruns,
                    playback_depth_ms,
                    playback_underruns,
                    voice_transport_dedicated: net_stats.voice_transport_dedicated,
                    local_speaking,
                    input_level_db,
                    input_peak_db,
                    pre_denoise_level_db,
                    denoiser_inference_ms,
                    loopback_active,
                    speaking_session_ids: speaking_senders,
                    rtt_ms,
                    jitter_ms: mixer_telemetry.avg_jitter_buffer_ms,
                    jitter_target_ms: mixer_telemetry.avg_jitter_target_ms,
                    measured_jitter_ms: mixer_telemetry.measured_jitter_ms,
                    packet_loss_pct: mixer_telemetry.packet_loss_pct,
                    tx_kbps: cached_tx_kbps,
                    rx_kbps: cached_rx_kbps,
                    active_talkers,
                    red_recovered: mixer_telemetry.red_recovered,
                    fec_recovered: mixer_telemetry.fec_recovered,
                    plc_frames: mixer_telemetry.plc_frames,
                    late_dropped: mixer_telemetry.late_dropped,
                    video_tx_kbps: cached_video_tx_kbps,
                    video_rx_kbps: cached_video_rx_kbps,
                    video_encode_ms: video_encode_ms.0,
                    video_fps: cached_video_fps,
                    video_target_kbps: video_encode_ms.1,
                    video_dropped_frames: video_encode_ms.2,
                    video_streams: cached_video_streams.clone(),
                };
                if let Ok(mut lt) = last_telemetry_arc.lock() {
                    *lt = telemetry.clone();
                }
                let _ = events_tx.send(ControllerEvent::VoiceTelemetry(telemetry));
            }
        }
    })
}
