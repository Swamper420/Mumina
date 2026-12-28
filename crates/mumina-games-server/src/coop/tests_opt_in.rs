//! Nobody has a chicken until they first open the coop.
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mumina_chicken::wire::{CoopEvent, NEGLECT_SECS};

use super::super::neglect::new_egg;
use super::{A, B, Rig, drain, hatched, link, me};

const T: u64 = 1_700_000_000;

#[tokio::test]
async fn connecting_alone_leaves_no_trace() {
    let rig = Rig::new("opt-in-none", &[]).await;
    rig.hub()
        .await
        .connect(1, A, "Ann".into(), None, rig.t0)
        .await;
    // A credit, an owner refresh and a session end pass by without a chicken.
    rig.hub().await.tick(rig.at(61.0)).await;
    rig.hub().await.tick(rig.at(400.0)).await;
    for _ in 0..50 {
        assert_eq!(rig.coop.hat_drop(A).await, None);
    }
    rig.hub().await.disconnect(1, A, rig.at(500.0)).await;
    assert_eq!(rig.store.load_chicken(A).await.unwrap(), None);
    assert_eq!(rig.store.load_last_seen(A).await.unwrap(), None);
    let hub = rig.hub().await;
    assert!(hub.chickens.is_empty() && hub.last_seen.is_empty() && hub.online.is_empty());
    drop(hub);
    rig.done().await;
}

#[tokio::test]
async fn the_first_coop_stream_brings_an_egg_that_counts_from_then() {
    let rig = Rig::new("opt-in-first", &[]).await;
    rig.hub()
        .await
        .connect(1, A, "Ann".into(), None, rig.t0)
        .await;
    let opened = rig.at(3000.0);
    let (link, mut ra) = link();
    rig.hub().await.open(1, A, link, opened).await.unwrap();
    assert_eq!(me(&drain(&mut ra)), Some(&new_egg(A)));
    assert_eq!(rig.stored(A).await, new_egg(A));
    assert!(rig.store.load_last_seen(A).await.unwrap().is_some());

    // The 50 minutes before the egg are not credited.
    rig.hub().await.credit(rig.at(3010.0)).await;
    assert_eq!(rig.stored(A).await.online_secs, 10);
    rig.done().await;
}

#[tokio::test]
async fn an_owner_is_followed_without_opening_the_coop() {
    let rig = Rig::new(
        "opt-in-owner",
        &[hatched(A, 2, vec![]), hatched(B, 2, vec![])],
    )
    .await;
    rig.store.touch_chickens(vec![A, B], T).await.unwrap();
    let clock = Arc::new(AtomicU64::new(T + 60));
    let read = Arc::clone(&clock);
    rig.hub().await.clock = Box::new(move || read.load(Ordering::Relaxed));
    let before = rig.stored(A).await.online_secs;
    rig.hub()
        .await
        .connect(1, A, "Ann".into(), None, rig.t0)
        .await;
    assert_eq!(rig.store.load_last_seen(A).await.unwrap(), Some(T + 60));
    rig.hub().await.credit(rig.at(30.0)).await;
    assert_eq!(rig.stored(A).await.online_secs, before + 30);

    // B stayed away too long: buried on arrival, told when the coop opens.
    clock.store(T + NEGLECT_SECS, Ordering::Relaxed);
    rig.hub()
        .await
        .connect(2, B, "Bo".into(), None, rig.t0)
        .await;
    assert_eq!(rig.stored(B).await, new_egg(B));
    let (link, mut rb) = link();
    rig.hub().await.open(2, B, link, rig.t0).await.unwrap();
    assert!(
        drain(&mut rb)
            .iter()
            .any(|e| matches!(e, CoopEvent::Obituary(o) if o.name == "Hen"))
    );
    rig.done().await;
}

#[tokio::test]
async fn neglect_pauses_while_the_server_offers_no_chickens() {
    let rig = Rig::new("opt-in-paused", &[hatched(A, 2, vec![])]).await;
    rig.store.touch_chickens(vec![A], 1).await.unwrap();
    let store = rig.store.clone();
    tokio::task::spawn_blocking(move || store.pause_neglect())
        .await
        .unwrap()
        .unwrap();
    let (_, mut ra) = rig.join(1, A).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().level(), Some(2));
    assert!(!got.iter().any(|e| matches!(e, CoopEvent::Obituary(_))));
    rig.done().await;
}
