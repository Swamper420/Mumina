use super::super::quality::Resolution::{P360, P480, P720, P1080, P1440};
use super::*;

const TICK: Duration = Duration::from_millis(250);

/// A link with a fixed capacity and a queue in front of it.
struct Sim {
    share: Adaptation,
    now: Instant,
    capacity_bps: u64,
    /// Rate the picture needs, as a share of the bitrate.
    motion: f64,
    queued_bits: f64,
    seen: Vec<Quality>,
    changed: Vec<Instant>,
    queued: usize,
    resets: usize,
    gave_up: bool,
}

impl Sim {
    fn new(selected: Quality, cap_bps: u64) -> Self {
        Self {
            share: Adaptation::new(selected, true, cap_bps),
            now: Instant::now(),
            capacity_bps: u64::MAX,
            motion: 1.0,
            queued_bits: 0.0,
            seen: vec![selected],
            changed: vec![Instant::now()],
            queued: 0,
            resets: 0,
            gave_up: false,
        }
    }

    fn run(&mut self, time: Duration) {
        let end = self.now + time;
        while self.now < end && !self.gave_up {
            self.now += TICK;
            let offered = self.share.video_bps() as f64 * self.motion * TICK.as_secs_f64();
            let room = self.capacity_bps as f64 * TICK.as_secs_f64();
            let total = self.queued_bits + offered;
            let delivered = total.min(room);
            self.queued_bits = total - delivered;
            let orders = self.share.on_link(
                LinkSample {
                    delay_ms: (self.queued_bits / self.capacity_bps as f64 * 1_000.0) as u32,
                    delivered_bps: Some((delivered / TICK.as_secs_f64()) as u64),
                },
                self.now,
            );
            self.queued += usize::from(self.queued_bits / self.capacity_bps as f64 > 0.06);
            if orders.reset {
                self.queued_bits = 0.0;
                self.resets += 1;
            }
            self.gave_up |= orders.give_up.is_some();
            if self.seen.last() != Some(&self.share.quality()) {
                self.seen.push(self.share.quality());
                self.changed.push(self.now);
            }
            assert!(self.share.budget_bps() <= self.share.cap_bps);
            assert!(self.share.video_bps() <= self.share.selected().video_bps().unwrap());
        }
    }
}

const fn q(resolution: super::super::quality::Resolution, fps: u8) -> Quality {
    Quality::new(resolution, fps)
}

#[test]
fn a_short_dip_only_trims_the_bitrate() {
    let mut sim = Sim::new(q(P1440, 120), 40_000_000);
    sim.run(Duration::from_secs(10));
    assert_eq!(sim.share.video_bps(), 28_000_000);
    sim.capacity_bps = 24_000_000;
    sim.run(Duration::from_millis(1_250));
    sim.capacity_bps = u64::MAX;
    let trimmed = sim.share.video_bps();
    assert!((14_000_000..24_000_000).contains(&trimmed), "{trimmed}");
    sim.run(Duration::from_secs(30));
    assert_eq!(sim.seen, [q(P1440, 120)], "the picture never changed size");
    assert_eq!(
        sim.share.video_bps(),
        28_000_000,
        "and is as good as before"
    );
    assert_eq!(sim.share.reduced(), None);
}

#[test]
fn one_late_report_changes_nothing() {
    let mut share = Adaptation::new(q(P1080, 60), true, 9_000_000);
    let mut now = Instant::now();
    for i in 0..40 {
        now += TICK;
        let sample = LinkSample {
            delay_ms: if i % 4 == 3 { 180 } else { 3 },
            delivered_bps: Some(8_000_000),
        };
        assert_eq!(share.on_link(sample, now), Orders::default());
        assert_eq!(share.video_bps(), 8_000_000);
    }
}

#[test]
fn lasting_pressure_costs_resolution_before_frame_rate() {
    let mut sim = Sim::new(q(P1440, 120), 40_000_000);
    sim.run(Duration::from_secs(2));
    sim.capacity_bps = 10_000_000;
    sim.run(Duration::from_secs(12));
    assert_eq!(sim.share.quality(), q(P720, 120), "{:?}", sim.seen);
    assert_eq!(sim.share.reduced(), Some(ReducedBy::Network));
    assert!(sim.queued_bits / 10_000_000.0 < 0.06, "the queue is gone");
    sim.capacity_bps = 4_600_000;
    sim.run(Duration::from_secs(12));
    assert_eq!(sim.share.quality(), q(P720, 60), "{:?}", sim.seen);
    assert!(sim.seen.iter().all(|s| s.resolution >= P720));
}

#[test]
fn a_severe_drop_skips_steps_and_drops_stale_video() {
    let mut sim = Sim::new(q(P1440, 120), 40_000_000);
    sim.run(Duration::from_secs(2));
    sim.capacity_bps = 1_600_000;
    sim.run(Duration::from_secs(10));
    assert!(sim.resets >= 1);
    assert!(sim.seen.len() <= 4, "{:?}", sim.seen);
    let now = sim.share.quality();
    assert!(now.video_bps().unwrap() <= 1_500_000, "{now:?}");
    assert!(!sim.gave_up);
    let before = sim.resets;
    sim.run(Duration::from_secs(10));
    assert_eq!(sim.resets, before, "no backlog at the safe pair");
}

#[test]
fn quality_returns_by_itself_with_frame_rate_first() {
    let mut sim = Sim::new(q(P1080, 60), 9_000_000);
    sim.capacity_bps = 1_300_000;
    sim.run(Duration::from_secs(20));
    let low = sim.share.quality();
    assert!(low.fps < 60 || low.resolution < P720, "{low:?}");
    sim.capacity_bps = u64::MAX;
    sim.seen = vec![low];
    let begun = sim.now;
    sim.changed = vec![*sim.changed.last().unwrap()];
    while sim.share.quality() != q(P1080, 60) {
        sim.run(Duration::from_secs(1));
        assert!(sim.now - begun < Duration::from_secs(240), "{:?}", sim.seen);
    }
    for wait in sim.changed.windows(2) {
        assert!(
            wait[1] - wait[0] >= Duration::from_secs(15),
            "{:?}",
            sim.seen
        );
    }
    let mut full_rate = false;
    for step in &sim.seen {
        full_rate |= step.fps == 60;
        assert!(
            step.resolution == low.resolution || full_rate,
            "{:?}",
            sim.seen
        );
    }
    sim.run(Duration::from_secs(20));
    assert_eq!(sim.share.video_bps(), 8_000_000);
    assert_eq!(sim.share.reduced(), None);
}

#[test]
fn a_wrong_step_up_is_taken_back_and_tried_less_often() {
    let mut sim = Sim::new(q(P1080, 60), 9_000_000);
    sim.capacity_bps = 3_900_000;
    sim.run(Duration::from_secs(300));
    let ups = sim
        .seen
        .windows(2)
        .filter(|w| w[1].video_bps() > w[0].video_bps())
        .count();
    assert!((1..=5).contains(&ups), "{ups} steps up in {:?}", sim.seen);
    assert!(sim.share.hold > STEP_UP_AFTER);
    assert!(sim.share.quality().video_bps() <= Some(4_000_000));
    assert!(sim.queued < 60, "{} queued reports", sim.queued);
}

#[test]
fn a_link_between_two_pairs_does_not_pump() {
    let mut sim = Sim::new(q(P1080, 60), 9_000_000);
    sim.capacity_bps = 5_000_000;
    sim.run(Duration::from_secs(300));
    assert_eq!(sim.seen, [q(P1080, 60)], "a trimmed bitrate is enough");
    assert!(sim.queued < 50, "{} queued reports", sim.queued);
}

#[test]
fn a_still_picture_is_weak_evidence() {
    let mut sim = Sim::new(q(P1080, 60), 9_000_000);
    sim.capacity_bps = 4_500_000;
    sim.run(Duration::from_secs(8));
    let low = sim.share.quality();
    assert_ne!(low, q(P1080, 60));
    let budget = sim.share.budget_bps();
    sim.motion = 0.01;
    sim.capacity_bps = u64::MAX;
    sim.run(STEP_UP_AFTER * 2);
    assert_eq!(sim.share.quality(), low);
    assert_eq!(
        sim.share.budget_bps(),
        budget,
        "idle time proves no capacity"
    );
}

#[test]
fn a_dead_link_ends_the_share() {
    let mut sim = Sim::new(q(P720, 30), 3_000_000);
    sim.capacity_bps = 100_000;
    sim.run(Duration::from_secs(60));
    assert!(sim.gave_up);
    assert_eq!(sim.seen.last(), Some(&q(P360, 15)));
}

#[test]
fn a_slow_encoder_lowers_the_picture_but_not_the_network_budget() {
    let mut share = Adaptation::new(q(P1440, 120), true, 40_000_000);
    let mut now = Instant::now();
    for _ in 0..12 {
        now += TICK;
        assert_eq!(share.on_encoder(true, now), Orders::default());
    }
    assert_eq!(share.quality(), q(P1080, 120));
    assert_eq!(share.budget_bps(), 40_000_000);
    assert_eq!(share.reduced(), Some(ReducedBy::Encoder));
    // A healthy network alone does not bring the slow pair back.
    for _ in 0..(STEP_UP_AFTER.as_millis() / TICK.as_millis() * 3) {
        now += TICK;
        share.on_encoder(false, now);
        let delivered_bps = Some(share.video_bps());
        share.on_link(
            LinkSample {
                delay_ms: 2,
                delivered_bps,
            },
            now,
        );
        assert_eq!(share.quality(), q(P1080, 120));
    }
}

#[test]
fn a_new_cap_applies_at_once() {
    let mut share = Adaptation::new(q(P1080, 60), true, 9_000_000);
    share.set_cap(4_500_000, Instant::now());
    assert!(share.video_bps() <= video_bps_within(4_500_000, true));
    assert_eq!(share.quality(), q(P720, 60));
    let mut tiny = Adaptation::new(q(P480, 30), true, 1_500_000);
    tiny.set_cap(100_000, Instant::now());
    assert!(tiny.budget_bps() <= 100_000);
}
