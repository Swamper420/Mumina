//! Plays speech over simulated bad connections and checks delay, losses and clicks.

use super::*;
use crate::opus_codec::{OpusConfig, OpusEncoder, OpusFrameDuration};

/// What the audio engine mixes at a time.
const MIX: usize = 240;
const MIX_MS: f64 = 5.0;
const FRAME_MS: f64 = 20.0;

/// Deterministic pseudo-random numbers in `0.0..1.0`.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX)
    }
}

/// A 130 Hz voice that talks for 1.6 s and then pauses for 0.4 s, sent without a break: the
/// voice gate stays open, so the buffer never gets to start over.
fn voice(duration: OpusFrameDuration, count: usize) -> Vec<bytes::Bytes> {
    let mut enc = OpusEncoder::new(OpusConfig {
        frame_duration: duration,
        ..OpusConfig::default()
    })
    .expect("encoder");
    let frame = duration.samples();
    let mut opus = vec![0_u8; 1500];
    (0..count)
        .map(|n| {
            let pcm: Vec<f32> = (n * frame..(n + 1) * frame)
                .map(|i| {
                    let t = i as f32 / 48_000.0;
                    let into_word = (i % 96_000) as f32 / 76_800.0;
                    let swell = (std::f32::consts::PI * into_word.min(1.0)).sin();
                    let phase = std::f32::consts::TAU * 130.0 * t;
                    let sound = phase.sin() + 0.5 * (phase * 2.0).sin() + 0.3 * (phase * 3.0).sin();
                    0.2 * swell * sound
                })
                .collect();
            let len = enc.encode_frame(&pcm, &mut opus).expect("encode");
            bytes::Bytes::copy_from_slice(&opus[..len])
        })
        .collect()
}

#[derive(Debug)]
struct Outcome {
    /// Delay between speaking and hearing during the second half, without the devices.
    delay_ms: f64,
    concealed: u64,
    dropped: u64,
    never_played: u64,
    biggest_step: f32,
}

/// `delay(seq)` is one packet's network delay in ms, or `None` if it is lost. Packets stay in
/// order, as they do in a congested queue.
fn play(seconds: usize, delay: impl FnMut(u32) -> Option<f64>) -> Outcome {
    play_packets(OpusFrameDuration::Ms20, seconds, delay)
}

fn play_packets(
    duration: OpusFrameDuration,
    seconds: usize,
    mut delay: impl FnMut(u32) -> Option<f64>,
) -> Outcome {
    let packet_ms = f64::from(duration.ms());
    let count = seconds * 1000 / duration.ms() as usize;
    let packets = voice(duration, count);
    let mut last_arrival = 0.0_f64;
    let mut arrivals = std::collections::VecDeque::new();
    for seq in 0..count as u32 {
        if let Some(ms) = delay(seq) {
            last_arrival = last_arrival.max(f64::from(seq + 1) * packet_ms + ms);
            arrivals.push_back((last_arrival, seq));
        }
    }
    let delivered = arrivals.len() as u64;

    let mut mixer = VoiceMixer::new(MIX, JitterBufferConfig::default(), false);
    let mut out = vec![0.0_f32; MIX * 2];
    let (mut delay_sum, mut delays, mut last, mut biggest_step) = (0.0, 0, 0.0_f32, 0.0_f32);
    let ticks = seconds * 200;
    for tick in 1..=ticks {
        // The playback clock is not in step with the sender's.
        let now = tick as f64 * MIX_MS + 2.0;
        while let Some(&(at, seq)) = arrivals.front().filter(|(at, _)| *at <= now) {
            arrivals.pop_front();
            mixer.simulated_ms = Some(at);
            let packet = JitterPacket {
                generation: 0,
                seq,
                timestamp: 0,
                flags: VoiceFlags::NONE,
                payload: packets[seq as usize].clone(),
            };
            mixer.push_packet(1, packet).expect("push");
        }
        mixer.simulated_ms = Some(now);
        mixer.mix_frame_stereo(&mut out).expect("mix");
        for pair in out.as_chunks::<2>().0 {
            biggest_step = biggest_step.max((pair[0] - last).abs());
            last = pair[0];
        }
        if let Some(ch) = mixer.senders.get(&1).filter(|_| tick > ticks / 2) {
            let played =
                f64::from(ch.jitter.next_seq()) * packet_ms - ch.pending_frames as f64 / 48.0;
            delay_sum += now + MIX_MS - played;
            delays += 1;
        }
    }
    let t = mixer.telemetry();
    let still_queued = mixer.senders[&1].jitter.buffered_packets() as u64;
    Outcome {
        delay_ms: delay_sum / f64::from(delays),
        concealed: t.plc_frames,
        dropped: t.late_dropped + t.overflow_dropped,
        never_played: delivered - arrivals.len() as u64 - still_queued - t.packets_popped,
        biggest_step,
    }
}

#[test]
fn a_steady_connection_gets_little_delay_and_no_gaps() {
    let mut rng = Rng(7);
    let got = play(30, |_| Some(30.0 + rng.next() * 3.0));
    println!("steady {got:?}");
    assert_eq!((got.concealed, got.dropped, got.never_played), (0, 0, 0));
    // 30 ms network + 20 ms packet + at most one tick of waiting and the buffer itself.
    assert!(got.delay_ms < 90.0, "{got:?}");
    assert!(got.biggest_step < 0.05, "{got:?}");

    let short = play_packets(OpusFrameDuration::Ms10, 30, |_| {
        Some(30.0 + rng.next() * 3.0)
    });
    println!("steady, 10 ms packets {short:?}");
    assert_eq!(
        (short.concealed, short.dropped, short.never_played),
        (0, 0, 0)
    );
    assert!(short.delay_ms < got.delay_ms, "{short:?} vs {got:?}");
}

#[test]
fn a_connection_that_always_runs_late_keeps_every_word() {
    let mut rng = Rng(11);
    let got = play(40, |_| Some(30.0 + rng.next() * 90.0));
    println!("late {got:?}");
    assert_eq!((got.dropped, got.never_played), (0, 0));
    assert!(got.concealed <= 12, "only while learning: {got:?}");
}

#[test]
fn one_spike_is_forgotten_and_the_delay_returns() {
    let mut spiked = Rng(3);
    let mut calm = Rng(3);
    let got = play(40, |seq| {
        let spike = if seq == 400 { 130.0 } else { 0.0 };
        Some(30.0 + spiked.next() * 3.0 + spike)
    });
    let without = play(40, |_| Some(30.0 + calm.next() * 3.0));
    println!("spike {got:?}");
    assert_eq!((got.dropped, got.never_played), (0, 0));
    assert!(
        got.delay_ms < without.delay_ms + FRAME_MS,
        "{got:?} vs {without:?}"
    );
    assert!(got.biggest_step < 0.08, "shrinking clicked: {got:?}");
}

#[test]
fn repeated_spikes_are_covered_after_the_first_ones() {
    let mut rng = Rng(5);
    let got = play(60, |seq| {
        let spike = if seq % 250 == 200 { 100.0 } else { 0.0 };
        Some(30.0 + rng.next() * 3.0 + spike)
    });
    println!("spikes {got:?}");
    assert_eq!((got.dropped, got.never_played), (0, 0));
    assert!(got.concealed <= 15, "12 spikes, few heard: {got:?}");
}

#[test]
fn bursts_from_an_old_client_lose_nothing() {
    // v9.0.0 on Linux read its microphone 42.7 ms at a time.
    let got = play(30, |seq| {
        let ready = f64::from(seq + 1) * FRAME_MS;
        let burst = 2048.0 / 48.0;
        Some((ready / burst).ceil() * burst - ready + 30.0)
    });
    println!("bursts {got:?}");
    assert_eq!((got.dropped, got.never_played), (0, 0));
    assert!(got.concealed <= 4, "{got:?}");
}

#[test]
fn lost_packets_do_not_build_up_delay() {
    let mut rng = Rng(9);
    let mut lost = 0;
    let got = play(60, |_| {
        if rng.next() < 0.03 {
            lost += 1;
            return None;
        }
        Some(30.0 + rng.next() * 3.0)
    });
    println!("loss {got:?} lost {lost}");
    assert_eq!((got.dropped, got.never_played), (0, 0));
    assert!(got.concealed <= lost + 5, "{got:?}, {lost} lost");
    assert!(got.delay_ms < 95.0, "{got:?}");
}

#[test]
fn a_sender_switching_between_the_longest_and_shortest_packets_is_harmless() {
    // Six empty 20 ms frames in one packet, and one 10 ms packet.
    let long = bytes::Bytes::from_static(&[(31 << 3) | 3, 6]);
    let short = voice(OpusFrameDuration::Ms10, 1).remove(0);
    let mut mixer = VoiceMixer::new(MIX, JitterBufferConfig::default(), true);
    let mut out = vec![0.0_f32; MIX * 2];
    let mut rng = Rng(21);
    let mut seq = 0;
    for tick in 0..20_000 {
        mixer.simulated_ms = Some(f64::from(tick) * MIX_MS);
        // Far more audio than time passes, so the delay always wants to shrink.
        if rng.next() < 0.1 {
            let packet = JitterPacket {
                generation: 0,
                seq,
                timestamp: 0,
                flags: VoiceFlags::NONE,
                payload: if rng.next() < 0.5 {
                    long.clone()
                } else {
                    short.clone()
                },
            };
            mixer.push_packet(1, packet).expect("push");
            seq += 1;
        }
        mixer.mix_frame_stereo(&mut out).expect("mix");
        assert!(out.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn intermittent_spikes_every_25_seconds_are_covered_without_late_drops() {
    let mut rng = Rng(13);
    // 50 ms hiccup once every 25 seconds (1250 x 20 ms frames) over 90 seconds.
    let got = play(90, |seq| {
        let spike = if seq > 0 && seq % 1250 == 500 {
            50.0
        } else {
            0.0
        };
        Some(30.0 + rng.next() * 4.0 + spike)
    });
    assert_eq!((got.dropped, got.never_played), (0, 0), "{got:?}");
    assert!(got.concealed <= 6, "spikes should stay covered: {got:?}");
}

#[test]
fn out_of_order_swapped_packets_are_not_dropped_late() {
    let duration = OpusFrameDuration::Ms20;
    let packet_ms = f64::from(duration.ms());
    let count = 30 * 50;
    let packets = voice(duration, count);
    let mut events: Vec<(f64, u32)> = Vec::with_capacity(count);
    for seq in 0..count as u32 {
        let mut at = f64::from(seq + 1) * packet_ms + 30.0;
        // Every 25th packet arrives 25 ms late (swapped past its successor).
        if seq > 5 && seq % 25 == 0 {
            at += 25.0;
        }
        events.push((at, seq));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut mixer = VoiceMixer::new(
        MIX,
        JitterBufferConfig {
            min_delay_ms: 40,
            max_delay_ms: 240,
            frame_ms: 20,
        },
        false,
    );
    let mut out = vec![0.0_f32; MIX * 2];
    let mut idx = 0;
    let mut late_after_warmup = 0_u64;
    for tick in 1..=(30 * 200 + 20) {
        let now = tick as f64 * MIX_MS + 2.0;
        while idx < events.len() && events[idx].0 <= now {
            let (at, seq) = events[idx];
            idx += 1;
            mixer.simulated_ms = Some(at);
            mixer
                .push_packet(
                    1,
                    JitterPacket {
                        generation: 0,
                        seq,
                        timestamp: seq * 960,
                        flags: VoiceFlags::NONE,
                        payload: packets[seq as usize].clone(),
                    },
                )
                .expect("push");
        }
        mixer.simulated_ms = Some(now);
        mixer.mix_frame_stereo(&mut out).expect("mix");
        if tick == 400 {
            late_after_warmup = mixer.telemetry().late_dropped;
        }
    }
    let t = mixer.telemetry();
    assert!(t.late_dropped <= 2, "too many initial late drops: {t:?}");
    assert_eq!(
        t.late_dropped, late_after_warmup,
        "swapped packets must not keep dropping after adapting: {t:?}"
    );
    assert_eq!(t.overflow_dropped, 0, "{t:?}");
}

#[test]
fn red_recovers_single_and_double_packet_loss_losslessly() {
    use mumina_protocol::{EncodedVoiceFrame, RedBundler};

    // Recovering seq from seq+1 requires >= 1 frame slack (min 45 ms); seq+2 requires >= 2 frames.
    for (red_depth, burst_len, min_delay_ms) in [(1_u8, 1_u32, 45_u16), (2_u8, 2_u32, 65_u16)] {
        let duration = OpusFrameDuration::Ms20;
        let count = 20 * 50;
        let raw_packets = voice(duration, count);
        let mut bundler = RedBundler::new();
        let bundled: Vec<EncodedVoiceFrame> = raw_packets
            .into_iter()
            .enumerate()
            .map(|(i, payload)| {
                let frame = EncodedVoiceFrame {
                    flags: VoiceFlags::NONE,
                    seq: i as u32,
                    timestamp: (i * 960) as u32,
                    opus_payload: payload,
                };
                bundler.bundle(frame, red_depth, 1180)
            })
            .collect();

        let mut mixer = VoiceMixer::new(
            MIX,
            JitterBufferConfig {
                min_delay_ms,
                max_delay_ms: 240,
                frame_ms: 20,
            },
            false,
        );
        let mut out = vec![0.0_f32; MIX * 2];
        let mut dropped_on_wire = 0_u64;
        for tick in 1..=(20 * 200) {
            let now = tick as f64 * MIX_MS;
            if tick % 4 == 0 {
                let seq = (tick / 4 - 1) as u32;
                let phase = seq % 50;
                let is_lost = seq >= 10 && phase < burst_len;
                if is_lost {
                    dropped_on_wire += 1;
                } else if let Some(frame) = bundled.get(seq as usize) {
                    mixer.simulated_ms = Some(now);
                    mixer
                        .push_packet(
                            1,
                            JitterPacket {
                                generation: 0,
                                seq: frame.seq,
                                timestamp: frame.timestamp,
                                flags: frame.flags,
                                payload: frame.opus_payload.clone(),
                            },
                        )
                        .expect("push");
                }
            }
            mixer.simulated_ms = Some(now);
            mixer.mix_frame_stereo(&mut out).expect("mix");
            assert!(out.iter().all(|s| s.is_finite()));
        }
        let t = mixer.telemetry();
        assert!(dropped_on_wire >= 10);
        assert_eq!(
            t.red_recovered, dropped_on_wire,
            "depth={red_depth}, burst={burst_len}: {t:?}"
        );
        assert_eq!(
            t.plc_frames, 0,
            "depth={red_depth}, burst={burst_len}: {t:?}"
        );
        assert_eq!(
            t.late_dropped, 0,
            "depth={red_depth}, burst={burst_len}: {t:?}"
        );
    }
}

#[test]
fn clock_drift_both_directions_stays_bounded_and_click_free() {
    for drift_ppm in [-150.0_f64, 150.0_f64] {
        // Sender sends slightly slower (positive drift) or faster (negative drift) than receiver.
        let got = play(60, |seq| {
            let drift_ms = f64::from(seq) * FRAME_MS * (drift_ppm / 1_000_000.0);
            Some(40.0 + drift_ms)
        });
        assert_eq!(
            (got.dropped, got.never_played),
            (0, 0),
            "drift {drift_ppm} ppm: {got:?}"
        );
        assert!(
            got.delay_ms < 120.0,
            "drift {drift_ppm} ppm ran away: {got:?}"
        );
        assert!(
            got.biggest_step < 0.09,
            "drift {drift_ppm} ppm clicked: {got:?}"
        );
    }
}
