use super::*;
use crate::opus_codec::{OpusConfig, OpusEncoder, OpusFrameDuration};

#[test]
fn mixer_telemetry_reports_jitter_and_loss() {
    let enc = OpusEncoder::new(OpusConfig::default()).expect("encoder");
    let frame_samples = enc.frame_samples();
    let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
    assert_eq!(mixer.telemetry(), MixerTelemetry::default());

    let mut enc = enc;
    let pcm = vec![0.1_f32; frame_samples];
    let mut opus = vec![0u8; 512];
    let len = enc.encode_frame(&pcm, &mut opus).expect("encode");
    let payload = bytes::Bytes::copy_from_slice(&opus[..len]);

    // Push seq 1 and seq 3 (skip seq 2 so PLC triggers once after buffering)
    mixer
        .push_packet(
            7,
            JitterPacket {
                generation: 0,
                seq: 1,
                timestamp: 0,
                flags: VoiceFlags::NONE,
                payload: payload.clone(),
            },
        )
        .expect("push 1");
    mixer
        .push_packet(
            7,
            JitterPacket {
                generation: 0,
                seq: 3,
                timestamp: 1920,
                flags: VoiceFlags::NONE,
                payload,
            },
        )
        .expect("push 3");

    let pre_pop = mixer.telemetry();
    assert_eq!(pre_pop.active_senders, 1);
    assert_eq!(pre_pop.packets_received, 2);
    assert!(pre_pop.avg_jitter_buffer_ms >= 40.0);

    let mut out = vec![0.0_f32; frame_samples];
    mixer.mix_frame(&mut out).expect("pop seq 1");
    mixer.mix_frame(&mut out).expect("pop seq 2 -> PLC");
    mixer.mix_frame(&mut out).expect("pop seq 3");

    let post = mixer.telemetry();
    assert_eq!(post.packets_popped, 2);
    assert_eq!(post.fec_recovered, 1);
    assert_eq!(post.plc_frames, 0);
    assert!((post.packet_loss_pct - (100.0 / 3.0)).abs() < 0.1);
}

fn encode_packets(duration: OpusFrameDuration, count: usize) -> Vec<bytes::Bytes> {
    let mut enc = OpusEncoder::new(OpusConfig {
        frame_duration: duration,
        dtx: false,
        ..OpusConfig::default()
    })
    .expect("encoder");
    let n = enc.frame_samples();
    let mut opus = vec![0u8; 1500];
    (0..count)
        .map(|i| {
            let pcm: Vec<f32> = (0..n)
                .map(|s| 0.3 * ((i * n + s) as f32 * 0.05).sin())
                .collect();
            let len = enc.encode_frame(&pcm, &mut opus).expect("encode");
            bytes::Bytes::copy_from_slice(&opus[..len])
        })
        .collect()
}

fn push_all(mixer: &mut VoiceMixer, sender: SessionId, first_seq: u32, pkts: &[bytes::Bytes]) {
    for (i, payload) in pkts.iter().enumerate() {
        mixer
            .push_packet(
                sender,
                JitterPacket {
                    generation: 0,
                    seq: first_seq + i as u32,
                    timestamp: 0,
                    flags: VoiceFlags::NONE,
                    payload: payload.clone(),
                },
            )
            .expect("push");
    }
}

/// Regression: a 20 ms receiver used to fail `decode_frame` ("buffer too small") on a
/// peer's 40 ms packets, and the error aborted the whole mix, silencing every sender.
#[test]
fn mixer_decodes_senders_with_different_frame_durations() {
    let local = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
    // 480 ms of audio from each: sender 1 in 40 ms frames, sender 2 in 10 ms frames.
    let slow = encode_packets(OpusFrameDuration::Ms40, 12);
    let fast = encode_packets(OpusFrameDuration::Ms10, 48);

    let mut out = vec![0.0_f32; local];
    let mut energy = 0.0_f32;
    // Deliver packets in real time, one 20 ms tick at a time, then drain.
    for tick in 0..32usize {
        if tick % 2 == 0 && tick / 2 < slow.len() {
            push_all(&mut mixer, 1, (tick / 2) as u32, &slow[tick / 2..=tick / 2]);
        }
        if tick * 2 + 1 < fast.len() {
            push_all(
                &mut mixer,
                2,
                (tick * 2) as u32,
                &fast[tick * 2..tick * 2 + 2],
            );
        }
        mixer
            .mix_frame(&mut out)
            .expect("mix never fails on peer frame size");
        assert!(out.iter().all(|s| s.is_finite()));
        energy += out.iter().map(|s| s * s).sum::<f32>();
    }
    assert!(energy > 1.0, "senders should be audible, energy={energy}");

    let t = mixer.telemetry();
    assert_eq!(t.active_senders, 2);
    assert_eq!(
        t.packets_popped,
        12 + 48,
        "every packet must be played exactly once"
    );
    assert_eq!(t.late_dropped + t.overflow_dropped, 0);
}

/// Regression: after a peer restarts its audio engine (any Opus settings change) its
/// sequence numbers restart at 0; the receiver must resync rather than drop them as late.
#[test]
fn mixer_resyncs_when_sender_sequence_restarts() {
    let local = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
    let pkts = encode_packets(OpusFrameDuration::Ms20, 20);
    let mut out = vec![0.0_f32; local];

    // Old stream is mid-playout at seq 500..; then the sender restarts at seq 0.
    let mut seqs: Vec<u32> = (500..504).collect();
    seqs.extend(0..16);
    for (i, &seq) in seqs.iter().enumerate() {
        mixer.simulated_ms = Some(i as f64 * 20.0);
        mixer
            .push_packet(
                9,
                JitterPacket {
                    generation: u32::from(i >= 4),
                    seq,
                    timestamp: 0,
                    flags: VoiceFlags::NONE,
                    payload: pkts[i].clone(),
                },
            )
            .unwrap();
        if i == 6 {
            push_all(&mut mixer, 9, 504, &pkts[0..1]);
        }
        mixer.mix_frame(&mut out).expect("mix");
    }
    for tick in 20..28 {
        mixer.simulated_ms = Some(f64::from(tick) * 20.0);
        mixer.mix_frame(&mut out).expect("mix");
    }
    let t = mixer.telemetry();
    assert_eq!(t.late_dropped, 0);
    // Old stream: 500..=502 played, 503 was still buffered and is discarded by the resync.
    // Restarted stream: all 16 packets play.
    assert_eq!(
        t.packets_popped,
        3 + 16,
        "restarted stream should play in full"
    );
}

#[test]
fn mixer_normalizes_loud_sender_toward_target() {
    let local = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), false);
    mixer.set_normalizer(NormalizerConfig::default());
    // A loud sine (~−13.5 dBFS RMS), delivered in real time for 4 s.
    let pkts = encode_packets(OpusFrameDuration::Ms20, 200);
    let mut out = vec![0.0_f32; local * 2];
    let mut last_rms_db = 0.0;
    for (i, pkt) in pkts.iter().enumerate() {
        push_all(&mut mixer, 3, i as u32, std::slice::from_ref(pkt));
        mixer.mix_frame_stereo(&mut out).expect("mix");
        assert!(out.iter().all(|s| s.is_finite()));
        let ms = out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32;
        last_rms_db = 10.0 * ms.max(1e-12).log10();
    }
    let gain = mixer.sender_normalization_db(3).expect("sender mixed");
    assert!(
        gain < -4.0,
        "loud sender should be turned down, gain={gain} dB"
    );
    assert!(
        (last_rms_db - -20.0).abs() < 1.5,
        "output should settle near the −20 dBFS target, got {last_rms_db}"
    );

    // Opting this sender out (as is done for bots) returns it to unity gain.
    mixer.set_sender_normalization(3, false);
    push_all(&mut mixer, 3, 200, &pkts[..1]);
    mixer.mix_frame_stereo(&mut out).expect("mix");
    assert_eq!(mixer.sender_normalization_db(3), Some(0.0));
    mixer.set_sender_normalization(3, true);

    // Switching normalization off returns the sender to unity gain.
    mixer.set_normalizer(NormalizerConfig::disabled());
    push_all(&mut mixer, 3, 201, &pkts[1..2]);
    mixer.mix_frame_stereo(&mut out).expect("mix");
    assert_eq!(mixer.sender_normalization_db(3), Some(0.0));
}

#[test]
fn mixer_preserves_stereo_separation_and_centers_mono() {
    use crate::opus_codec::{OpusMusicConfig, StereoOpusEncoder};
    use std::f32::consts::TAU;

    let local = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
    let mut st_enc = StereoOpusEncoder::new(OpusMusicConfig::default()).expect("stereo enc");
    let mut opus = vec![0u8; 1500];

    // Sender 1: left-only 440 Hz tone (stereo music bot).
    let mut st_pkts = Vec::new();
    for frame_idx in 0..10usize {
        let mut pcm = Vec::with_capacity(local * 2);
        for i in 0..local {
            let t = (frame_idx * local + i) as f32 / 48_000.0;
            pcm.push(0.45 * (TAU * 440.0 * t).sin());
            pcm.push(0.0);
        }
        let len = st_enc.encode_frame(&pcm, &mut opus).expect("encode stereo");
        st_pkts.push(bytes::Bytes::copy_from_slice(&opus[..len]));
    }

    // Mix stereo sender alone first to assert strong L/R separation.
    push_all(&mut mixer, 1, 0, &st_pkts);
    let mut out_stereo = vec![0.0_f32; local * 2];
    let mut left_e = 0.0_f32;
    let mut right_e = 0.0_f32;
    for tick in 0..10 {
        mixer.mix_frame_stereo(&mut out_stereo).expect("mix stereo");
        if tick >= 3 {
            for lr in out_stereo.as_chunks::<2>().0 {
                left_e += lr[0] * lr[0];
                right_e += lr[1] * lr[1];
            }
        }
    }
    assert!(
        left_e > 50.0 && left_e > right_e * 80.0,
        "expected clean L/R separation, left={left_e}, right={right_e}"
    );

    // Now push a mono voice sender and verify L == R.
    let mono_pkts = encode_packets(OpusFrameDuration::Ms20, 6);
    mixer.clear();
    push_all(&mut mixer, 2, 0, &mono_pkts);
    for _ in 0..6 {
        mixer.mix_frame_stereo(&mut out_stereo).expect("mix mono");
        for lr in out_stereo.as_chunks::<2>().0 {
            assert!(
                (lr[0] - lr[1]).abs() < 1e-5,
                "mono sender must remain centered in stereo mix"
            );
        }
    }
}
