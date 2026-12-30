//! The chicken battle screen rendered headless (no display server): a league fight, a turn
//! playing step by step, the hat claim and the result with its level-up, in desktop, small and
//! touch sizes, with the mouse and the keyboard.
//!
//! The view mapping and the playback are private to the desktop crate and only need the Slint
//! bindings and `mumina-chicken`, so they are compiled in here and drive the real screen.
#![allow(dead_code)] // The app uses more of these modules than this test does.

#[path = "../../../src/coop/art.rs"]
mod art;
#[path = "../../../src/coop/battle_art.rs"]
mod battle_art;
#[path = "../../../src/coop/battle_playback.rs"]
mod battle_playback;
#[path = "../../../src/coop/battle_view.rs"]
mod battle_view;
#[path = "../../../src/coop/text.rs"]
mod text;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use art::Art;
use battle_art::Place;
use battle_playback::{Playback, Standing, Take};
use mumina_chicken::{
    BattleEvent, BattlePhase, BattleReward, BattleView, Chicken, EGG_SECS, Fighter, MOVES,
    Opponent, Stat, Status, element_of, league_foe, move_info,
};
use mumina_games_ui::{CoopHat, CoopState, CoopWindow, Theme};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, SharedString, VecModel};

use crate::harness::{key, save};

/// A window without a display and a clock the test moves by hand.
struct Clocked {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
}

impl Platform for Clocked {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.now.get()
    }
}

struct Screen {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
    size: &'static str,
}

impl Screen {
    fn wait(&self, ms: u64) {
        // In small steps, as frames would.
        for _ in 0..ms.div_ceil(20) {
            self.now
                .set(self.now.get() + Duration::from_millis(20.min(ms)));
            platform::update_timers_and_animations();
        }
    }

    fn shot(&self, name: &str) {
        platform::update_timers_and_animations();
        let frame = self.window.take_snapshot().unwrap();
        if let Some(dir) = std::env::var_os("MUMINA_COOP_SHOTS") {
            let file = format!("battle-{}-{name}", self.size);
            save(std::path::Path::new(&dir), &file, &frame);
        }
    }

    fn click(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        self.window
            .dispatch_event(WindowEvent::PointerMoved { position });
        self.window
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        self.window
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        self.window.dispatch_event(WindowEvent::PointerExited);
        platform::update_timers_and_animations();
    }

    fn key(&self, text: impl Into<SharedString>) {
        key(&self.window, text);
        platform::update_timers_and_animations();
    }
}

fn move_id(name: &str) -> u8 {
    MOVES.iter().position(|m| m.name == name).unwrap() as u8
}

fn nugget() -> Chicken {
    Chicken {
        name: "Nugget".into(),
        color: 0xD8352A,
        online_secs: EGG_SECS,
        hat: Some(6),
        hats: vec![6],
        moves: ["Cinder Peck", "Growl", "Puddle Splash", "Peck"]
            .map(move_id)
            .to_vec(),
        has_cluck: true,
        ..Chicken::default()
    }
}

fn fighter(session_id: u16, nickname: &str, chicken: Chicken, level: u8, hp: u16) -> Fighter {
    Fighter {
        session_id,
        nickname: nickname.into(),
        level,
        hp,
        max_hp: 64,
        status: Status::None,
        stages: [0; 7],
        pp: chicken
            .moves
            .iter()
            .enumerate()
            .map(|(i, &m)| if i == 3 { 0 } else { move_info(m).pp })
            .collect(),
        chicken,
    }
}

const CHOOSE: BattlePhase = BattlePhase::Choose {
    deadline_ms: 40_000,
    chosen: [false; 2],
};

fn battle(opponent: Opponent, hp: [u16; 2]) -> BattleView {
    let foe = match opponent {
        Opponent::League { trainer } => {
            let foe = league_foe(trainer).unwrap();
            fighter(0, foe.owner, foe.chicken, foe.level, hp[1])
        }
        _ => {
            let wild = Chicken {
                name: "Henrietta".into(),
                // Grass: Fire hits it hard, Water doesn't.
                color: 0x4FA83D,
                breed: 4,
                hats: vec![18, 0, 6],
                moves: vec![0, 1],
                ..Chicken::default()
            };
            let nickname = match opponent {
                Opponent::Wild => "Wild chicken",
                _ => "Alice of the Long Nickname",
            };
            fighter(7, nickname, wild, 12, hp[1])
        }
    };
    BattleView {
        battle_id: 1,
        you: 0,
        turn: 0,
        fighters: [fighter(1, "Me", nugget(), 12, hp[0]), foe],
        phase: CHOOSE,
        log: vec![],
        opponent,
        reward: None,
    }
}

/// Show a settled view as `coop/battle.rs` does.
fn settle(coop: &CoopState<'_>, art: &mut Art, b: &BattleView) {
    coop.set_battle_playing(false);
    let sides = b.fighters.each_ref().map(Standing::of);
    battle_view::fighters(coop, art, b, &sides, battle_view::fallen(b));
    coop.set_battle_turn(battle_view::turn(b).into());
    let moves = battle_view::moves(&b.fighters[0], &b.fighters[1]);
    coop.set_battle_moves(ModelRc::new(VecModel::from(moves)));
    coop.set_chosen(false);
    coop.set_battle_timer("0:40".into());
    coop.set_battle_timer_fraction(0.66);
    let phase = match b.phase {
        BattlePhase::Choose { .. } => 0,
        BattlePhase::Claim { .. } => {
            coop.set_claim_mine(true);
            1
        }
        BattlePhase::Over { winner } => {
            let (title, kind, detail) = battle_view::result(b, winner);
            coop.set_result_title(title.into());
            coop.set_result_kind(kind);
            coop.set_result_detail(detail.into());
            coop.set_battle_timer("".into());
            coop.set_reward(battle_view::reward(art, b.reward.as_ref()));
            2
        }
    };
    coop.set_battle_phase(phase);
}

/// Start showing `b`, with its scene and introduction.
fn open(coop: &CoopState<'_>, art: &mut Art, b: &BattleView) -> Rc<VecModel<SharedString>> {
    let tint = element_of(b.fighters[1].chicken.color).color();
    let place = match b.opponent {
        Opponent::League { .. } => Place::Arena,
        _ => Place::Meadow,
    };
    // A fresh overlay.
    coop.set_battle_phase(-1);
    platform::update_timers_and_animations();
    coop.set_battle_scene(battle_art::scene(place, tint));
    coop.set_battle_pad(battle_art::pad(place, tint));
    coop.set_battle_kind(battle_view::kind(b));
    coop.set_battle_trainer(0);
    coop.set_battle_title(battle_view::trainer(b).map_or("", |t| t.title).into());
    coop.set_forfeit_text(battle_view::forfeit_text(b, true).into());
    let log = Rc::new(VecModel::from(vec![battle_view::intro(b).into()]));
    coop.set_battle_log(ModelRc::from(Rc::clone(&log)));
    settle(coop, art, b);
    log
}

/// A turn with something of everything; Nugget wins it.
fn turn() -> Vec<BattleEvent> {
    use BattleEvent as E;
    let hit = |side, amount, effectiveness, critical| E::Damage {
        side,
        amount,
        effectiveness,
        critical,
    };
    let mv = move_id("Cinder Peck");
    vec![
        E::Used { side: 0, mv },
        hit(1, 24, 8, false),
        E::Afflicted {
            side: 1,
            status: Status::Burn,
        },
        E::Used { side: 1, mv: 0 },
        hit(0, 21, 4, true),
        E::StatChange {
            side: 0,
            stat: Stat::Defense,
            delta: -1,
        },
        E::Missed { side: 1 },
        E::Healed {
            side: 0,
            amount: 12,
        },
        E::Hurt {
            side: 1,
            status: Status::Burn,
            amount: 6,
        },
        E::Fainted { side: 1 },
    ]
}

#[test]
fn battles_play_turns_and_pay_out() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let now = Rc::new(Cell::new(Duration::ZERO));
    platform::set_platform(Box::new(Clocked {
        window: window.clone(),
        now: now.clone(),
    }))
    .unwrap();
    let ui = CoopWindow::new().unwrap();
    let coop = ui.global::<CoopState>();
    coop.set_connected(true);
    coop.set_ready(true);
    coop.set_subtitle("Nugget · Lv 12".into());
    ui.show().unwrap();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));

    let calls = Rc::new(RefCell::new(Vec::<String>::new()));
    let log_call = |name: &'static str| {
        let calls = calls.clone();
        move || calls.borrow_mut().push(name.into())
    };
    coop.on_skip_playback(log_call("skip"));
    coop.on_forfeit(log_call("forfeit"));
    coop.on_close_battle(log_call("close"));
    let c = calls.clone();
    coop.on_act(move |slot| c.borrow_mut().push(format!("act {slot}")));
    let c = calls.clone();
    coop.on_fight_trainer(move |id| c.borrow_mut().push(format!("trainer {id}")));
    let mut art = Art::default();

    for (width, height, touch, size) in [
        (1000u32, 660u32, false, "desktop"),
        (760, 520, false, "small"),
        (390, 800, true, "touch"),
    ] {
        let at = Screen {
            window: window.clone(),
            now: now.clone(),
            size,
        };
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        let (w, h) = (width as f32, height as f32);

        // A league fight starts.
        let league = battle(Opponent::League { trainer: 0 }, [64, 64]);
        open(&coop, &mut art, &league);
        at.wait(700);
        at.shot("1-league");
        // Moves by key and by click; a move without PP is refused.
        for key in ["1", "4", "3", "x"] {
            at.key(key);
        }
        assert_eq!(calls.take(), ["act 0", "act 2"]);
        at.click(w - 60.0, h - if touch { 102.0 } else { 90.0 });
        assert_eq!(calls.take(), ["act 1"]);
        coop.set_chosen(true);
        coop.set_waiting_text("Clementine is making its move…".into());
        at.key("1");
        at.shot("2-waiting");
        assert!(calls.take().is_empty(), "chosen already");
        coop.set_confirm_forfeit(true);
        at.shot("3-forfeit");
        coop.set_confirm_forfeit(false);

        // A turn against a wild chicken plays step by step.
        let before = battle(Opponent::Wild, [58, 30]);
        let log = open(&coop, &mut art, &before);
        at.wait(700);
        at.shot("4-wild");
        let mut playback = Playback::default();
        assert_eq!(playback.take(&before, 0, true), Take::Settle);
        let mut after = battle(Opponent::Wild, [49, 0]);
        after.turn = 1;
        after.log = turn();
        after.fighters[1].status = Status::Burn;
        after.fighters[0].stages[Stat::Defense as usize] = -1;
        after.phase = BattlePhase::Over { winner: Some(0) };
        after.reward = Some(BattleReward {
            xp: 96,
            daily_xp: 46,
            streak_xp: 4,
            xp_before: 1018,
            streak: 3,
            hat: Some(18),
            badge: None,
        });
        let lines = after.log.len();
        assert_eq!(
            playback.take(&after, lines, true),
            Take::Play { events: lines }
        );
        coop.set_battle_playing(true);
        let names = [0, 1].map(|i: usize| after.fighters[i].chicken.name.clone());
        for (i, event) in after.log.iter().enumerate() {
            let step = playback.next().unwrap();
            let line = mumina_chicken::describe(event, [&names[0], &names[1]]);
            log.push(line.into());
            coop.set_battle_log_tick(i as i32 + 1);
            battle_view::step(&coop, &mut art, &after, &step, i as i32 + 1);
            platform::update_timers_and_animations();
            // Caught mid-lunge, mid-flash and with the number up.
            at.wait(u64::from(step.ms) * 2 / 10);
            if step.lunge.is_some() {
                at.shot(&format!("5-play-{i}"));
            }
            at.wait(u64::from(step.ms) * 3 / 10);
            if step.lunge.is_none() {
                at.shot(&format!("5-play-{i}"));
            }
            assert_eq!(coop.get_battle_phase(), 0, "the result waits");
            if i == 1 {
                // No picking meanwhile; the field, Space and Esc skip to the end.
                at.key("1");
                at.key(" ");
                at.click(w / 2.0, h * 0.35);
                at.click(w - 60.0, h - if touch { 62.0 } else { 60.0 });
                assert!(coop.invoke_escape());
                assert_eq!(calls.take(), ["skip"; 4]);
            }
            at.wait(u64::from(step.ms) * 5 / 10);
        }
        assert_eq!(playback.next(), None);

        // The result: XP runs in, the level goes up, a hat dropped.
        settle(&coop, &mut art, &after);
        at.wait(60);
        at.shot("6-won-start");
        at.wait(1300);
        at.shot("7-won-level-up");
        at.wait(2000);
        at.shot("8-won-end");
        coop.set_tab(1);
        at.key(slint::platform::Key::Return);
        assert_eq!(calls.take(), ["close"]);
        assert_eq!(coop.get_tab(), 0, "Next fight goes to the Battle tab");

        // A first badge, without a level-up.
        let mut badge = battle(Opponent::League { trainer: 0 }, [12, 0]);
        badge.phase = BattlePhase::Over { winner: Some(0) };
        badge.reward = Some(BattleReward {
            xp: 21,
            xp_before: 1018,
            streak: 1,
            badge: Some(0),
            hat: Some(6),
            ..BattleReward::default()
        });
        open(&coop, &mut art, &badge);
        at.wait(3000);
        at.shot("9-badge");

        // Lost to a trainer: a little XP and a rematch.
        let mut lost = battle(Opponent::League { trainer: 0 }, [0, 31]);
        lost.phase = BattlePhase::Over { winner: Some(1) };
        lost.reward = Some(BattleReward {
            xp: 9,
            xp_before: 1018,
            ..BattleReward::default()
        });
        open(&coop, &mut art, &lost);
        at.wait(3000);
        at.shot("10-lost");
        at.key(slint::platform::Key::Return);
        assert_eq!(calls.take(), ["close", "trainer 0"]);

        // Against a player: the hat claim, then a result without XP (an older server).
        let mut duel = battle(Opponent::Player, [40, 0]);
        duel.phase = BattlePhase::Claim {
            winner: 0,
            deadline_ms: 20_000,
        };
        open(&coop, &mut art, &duel);
        let hats = [(18u8, "Crown"), (6, "Top Hat"), (0, "Party Hat")].map(|(id, name)| CoopHat {
            hat_id: id.into(),
            name: name.into(),
            icon: art.hat(id),
            count: 1,
            rarity: "Common".into(),
            rarity_color: text::color(0x5FAE5F),
        });
        coop.set_claim_hats(ModelRc::new(VecModel::from(hats.to_vec())));
        at.wait(700);
        at.shot("11-claim");
        duel.phase = BattlePhase::Over { winner: Some(0) };
        duel.log = vec![BattleEvent::HatClaimed { side: 0, hat: 18 }];
        settle(&coop, &mut art, &duel);
        at.wait(3000);
        at.shot("12-duel-over");
        at.key(slint::platform::Key::Return);
        assert_eq!(calls.take(), ["close"]);
    }
}

#[test]
#[ignore = "refreshes the site's chicken battle screenshot"]
fn site_pictures_chickens() {
    let window = crate::harness::headless();
    let ui = CoopWindow::new().unwrap();
    let coop = ui.global::<CoopState>();
    coop.set_ready(true);
    coop.set_connected(true);
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(1024, 640));
    let mut duel = battle(Opponent::Player, [51, 29]);
    duel.turn = 2;
    let [mine, foe] = &mut duel.fighters;
    mine.chicken.color = 0xffb12f;
    mine.chicken.hat = Some(18);
    foe.nickname = "Bob".into();
    foe.chicken.name = "Merlin".into();
    foe.chicken.breed = 0;
    foe.chicken.color = 0x6ecaff;
    foe.chicken.hat = Some(16);
    for f in &mut duel.fighters {
        f.level = 42;
    }
    let log = open(&coop, &mut Art::default(), &duel);
    log.push("Merlin used Peck!".into());
    log.push("Nugget used Cinder Peck!".into());
    crate::harness::settle(&window);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../site/assets");
    save(&dir, "chickens", &window.take_snapshot().unwrap());
}
