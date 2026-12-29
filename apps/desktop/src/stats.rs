//! Live Stats panel rows (`Store.stats`): connection, voice, your outgoing screen share, and
//! every watched stream. Rebuilt on each telemetry tick while the panel is shown.

use std::rc::Rc;

use mumina_client_core::{ClientSnapshot, ReducedBy, VideoCodec, VoiceTelemetry};
use slint::{Model, ModelRc, VecModel};

use crate::StatRow;
use crate::app::MainPresenter;

const NORMAL: i32 = 0;
const GOOD: i32 = 1;
const WARN: i32 = 2;
const BAD: i32 = 3;

/// Refresh the panel from the latest telemetry and snapshot (no-op while it is hidden).
pub fn refresh(app: &Rc<MainPresenter>) {
    let store = app.store();
    if !store.get_show_telemetry() {
        return;
    }
    let rows = {
        let st = app.model.st.borrow();
        let (Some(t), Some(snap)) = (st.telemetry.as_ref(), st.snap.as_ref()) else {
            return;
        };
        build(t, snap)
    };
    let model = store.get_stats();
    if let Some(vec) = model.as_any().downcast_ref::<VecModel<StatRow>>() {
        if vec.row_count() == rows.len() {
            for (i, row) in rows.into_iter().enumerate() {
                if vec.row_data(i).as_ref() != Some(&row) {
                    vec.set_row_data(i, row);
                }
            }
        } else {
            vec.set_vec(rows);
        }
        return;
    }
    store.set_stats(ModelRc::new(VecModel::from(rows)));
}

pub fn codec_name(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::H264 => "H.264",
        VideoCodec::Opus => "Opus",
    }
}

fn section(label: impl Into<String>) -> StatRow {
    StatRow {
        section: true,
        label: label.into().into(),
        value: Default::default(),
        tone: NORMAL,
    }
}

fn row(label: &str, value: impl Into<String>, tone: i32) -> StatRow {
    StatRow {
        section: false,
        label: label.into(),
        value: value.into().into(),
        tone,
    }
}

fn tone_above(value: f32, warn: f32, bad: f32) -> i32 {
    if value >= bad {
        BAD
    } else if value >= warn {
        WARN
    } else {
        NORMAL
    }
}

fn build(t: &VoiceTelemetry, snap: &ClientSnapshot) -> Vec<StatRow> {
    let mut rows = link_and_voice(t);
    share_rows(&mut rows, t, snap);
    rows
}

/// The Connection and Voice sections, which only need telemetry.
fn link_and_voice(t: &VoiceTelemetry) -> Vec<StatRow> {
    let mut rows = vec![section("Connection")];
    rows.push(match t.rtt_ms {
        Some(rtt) => row(
            "Round trip",
            format!("{rtt} ms"),
            match rtt {
                0..80 => GOOD,
                80..200 => NORMAL,
                200..400 => WARN,
                _ => BAD,
            },
        ),
        None => row("Round trip", "-", NORMAL),
    });
    rows.push(row(
        "Voice link",
        if t.voice_transport_dedicated {
            "Dedicated QUIC"
        } else {
            "Main QUIC (fallback)"
        },
        if t.voice_transport_dedicated {
            GOOD
        } else {
            NORMAL
        },
    ));
    let jitter_display = if t.jitter_target_ms > 0.0 {
        format!("{:.0} / {:.0} ms", t.jitter_ms, t.jitter_target_ms)
    } else {
        format!("{:.1} ms", t.jitter_ms)
    };
    rows.push(row(
        "Jitter / target",
        jitter_display,
        tone_above(t.jitter_ms.max(t.measured_jitter_ms), 60.0, 120.0),
    ));
    rows.push(row(
        "Packet loss",
        format!("{:.1}%", t.packet_loss_pct),
        if t.packet_loss_pct < 0.5 {
            GOOD
        } else {
            tone_above(t.packet_loss_pct, 2.0, 5.0)
        },
    ));
    rows.push(row(
        "Voice send / receive",
        format!("{:.1} / {:.1} kbps", t.tx_kbps, t.rx_kbps),
        NORMAL,
    ));
    if t.video_tx_kbps > 0.0 || t.video_rx_kbps > 0.0 {
        rows.push(row(
            "Video send / receive",
            format!("{:.0} / {:.0} kbps", t.video_tx_kbps, t.video_rx_kbps),
            NORMAL,
        ));
    }

    rows.push(section("Voice"));
    rows.push(row("Talking now", t.active_talkers.to_string(), NORMAL));
    rows.push(row(
        "Microphone",
        format!("{:.1} dB (peak {:.1})", t.input_level_db, t.input_peak_db),
        NORMAL,
    ));
    let rtf = t.denoiser_inference_ms / 10.0;
    rows.push(if t.denoiser_inference_ms > 0.0 {
        row(
            "Noise suppression",
            format!("{:.2} ms (RTF {rtf:.2})", t.denoiser_inference_ms),
            tone_above(rtf, 0.4, 0.9),
        )
    } else {
        row("Noise suppression", "idle", NORMAL)
    });
    rows.push(row(
        "Too large / send errors",
        format!("{} / {}", t.oversized_voice, t.failed_voice),
        if t.oversized_voice + t.failed_voice > 0 {
            WARN
        } else {
            NORMAL
        },
    ));
    rows.push(row(
        "Local queue drops",
        t.voice_queue_drops.to_string(),
        NORMAL,
    ));
    rows.push(row(
        "Playback / underruns",
        format!("{} ms / {}", t.playback_depth_ms, t.playback_underruns),
        NORMAL,
    ));
    rows.push(row(
        "Recovered (RED / FEC)",
        format!("{} / {}", t.red_recovered, t.fec_recovered),
        if t.red_recovered + t.fec_recovered > 0 {
            GOOD
        } else {
            NORMAL
        },
    ));
    rows.push(row(
        "Concealed / late frames",
        format!("{} / {}", t.plc_frames, t.late_dropped),
        if t.late_dropped > 0 { WARN } else { NORMAL },
    ));
    if t.capture_overruns > 0 {
        rows.push(row(
            "Capture overruns",
            t.capture_overruns.to_string(),
            WARN,
        ));
    }
    rows
}

/// Your outgoing share and every watched stream.
fn share_rows(rows: &mut Vec<StatRow>, t: &VoiceTelemetry, snap: &ClientSnapshot) {
    if let Some(info) = &snap.local_screen_sharing {
        rows.push(section("Your screen share"));
        rows.push(row("Source", info.source_name.clone(), NORMAL));
        rows.push(row(
            "Picture",
            format!(
                "{} {}x{} @ {} fps",
                codec_name(info.codec),
                info.width,
                info.height,
                info.fps
            ),
            NORMAL,
        ));
        if let Some(reduced) = snap.local_share_status.as_ref().and_then(|s| s.reduced) {
            let by = match reduced {
                ReducedBy::Network => "network",
                ReducedBy::Encoder => "encoder",
            };
            rows.push(row("Reduced by", by, WARN));
        }
        if let Some(enc) = &snap.local_share_encoder {
            rows.push(row(
                "Encoder",
                format!(
                    "{} ({})",
                    enc.encoder_name,
                    if enc.hardware { "hardware" } else { "software" }
                ),
                if enc.hardware { GOOD } else { NORMAL },
            ));
        }
        let mut sending = format!("{:.0} kbps", t.video_tx_kbps);
        if t.video_target_kbps > 0 {
            sending.push_str(&format!(" (target {})", t.video_target_kbps));
        }
        rows.push(row("Sending", sending, NORMAL));
        rows.push(row("Frame rate", format!("{:.1} fps", t.video_fps), NORMAL));
        rows.push(row(
            "Encode time",
            format!("{:.1} ms", t.video_encode_ms),
            tone_above(
                t.video_encode_ms,
                800.0 / f32::from(info.fps.max(1)),
                1000.0 / f32::from(info.fps.max(1)),
            ),
        ));
        rows.push(row(
            "Dropped frames",
            t.video_dropped_frames.to_string(),
            if t.video_dropped_frames > 0 {
                WARN
            } else {
                NORMAL
            },
        ));
        rows.push(row("Watching", info.watcher_count.to_string(), NORMAL));
        rows.push(row(
            "Sound",
            if info.has_audio { "shared" } else { "off" },
            NORMAL,
        ));
    }

    for sid in &snap.watching_session_ids {
        let Some(info) = snap
            .active_screen_shares
            .iter()
            .find(|s| s.session_id == *sid)
        else {
            continue;
        };
        let name = snap
            .peers
            .iter()
            .find(|p| p.session_id == *sid)
            .map_or_else(
                || format!("Session {sid}"),
                |p| crate::view::peer_name(snap, p),
            );
        rows.push(section(format!("{name}'s screen")));
        rows.push(row("Source", info.source_name.clone(), NORMAL));
        let stream = t
            .video_streams
            .iter()
            .find(|s| s.presenter_session_id == *sid && !s.local_preview);
        let codec = stream.and_then(|s| s.codec).unwrap_or(info.codec);
        let (w, h) = stream
            .filter(|s| s.width > 0)
            .map_or((info.width, info.height), |s| (s.width, s.height));
        rows.push(row(
            "Picture",
            format!("{} {w}x{h}", codec_name(codec)),
            NORMAL,
        ));
        if !info.encoder_name.is_empty() {
            rows.push(row("Their encoder", info.encoder_name.clone(), NORMAL));
        }
        rows.push(row("Watching", info.watcher_count.to_string(), NORMAL));
        let Some(s) = stream else {
            rows.push(row("Stream", "waiting for video", WARN));
            continue;
        };
        rows.push(row(
            "Decoded",
            format!("{:.1} / {} fps", s.fps, info.fps),
            NORMAL,
        ));
        rows.push(row(
            "Shown",
            format!("{:.1} fps", s.presented_fps),
            // The window leaves pictures out.
            if s.presented_fps < s.fps * 0.8 && s.fps > 5.0 {
                WARN
            } else {
                NORMAL
            },
        ));
        rows.push(row("Bitrate", format!("{:.0} kbps", s.kbps), NORMAL));
        if !s.decoder.is_empty() {
            rows.push(row(
                "Decoder",
                s.decoder.clone(),
                if s.decoder == "software" {
                    NORMAL
                } else {
                    GOOD
                },
            ));
        }
        #[allow(clippy::cast_precision_loss)] // Milliseconds; far below f32 precision limits.
        let delay = s.delay_ms as f32;
        rows.push(row(
            "Delay",
            format!("{} ms", s.delay_ms),
            tone_above(delay, 150.0, 400.0),
        ));
        if let Some(skew) = s.audio_skew_ms {
            rows.push(row("Sound offset", format!("{skew} ms"), NORMAL));
        }
        rows.push(row(
            "Dropped frames",
            s.dropped_frames.to_string(),
            if s.dropped_frames > 0 { WARN } else { NORMAL },
        ));
        rows.push(row(
            "Refreshes / resyncs",
            format!("{} / {}", s.keyframe_requests, s.resyncs),
            NORMAL,
        ));
        rows.push(if s.audio_packets == 0 {
            row("Sound", "none", NORMAL)
        } else if s.audio_playing {
            row("Sound", "playing", GOOD)
        } else {
            row("Sound", "not playing", WARN)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_voice_only_lists_connection_and_voice() {
        let rows = link_and_voice(&VoiceTelemetry::default());
        let sections: Vec<&str> = rows
            .iter()
            .filter(|r| r.section)
            .map(|r| r.label.as_str())
            .collect();
        assert_eq!(sections, ["Connection", "Voice"]);
        assert!(
            rows.iter()
                .any(|r| r.label == "Round trip" && r.value == "-")
        );
    }

    #[test]
    fn heavy_loss_is_flagged() {
        let t = VoiceTelemetry {
            packet_loss_pct: 7.5,
            ..VoiceTelemetry::default()
        };
        let rows = link_and_voice(&t);
        let loss = rows.iter().find(|r| r.label == "Packet loss").unwrap();
        assert_eq!(loss.tone, BAD);
    }
}
