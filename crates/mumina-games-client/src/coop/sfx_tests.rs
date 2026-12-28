use mumina_audio::{SoundClip, SoundCue};
use mumina_client_core::{ClientSettings, Cues, SoundPref, install_cue_synth};

use super::{
    ChickenSfx as S, battle_event_sfx, battle_result_sfx, element_sfx, part, rendered, sequence,
    sounds_for, synth_cue,
};
use crate::coop::view::CoopView;
use mumina_chicken::wire::{
    BattleEvent, BattlePhase, BattleReward, BattleView, Challenge, Chicken, CoopEvent, CoopPlayer,
    Fighter, HATCH_SECS, LEVEL_SECS, MoveId, Obituary, Opponent, RoamChicken, RoamEmote, RoamPose,
    RoamSnapshot, Stat, Status, xp_to_next,
};
use mumina_chicken::{ELEMENTS, move_info};

/// Move 0 (Peck, Flying) and move 1 (Growl, Normal status move).
const PECK: MoveId = 0;
const GROWL: MoveId = 1;

fn chicken(key: u8, online_secs: u64) -> Chicken {
    Chicken {
        pubkey: [key; 32],
        name: format!("hen{key}"),
        online_secs,
        ..Chicken::default()
    }
}

fn fighter(session_id: u16) -> Fighter {
    Fighter {
        session_id,
        nickname: format!("player{session_id}"),
        chicken: chicken(session_id as u8, HATCH_SECS),
        level: 5,
        hp: 100,
        max_hp: 100,
        status: Status::None,
        stages: [0; 7],
        pp: vec![35, 40],
    }
}

fn battle_view(battle_id: u32, phase: BattlePhase, log: Vec<BattleEvent>) -> BattleView {
    BattleView {
        battle_id,
        you: 0,
        turn: 1,
        fighters: [fighter(1), fighter(2)],
        phase,
        log,
        opponent: Opponent::Player,
        reward: None,
    }
}

const CHOOSE: BattlePhase = BattlePhase::Choose {
    deadline_ms: 45_000,
    chosen: [false; 2],
};

fn in_battle(battle_id: u32) -> CoopView {
    CoopView {
        battle: Some(battle_view(battle_id, CHOOSE, Vec::new())),
        ..CoopView::default()
    }
}

fn battle_sounds(old: &CoopView, view: BattleView) -> Vec<S> {
    sounds_for(old, &CoopEvent::Battle(Box::new(view)))
}

fn damage(side: u8, amount: u16, effectiveness: u8, critical: bool) -> BattleEvent {
    BattleEvent::Damage {
        side,
        amount,
        effectiveness,
        critical,
    }
}

#[test]
fn battle_events_have_their_own_sounds() {
    assert_eq!(move_info(PECK).element, mumina_chicken::Element::Flying);
    let stat = |delta| BattleEvent::StatChange {
        side: 1,
        stat: Stat::Attack,
        delta,
    };
    let cases = [
        (BattleEvent::Used { side: 0, mv: PECK }, Some(S::TypeFlying)),
        (
            BattleEvent::Used { side: 1, mv: GROWL },
            Some(S::TypeNormal),
        ),
        (damage(1, 10, 4, true), Some(S::CriticalHit)),
        (damage(1, 10, 8, false), Some(S::SuperEffective)),
        (damage(1, 10, 2, false), Some(S::NotVeryEffective)),
        (damage(1, 50, 4, false), Some(S::BigHit)),
        (damage(1, 5, 4, false), Some(S::Peck)),
        (BattleEvent::Missed { side: 0 }, Some(S::Miss)),
        (BattleEvent::Protected { side: 1 }, Some(S::Protect)),
        (BattleEvent::Healed { side: 0, amount: 9 }, Some(S::Heal)),
        (stat(1), Some(S::StatUp)),
        (stat(-1), Some(S::StatDown)),
        (stat(0), None),
        (BattleEvent::Fainted { side: 1 }, Some(S::Faint)),
    ];
    let view = battle_view(1, CHOOSE, Vec::new());
    for (event, want) in cases {
        assert_eq!(battle_event_sfx(&view, &event), want, "{event:?}");
    }
}

#[test]
fn battles_open_with_a_crow_and_never_spoil_the_turn() {
    let crow = battle_sounds(&CoopView::default(), battle_view(3, CHOOSE, Vec::new()));
    assert_eq!(crow, vec![S::Crow]);
    // The deciding view arrives before the UI has played its turn.
    let ko = vec![
        BattleEvent::Used { side: 0, mv: PECK },
        BattleEvent::Fainted { side: 1 },
    ];
    let won = battle_view(3, BattlePhase::Over { winner: Some(0) }, ko);
    assert!(battle_sounds(&in_battle(3), won).is_empty());
    // So does the level it won me.
    let old = CoopView {
        me: Some(chicken(1, HATCH_SECS)),
        ..in_battle(3)
    };
    let me = CoopEvent::Me(chicken(1, HATCH_SECS + LEVEL_SECS));
    assert!(sounds_for(&old, &me).is_empty());
}

#[test]
fn results_sound_by_outcome_and_level_up() {
    let over = |winner| battle_view(3, BattlePhase::Over { winner }, Vec::new());
    assert!(battle_result_sfx(&battle_view(3, CHOOSE, Vec::new())).is_empty());
    assert_eq!(battle_result_sfx(&over(Some(1))), vec![S::Defeat]);
    assert_eq!(battle_result_sfx(&over(None)), vec![S::Squawk]);
    let mut won = over(Some(0));
    won.reward = Some(BattleReward {
        xp: xp_to_next(1) - 1,
        ..BattleReward::default()
    });
    assert_eq!(battle_result_sfx(&won), vec![S::Victory]);
    won.reward = won.reward.map(|r| BattleReward { xp: r.xp + 1, ..r });
    assert_eq!(battle_result_sfx(&won), vec![S::Victory, S::LevelUp]);
}

#[test]
fn my_chicken_hatching_and_levelling_up_are_heard() {
    let egg = CoopView {
        me: Some(chicken(1, HATCH_SECS - 1)),
        ..CoopView::default()
    };
    let hatched = CoopEvent::Me(chicken(1, HATCH_SECS));
    assert_eq!(sounds_for(&egg, &hatched), vec![S::Hatch]);

    let level1 = CoopView {
        me: Some(chicken(1, HATCH_SECS)),
        ..CoopView::default()
    };
    let level2 = CoopEvent::Me(chicken(1, HATCH_SECS + LEVEL_SECS));
    assert_eq!(sounds_for(&level1, &level2), vec![S::LevelUp]);

    // The first `Me` and plain refreshes are silent.
    assert!(sounds_for(&CoopView::default(), &level2).is_empty());
    assert!(sounds_for(&level1, &CoopEvent::Me(chicken(1, HATCH_SECS + 5))).is_empty());
}

#[test]
fn incoming_challenges_hats_and_obituaries_have_sounds() {
    let view = CoopView {
        players: vec![CoopPlayer {
            session_id: 9,
            nickname: "rival".into(),
            chicken: chicken(9, HATCH_SECS),
            busy: false,
        }],
        ..CoopView::default()
    };
    let incoming = CoopEvent::Challenges(vec![Challenge {
        from: 9,
        to: 1,
        expires_in_ms: 30_000,
    }]);
    assert_eq!(sounds_for(&view, &incoming), vec![S::Challenge]);
    // My own outgoing challenge is silent.
    let outgoing = CoopEvent::Challenges(vec![Challenge {
        from: 1,
        to: 9,
        expires_in_ms: 30_000,
    }]);
    assert!(sounds_for(&view, &outgoing).is_empty());

    assert_eq!(
        sounds_for(&view, &CoopEvent::HatFound { hat: 3 }),
        vec![S::HatFound]
    );
    let obituary = CoopEvent::Obituary(Obituary {
        name: "Nugget".into(),
        level: Some(4),
        wins: 2,
        losses: 1,
        days_away: 15,
    });
    assert_eq!(sounds_for(&view, &obituary), vec![S::Dirge]);
}

#[test]
fn roaming_chickens_are_silent() {
    let roam = |emote| {
        CoopEvent::Roam(RoamSnapshot {
            tick: 1,
            chickens: vec![RoamChicken {
                session_id: 4,
                x: 10,
                y: 10,
                facing_left: false,
                pose: RoamPose::Hop,
                emote,
            }],
            items: Vec::new(),
        })
    };
    for emote in [RoamEmote::Heart, RoamEmote::Exclaim, RoamEmote::Zzz] {
        assert!(sounds_for(&CoopView::default(), &roam(emote)).is_empty());
    }
}

#[test]
fn every_element_has_its_own_sound() {
    let mut sounds: Vec<S> = ELEMENTS.iter().map(|&e| element_sfx(e)).collect();
    sounds.sort();
    sounds.dedup();
    assert_eq!(sounds.len(), ELEMENTS.len());
}

#[test]
fn sequences_stagger_sounds_and_never_clip() {
    let peck = || (rendered(S::Peck), 1.0);
    let one = sequence(&[peck()]);
    let three = sequence(&[peck(), peck(), peck()]);
    assert!(
        three.len() > one.len() * 2,
        "sounds should not all start together"
    );
    assert!(three.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(sequence(&[]).is_empty());
}

#[test]
fn big_moments_follow_their_cue_settings() {
    let off = SoundPref {
        enabled: false,
        ..SoundPref::default()
    };
    let quiet = SoundPref {
        volume_pct: 50,
        ..SoundPref::default()
    };
    let mut settings = ClientSettings::default();
    settings.set_sound_pref(SoundCue::ChickenVictory, off);
    settings.set_sound_pref(SoundCue::ChickenDefeat, quiet);
    let dir = std::env::temp_dir().join(format!("mumina-coop-sfx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cues = Cues::standalone(&settings, Some(dir.clone()));
    assert!(part(&cues, S::Victory).is_none());
    assert_eq!(part(&cues, S::Defeat).unwrap().1, 0.5);
    assert_eq!(part(&cues, S::Peck).unwrap().1, 1.0);

    let tone: Vec<f32> = (0..9_600).map(|i| (i as f32 * 0.05).sin()).collect();
    let clip = SoundClip::from_mono(&tone).unwrap();
    // The user's own sound replaces the synthesised one.
    let file = format!("{}.opus", SoundCue::ChickenDefeat.file_stem());
    std::fs::write(dir.join(file), clip.encode().unwrap()).unwrap();
    let (pcm, level) = part(&cues, S::Defeat).unwrap();
    assert_eq!((pcm.len(), level), (clip.pcm().len() / 2, 0.5));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_chicken_cue_has_its_synthesised_sound() {
    install_cue_synth(synth_cue);
    let cues = Cues::standalone(&ClientSettings::default(), None);
    for (cue, sfx) in [
        (SoundCue::ChickenChallenge, S::Challenge),
        (SoundCue::ChickenBattleStart, S::Crow),
        (SoundCue::ChickenVictory, S::Victory),
        (SoundCue::ChickenDefeat, S::Defeat),
        (SoundCue::ChickenLevelUp, S::LevelUp),
        (SoundCue::ChickenHatch, S::Hatch),
        (SoundCue::ChickenHat, S::HatFound),
        (SoundCue::ChickenDied, S::Dirge),
    ] {
        assert_eq!(synth_cue(cue), sfx.synthesize(0), "{cue:?}");
        let pcm = cues.sound(cue).pcm;
        let frames = pcm.len() / 2;
        assert!((7_200..=192_000).contains(&frames), "{cue:?}: {frames}");
        let peak = pcm.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.15 && peak <= 0.4501, "{cue:?} peak {peak}");
        let energy: f32 = pcm.iter().map(|s| s * s).sum();
        assert!(energy > 0.5, "{cue:?} is too quiet");
        let ends = [pcm[0], pcm[1], pcm[pcm.len() - 2], pcm[pcm.len() - 1]];
        assert!(ends.iter().all(|s| s.abs() < 0.01), "{cue:?} clicks");
    }
    assert!(synth_cue(SoundCue::UiClick).is_empty());
}
