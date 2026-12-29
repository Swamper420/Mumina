use super::*;

const MAX_BYTES: u64 = 40 * 1024 * 1024;
const TICK_US: u64 = 1_000_000 / SHAPE_FPS as u64;

/// A link simulated picture by picture.
struct Link {
    bps: u64,
    rtt_ms: u64,
    /// Extra delay of a picture, from a cheap generator.
    jitter_ms: u64,
    /// Every how many pictures a packet is lost, which holds the stream for a round trip.
    loss_every: Option<u64>,
    /// Bytes that pass at any speed before a policer sets in.
    bucket: u64,
}

const fn link(bps: u64) -> Link {
    Link {
        bps,
        rtt_ms: 20,
        jitter_ms: 0,
        loss_every: None,
        bucket: 0,
    }
}

struct Outcome {
    result: Result<u64, TestFailure>,
    took: Duration,
    sent: u64,
}

fn run(link: &Link, enough: Option<u64>) -> Outcome {
    let mut test = Measurement::new(enough, MAX_BYTES);
    let mut shape = Shape::new();
    let mut now = 0u64;
    let (mut sent, mut free_at, mut bucket, mut seed) = (0u64, 0u64, link.bucket, 7u64);
    // (arrival, sent at, bytes, step)
    let mut flying: std::collections::VecDeque<(u64, u64, u64, u16)> = Default::default();
    let (mut total, mut step, mut step_bytes, mut step_first, mut step_last) = (0, 0, 0, 0, 0);
    let mut base = u64::MAX;
    let mut delays: Vec<u64> = Vec::new();
    let mut next_report = 0;
    let mut count = 0u64;
    loop {
        let at = Duration::from_micros(now);
        match test.offer() {
            Offer::Done(result) => {
                return Outcome {
                    result,
                    took: at,
                    sent,
                };
            }
            Offer::Pause => {}
            Offer::Send { step, bps } => {
                let (picture, sound) = shape.next(bps);
                let bytes = picture + sound;
                sent += bytes;
                count += 1;
                let unshaped = bytes.min(bucket);
                bucket -= unshaped;
                free_at = free_at.max(now) + (bytes - unshaped) * 8_000_000 / link.bps;
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let mut arrival = free_at + link.rtt_ms * 500;
                if link.jitter_ms > 0 {
                    arrival += (seed >> 33) % (link.jitter_ms * 1_000);
                }
                if link.loss_every.is_some_and(|n| count.is_multiple_of(n)) {
                    arrival += link.rtt_ms * 1_250;
                }
                // A stream delivers in order.
                arrival = arrival.max(flying.back().map_or(0, |f| f.0));
                flying.push_back((arrival, now, bytes, step));
            }
        }
        while let Some(&(arrival, sent_at, bytes, of)) = flying.front() {
            if arrival > now {
                break;
            }
            flying.pop_front();
            if of != step {
                (step, step_bytes, step_first) = (of, 0, arrival);
            }
            total += bytes;
            step_bytes += bytes;
            step_last = arrival;
            base = base.min(arrival - sent_at);
            delays.push(arrival - sent_at - base);
        }
        if now >= next_report {
            next_report += 250_000;
            delays.sort_unstable();
            let median = delays.get(delays.len() / 2).copied().unwrap_or(0);
            delays.clear();
            let report = Arrived {
                step,
                total_bytes: total,
                step_bytes,
                step_elapsed_us: step_last - step_first,
                median_delay_us: median as u32,
            };
            test.on_report(report, at);
        }
        test.on_time(at, sent, total);
        now += TICK_US;
    }
}

fn assert_close(out: &Outcome, truth: u64, what: &str) {
    let got = out.result.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert!(got * 100 <= truth * 105, "{what}: {got} is too much");
    assert!(got * 100 >= truth * 85, "{what}: {got} is too little");
    assert!(
        out.took <= Duration::from_secs(10),
        "{what}: {:?}",
        out.took
    );
    assert!(out.sent <= MAX_BYTES, "{what}: {} bytes", out.sent);
}

#[test]
fn finds_the_rate_of_stable_links() {
    for mbps in [1, 3, 5, 10, 15, 25, 50, 60] {
        for rtt_ms in [4, 20, 80, 180] {
            let out = run(
                &Link {
                    rtt_ms,
                    ..link(mbps * 1_000_000)
                },
                None,
            );
            assert_close(
                &out,
                mbps * 1_000_000,
                &format!("{mbps} Mbit/s, {rtt_ms} ms"),
            );
        }
    }
}

#[test]
fn a_fast_link_is_not_measured_beyond_what_shares_need() {
    let out = run(&link(900_000_000), None);
    let got = out.result.expect("result");
    assert!(
        (HIGHEST_BPS * 95 / 100..=HIGHEST_BPS).contains(&got),
        "{got}"
    );
    assert!(out.took <= Duration::from_secs(7), "{:?}", out.took);
    assert!(out.sent < 34_000_000, "{}", out.sent);

    let capped = run(&link(900_000_000), Some(10_000_000));
    assert!(capped.result.expect("result") <= 10_000_000);
    assert!(capped.sent < 6_000_000, "{}", capped.sent);
}

#[test]
fn single_losses_and_jitter_do_not_spoil_the_result() {
    for mbps in [5, 15, 50] {
        let lossy = Link {
            rtt_ms: 60,
            loss_every: Some(90),
            ..link(mbps * 1_000_000)
        };
        assert_close(&run(&lossy, None), mbps * 1_000_000, "loss");
        let wireless = Link {
            jitter_ms: 25,
            ..link(mbps * 1_000_000)
        };
        assert_close(&run(&wireless, None), mbps * 1_000_000, "jitter");
    }
}

#[test]
fn a_burst_allowance_does_not_count_as_capacity() {
    let policed = Link {
        bucket: 2_000_000,
        ..link(8_000_000)
    };
    let out = run(&policed, None);
    if let Ok(got) = out.result {
        assert!(got <= 8_400_000, "{got}");
    }
    assert!(out.took <= Duration::from_secs(10));
}

#[test]
fn a_hopeless_link_fails_in_time() {
    for bps in [20_000, 200_000] {
        let out = run(&link(bps), None);
        assert!(out.result.is_err(), "{bps}: {:?}", out.result);
        assert!(out.took <= Duration::from_secs(10), "{:?}", out.took);
    }
}

#[test]
fn a_hold_needs_every_kind_of_proof() {
    let report = |i: u64, late| Arrived {
        step: 1,
        total_bytes: 0,
        step_bytes: i * 250_000,
        step_elapsed_us: i * 250_000,
        median_delay_us: if late { 80_000 } else { 1_000 },
    };
    let seen: Vec<_> = (0..=10).map(|i| report(i, false)).collect();
    assert_eq!(conclude(&seen, 8_000_000, 0, QUEUE_US), Some(8_000_000));
    assert_eq!(
        conclude(&seen, 7_900_000, 0, QUEUE_US),
        Some(7_900_000),
        "no guess above"
    );
    assert_eq!(
        conclude(&seen, 9_000_000, 0, QUEUE_US),
        None,
        "too little arrived"
    );
    assert_eq!(
        conclude(&seen, 8_000_000, 2, QUEUE_US),
        None,
        "the sender stalled"
    );
    assert_eq!(
        conclude(&seen[..7], 8_000_000, 0, QUEUE_US),
        None,
        "too short"
    );
    let one: Vec<_> = (0..=10).map(|i| report(i, i == 4)).collect();
    assert!(conclude(&one, 8_000_000, 0, QUEUE_US).is_some());
    let two: Vec<_> = (0..=10).map(|i| report(i, i % 3 == 2)).collect();
    assert_eq!(conclude(&two, 8_000_000, 0, QUEUE_US), None);
}

#[test]
fn the_generated_stream_has_the_offered_rate_and_large_pictures() {
    for bps in [500_000, 1_000_000, 8_000_000, 64_000_000] {
        let mut shape = Shape::new();
        let (mut sum, mut largest, mut sounds) = (0, 0, 0);
        for _ in 0..SHAPE_FPS * 4 {
            let (picture, sound) = shape.next(bps);
            sum += picture + sound;
            largest = largest.max(picture);
            sounds += u32::from(sound > 0);
        }
        let got = sum * 8 / 4;
        assert!(got.abs_diff(bps) * 100 <= bps * 2, "{bps}: {got}");
        assert!(largest > sum / u64::from(SHAPE_FPS * 4) * 3);
        assert_eq!(sounds, if bps >= 1_000_000 { 100 } else { 0 });
    }
}
