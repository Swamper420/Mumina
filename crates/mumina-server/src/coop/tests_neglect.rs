//! Chickens die after `NEGLECT_SECS` without their owner; the wall clock is faked.
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mumina_protocol::PublicKeyBytes;
use mumina_protocol::coop::{CoopEvent, NEGLECT_SECS, Obituary};

use super::super::neglect::new_egg;
use super::{A, B, Rig, drain, hatched, me};

const T: u64 = 1_700_000_000;
const DAY: u64 = 24 * 3600;

/// Owners of `seeded` were last seen at `T`; returns the hub's clock (starts at `T`).
async fn clocked(rig: &Rig, seeded: &[PublicKeyBytes]) -> Arc<AtomicU64> {
    rig.store.touch_chickens(seeded.to_vec(), T).await.unwrap();
    let clock = Arc::new(AtomicU64::new(T));
    let read = Arc::clone(&clock);
    rig.hub().await.clock = Box::new(move || read.load(Ordering::Relaxed));
    clock
}

fn obituaries(events: &[CoopEvent]) -> Vec<&Obituary> {
    events
        .iter()
        .filter_map(|e| match e {
            CoopEvent::Obituary(o) => Some(o),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn thirteen_days_away_is_survivable() {
    let rig = Rig::new("neglect-13", &[hatched(A, 3, vec![2])]).await;
    let clock = clocked(&rig, &[A]).await;
    clock.store(T + NEGLECT_SECS - 1, Ordering::Relaxed);
    let (_, mut ra) = rig.join(1, A).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().name, "Hen");
    assert!(obituaries(&got).is_empty());
    assert_eq!(
        rig.store.load_last_seen(A).await.unwrap(),
        Some(T + NEGLECT_SECS - 1)
    );
    rig.done().await;
}

#[tokio::test]
async fn fourteen_days_away_kills_the_chicken() {
    let mut old = hatched(A, 3, vec![2, 5]);
    old.hat = Some(5);
    (old.wins, old.losses) = (4, 2);
    let rig = Rig::new("neglect-15", &[old, hatched(B, 1, vec![])]).await;
    rig.store.save_cluck(A, Some(vec![1, 2, 3])).await.unwrap();
    let clock = clocked(&rig, &[A]).await;
    let away = 15 * DAY + 5 * 3600;
    // B was around yesterday.
    rig.store
        .touch_chickens(vec![B], T + away - DAY)
        .await
        .unwrap();
    clock.store(T + away, Ordering::Relaxed);
    let (_, mut rb) = rig.join(2, B).await;
    assert!(obituaries(&drain(&mut rb)).is_empty());
    let (_, mut ra) = rig.join(1, A).await;
    let got = drain(&mut ra);
    // The fresh egg comes first, then the obituary.
    assert_eq!(me(&got[..1]), Some(&new_egg(A)));
    assert_eq!(
        obituaries(&got),
        vec![&Obituary {
            name: "Hen".into(),
            level: Some(3),
            wins: 4,
            losses: 2,
            days_away: 15,
        }]
    );
    assert!(matches!(got[1], CoopEvent::Obituary(_)));
    assert_eq!(rig.stored(A).await, new_egg(A));
    assert_eq!(rig.store.load_cluck(A).await.unwrap(), None);
    assert_eq!(rig.store.load_last_seen(A).await.unwrap(), Some(T + away));
    // Others are told the old cluck is gone.
    assert!(drain(&mut rb).iter().any(
        |e| matches!(e, CoopEvent::Cluck { pubkey, data } if *pubkey == A && data.is_empty())
    ));

    // Only once: the next visit finds the egg alive.
    rig.hub().await.disconnect(1, A, rig.t0).await;
    clock.store(T + away + DAY, Ordering::Relaxed);
    let (_, mut ra) = rig.join(3, A).await;
    assert!(obituaries(&drain(&mut ra)).is_empty());
    rig.done().await;
}

#[tokio::test]
async fn connected_owners_never_neglect_their_chicken() {
    let rig = Rig::new("neglect-online", &[hatched(A, 2, vec![])]).await;
    let clock = clocked(&rig, &[A]).await;
    let (_, mut ra) = rig.join(1, A).await;
    drain(&mut ra);
    clock.store(T + 20 * DAY, Ordering::Relaxed);
    // Another session of a connected owner is not an arrival.
    let (_, mut rb) = rig.join(2, A).await;
    assert!(obituaries(&drain(&mut rb)).is_empty());
    // While connected, the ticker refreshes `last_seen` every few minutes.
    rig.hub().await.tick(rig.at(60.0)).await;
    assert_eq!(rig.store.load_last_seen(A).await.unwrap(), Some(T));
    rig.hub().await.tick(rig.at(301.0)).await;
    assert_eq!(
        rig.store.load_last_seen(A).await.unwrap(),
        Some(T + 20 * DAY)
    );
    // Leaving records the time too.
    clock.store(T + 21 * DAY, Ordering::Relaxed);
    rig.hub().await.disconnect(2, A, rig.at(302.0)).await;
    rig.hub().await.disconnect(1, A, rig.at(303.0)).await;
    assert_eq!(
        rig.store.load_last_seen(A).await.unwrap(),
        Some(T + 21 * DAY)
    );
    clock.store(T + 34 * DAY, Ordering::Relaxed);
    let (_, mut ra) = rig.join(3, A).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().level(), Some(2));
    assert!(obituaries(&got).is_empty());
    rig.done().await;
}

#[tokio::test]
async fn upgraded_rows_without_last_seen_survive() {
    let rig = Rig::new("neglect-upgrade", &[hatched(A, 2, vec![])]).await;
    // A row without a time (as an older server wrote it) counts as seen now; the migration
    // itself is covered in `store::chickens`.
    rig.store.forget_last_seen(A).await;
    let (_, mut ra) = rig.join(1, A).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().level(), Some(2));
    assert!(obituaries(&got).is_empty());
    rig.done().await;
}

#[tokio::test]
async fn new_chickens_start_seen_now() {
    let rig = Rig::new("neglect-new", &[]).await;
    let clock = clocked(&rig, &[]).await;
    clock.store(T + 100 * DAY, Ordering::Relaxed);
    let (_, mut ra) = rig.join(1, A).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got), Some(&new_egg(A)));
    assert!(obituaries(&got).is_empty());
    assert_eq!(
        rig.store.load_last_seen(A).await.unwrap(),
        Some(T + 100 * DAY)
    );
    rig.done().await;
}
