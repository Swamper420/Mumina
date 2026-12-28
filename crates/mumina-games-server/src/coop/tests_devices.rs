//! One account connected from several devices.
use mumina_chicken::wire::{BattleEvent, Challenge, RoamSnapshot};

use super::*;

/// The open challenges as last sent.
fn challenges(events: &[CoopEvent]) -> Option<Vec<(SessionId, SessionId)>> {
    events.iter().rev().find_map(|e| match e {
        CoopEvent::Challenges(list) => {
            Some(list.iter().map(|c: &Challenge| (c.from, c.to)).collect())
        }
        _ => None,
    })
}

/// The ids of the players as last sent.
fn players(events: &[CoopEvent]) -> Option<Vec<SessionId>> {
    events.iter().rev().find_map(|e| match e {
        CoopEvent::Players(list) => Some(list.iter().map(|p| p.session_id).collect()),
        _ => None,
    })
}

fn rooms(events: &[CoopEvent]) -> Option<&RoamSnapshot> {
    events.iter().rev().find_map(|e| match e {
        CoopEvent::Roam(snapshot) => Some(snapshot),
        _ => None,
    })
}

#[tokio::test]
async fn time_counts_once_until_the_last_device_leaves() {
    let rig = Rig::new("devices-time", &[]).await;
    let (_, mut ra) = rig.join(1, A).await;
    rig.join(4, A).await;
    rig.hub().await.disconnect(1, A, rig.at(100.0)).await;
    rig.hub().await.credit(rig.at(200.0)).await;
    assert_eq!(rig.stored(A).await.online_secs, 200, "still connected");
    rig.hub().await.disconnect(4, A, rig.at(250.0)).await;
    assert_eq!(rig.stored(A).await.online_secs, 250);
    rig.hub().await.credit(rig.at(900.0)).await;
    assert_eq!(rig.stored(A).await.online_secs, 250, "nobody is there");
    drain(&mut ra);
    rig.done().await;
}

#[tokio::test]
async fn a_challenge_reaches_every_device_and_any_may_accept() {
    let seeds = [hatched(A, 10, vec![]), hatched(B, 10, vec![])];
    let rig = Rig::new("devices-challenge", &seeds).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    let (b2, mut rb2) = rig.join(5, B).await;
    let seen = drain(&mut ra);
    assert_eq!(players(&seen), Some(vec![2]), "one entry for both devices");

    let challenge = CoopRequest::Challenge { session_id: 2 };
    rig.send(1, a, challenge, rig.t0).await;
    // Each device knows itself by its own id.
    assert_eq!(challenges(&drain(&mut ra)), Some(vec![(1, 2)]));
    assert_eq!(challenges(&drain(&mut rb)), Some(vec![(1, 2)]));
    assert_eq!(challenges(&drain(&mut rb2)), Some(vec![(1, 5)]));

    // The device the others know closes: the challenge and the player stay, under the next id.
    rig.hub().await.close_stream(2, None, rig.t0).await;
    let seen = drain(&mut ra);
    assert_eq!(players(&seen), Some(vec![5]));
    assert_eq!(challenges(&seen), Some(vec![(1, 5)]));

    let accept = CoopRequest::Answer {
        from: 1,
        accept: true,
    };
    rig.send(5, b2, accept, rig.t0).await;
    assert_eq!(views(&drain(&mut ra)).len(), 1);
    assert_eq!(views(&drain(&mut rb2)).len(), 1);
    rig.done().await;
}

#[tokio::test]
async fn a_battle_is_shared_and_lost_only_with_the_last_device() {
    let seeds = [hatched(A, 10, vec![]), hatched(B, 10, vec![])];
    let rig = Rig::new("devices-battle", &seeds).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    start_battle(&rig, a, b, &mut ra, &mut rb).await;

    // A second device joins in on the running battle, as itself.
    let (a2, mut ra2) = rig.join(4, A).await;
    let got = drain(&mut ra2);
    let view = views(&got)[0];
    assert_eq!(view.you, 0);
    assert_eq!(view.fighters[0].session_id, 4);
    assert_eq!(view.fighters[1].session_id, 2);

    // One move per turn, whichever device makes it.
    let act = || CoopRequest::Act(BattleAction::Move(0));
    drain(&mut ra);
    rig.send(4, a2, act(), rig.t0).await;
    assert_eq!(views(&drain(&mut ra)).len(), 1, "the first device follows");
    rig.send(1, a, act(), rig.t0).await;
    assert_eq!(errors(&drain(&mut ra)), 1);

    rig.hub().await.close_stream(1, Some(a), rig.t0).await;
    assert_eq!(rig.hub().await.battles.len(), 1, "device 4 plays on");
    drain(&mut rb);
    rig.hub().await.disconnect(4, A, rig.t0).await;
    let got = drain(&mut rb);
    assert_eq!(views(&got)[0].log, vec![BattleEvent::Forfeited { side: 0 }]);
    assert!(rig.hub().await.battles.is_empty());
    rig.done().await;
}

#[tokio::test]
async fn devices_show_one_roaming_chicken_under_their_own_id() {
    let rig = Rig::new("devices-roam", &[]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    let (a2, mut ra2) = rig.join(4, A).await;
    for (id, token) in [(1, a), (2, b), (4, a2)] {
        let roam = CoopRequest::SetRoaming { enabled: true };
        rig.send(id, token, roam, rig.t0).await;
    }
    let ids = |events: Vec<CoopEvent>| {
        let mut ids: Vec<_> = rooms(&events)
            .expect("a room")
            .chickens
            .iter()
            .map(|c| c.session_id)
            .collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(ids(drain(&mut ra)), [1, 2]);
    assert_eq!(ids(drain(&mut rb)), [1, 2]);
    assert_eq!(ids(drain(&mut ra2)), [2, 4]);
    rig.hub().await.close_stream(1, None, rig.t0).await;
    assert_eq!(ids(drain(&mut rb)), [2, 4], "the chicken stays");
    rig.done().await;
}
