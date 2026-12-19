use std::collections::HashMap;
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{
    RoamChicken, RoamEmote, RoamItem, RoamItemKind, RoamPose, RoamSnapshot,
};

use super::*;
use crate::coop::roam_mess_spawn::{Look, MessSpawner};

const LAYER: (f32, f32) = (1000.0, 600.0);

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

fn chick(sid: u16, x: u16, y: u16, pose: RoamPose, emote: RoamEmote) -> RoamChicken {
    RoamChicken {
        session_id: sid,
        x,
        y,
        facing_left: false,
        pose,
        emote,
    }
}

fn snap(chickens: Vec<RoamChicken>, items: Vec<RoamItem>) -> RoamSnapshot {
    RoamSnapshot {
        tick: 0,
        chickens,
        items,
    }
}

fn looks(sids: &[u16]) -> HashMap<u16, Look> {
    sids.iter()
        .map(|&s| {
            (
                s,
                Look {
                    hatched: true,
                    color: 0xD04020,
                    egg_style: 4,
                },
            )
        })
        .collect()
}

/// Swipe horizontally straight through the centre of the first mess of `kind`.
fn swipe_through(b: &mut MessBoard, kind: MessKind, len: f32, now: Instant) -> bool {
    let m = b.items().iter().find(|m| m.kind == kind).unwrap();
    let (cx, cy) = (m.x * LAYER.0, m.y * LAYER.1);
    b.clear_swipe_cursor();
    b.on_swipe(Some((cx - len / 2.0, cy)), LAYER, now);
    b.on_swipe(Some((cx + len / 2.0, cy)), LAYER, now)
}

#[test]
fn caps_are_per_category_and_adds_emit_events() {
    let mut b = MessBoard::default();
    let t0 = Instant::now();
    for i in 0..(MAX_DROPPINGS + 10) {
        b.add(MessKind::Splat, i as u8, (0.5, 0.5), 0, t0);
    }
    for _ in 0..(MAX_FEATHERS + 3) {
        b.add(MessKind::Feather, 0, (0.5, 0.5), 0xFF0000, t0);
    }
    for _ in 0..(MAX_EGGS + 3) {
        b.add(MessKind::Egg, 0, (0.5, 0.5), 2, t0);
    }
    assert_eq!(b.count(MessKind::is_dropping), MAX_DROPPINGS);
    assert_eq!(b.count(|k| k == MessKind::Feather), MAX_FEATHERS);
    assert_eq!(b.count(|k| k == MessKind::Egg), MAX_EGGS);
    // Variants wrap to the kind's art count.
    assert!(b.items().iter().all(|m| m.variant < m.kind.variants()));

    let events = b.drain_events();
    assert!(events.contains(&MessEvent::Dropped {
        kind: MessKind::Splat
    }));
    assert!(events.contains(&MessEvent::EggLaid));
    assert!(b.drain_events().is_empty());
}

#[test]
fn event_queue_is_bounded_when_nobody_drains() {
    let mut b = MessBoard::default();
    let t0 = Instant::now();
    for _ in 0..50 {
        for _ in 0..MAX_DROPPINGS {
            b.add(MessKind::Dot, 0, (0.5, 0.5), 0, t0);
        }
        b.hose(t0);
    }
    assert!(b.drain_events().len() <= 128);
}

#[test]
fn scrub_difficulty_depends_on_kind() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    b.add(MessKind::Feather, 0, (0.3, 0.5), 0xFFFFFF, t0);
    b.add(MessKind::Burst, 0, (0.7, 0.5), 0, t0);
    let settled = t0 + secs(5.0);
    // One 30 px stroke wipes a feather but barely dents a burst.
    assert!(swipe_through(&mut b, MessKind::Feather, 30.0, settled));
    assert_eq!(b.count(|k| k == MessKind::Feather), 0);
    assert!(swipe_through(&mut b, MessKind::Burst, 30.0, settled));
    let burst = &b.items()[0];
    assert!(burst.opacity > 0.7 && burst.opacity < 1.0);
    // Several more passes finish it.
    for _ in 0..6 {
        if b.items().is_empty() {
            break;
        }
        swipe_through(&mut b, MessKind::Burst, 30.0, settled);
    }
    assert!(b.items().is_empty());
    let events = b.drain_events();
    assert!(events.contains(&MessEvent::Cleared {
        kind: MessKind::Feather
    }));
    assert!(events.contains(&MessEvent::Cleared {
        kind: MessKind::Burst
    }));
    assert!(MessKind::Feather.scrub_dist_px() < MessKind::Dot.scrub_dist_px());
    assert!(MessKind::Dot.scrub_dist_px() < MessKind::Splat.scrub_dist_px());
    assert!(MessKind::Splat.scrub_dist_px() < MessKind::Runny.scrub_dist_px());
}

#[test]
fn swipe_needs_a_seeded_line_and_misses_far_messes() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    b.add(MessKind::Splat, 0, (0.5, 0.5), 0, t0);
    let now = t0 + secs(5.0);
    // A lone first position or a stroke far away does nothing.
    assert!(!b.on_swipe(Some((100.0, 100.0)), LAYER, now));
    assert!(!b.on_swipe(Some((100.0, 140.0)), LAYER, now));
    // Leaving and re-entering does not draw a phantom line across the mess.
    assert!(!b.on_swipe(Some((100.0, 300.0)), LAYER, now));
    assert!(!b.on_swipe(None, LAYER, now));
    assert!(!b.on_swipe(Some((900.0, 300.0)), LAYER, now));
    assert_eq!(b.items()[0].opacity, 1.0);
}

#[test]
fn eggs_pop_on_click_or_swipe_then_vanish() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    let a = b.add(MessKind::Egg, 0, (0.2, 0.5), 3, t0).unwrap();
    b.add(MessKind::Egg, 0, (0.8, 0.5), 3, t0);
    b.drain_events();
    let now = t0 + secs(2.0);

    assert!(b.pop_egg(a, now));
    assert!(!b.pop_egg(a, now), "an egg pops only once");
    // Swipe across the second egg.
    b.on_swipe(Some((790.0, 300.0)), LAYER, now);
    assert!(b.on_swipe(Some((810.0, 300.0)), LAYER, now));
    assert!(b.items().iter().all(|m| m.popped_at.is_some()));
    assert_eq!(
        b.drain_events(),
        vec![MessEvent::EggPopped, MessEvent::EggPopped]
    );
    // Crack frames advance, then the eggs disappear.
    assert_eq!(b.items()[0].visual(now).frame, 1);
    assert_eq!(b.items()[0].visual(now + secs(0.3)).frame, 2);
    assert_eq!(b.schedule(now), Schedule::Fast);
    assert!(!b.advance(now + secs(EGG_CRACK_SECS * 0.5)));
    assert!(b.advance(now + secs(EGG_CRACK_SECS + 0.01)));
    assert!(b.items().is_empty());
}

#[test]
fn swiping_over_an_egg_pops_it() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    b.add(MessKind::Egg, 0, (0.5, 0.5), 0, t0);
    b.drain_events();
    assert!(swipe_through(&mut b, MessKind::Egg, 10.0, t0 + secs(1.0)));
    assert!(b.items()[0].popped_at.is_some());
    assert_eq!(b.drain_events(), vec![MessEvent::EggPopped]);
}

#[test]
fn fresh_droppings_fall_and_settle() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    b.add(MessKind::Pile, 0, (0.5, 0.5), 0, t0);
    let m = &b.items()[0];
    let start = m.visual(t0);
    assert!(start.dy < -7.0 && start.sy > 1.0);
    let landing = m.visual(t0 + secs(FRESH_SECS * 0.5));
    assert!(landing.dy == 0.0 && (landing.sx - 1.0).abs() > 0.01);
    let settled = m.visual(t0 + secs(FRESH_SECS + 0.1));
    assert_eq!(
        (settled.dx, settled.dy, settled.sx, settled.sy),
        (0.0, 0.0, 1.0, 1.0)
    );
    assert!(m.animating(t0) && !m.animating(t0 + secs(FRESH_SECS)));
}

#[test]
fn feathers_drift_down_with_sway_and_settle() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    b.add(MessKind::Feather, 1, (0.5, 0.5), 0x00FF00, t0);
    let f = &b.items()[0];
    assert_eq!(f.tint, 0x00FF00);
    let start = f.visual(t0);
    assert!(start.dy < -30.0);
    let mid = f.visual(t0 + secs(FEATHER_FALL_SECS * 0.5));
    assert!(mid.dy < 0.0 && mid.dy > start.dy);
    // The sway changes direction over time while falling.
    let sway: Vec<f32> = (0..12)
        .map(|i| f.visual(t0 + secs(i as f32 * 0.2)).dx)
        .collect();
    assert!(sway.iter().any(|&d| d > 0.5) && sway.iter().any(|&d| d < -0.5));
    let rest = f.visual(t0 + secs(FEATHER_FALL_SECS));
    assert!(rest.dy.abs() < 1e-3 && rest.dx.abs() < 1e-3);
    assert_eq!(
        rest.angle,
        f.visual(t0 + secs(FEATHER_FALL_SECS + 10.0)).angle
    );
    assert!(f.animating(t0) && !f.animating(t0 + secs(FEATHER_FALL_SECS)));
}

#[test]
fn old_droppings_grow_flies_and_schedule_follows() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    assert_eq!(b.schedule(t0), Schedule::Idle);
    b.add(MessKind::Dot, 0, (0.1, 0.5), 0, t0);
    b.add(MessKind::Feather, 0, (0.2, 0.5), 0, t0);
    assert_eq!(b.schedule(t0), Schedule::Fast);
    // Dots and feathers never attract flies: nothing left to animate once settled.
    assert_eq!(b.schedule(t0 + secs(5.0)), Schedule::Idle);

    b.add(MessKind::Pile, 0, (0.5, 0.5), 0, t0);
    let settled = t0 + secs(5.0);
    assert_eq!(b.schedule(settled), Schedule::WakeAt(t0 + FLY_AGE));
    let mut flies = Vec::new();
    b.flies(settled, &mut flies);
    assert!(flies.is_empty());

    let old = t0 + FLY_AGE + secs(1.0);
    assert_eq!(b.schedule(old), Schedule::Slow);
    b.flies(old, &mut flies);
    assert_eq!(flies.len(), MessKind::Pile.fly_count());
    assert!(flies.iter().all(|f| f.dx.abs() < 20.0 && f.dy < 0.0));
    // Flies move over time.
    let before = flies.clone();
    b.flies(old + secs(0.1), &mut flies);
    assert_ne!(before, flies);

    // Flies are capped however much mess ages.
    for i in 0..40 {
        b.add(MessKind::Burst, 0, (i as f32 / 40.0, 0.4), 0, t0);
    }
    b.flies(old, &mut flies);
    assert_eq!(flies.len(), MAX_FLIES);

    // Hosing the board off stops all animation.
    b.hose(old);
    assert_eq!(b.schedule(old), Schedule::Idle);
}

#[test]
fn hose_washes_mess_and_pops_eggs() {
    let t0 = Instant::now();
    let mut b = MessBoard::default();
    assert!(!b.hose(t0));
    b.add(MessKind::Sick, 0, (0.5, 0.5), 0, t0);
    b.add(MessKind::Feather, 0, (0.5, 0.5), 0, t0);
    b.add(MessKind::Egg, 0, (0.5, 0.5), 0, t0);
    assert_eq!(b.cleanable(), 3);
    b.drain_events();
    assert!(b.hose(t0));
    assert_eq!(b.cleanable(), 0);
    assert_eq!(b.items().len(), 1, "the egg stays while it cracks");
    assert_eq!(
        b.drain_events(),
        vec![MessEvent::EggPopped, MessEvent::Hosed { count: 3 }]
    );
    assert!(!b.hose(t0));
}

// --- Spawner -------------------------------------------------------------------------------

/// Walk chicken 1 back and forth every `dt` seconds for `total` seconds.
fn walk(sp: &mut MessSpawner, b: &mut MessBoard, t0: Instant, dt: f32, total: f32) -> Instant {
    let lk = looks(&[1]);
    let mut t = 0.0;
    let mut i = 0u32;
    while t <= total {
        let x = 3000 + (i % 2) as u16 * 800;
        let s = snap(
            vec![chick(1, x, 6000, RoamPose::Walk, RoamEmote::None)],
            vec![],
        );
        sp.observe(&s, &lk, t0 + secs(t), b);
        t += dt;
        i += 1;
    }
    t0 + secs(total)
}

#[test]
fn walking_chicken_drops_often_but_not_immediately() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    walk(&mut sp, &mut b, t0, 0.2, 1.8);
    assert_eq!(b.count(MessKind::is_dropping), 0);
    walk(&mut sp, &mut b, t0 + secs(2.0), 0.2, 3.4);
    assert!(b.count(MessKind::is_dropping) >= 1, "first drop by 5.4 s");

    // Ten minutes of wandering fill the board up to the cap.
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    walk(&mut sp, &mut b, t0, 0.2, 200.0);
    let n = b.count(MessKind::is_dropping);
    assert!((22..=50).contains(&n), "≈ one drop per 4–9 s, got {n}");
    walk(&mut sp, &mut b, t0 + secs(200.0), 0.2, 600.0);
    assert_eq!(b.count(MessKind::is_dropping), MAX_DROPPINGS);
    // Variety: several dropping kinds show up.
    let kinds: std::collections::HashSet<MessKind> = b
        .items()
        .iter()
        .filter(|m| m.kind.is_dropping())
        .map(|m| m.kind)
        .collect();
    assert!(kinds.len() >= 4, "{kinds:?}");
}

#[test]
fn eggs_and_unknown_chickens_still_drop_but_sleepers_dont() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    let mut lk = looks(&[1, 3]);
    lk.get_mut(&1).unwrap().hatched = false;
    // Long enough (20 min) that a hatched walker would have laid eggs too.
    for i in 0..2400u32 {
        let x = 3000 + (i % 2) as u16 * 800;
        let s = snap(
            vec![
                chick(1, x, 5000, RoamPose::Walk, RoamEmote::Heart),
                chick(2, x, 7000, RoamPose::Walk, RoamEmote::None),
                chick(3, 6000, 9000, RoamPose::Sleep, RoamEmote::Zzz),
            ],
            vec![],
        );
        let now = t0 + secs(i as f32 * 0.5);
        sp.observe(&s, &lk, now, &mut b);
        b.advance(now);
    }
    let near = |y: f32| {
        b.items()
            .iter()
            .filter(|m| (m.y - y).abs() < 0.02)
            .map(|m| m.kind)
            .collect::<Vec<_>>()
    };
    let egg = near(0.5);
    assert!(
        egg.iter().any(|k| k.is_dropping()),
        "unhatched egg drops: {egg:?}"
    );
    assert!(
        !egg.iter()
            .any(|k| matches!(k, MessKind::Egg | MessKind::Feather)),
        "an egg lays no eggs and sheds no feathers: {egg:?}"
    );
    assert!(
        near(0.7).iter().any(|k| k.is_dropping()),
        "unknown chicken drops"
    );
    assert!(near(0.9).is_empty(), "sleeper stays clean");
}

#[test]
fn running_leaves_a_bounded_dot_trail() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    let lk = looks(&[1]);
    sp.observe(
        &snap(
            vec![chick(1, 1000, 5000, RoamPose::Idle, RoamEmote::None)],
            vec![],
        ),
        &lk,
        t0,
        &mut b,
    );
    for i in 1..=30u16 {
        let s = snap(
            vec![chick(
                1,
                1000 + i * 300,
                5000,
                RoamPose::Run,
                RoamEmote::None,
            )],
            vec![],
        );
        sp.observe(&s, &lk, t0 + secs(f32::from(i) * 0.05), &mut b);
    }
    let dots = b.count(|k| k == MessKind::Dot);
    assert!((3..=6).contains(&dots), "{dots}");
}

#[test]
fn petting_sheds_tinted_feathers() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    let lk = looks(&[1]);
    sp.observe(
        &snap(
            vec![chick(1, 5000, 5000, RoamPose::Idle, RoamEmote::None)],
            vec![],
        ),
        &lk,
        t0,
        &mut b,
    );
    sp.observe(
        &snap(
            vec![chick(1, 5000, 5000, RoamPose::Hop, RoamEmote::Heart)],
            vec![],
        ),
        &lk,
        t0 + secs(0.2),
        &mut b,
    );
    let feathers: Vec<&Mess> = b
        .items()
        .iter()
        .filter(|m| m.kind == MessKind::Feather)
        .collect();
    assert!((2..=3).contains(&feathers.len()));
    assert!(feathers.iter().all(|f| f.tint == 0xD04020));
    // Staying happy does not keep shedding.
    let n = b.items().len();
    sp.observe(
        &snap(
            vec![chick(1, 5000, 5000, RoamPose::Hop, RoamEmote::Heart)],
            vec![],
        ),
        &lk,
        t0 + secs(0.4),
        &mut b,
    );
    assert_eq!(b.items().len(), n);
}

#[test]
fn eating_a_treat_causes_a_burst_and_drinking_a_runny_splat() {
    for (item, expect) in [
        (RoamItemKind::Treat, MessKind::Burst),
        (RoamItemKind::Seeds, MessKind::Burst),
        (RoamItemKind::Water, MessKind::Runny),
    ] {
        let t0 = Instant::now();
        let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
        let lk = looks(&[1]);
        let it = RoamItem {
            id: 9,
            kind: item,
            x: 5100,
            y: 5000,
            charges: 1,
        };
        let pecking = snap(
            vec![chick(1, 5000, 5000, RoamPose::Peck, RoamEmote::Crumb)],
            vec![it],
        );
        sp.observe(&pecking, &lk, t0, &mut b);
        sp.observe(&pecking, &lk, t0 + secs(0.2), &mut b);
        let happy = |t: f32, b: &mut MessBoard, sp: &mut MessSpawner| {
            sp.observe(
                &snap(
                    vec![chick(1, 5000, 5000, RoamPose::Idle, RoamEmote::None)],
                    vec![],
                ),
                &lk,
                t0 + secs(t),
                b,
            );
        };
        sp.observe(
            &snap(
                vec![chick(1, 5000, 5000, RoamPose::Hop, RoamEmote::Heart)],
                vec![],
            ),
            &lk,
            t0 + secs(0.4),
            &mut b,
        );
        happy(1.0, &mut b, &mut sp);
        assert_eq!(b.count(|k| k == expect), 0, "{item:?}: not instant");
        happy(4.5, &mut b, &mut sp);
        assert_eq!(b.count(|k| k == expect), 1, "{item:?}");
    }
}

#[test]
fn bumping_chickens_shed_one_feather_each_once() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    let lk = looks(&[1, 2]);
    let at = |x2: u16| {
        snap(
            vec![
                chick(1, 5000, 5000, RoamPose::Idle, RoamEmote::None),
                chick(2, x2, 5000, RoamPose::Idle, RoamEmote::None),
            ],
            vec![],
        )
    };
    sp.observe(&at(8000), &lk, t0, &mut b);
    sp.observe(&at(5200), &lk, t0 + secs(0.2), &mut b);
    assert_eq!(b.count(|k| k == MessKind::Feather), 2);
    // Still touching: no more feathers.
    sp.observe(&at(5250), &lk, t0 + secs(3.0), &mut b);
    assert_eq!(b.count(|k| k == MessKind::Feather), 2);
    // Part and bump again later.
    sp.observe(&at(8000), &lk, t0 + secs(4.0), &mut b);
    sp.observe(&at(5200), &lk, t0 + secs(6.0), &mut b);
    assert_eq!(b.count(|k| k == MessKind::Feather), 4);
}

#[test]
fn chickens_lay_eggs_rarely_with_their_egg_style() {
    let t0 = Instant::now();
    let (mut sp, mut b) = (MessSpawner::default(), MessBoard::default());
    let lk = looks(&[1]);
    let idle = snap(
        vec![chick(1, 5000, 5000, RoamPose::Idle, RoamEmote::None)],
        vec![],
    );
    let mut t = 0.0;
    while t < 89.0 {
        sp.observe(&idle, &lk, t0 + secs(t), &mut b);
        t += 1.0;
    }
    assert_eq!(
        b.count(|k| k == MessKind::Egg),
        0,
        "no egg in the first 90 s"
    );
    while t < 241.0 {
        sp.observe(&idle, &lk, t0 + secs(t), &mut b);
        t += 1.0;
    }
    assert_eq!(b.count(|k| k == MessKind::Egg), 1);
    let egg = b.items().iter().find(|m| m.kind == MessKind::Egg).unwrap();
    assert_eq!(egg.tint, 4);
    assert!(b.drain_events().contains(&MessEvent::EggLaid));
    // Roughly one every 3–7 minutes afterwards.
    while t < 241.0 + 179.0 {
        sp.observe(&idle, &lk, t0 + secs(t), &mut b);
        t += 1.0;
    }
    assert_eq!(b.count(|k| k == MessKind::Egg), 1);
}
