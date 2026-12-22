//! Careers: old chickens keep their level, eggs hatch by `EGG_SECS`, time trickles XP.
use mumina_chicken::career::SECS_PER_XP;
use mumina_chicken::learn::{STARTERS, offer};
use mumina_protocol::coop::{
    Career, CoopEvent, CoopRequest, EGG_SECS, HATCH_SECS, LEVEL_SECS, xp_at_level, xp_to_next,
};

use super::super::Coop;
use super::super::neglect::new_egg;
use super::{A, B, Rig, drain, errors, hatched, me};

fn broadcasts(events: &[CoopEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, CoopEvent::Players(_)))
        .count()
}

#[tokio::test]
async fn rows_from_before_careers_keep_their_level() {
    let mut rig = Rig::new("migrate", &[]).await;
    let mut old = hatched(A, 7, vec![2, 5]);
    old.online_secs += LEVEL_SECS / 2;
    old.learned_level = 6;
    (old.hat, old.wins, old.losses) = (Some(5), 4, 2);
    rig.store.save_chicken_without_career(&old).await;
    assert_eq!(rig.stored(A).await, old, "the row really has no career");
    // An egg that was an hour into the old three is past the new ten minutes.
    let mut egg = new_egg(B);
    egg.online_secs = 3600;
    egg.career = None;
    rig.store.save_chicken_without_career(&egg).await;

    let (_, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    let mine = me(&drain(&mut ra)).cloned().unwrap();
    let xp = xp_at_level(7) + xp_to_next(7) / 2;
    assert_eq!(mine.level(), Some(7));
    assert_eq!(
        mine.career.unwrap().xp,
        xp,
        "half a level stays half a level"
    );
    old.career = mine.career;
    assert_eq!(mine, old, "nothing else changed");
    assert_eq!(
        offer(&mine).unwrap().level,
        7,
        "the open offer is still open"
    );
    assert_eq!(rig.stored(A).await, mine, "saved right away");
    let hatchling = me(&drain(&mut rb)).cloned().unwrap();
    assert_eq!((hatchling.level(), hatchling.learned_level), (Some(1), 1));
    assert_eq!(hatchling.moves, STARTERS.to_vec());
    assert_eq!(rig.stored(B).await, hatchling);

    // The next run finds the career and leaves it alone.
    rig.coop = Coop::new(rig.store.clone());
    let (_, mut ra) = rig.join(1, A).await;
    assert_eq!(me(&drain(&mut ra)), Some(&mine));
    rig.done().await;
}

#[tokio::test]
async fn new_eggs_have_a_career_and_hatch_on_the_second() {
    let rig = Rig::new("new-egg", &[]).await;
    let (_, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    assert_eq!(me(&drain(&mut ra)), Some(&new_egg(A)));
    assert_eq!(rig.stored(A).await.career, Some(Career::default()));
    // B's egg is older; its hatching must not wait for the minute's credit.
    rig.hub().await.chickens.get_mut(&B).unwrap().online_secs = 30;
    let hatches = (EGG_SECS - 30) as f64;
    rig.hub().await.last_credit = rig.at(hatches - 5.0);
    rig.hub().await.tick(rig.at(hatches - 1.0)).await;
    drain(&mut rb);
    rig.hub().await.tick(rig.at(hatches)).await;
    let chick = me(&drain(&mut rb)).cloned().unwrap();
    assert_eq!((chick.level(), chick.online_secs), (Some(1), EGG_SECS));
    assert_eq!(chick.career.unwrap().xp, 0);
    assert!(broadcasts(&drain(&mut ra)) > 0);
    assert_eq!(rig.stored(B).await, chick);
    rig.done().await;
}

#[tokio::test]
async fn passive_xp_reaches_the_owner_without_broadcasts() {
    let mut a = hatched(A, 4, vec![]);
    a.online_secs = HATCH_SECS;
    a.career = Some(Career {
        xp: xp_at_level(5) - 2,
        ..Career::default()
    });
    let rig = Rig::new("passive", &[a]).await;
    let (_, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    drain(&mut ra);
    drain(&mut rb);
    let step = SECS_PER_XP as f64;
    rig.hub().await.credit(rig.at(step)).await;
    let mine = me(&drain(&mut ra)).cloned().unwrap();
    assert_eq!(mine.career.unwrap().xp, xp_at_level(5) - 1);
    assert_eq!(broadcasts(&drain(&mut rb)), 0);
    // The point that completes a level is news to everyone.
    rig.hub().await.credit(rig.at(2.0 * step)).await;
    assert_eq!(me(&drain(&mut ra)).unwrap().level(), Some(5));
    assert!(
        drain(&mut rb)
            .iter()
            .any(|e| matches!(e, CoopEvent::Players(p) if p[0].chicken.level() == Some(5)))
    );
    rig.done().await;
}

#[tokio::test]
async fn several_levels_at_once_queue_their_offers() {
    let mut a = hatched(A, 1, vec![]);
    a.career = Some(Career::default());
    let rig = Rig::new("levels", &[a]).await;
    let (token, mut ra) = rig.join(1, A).await;
    rig.hub().await.chickens.get_mut(&A).unwrap().career = Some(Career {
        xp: xp_at_level(4),
        ..Career::default()
    });
    drain(&mut ra);
    for level in 2..=4 {
        let learn = CoopRequest::Learn {
            level,
            pick: None,
            replace: None,
        };
        rig.send(1, token, learn, rig.t0).await;
        let got = drain(&mut ra);
        assert_eq!(errors(&got), 0);
        assert_eq!(me(&got).unwrap().learned_level, level);
    }
    assert_eq!(offer(&rig.stored(A).await), None);
    rig.done().await;
}
