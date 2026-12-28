//! Hub logic without a network: streams are plain mpsc channels, time is explicit.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_chicken::wire::{
    BattleAction, BattleEvent, BattlePhase, BattleView, Chicken, CoopEvent, CoopRequest, EGG_SECS,
    HATCH_SECS, HatId, LEVEL_SECS, MAX_HATS, PATTERN_BYTES, encode_cluck,
};
use mumina_protocol::{PublicKeyBytes, SessionId};
use tokio::sync::mpsc;

use super::{Coop, Hub, Link};
use crate::store::GameStore;

const A: PublicKeyBytes = [1; 32];
const B: PublicKeyBytes = [2; 32];
const C: PublicKeyBytes = [3; 32];

struct Rig {
    coop: Arc<Coop>,
    store: GameStore,
    dir: PathBuf,
    t0: Instant,
}

impl Rig {
    async fn new(name: &str, seeds: &[Chicken]) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-coop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.clone();
        let store = tokio::task::spawn_blocking(move || GameStore::open_in_dir(&path))
            .await
            .unwrap()
            .unwrap();
        for chicken in seeds {
            store.save_chicken(chicken).await.unwrap();
        }
        let coop = Coop::new(store.clone());
        let t0 = coop.hub.lock().await.last_credit;
        Self {
            coop,
            store,
            dir,
            t0,
        }
    }

    fn at(&self, secs: f64) -> Instant {
        self.t0 + Duration::from_secs_f64(secs)
    }

    async fn hub(&self) -> tokio::sync::MutexGuard<'_, Hub> {
        self.coop.hub.lock().await
    }

    /// Connect a session and open its stream; returns the stream token and events.
    async fn join(&self, id: SessionId, pk: PublicKeyBytes) -> (u64, mpsc::Receiver<CoopEvent>) {
        let mut hub = self.hub().await;
        hub.connect(id, pk, format!("P{id}"), None, self.t0).await;
        let (link, rx) = link();
        let token = hub.open(id, pk, link, self.t0).await.unwrap();
        (token, rx)
    }

    async fn send(&self, id: SessionId, token: u64, request: CoopRequest, now: Instant) {
        self.hub().await.request(id, token, request, now).await;
    }

    async fn stored(&self, pk: PublicKeyBytes) -> Chicken {
        self.store.load_chicken(pk).await.unwrap().unwrap()
    }

    async fn done(self) {
        drop(self.coop);
        drop(self.store);
        let _ = tokio::fs::remove_dir_all(self.dir).await;
    }
}

fn link() -> (Link, mpsc::Receiver<CoopEvent>) {
    let (tx, rx) = mpsc::channel(64);
    (
        Link {
            tx,
            kill: Arc::default(),
        },
        rx,
    )
}

fn drain(rx: &mut mpsc::Receiver<CoopEvent>) -> Vec<CoopEvent> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

/// A chicken from before careers (level by online time); loading it adds one.
fn hatched(pubkey: PublicKeyBytes, level: u8, hats: Vec<HatId>) -> Chicken {
    Chicken {
        pubkey,
        name: "Hen".into(),
        online_secs: HATCH_SECS + u64::from(level - 1) * LEVEL_SECS,
        color: 0xF2_E8_D5,
        hats,
        moves: vec![0, 1],
        learned_level: level,
        ..Chicken::default()
    }
}

fn me(events: &[CoopEvent]) -> Option<&Chicken> {
    events.iter().rev().find_map(|e| match e {
        CoopEvent::Me(c) => Some(c),
        _ => None,
    })
}

fn errors(events: &[CoopEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, CoopEvent::Error(_)))
        .count()
}

fn views(events: &[CoopEvent]) -> Vec<&BattleView> {
    events
        .iter()
        .filter_map(|e| match e {
            CoopEvent::Battle(v) => Some(&**v),
            _ => None,
        })
        .collect()
}

fn closed(events: &[CoopEvent]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, CoopEvent::BattleClosed { .. }))
}

/// A (session 1, side 0) challenges B (session 2, side 1), who accepts.
async fn start_battle(
    rig: &Rig,
    a: u64,
    b: u64,
    ra: &mut mpsc::Receiver<CoopEvent>,
    rb: &mut mpsc::Receiver<CoopEvent>,
) {
    rig.send(1, a, CoopRequest::Challenge { session_id: 2 }, rig.t0)
        .await;
    let got = drain(rb);
    assert!(
        got.iter()
            .any(|e| matches!(e, CoopEvent::Challenges(c) if c.len() == 1 && c[0].from == 1))
    );
    drain(ra);
    let accept = CoopRequest::Answer {
        from: 1,
        accept: true,
    };
    rig.send(2, b, accept, rig.t0).await;
    for (rx, you) in [(&mut *ra, 0), (&mut *rb, 1)] {
        let got = drain(rx);
        let v = views(&got);
        assert_eq!(v.len(), 1, "{got:?}");
        assert_eq!(v[0].you, you);
        assert!(matches!(v[0].phase, BattlePhase::Choose { .. }));
        assert!(
            got.iter()
                .any(|e| matches!(e, CoopEvent::Players(p) if p.iter().any(|p| p.busy)))
        );
    }
}

#[tokio::test]
async fn online_time_hatches_and_counts_identities_once() {
    let rig = Rig::new("online", &[]).await;
    let (_, mut ra) = rig.join(1, A).await;
    let first = drain(&mut ra);
    assert_eq!(me(&first).unwrap().name, "Chick");
    assert_eq!(me(&first).unwrap().level(), None);
    // A second session of the same identity is not credited twice.
    rig.hub()
        .await
        .connect(5, A, "Ann".into(), None, rig.t0)
        .await;
    let (_, mut rc) = rig.join(3, C).await;
    drain(&mut ra);

    rig.hub().await.credit(rig.at(EGG_SECS as f64 - 1.0)).await;
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().online_secs, EGG_SECS - 1);
    assert!(!got.iter().any(|e| matches!(e, CoopEvent::Players(_))));
    drain(&mut rc);

    rig.hub().await.credit(rig.at(EGG_SECS as f64 + 0.5)).await;
    let got = drain(&mut ra);
    let hatched = me(&got).unwrap();
    assert_eq!((hatched.level(), hatched.learned_level), (Some(1), 1));
    assert_eq!(hatched.moves, mumina_chicken::learn::STARTERS.to_vec());
    // Others see the hatch.
    let seen = drain(&mut rc);
    assert!(
        seen.iter()
            .any(|e| matches!(e, CoopEvent::Players(p) if p[0].chicken.level() == Some(1)))
    );

    // The 1 s ticker credits once a minute.
    rig.hub().await.last_credit = rig.at(EGG_SECS as f64 + 0.5);
    rig.hub().await.tick(rig.at(EGG_SECS as f64 + 30.0)).await;
    assert!(me(&drain(&mut ra)).is_none());
    rig.hub().await.tick(rig.at(EGG_SECS as f64 + 61.0)).await;
    assert_eq!(me(&drain(&mut ra)).unwrap().online_secs, EGG_SECS + 61);

    // Session 5 leaving credits nothing; the last session credits whole seconds and saves.
    rig.hub()
        .await
        .disconnect(5, A, rig.at(EGG_SECS as f64 + 70.0))
        .await;
    assert_eq!(rig.stored(A).await.online_secs, EGG_SECS + 61);
    rig.hub()
        .await
        .disconnect(1, A, rig.at(EGG_SECS as f64 + 72.9))
        .await;
    let saved = rig.stored(A).await;
    assert_eq!(saved.online_secs, EGG_SECS + 72);
    assert_eq!(saved.moves, vec![0, 1]);
    assert!(!rig.hub().await.online.contains_key(&A));
    rig.done().await;
}

#[tokio::test]
async fn customize_is_validated_and_reaches_everyone() {
    let rig = Rig::new("customize", &[hatched(A, 3, vec![4])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    drain(&mut ra);
    drain(&mut rb);
    let custom = |name: &str, color, pattern: Vec<u8>, hat| CoopRequest::Customize {
        name: name.into(),
        color,
        pattern,
        hat,
        breed: 0,
        egg_style: 0,
    };
    for bad in [
        custom("   ", 0, vec![], None),
        custom(&"x".repeat(21), 0, vec![], None),
        custom("Nug\u{7}get", 0, vec![], None),
        custom("Nugget", 0x0100_0000, vec![], None),
        custom("Nugget", 0, vec![1; 5], None),
        custom("Nugget", 0, vec![], Some(9)),
    ] {
        rig.send(1, a, bad, rig.t0).await;
        assert_eq!(errors(&drain(&mut ra)), 1);
    }
    assert!(drain(&mut rb).is_empty(), "refusals go to the sender only");
    let good = custom(
        &format!("  {}  ", "é".repeat(20)),
        0x12_34_56,
        vec![0x31; PATTERN_BYTES],
        Some(4),
    );
    rig.send(1, a, good, rig.t0).await;
    let mine = me(&drain(&mut ra)).cloned().unwrap();
    assert_eq!(mine.name, "é".repeat(20));
    assert_eq!((mine.color, mine.hat), (0x12_34_56, Some(4)));
    assert!(
        drain(&mut rb)
            .iter()
            .any(|e| matches!(e, CoopEvent::Players(p) if p[0].chicken == mine))
    );
    assert_eq!(rig.stored(A).await, mine);

    // Nickname changes reach the coop.
    rig.hub().await.rename(1, "Annie");
    assert!(
        drain(&mut rb)
            .iter()
            .any(|e| matches!(e, CoopEvent::Players(p) if p[0].nickname == "Annie"))
    );
    rig.done().await;
}

#[tokio::test]
async fn clucks_are_validated_stored_and_shared() {
    let rig = Rig::new("cluck", &[]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    drain(&mut ra);
    drain(&mut rb);
    for bad in [vec![0, 9, 1], vec![0, 0]] {
        rig.send(1, a, CoopRequest::SetCluck { data: bad }, rig.t0)
            .await;
        assert_eq!(errors(&drain(&mut ra)), 1);
    }
    let cluck = encode_cluck(&[vec![7u8; 30], vec![8u8; 40]]);
    let set = CoopRequest::SetCluck {
        data: cluck.clone(),
    };
    rig.send(1, a, set, rig.t0).await;
    assert!(me(&drain(&mut ra)).unwrap().has_cluck);
    assert!(
        drain(&mut rb).iter().any(
            |e| matches!(e, CoopEvent::Cluck { pubkey, data } if *pubkey == A && *data == cluck)
        )
    );
    rig.send(2, b, CoopRequest::GetCluck { pubkey: A }, rig.t0)
        .await;
    assert_eq!(
        drain(&mut rb),
        vec![CoopEvent::Cluck {
            pubkey: A,
            data: cluck.clone()
        }]
    );
    rig.send(2, b, CoopRequest::GetCluck { pubkey: C }, rig.t0)
        .await;
    assert_eq!(
        drain(&mut rb),
        vec![CoopEvent::Cluck {
            pubkey: C,
            data: vec![]
        }]
    );
    rig.send(1, a, CoopRequest::SetCluck { data: vec![] }, rig.t0)
        .await;
    assert!(!me(&drain(&mut ra)).unwrap().has_cluck);
    assert_eq!(rig.store.load_cluck(A).await.unwrap(), None);
    rig.done().await;
}

#[tokio::test]
async fn learning_follows_the_offer_queue() {
    let mut seed = hatched(A, 3, vec![]);
    seed.learned_level = 1;
    let rig = Rig::new("learn", &[seed]).await;
    let (a, mut ra) = rig.join(1, A).await;
    drain(&mut ra);
    let learn = |level, pick| CoopRequest::Learn {
        level,
        pick,
        replace: None,
    };
    rig.send(1, a, learn(3, Some(0)), rig.t0).await;
    assert_eq!(errors(&drain(&mut ra)), 1);
    rig.send(1, a, learn(2, Some(0)), rig.t0).await;
    let after = me(&drain(&mut ra)).cloned().unwrap();
    assert_eq!((after.moves.len(), after.learned_level), (3, 2));
    rig.send(1, a, learn(3, None), rig.t0).await;
    assert_eq!(me(&drain(&mut ra)).unwrap().learned_level, 3);
    rig.send(1, a, learn(4, None), rig.t0).await;
    assert_eq!(errors(&drain(&mut ra)), 1);
    assert_eq!(rig.stored(A).await.learned_level, 3);
    rig.done().await;
}

#[tokio::test]
async fn hat_drops_fill_the_box_but_never_overflow_it() {
    let rig = Rig::new("hats", &[]).await;
    let (_, mut ra) = rig.join(1, A).await;
    drain(&mut ra);
    let hat = loop {
        if let Some(hat) = rig.coop.hat_drop(A).await {
            break hat;
        }
    };
    let got = drain(&mut ra);
    assert_eq!(me(&got).unwrap().hats, vec![hat]);
    assert!(got.contains(&CoopEvent::HatFound { hat }));
    assert_eq!(rig.stored(A).await.hats, vec![hat]);

    rig.hub().await.chickens.get_mut(&A).unwrap().hats = vec![0; MAX_HATS];
    for _ in 0..50 {
        assert_eq!(rig.coop.hat_drop(A).await, None);
    }
    assert_eq!(rig.hub().await.chickens[&A].hats.len(), MAX_HATS);
    rig.done().await;
}

#[tokio::test]
async fn battle_then_claim_moves_exactly_one_hat() {
    let mut loser = hatched(B, 50, vec![5, 9, 5]);
    loser.hat = Some(9);
    let rig = Rig::new("claim", &[hatched(A, 50, vec![]), loser]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    let (c, mut rc) = rig.join(3, C).await;
    drain(&mut rc);
    // An egg can't battle, nobody battles themselves.
    rig.send(3, c, CoopRequest::Challenge { session_id: 1 }, rig.t0)
        .await;
    rig.send(1, a, CoopRequest::Challenge { session_id: 3 }, rig.t0)
        .await;
    rig.send(1, a, CoopRequest::Challenge { session_id: 1 }, rig.t0)
        .await;
    assert_eq!(errors(&drain(&mut rc)), 1);
    assert_eq!(errors(&drain(&mut ra)), 2);
    drain(&mut rb);

    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    // Busy players can't restyle or take new challenges.
    let restyle = CoopRequest::Customize {
        name: "X".into(),
        color: 0,
        pattern: vec![],
        hat: None,
        breed: 0,
        egg_style: 0,
    };
    rig.send(2, b, restyle, rig.t0).await;
    rig.send(2, b, CoopRequest::Challenge { session_id: 3 }, rig.t0)
        .await;
    assert_eq!(errors(&drain(&mut rb)), 2);

    // One turn: chosen flags first, then the resolved turn.
    rig.send(1, a, CoopRequest::Act(BattleAction::Move(0)), rig.t0)
        .await;
    let got = drain(&mut rb);
    let v = views(&got);
    assert!(v[0].log.is_empty());
    assert!(matches!(
        v[0].phase,
        BattlePhase::Choose {
            chosen: [true, false],
            ..
        }
    ));
    rig.send(1, a, CoopRequest::Act(BattleAction::Move(1)), rig.t0)
        .await;
    assert_eq!(errors(&drain(&mut ra)), 1);
    rig.send(2, b, CoopRequest::Act(BattleAction::Move(9)), rig.t0)
        .await;
    assert_eq!(errors(&drain(&mut rb)), 1);
    rig.send(2, b, CoopRequest::Act(BattleAction::Move(0)), rig.t0)
        .await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].turn, 1);
    assert!(v[0].log.contains(&BattleEvent::Used { side: 0, mv: 0 }));

    rig.send(2, b, CoopRequest::Act(BattleAction::Forfeit), rig.t0)
        .await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].log, vec![BattleEvent::Forfeited { side: 1 }]);
    assert!(matches!(v[0].phase, BattlePhase::Claim { winner: 0, .. }));
    drain(&mut rb);
    rig.send(2, b, CoopRequest::Claim { hat: 5 }, rig.t0).await;
    rig.send(1, a, CoopRequest::Claim { hat: 7 }, rig.t0).await;
    assert_eq!(errors(&drain(&mut rb)), 1);
    assert_eq!(errors(&drain(&mut ra)), 1);

    rig.send(1, a, CoopRequest::Claim { hat: 9 }, rig.t0).await;
    for rx in [&mut ra, &mut rb] {
        let got = drain(rx);
        let v = views(&got);
        assert_eq!(v[0].log, vec![BattleEvent::HatClaimed { side: 0, hat: 9 }]);
        assert_eq!(v[0].phase, BattlePhase::Over { winner: Some(0) });
        assert!(closed(&got));
    }
    let (w, l) = (rig.stored(A).await, rig.stored(B).await);
    assert_eq!((w.hats, w.wins, w.losses), (vec![9], 1, 0));
    assert_eq!((l.hats, l.hat, l.wins, l.losses), (vec![5, 5], None, 0, 1));
    assert!(rig.hub().await.battles.is_empty());
    rig.done().await;
}

#[tokio::test]
async fn leaving_forfeits_and_a_departed_winner_gets_a_random_hat() {
    let seeds = [hatched(A, 10, vec![]), hatched(B, 10, vec![2, 3])];
    let rig = Rig::new("forfeit", &seeds).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    rig.hub().await.disconnect(2, B, rig.t0).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].log, vec![BattleEvent::Forfeited { side: 1 }]);
    assert!(matches!(v[0].phase, BattlePhase::Claim { winner: 0, .. }));
    // The winner leaves while picking: a random hat of the departed loser.
    rig.hub().await.close_stream(1, Some(a), rig.t0).await;
    let (w, l) = (rig.stored(A).await, rig.stored(B).await);
    assert_eq!((w.hats.len(), l.hats.len()), (1, 1));
    assert_ne!(w.hats, l.hats);
    assert!(rig.hub().await.battles.is_empty());

    // A stale token never closes the current stream; a closing stream forfeits.
    let (stream, mut ra) = link();
    let a = rig.hub().await.open(1, A, stream, rig.t0).await.unwrap();
    let (b, mut rb) = rig.join(2, B).await;
    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    rig.hub().await.close_stream(1, Some(a - 1), rig.t0).await;
    assert_eq!(rig.hub().await.battles.len(), 1);
    rig.hub().await.close_stream(1, Some(a), rig.t0).await;
    let got = drain(&mut rb);
    let v = views(&got);
    // A owns a hat now, B has room: B (winner) is asked to pick.
    assert_eq!(v[0].log, vec![BattleEvent::Forfeited { side: 0 }]);
    assert!(matches!(v[0].phase, BattlePhase::Claim { winner: 1, .. }));
    rig.done().await;
}

#[tokio::test]
async fn challenges_turns_and_claims_time_out() {
    let seeds = [hatched(A, 20, vec![]), hatched(B, 20, vec![6])];
    let rig = Rig::new("timeouts", &seeds).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    rig.send(1, a, CoopRequest::Challenge { session_id: 2 }, rig.t0)
        .await;
    drain(&mut ra);
    drain(&mut rb);
    rig.hub().await.tick(rig.at(61.0)).await;
    for rx in [&mut ra, &mut rb] {
        assert!(drain(rx).contains(&CoopEvent::Challenges(vec![])));
    }
    let accept = CoopRequest::Answer {
        from: 1,
        accept: true,
    };
    rig.send(2, b, accept, rig.at(61.0)).await;
    assert_eq!(errors(&drain(&mut rb)), 1);

    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    rig.hub().await.tick(rig.at(44.0)).await;
    assert!(views(&drain(&mut ra)).is_empty());
    rig.hub().await.tick(rig.at(45.0)).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].turn, 1);
    assert!(v[0].log.contains(&BattleEvent::TimedOut { side: 0 }));
    assert!(v[0].log.contains(&BattleEvent::TimedOut { side: 1 }));
    // Only the side that did not choose times out.
    rig.send(1, a, CoopRequest::Act(BattleAction::Move(0)), rig.at(50.0))
        .await;
    drain(&mut ra);
    rig.hub().await.tick(rig.at(90.0)).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].turn, 2);
    assert!(!v[0].log.contains(&BattleEvent::TimedOut { side: 0 }));
    assert!(v[0].log.contains(&BattleEvent::TimedOut { side: 1 }));

    rig.send(2, b, CoopRequest::Act(BattleAction::Forfeit), rig.at(91.0))
        .await;
    drain(&mut ra);
    rig.hub().await.tick(rig.at(150.0)).await;
    assert!(views(&drain(&mut ra)).is_empty());
    rig.hub().await.tick(rig.at(151.0)).await;
    let got = drain(&mut ra);
    assert_eq!(
        views(&got)[0].log,
        vec![BattleEvent::HatClaimed { side: 0, hat: 6 }]
    );
    assert!(closed(&got));
    assert_eq!(rig.stored(A).await.hats, vec![6]);
    assert!(rig.stored(B).await.hats.is_empty());
    rig.done().await;
}

#[tokio::test]
async fn roaming_rooms_sync_per_channel_and_follow_channel_moves() {
    let rig = Rig::new("roaming", &[]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    let (c, mut rc) = rig.join(3, C).await;

    // Move A and B into channel 10; leave C in channel 20.
    rig.hub().await.set_channel(1, Some(10));
    rig.hub().await.set_channel(2, Some(10));
    rig.hub().await.set_channel(3, Some(20));

    rig.send(1, a, CoopRequest::SetRoaming { enabled: true }, rig.t0)
        .await;
    rig.send(2, b, CoopRequest::SetRoaming { enabled: true }, rig.t0)
        .await;
    rig.send(3, c, CoopRequest::SetRoaming { enabled: true }, rig.t0)
        .await;
    drain(&mut ra);
    drain(&mut rb);
    drain(&mut rc);

    // A places seeds in channel 10.
    rig.send(
        1,
        a,
        CoopRequest::RoamAct(mumina_chicken::wire::RoamAction::Place {
            kind: mumina_chicken::wire::RoamItemKind::Seeds,
            x: 5000,
            y: 7000,
        }),
        rig.at(0.3),
    )
    .await;

    let last_roam = |events: Vec<CoopEvent>| {
        events
            .into_iter()
            .filter_map(|e| match e {
                CoopEvent::Roam(s) => Some(s),
                _ => None,
            })
            .next_back()
    };

    let sa = last_roam(drain(&mut ra)).expect("A should get roam snapshot");
    let sb = last_roam(drain(&mut rb)).expect("B should get roam snapshot");
    assert_eq!(
        sa, sb,
        "A and B in channel 10 should see identical snapshots"
    );
    assert_eq!(sa.chickens.len(), 2);
    assert_eq!(sa.items.len(), 1);
    assert!(
        last_roam(drain(&mut rc)).is_none(),
        "C in channel 20 must not receive ch 10 event"
    );

    // Only eggs around, so the seeds just expire, and that is all there is to tell.
    for _ in 0..240 {
        rig.hub().await.step_rooms();
    }
    let news = drain(&mut ra);
    assert_eq!(news.len(), 1);
    assert_eq!(news, drain(&mut rb));
    assert!(last_roam(news).is_some_and(|s| s.items.is_empty()));
    assert!(drain(&mut rc).is_empty(), "an idle room is silent");

    // Move B from channel 10 to channel 20.
    rig.hub().await.set_channel(2, Some(20));
    let sa2 = last_roam(drain(&mut ra)).expect("A updated after B left");
    let sc2 = last_roam(drain(&mut rc)).expect("C updated after B arrived");
    assert_eq!(sa2.chickens.len(), 1);
    assert_eq!(sa2.chickens[0].session_id, 1);
    assert_eq!(sc2.chickens.len(), 2);
    assert!(sc2.items.is_empty(), "the seeds are in the other room");
    rig.done().await;
}

#[path = "tests_career.rs"]
mod career;
#[path = "tests_devices.rs"]
mod devices;
#[path = "tests_neglect.rs"]
mod neglect;
#[path = "tests_opt_in.rs"]
mod opt_in;
#[path = "tests_solo.rs"]
mod solo;
