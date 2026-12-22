use super::*;
use BattleEvent as E;
use mumina_client_core::chicken::{BattlePhase, Chicken, Opponent};

fn at(hp: u16) -> Standing {
    Standing {
        hp,
        max_hp: 50,
        ..Standing::default()
    }
}

fn hit(side: u8, amount: u16) -> BattleEvent {
    E::Damage {
        side,
        amount,
        effectiveness: 4,
        critical: false,
    }
}

fn view(battle_id: u32, hp: [u16; 2], log: Vec<BattleEvent>) -> BattleView {
    let fighter = |hp| Fighter {
        session_id: 1,
        nickname: "A".into(),
        chicken: Chicken::default(),
        level: 5,
        hp,
        max_hp: 50,
        status: Status::None,
        stages: [0; 7],
        pp: vec![],
    };
    BattleView {
        battle_id,
        you: 0,
        turn: 1,
        fighters: hp.map(fighter),
        phase: BattlePhase::Over { winner: None },
        log,
        opponent: Opponent::Wild,
        reward: None,
    }
}

#[test]
fn hp_and_status_run_step_by_step() {
    let mut end = [at(41), at(26)];
    end[1].status = Status::Burn;
    end[1].stages[0] = -1;
    let steps = plan(
        &[
            E::Used { side: 0, mv: 0 },
            hit(1, 20),
            E::Afflicted {
                side: 1,
                status: Status::Burn,
            },
            E::StatChange {
                side: 1,
                stat: Stat::Attack,
                delta: -1,
            },
            E::Used { side: 1, mv: 0 },
            hit(0, 9),
            E::Hurt {
                side: 1,
                status: Status::Burn,
                amount: 4,
            },
        ],
        [at(50), at(50)],
        end,
    );
    let hp: Vec<_> = steps.iter().map(|s| s.sides.map(|x| x.hp)).collect();
    assert_eq!(
        hp,
        [
            [50, 50],
            [50, 30],
            [50, 30],
            [50, 30],
            [50, 30],
            [41, 30],
            [41, 26]
        ]
    );
    assert_eq!(steps[0].lunge, Some(0));
    assert_eq!((steps[1].hit, steps[4].lunge), (Some(1), Some(1)));
    assert_eq!(steps[1].float.as_ref().unwrap().text, "−20");
    assert_eq!(steps[1].sides[1].status, Status::None);
    assert_eq!(steps[2].sides[1].status, Status::Burn);
    assert_eq!(steps[3].float.as_ref().unwrap().text, "Atk −1");
    assert_eq!(steps[3].sides[1].stages[0], -1);
    assert!(steps.iter().all(|s| (260..=700).contains(&s.ms)));
}

#[test]
fn hits_heals_and_misses_have_their_tone() {
    let dmg = |effectiveness, critical| E::Damage {
        side: 1,
        amount: 3,
        effectiveness,
        critical,
    };
    let events = [
        dmg(4, false),
        dmg(8, false),
        dmg(2, false),
        dmg(8, true),
        dmg(0, false),
        E::Healed {
            side: 0,
            amount: 90,
        },
        E::Missed { side: 0 },
    ];
    let steps = plan(&events, [at(40), at(50)], [at(50), at(38)]);
    let floats: Vec<_> = steps.iter().filter_map(|s| s.float.clone()).collect();
    let tones: Vec<_> = floats.iter().map(|f| f.tone).collect();
    assert_eq!(
        tones,
        [
            Tone::Hit,
            Tone::Super,
            Tone::Weak,
            Tone::Crit,
            Tone::Note,
            Tone::Heal,
            Tone::Note
        ]
    );
    assert_eq!(steps[4].hit, None, "an immune target doesn't flinch");
    assert_eq!(steps[5].sides[0].hp, 50, "heals stop at full HP");
    // The attacker missed: the note floats over its target.
    assert_eq!((floats[6].side, floats[6].text.as_str()), (1, "Miss"));
}

#[test]
fn the_last_step_is_the_servers_view() {
    // An unseen turn before this one: the events don't add up from what was shown.
    let steps = plan(
        &[hit(1, 200), E::Fainted { side: 1 }],
        [at(50), at(50)],
        [at(12), at(0)],
    );
    assert_eq!(steps[0].sides[1].hp, 0);
    assert_eq!(steps[1].sides, [at(12), at(0)]);
    assert_eq!((steps[0].down, steps[1].down), ([false; 2], [false, true]));
    assert!(plan(&[], [at(1), at(1)], [at(2), at(2)]).is_empty());
    // Out-of-range sides don't panic.
    let odd = [E::Fainted { side: 9 }, E::Missed { side: 7 }, hit(5, 1)];
    assert_eq!(plan(&odd, [at(5), at(5)], [at(5), at(4)]).len(), 3);
}

#[test]
fn long_turns_are_squeezed() {
    let events: Vec<_> = (0..24)
        .map(|i| {
            if i % 2 == 0 {
                E::Used { side: 0, mv: 0 }
            } else {
                hit(1, 1)
            }
        })
        .collect();
    let steps = plan(&events, [at(50), at(50)], [at(50), at(38)]);
    let total: u32 = steps.iter().map(|s| s.ms).sum();
    assert!(total <= TURN_MS, "{total}");
    assert!(steps.iter().all(|s| s.ms >= MIN_MS));
}

#[test]
fn turns_play_once_and_end_at_the_newest_view() {
    let mut p = Playback::default();
    assert_eq!(p.take(&view(1, [50, 50], vec![]), 0, true), Take::Settle);
    let turn = view(1, [50, 30], vec![E::Used { side: 0, mv: 0 }, hit(1, 20)]);
    assert_eq!(p.take(&turn, 2, true), Take::Play { events: 2 });
    assert_eq!(p.next().unwrap().sides[1].hp, 50);
    // The same view again (my record changed) or a pick without a log: keep playing.
    assert_eq!(p.take(&turn, 2, true), Take::Keep);
    assert_eq!(p.take(&view(1, [50, 30], vec![]), 2, true), Take::Keep);
    assert_eq!(p.next().unwrap().sides[1].hp, 30);
    assert!(p.playing());
    assert_eq!(p.next(), None);
    assert!(!p.playing());
    assert_eq!(p.take(&turn, 2, true), Take::Settle, "played already");
}

#[test]
fn a_newer_turn_replaces_the_one_playing() {
    let mut p = Playback::default();
    p.take(&view(1, [50, 50], vec![]), 0, true);
    p.take(&view(1, [50, 30], vec![hit(1, 20)]), 1, true);
    let next = view(1, [40, 30], vec![hit(0, 10)]);
    assert_eq!(p.take(&next, 2, true), Take::Play { events: 1 });
    let step = p.next().unwrap();
    assert_eq!(step.sides.map(|s| s.hp), [40, 30], "from the newer view");
    assert_eq!(p.next(), None);
}

#[test]
fn skipped_views_closed_pages_and_new_battles_settle() {
    let mut p = Playback::default();
    p.take(&view(1, [50, 50], vec![]), 0, true);
    // Three lines arrived but only the last view's two events are known.
    let turn = view(1, [40, 30], vec![E::Used { side: 1, mv: 0 }, hit(0, 10)]);
    assert_eq!(p.take(&turn, 3, true), Take::Play { events: 2 });
    // The page closed.
    assert_eq!(p.take(&turn, 3, false), Take::Settle);
    assert!(!p.playing());
    // A line came in with a view that was replaced before it was seen.
    assert_eq!(p.take(&view(1, [40, 30], vec![]), 4, true), Take::Settle);
    // Another battle starts while a turn plays.
    p.take(&view(1, [30, 30], vec![hit(0, 10)]), 5, true);
    assert!(p.playing());
    assert_eq!(p.take(&view(2, [50, 50], vec![]), 0, true), Take::Settle);
    assert_eq!((p.playing(), p.battle()), (false, Some(2)));
    // Opened in the middle of a battle: no replay.
    let mut p = Playback::default();
    assert_eq!(p.take(&turn, 6, true), Take::Settle);
}
