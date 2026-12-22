//! End-to-end pet chickens over a real loopback server: Hello/Me, the player list, customizing
//! (and refusals), clucks, move offers, eggs refused from battles, a battle that ends in a hat
//! claim, a disconnect that forfeits, and a solo league battle played for XP and a badge.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::connect;
use mumina_client_core::chicken::describe::describe;
use mumina_client_core::chicken::{
    BattleAction, BattleEvent, BattlePhase, BattleView, Career, Chicken, CoopRequest, Encounter,
    HATCH_SECS, LEVEL_SECS, Opponent, PATTERN_BYTES, RoamAction, RoamItemKind, TRAINERS,
    encode_cluck, xp_at_level,
};
use mumina_client_core::{ClientController, Coop, CoopView};
use mumina_crypto::{IdentityKeypair, format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig, ServerStore};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-coop-{tag}-{}", std::process::id()))
}

/// A controller with a fresh identity, and that identity's public key.
async fn controller(tag: &str, nickname: &str) -> (ClientController, [u8; 32]) {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let ctrl = ClientController::open_in_dir(&dir).expect("open controller");
    let mut settings = ctrl.settings().await;
    settings.nickname = nickname.to_string();
    ctrl.update_settings(settings).await.expect("settings");
    let pubkey = IdentityKeypair::load_or_create(&dir.join("identity.key"))
        .expect("identity")
        .public_key_bytes();
    (ctrl, pubkey)
}

async fn session_id(ctrl: &ClientController) -> u16 {
    ctrl.snapshot().await.session_id.expect("session id")
}

/// Wait (through `Coop::changed`) until `pred` holds for the view.
async fn wait(coop: &mut Coop, what: &str, mut pred: impl FnMut(&CoopView) -> bool) -> CoopView {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let view = coop.view();
        if pred(&view) {
            return (*view).clone();
        }
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, coop.changed()).await {
            Ok(true) => {}
            Ok(false) => {
                let view = coop.view();
                assert!(pred(&view), "stream closed waiting for {what}: {view:#?}");
                return (*view).clone();
            }
            Err(_) => panic!("timed out waiting for {what}: {view:#?}"),
        }
    }
}

fn hatched(pubkey: [u8; 32], name: &str, hats: Vec<u8>, learned_level: u8) -> Chicken {
    Chicken {
        pubkey,
        name: name.into(),
        online_secs: HATCH_SECS + 4 * LEVEL_SECS,
        color: 0xF2E8D5,
        hats,
        moves: vec![0, 1],
        learned_level,
        ..Chicken::default()
    }
}

/// How the view describes `event` of `battle`.
fn line(battle: &BattleView, event: BattleEvent) -> String {
    let [a, b] = &battle.fighters;
    describe(&event, [&a.chicken.name, &b.chicken.name])
}

/// Play the battle with each side's first move that has PP, until it leaves `Choose` or
/// `turns` turns have been played.
async fn play_turns(a: &mut Coop, b: &mut Coop, turns: u16) {
    for _ in 0..turns {
        let view = a.view();
        let Some(battle) = view.battle.as_ref() else {
            return;
        };
        if !matches!(battle.phase, BattlePhase::Choose { .. }) {
            return;
        }
        let turn = battle.turn;
        for coop in [&*a, &*b] {
            let view = coop.view();
            let battle = view.battle.as_ref().expect("both in the battle");
            let me = &battle.fighters[usize::from(battle.you)];
            let slot = me.pp.iter().position(|&pp| pp > 0).unwrap_or(0);
            assert!(coop.send(CoopRequest::Act(BattleAction::Move(slot as u8))));
        }
        wait(a, "the turn to resolve", |v| {
            v.battle
                .as_ref()
                .is_none_or(|b| b.turn != turn || !matches!(b.phase, BattlePhase::Choose { .. }))
        })
        .await;
    }
}

#[tokio::test]
async fn chickens_customize_cluck_learn_and_battle_over_loopback() {
    let password = "coop-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let (ann, ann_key) = controller("ann", "Ann").await;
    let (bo, bo_key) = controller("bo", "Bo").await;
    let (cy, _) = controller("cy", "Cy").await;
    // Ann and Bo are level 5 hens; Cy has never been here (an egg). Ann has offers pending.
    {
        let store = ServerStore::open(
            &cfg.data_dir,
            cfg.max_upload_bytes,
            cfg.max_media_storage_bytes,
        )
        .expect("store");
        let seeded = [
            hatched(ann_key, "Hen", vec![6, 1], 1),
            hatched(bo_key, "Pip", vec![4, 10], 5),
        ];
        for chicken in &seeded {
            store.save_chicken(chicken).await.expect("seed chicken");
        }
    }
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    for ctrl in [&ann, &bo, &cy] {
        connect(ctrl, port, password, &fingerprint).await;
    }
    let ann_sid = session_id(&ann).await;
    let bo_sid = session_id(&bo).await;

    // Hello -> Me, then everyone in everyone's player list.
    let mut a = ann.open_coop().await.expect("ann coop");
    let mut b = bo.open_coop().await.expect("bo coop");
    let mut c = cy.open_coop().await.expect("cy coop");
    assert_eq!(a.pubkey(), ann_key);
    let me = wait(&mut a, "Ann's chicken", |v| v.me.is_some())
        .await
        .me
        .unwrap();
    assert_eq!((me.name.as_str(), me.level()), ("Hen", Some(5)));
    let egg = wait(&mut c, "Cy's egg", |v| v.me.is_some())
        .await
        .me
        .unwrap();
    assert_eq!(egg.level(), None);
    assert!(egg.moves.is_empty());
    let view = wait(&mut a, "Bo and Cy in Ann's list", |v| v.players.len() == 2).await;
    assert!(view.players.iter().all(|p| p.chicken.pubkey != ann_key));
    let bo_entry = view
        .players
        .iter()
        .find(|p| p.session_id == bo_sid)
        .unwrap();
    assert_eq!(
        (bo_entry.nickname.as_str(), bo_entry.chicken.name.as_str()),
        ("Bo", "Pip")
    );
    wait(&mut b, "Bo's chicken and list", |v| {
        v.me.is_some() && v.players.len() == 2
    })
    .await;

    // Customize round-trips and shows up in Bo's list.
    assert!(a.send(CoopRequest::Customize {
        name: "Nugget".into(),
        color: 0xFF8800,
        pattern: vec![0x12; PATTERN_BYTES],
        hat: Some(6),
        breed: 1,
        egg_style: 2,
    }));
    let me = wait(&mut a, "customized Me", |v| {
        v.me.as_ref().is_some_and(|m| m.name == "Nugget")
    })
    .await
    .me
    .unwrap();
    assert_eq!(
        (me.color, me.hat, me.pattern.len()),
        (0xFF8800, Some(6), PATTERN_BYTES)
    );
    wait(&mut b, "Nugget in Bo's list", |v| {
        v.players.iter().any(|p| {
            p.session_id == ann_sid && p.chicken.name == "Nugget" && p.chicken.hat == Some(6)
        })
    })
    .await;

    // Refusals: a hat Ann doesn't own, a blank name, a bad pattern. A valid Learn after them
    // is the barrier: none of the refused changes may show up in the Me it brings.
    for bad in [
        (Some(19), "Nugget", vec![]),
        (None, "   ", vec![]),
        (None, "Nugget", vec![1, 2, 3]),
    ] {
        assert!(a.send(CoopRequest::Customize {
            name: bad.1.into(),
            color: 0xFF8800,
            pattern: bad.2,
            hat: bad.0,
            breed: 0,
            egg_style: 0,
        }));
    }
    let offer = mumina_client_core::chicken::learn::offer(&me).expect("level 2 offer");
    assert_eq!(offer.level, 2);
    let pick = (!offer.moves.is_empty()).then_some(0);
    assert!(a.send(CoopRequest::Learn {
        level: 2,
        pick,
        replace: None,
    }));
    let view = wait(&mut a, "the level 2 move", |v| {
        v.me.as_ref().is_some_and(|m| m.learned_level == 2)
    })
    .await;
    let me = view.me.unwrap();
    assert!(view.error.is_some(), "refusals must report an error");
    assert_eq!(
        (me.name.as_str(), me.hat, me.pattern.len()),
        ("Nugget", Some(6), PATTERN_BYTES)
    );
    if let Some(&learned) = offer.moves.first() {
        assert_eq!(me.moves, vec![0, 1, learned]);
    }

    // Clucks: Ann records one, Bo fetches it (once), nobody asks for a chicken without one.
    let cluck = encode_cluck(&[vec![0xF8u8; 20], vec![0xF8; 30]]);
    assert!(a.send(CoopRequest::SetCluck {
        data: cluck.clone()
    }));
    assert_eq!(a.cluck(ann_key).as_deref(), Some(&cluck[..]));
    wait(&mut a, "Ann's has_cluck", |v| {
        v.me.as_ref().is_some_and(|m| m.has_cluck)
    })
    .await;
    let fetch = b.clone();
    wait(&mut b, "Ann's cluck at Bo", |v| {
        v.players
            .iter()
            .any(|p| p.chicken.pubkey == ann_key && p.chicken.has_cluck)
            && fetch.cluck(ann_key).is_some_and(|d| *d == *cluck)
    })
    .await;
    assert_eq!(b.cluck(bo_key), None);

    // An egg can't battle.
    assert!(c.send(CoopRequest::Challenge {
        session_id: ann_sid
    }));
    wait(&mut c, "the egg's refusal", |v| v.error.is_some()).await;

    // Ann challenges Bo, Bo accepts, one turn is played, then Bo forfeits.
    assert!(a.send(CoopRequest::Challenge { session_id: bo_sid }));
    wait(&mut b, "Ann's challenge", |v| {
        v.challenges
            .iter()
            .any(|ch| ch.from == ann_sid && ch.to == bo_sid)
    })
    .await;
    assert!(b.send(CoopRequest::Answer {
        from: ann_sid,
        accept: true
    }));
    let battle = wait(&mut a, "the battle", |v| v.battle.is_some())
        .await
        .battle
        .unwrap();
    wait(&mut b, "Bo's battle", |v| v.battle.is_some()).await;
    let (ann_side, bo_side) = (battle.you, 1 - battle.you);
    assert_eq!(
        battle.fighters[usize::from(ann_side)].chicken.name,
        "Nugget"
    );
    assert_eq!(battle.fighters[usize::from(bo_side)].session_id, bo_sid);
    assert!(a.view().challenges.is_empty());
    wait(&mut c, "both busy in Cy's list", |v| {
        v.players.len() == 2 && v.players.iter().all(|p| p.busy)
    })
    .await;
    play_turns(&mut a, &mut b, 1).await;
    assert!(!a.view().battle_log.is_empty(), "turn one is described");
    assert!(b.send(CoopRequest::Act(BattleAction::Forfeit)));
    let view = wait(&mut a, "Ann's claim", |v| {
        v.battle
            .as_ref()
            .is_some_and(|b| matches!(b.phase, BattlePhase::Claim { .. }))
    })
    .await;
    assert!(
        view.battle_log
            .contains(&line(&battle, BattleEvent::Forfeited { side: bo_side }))
    );
    assert!(matches!(
        view.battle.unwrap().phase,
        BattlePhase::Claim { winner, .. } if winner == ann_side
    ));
    assert!(a.send(CoopRequest::Claim { hat: 4 }));
    let view = wait(&mut a, "the claimed hat", |v| {
        v.me.as_ref().is_some_and(|m| m.hats.len() == 3)
            && v.battle
                .as_ref()
                .is_some_and(|b| matches!(b.phase, BattlePhase::Over { .. }))
    })
    .await;
    let me = view.me.unwrap();
    assert!(me.hats.contains(&4) && me.wins == 1);
    assert!(view.battle_log.contains(&line(
        &battle,
        BattleEvent::HatClaimed {
            side: ann_side,
            hat: 4
        }
    )));
    let bo_me = wait(&mut b, "Bo's lost hat", |v| {
        v.me.as_ref()
            .is_some_and(|m| m.hats == [10] && m.losses == 1)
    })
    .await;
    assert!(bo_me.battle.is_some_and(
        |b| matches!(b.phase, BattlePhase::Over { winner: Some(w) } if w == ann_side)
    ));
    assert!(a.dismiss_battle());
    assert!(a.view().battle.is_none() && a.view().battle_log.is_empty());

    // A rematch that Bo walks out of: disconnecting forfeits, and Ann claims his last hat.
    assert!(b.send(CoopRequest::Challenge {
        session_id: ann_sid
    }));
    wait(&mut a, "Bo's challenge", |v| {
        v.challenges.iter().any(|ch| ch.from == bo_sid)
    })
    .await;
    assert!(a.send(CoopRequest::Answer {
        from: bo_sid,
        accept: true
    }));
    let rematch = wait(&mut a, "the rematch", |v| v.battle.is_some())
        .await
        .battle
        .unwrap();
    assert_ne!(rematch.battle_id, battle.battle_id);
    wait(&mut b, "Bo in the rematch", |v| v.battle.is_some()).await;
    bo.disconnect().await;
    let closed = wait(&mut b, "Bo's stream closing", |v| v.closed).await;
    assert!(closed.closed);
    assert!(!b.changed().await, "a closed coop reports no more changes");
    let ann_side = rematch.you;
    let view = wait(&mut a, "Ann's walkover", |v| {
        v.battle.as_ref().is_some_and(
            |b| matches!(b.phase, BattlePhase::Claim { winner, .. } if winner == ann_side),
        )
    })
    .await;
    let forfeit = line(&rematch, BattleEvent::Forfeited { side: 1 - ann_side });
    assert!(view.battle_log.contains(&forfeit), "{:?}", view.battle_log);
    assert!(a.send(CoopRequest::Claim { hat: 10 }));
    wait(&mut a, "Bo's last hat", |v| {
        v.me.as_ref()
            .is_some_and(|m| m.hats.len() == 4 && m.hats.contains(&10) && m.wins == 2)
    })
    .await;

    ann.disconnect().await;
    cy.disconnect().await;
    shutdown_tx.send(true).expect("shutdown");
    server_handle
        .await
        .expect("server task")
        .expect("server run");
    for tag in ["server", "ann", "bo", "cy"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}

#[tokio::test]
async fn roaming_chickens_sync_in_same_channel_end_to_end() {
    let password = "pw";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let dir = temp_dir("roam-server");
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let channel = {
        let store = ServerStore::open(
            &cfg.data_dir,
            cfg.max_upload_bytes,
            cfg.max_media_storage_bytes,
        )
        .expect("store");
        store
            .create_channel("Coop Roam".into(), "Testing roaming".into())
            .await
            .expect("channel")
    };
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let (ann, _) = controller("roam-ann", "Ann").await;
    let (bo, _) = controller("roam-bo", "Bo").await;
    connect(&ann, port, password, &fp).await;
    connect(&bo, port, password, &fp).await;
    ann.join_channel(Some(channel.id)).await.unwrap();
    bo.join_channel(Some(channel.id)).await.unwrap();
    let ann_sid = session_id(&ann).await;
    let bo_sid = session_id(&bo).await;

    let mut a = ann.open_coop().await.unwrap();
    let mut b = bo.open_coop().await.unwrap();
    assert!(a.send(CoopRequest::SetRoaming { enabled: true }));
    assert!(b.send(CoopRequest::SetRoaming { enabled: true }));

    wait(&mut a, "both chickens roaming for Ann", |v| {
        v.roam.chickens.iter().any(|c| c.session_id == ann_sid)
            && v.roam.chickens.iter().any(|c| c.session_id == bo_sid)
    })
    .await;
    wait(&mut b, "both chickens roaming for Bo", |v| {
        v.roam.chickens.iter().any(|c| c.session_id == ann_sid)
            && v.roam.chickens.iter().any(|c| c.session_id == bo_sid)
    })
    .await;

    assert!(a.send(CoopRequest::RoamAct(RoamAction::Place {
        kind: RoamItemKind::Seeds,
        x: 5000,
        y: 7000,
    })));
    let va = wait(&mut a, "seeds for Ann", |v| {
        v.roam
            .items
            .iter()
            .any(|it| it.kind == RoamItemKind::Seeds && it.x == 5000)
    })
    .await;
    let vb = wait(&mut b, "seeds for Bo", |v| {
        v.roam
            .items
            .iter()
            .any(|it| it.kind == RoamItemKind::Seeds && it.x == 5000)
    })
    .await;
    assert_eq!(va.roam.items[0].kind, vb.roam.items[0].kind);

    ann.disconnect().await;
    bo.disconnect().await;
    shutdown_tx.send(true).expect("shutdown");
    server_handle
        .await
        .expect("server task")
        .expect("server run");
    for tag in ["roam-server", "roam-ann", "roam-bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}

#[tokio::test]
async fn a_solo_league_battle_pays_xp_end_to_end() {
    let password = "solo-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let dir = temp_dir("solo-server");
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let (ann, ann_key) = controller("solo-ann", "Ann").await;
    let (bo, _) = controller("solo-bo", "Bo").await;
    // Far above the first trainer, and one XP short of level 61.
    let seeded_xp = xp_at_level(61) - 1;
    {
        let store = ServerStore::open(
            &cfg.data_dir,
            cfg.max_upload_bytes,
            cfg.max_media_storage_bytes,
        )
        .expect("store");
        let mut hen = hatched(ann_key, "Hen", vec![], 60);
        hen.career = Some(Career {
            xp: seeded_xp,
            ..Career::default()
        });
        store.save_chicken(&hen).await.expect("seed chicken");
    }
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });
    connect(&ann, port, password, &fp).await;
    connect(&bo, port, password, &fp).await;
    let ann_sid = session_id(&ann).await;
    let mut a = ann.open_coop().await.expect("ann coop");
    let mut b = bo.open_coop().await.expect("bo coop");
    let me = wait(&mut a, "Ann's chicken", |v| v.me.is_some())
        .await
        .me
        .unwrap();
    assert_eq!(me.level(), Some(60));

    // The second trainer is locked; the first one fights.
    let league = |trainer| CoopRequest::Fight(Encounter::League { trainer });
    assert!(a.send(league(1)));
    let view = wait(&mut a, "the locked trainer's refusal", |v| {
        v.error.is_some()
    })
    .await;
    assert!(view.battle.is_none());
    assert!(a.send(league(0)));
    let battle = wait(&mut a, "the league battle", |v| v.battle.is_some())
        .await
        .battle
        .unwrap();
    assert_eq!(
        (battle.you, battle.opponent, battle.reward),
        (0, Opponent::League { trainer: 0 }, None)
    );
    let foe = &battle.fighters[1];
    assert_eq!(
        (foe.session_id, foe.nickname.as_str()),
        (0, TRAINERS[0].name)
    );
    wait(&mut b, "Ann busy in Bo's list", |v| {
        v.players.len() == 1 && v.players[0].session_id == ann_sid && v.players[0].busy
    })
    .await;

    // Each move resolves a turn without anyone else acting.
    let over = |b: &BattleView| matches!(b.phase, BattlePhase::Over { .. });
    let mut battle = battle;
    while !over(&battle) {
        let slot = battle.fighters[0].pp.iter().position(|&pp| pp > 0);
        let slot = slot.unwrap_or(0) as u8;
        assert!(a.send(CoopRequest::Act(BattleAction::Move(slot))));
        let turn = battle.turn;
        battle = wait(&mut a, "the turn to resolve", |v| {
            v.battle.as_ref().is_some_and(|b| b.turn > turn || over(b))
        })
        .await
        .battle
        .unwrap();
    }
    assert_eq!(battle.phase, BattlePhase::Over { winner: Some(0) });
    let reward = battle.reward.expect("a reward with the deciding view");
    assert!(reward.xp > 0 && reward.daily_xp > 0);
    assert_eq!((reward.xp_before, reward.badge), (seeded_xp, Some(0)));
    let view = wait(&mut a, "the new XP", |v| {
        v.me.as_ref()
            .and_then(|m| m.career)
            .is_some_and(|c| c.xp == seeded_xp + reward.xp)
    })
    .await;
    assert!(
        view.battle_log
            .contains(&line(&battle, BattleEvent::Fainted { side: 1 }))
    );
    let me = view.me.unwrap();
    let career = me.career.unwrap();
    assert!(me.level() > Some(60));
    assert_eq!((career.solo_wins, career.badges, me.wins), (1, 1, 0));
    assert_eq!(me.hats, reward.hat.into_iter().collect::<Vec<_>>());
    wait(&mut b, "Ann's level and badge at Bo", |v| {
        v.players.len() == 1
            && !v.players[0].busy
            && v.players[0].chicken.level() == me.level()
            && v.players[0].chicken.career.is_some_and(|c| c.badges == 1)
    })
    .await;
    assert!(a.dismiss_battle());

    ann.disconnect().await;
    bo.disconnect().await;
    shutdown_tx.send(true).expect("shutdown");
    server_handle
        .await
        .expect("server task")
        .expect("server run");
    for tag in ["solo-server", "solo-ann", "solo-bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}
