//! The Battle and My Chicken tabs rendered headless (no display server): an egg, a fresh
//! chicken, one in mid-league with challenges, and a server without solo battles, on a normal,
//! a small and a phone-sized window. Clicking Fight sends the right wild chicken or trainer.
//! `MUMINA_COOP_SHOTS=<dir>` saves each screen as a PNG for a visual check.
use std::cell::RefCell;
use std::rc::Rc;

use mumina_client_core::chicken::{Chicken, Look, SPRITE_SIDE, render};
use mumina_desktop_ui::{
    AppWindow, CoopChallengeRow, CoopFoeCard, CoopMove, CoopPlayerRow, CoopStat, CoopState,
    CoopTrainerRow, Store, Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    Color, ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, Rgba8Pixel,
    SharedPixelBuffer, VecModel,
};

struct Headless(Rc<MinimalSoftwareWindow>);

/// The battles asked for: kind, and wild slot or trainer.
type Fought = RefCell<Vec<(&'static str, i32)>>;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const SIZES: [(&str, u32, u32, bool); 3] = [
    ("1000", 1000, 660, false),
    ("760", 760, 520, false),
    ("touch", 390, 800, true),
];

/// Name, colour and look of a type.
const FIRE: (&str, u32, u32) = ("Fire", 0xE0703A, 0xD23C2A);
const WATER: (&str, u32, u32) = ("Water", 0x4A7DDB, 0x3B6FD6);
const GRASS: (&str, u32, u32) = ("Grass", 0x6BB34A, 0x4FA83D);
const NORMAL: (&str, u32, u32) = ("Normal", 0xA8A878, 0xF4F1EA);
const FIGHTING: (&str, u32, u32) = ("Fighting", 0xB8483C, 0xF08A24);
const ELECTRIC: (&str, u32, u32) = ("Electric", 0xE0B830, 0xF2C230);

fn rgb(v: u32) -> Color {
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

/// A chicken sprite (`level` 0: an egg).
fn sprite(color: u32, level: u8, breed: u8, hat: Option<u8>, facing_left: bool) -> Image {
    let chicken = Chicken {
        color,
        hat,
        breed,
        online_secs: 3 * 3600 * u64::from(level),
        ..Chicken::default()
    };
    let look = Look {
        facing_left,
        ..Look::of(&chicken)
    };
    let side = SPRITE_SIDE as u32;
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &render(&look),
        side,
        side,
    ))
}

/// The lower middle of a sprite, roughly like `Art::portrait` crops it.
fn portrait(color: u32, level: u8, breed: u8, hat: Option<u8>, facing_left: bool) -> Image {
    let whole = sprite(color, level, breed, hat, facing_left)
        .to_rgba8()
        .unwrap();
    let side = (36 + usize::from(level) / 2).min(SPRITE_SIDE);
    let (x, y) = ((SPRITE_SIDE - side) / 2, SPRITE_SIDE - side);
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(side as u32, side as u32);
    for (row, line) in out.make_mut_slice().chunks_mut(side).enumerate() {
        let from = (y + row) * SPRITE_SIDE + x;
        line.copy_from_slice(&whole.as_slice()[from..from + side]);
    }
    Image::from_rgba8(out)
}

fn wild(level: u8) -> ModelRc<CoopFoeCard> {
    let foes = [
        ("Pecksworth", WATER, "Easy", "Weak to its Water moves", -1),
        ("Henrietta", FIGHTING, "Even", "Even matchup", 0),
        ("Dumpling", GRASS, "Hard", "Your Fire moves hit hard", 1),
    ];
    model(
        (0..)
            .zip(foes)
            .map(|(slot, (name, (kind, tone, feathers), tier, hint, good))| {
                let level = (i32::from(level) + (slot - 1) * 2).max(1);
                CoopFoeCard {
                    slot,
                    name: name.into(),
                    sprite: portrait(feathers, level as u8, slot as u8 * 3, None, true),
                    level: format!("Lv {level}").into(),
                    type_name: kind.into(),
                    type_color: rgb(tone),
                    tier: tier.into(),
                    tier_index: slot,
                    xp: format!("+{} XP", 20 + 4 * level).into(),
                    matchup: hint.into(),
                    matchup_tone: good,
                }
            })
            .collect(),
    )
}

fn league(beaten: i32) -> ModelRc<CoopTrainerRow> {
    let trainers = [
        (
            "Farmer Greta",
            "Gatekeeper of the yard",
            "Muddy Boot",
            NORMAL,
        ),
        ("Old Rusty", "Retired rooster", "Rusty Spur", FIRE),
        ("Puddles", "Duck in disguise", "Rain Drop", WATER),
        (
            "Miss Clover",
            "Champion of the vegetable patch",
            "Lucky Leaf",
            GRASS,
        ),
        (
            "Bolt",
            "Keeper of the electric fence",
            "Live Wire",
            ELECTRIC,
        ),
        (
            "Sergeant Drumstick",
            "Dawn drill instructor",
            "Iron Beak",
            FIGHTING,
        ),
        ("Granny Feather", "Knits her own nests", "Wool Ball", NORMAL),
        ("Ember", "Sleeps in the oven", "Hot Coal", FIRE),
        ("Captain Bilge", "Terror of the duck pond", "Anchor", WATER),
        ("Thistle", "Nobody hugs Thistle twice", "Thorn", GRASS),
        (
            "Professor Volt",
            "Hatched in a laboratory",
            "Spark Plug",
            ELECTRIC,
        ),
        (
            "The Golden Hen",
            "Undefeated since the first egg",
            "Golden Egg",
            FIGHTING,
        ),
    ];
    model(
        (0..)
            .zip(trainers)
            .map(|(id, (name, title, badge, (kind, tone, feathers)))| {
                let level = 4 + 7 * id;
                let hat = (id % 3 == 1).then_some(id as u8);
                CoopTrainerRow {
                    id,
                    name: name.into(),
                    title: title.into(),
                    quote: "You walked past my fence without wiping your claws. Let's settle that."
                        .into(),
                    chicken_name: "Clementine".into(),
                    sprite: portrait(feathers, level as u8, id as u8, hat, true),
                    level: format!("Lv {level}").into(),
                    type_name: kind.into(),
                    type_color: rgb(tone),
                    badge: badge.into(),
                    beaten: id < beaten,
                    unlocked: id <= beaten,
                    next: id == beaten,
                    xp: format!("+{} XP", 50 + 10 * level).into(),
                    matchup: "Your Fire moves hit hard".into(),
                    matchup_tone: 1,
                }
            })
            .collect(),
    )
}

fn players() -> ModelRc<CoopPlayerRow> {
    let row =
        |session_id, nickname: &str, chicken: &str, level: u8, t: (&str, u32, u32)| CoopPlayerRow {
            session_id,
            nickname: nickname.into(),
            chicken_name: chicken.into(),
            sprite: portrait(t.2, level, session_id as u8, None, false),
            level: format!("Lv {level}").into(),
            type_name: t.0.into(),
            type_color: rgb(t.1),
            record: "3W 1L".into(),
            xp: "+96 XP".into(),
            ..Default::default()
        };
    model(vec![
        CoopPlayerRow {
            badges: 7,
            has_cluck: true,
            ..row(2, "Alice", "Blue Bea", 41, WATER)
        },
        CoopPlayerRow {
            badges: 2,
            busy: true,
            ..row(
                3,
                "Maximilian the Third",
                "Sir Clucks-a-Lot XII",
                12,
                ELECTRIC,
            )
        },
        CoopPlayerRow {
            egg: true,
            level: "Egg".into(),
            ..row(4, "Bob", "Chick", 0, NORMAL)
        },
    ])
}

fn challenges() -> ModelRc<CoopChallengeRow> {
    model(vec![CoopChallengeRow {
        session_id: 2,
        nickname: "Alice".into(),
        chicken_name: "Blue Bea".into(),
        sprite: portrait(WATER.2, 41, 2, None, false),
        level: "Lv 41".into(),
        type_name: "Water".into(),
        type_color: rgb(WATER.1),
        time: "0:42".into(),
        fraction: 0.7,
    }])
}

fn moves(names: &[(&str, (&str, u32, u32))]) -> ModelRc<CoopMove> {
    model(
        names
            .iter()
            .map(|&(name, t)| CoopMove {
                name: name.into(),
                type_name: t.0.into(),
                type_color: rgb(t.1),
                category: "Physical".into(),
                power: "40".into(),
                accuracy: "100%".into(),
                pp: "35".into(),
                description: "Pecks the foe with a sharp beak. May lower its Defense.".into(),
            })
            .collect(),
    )
}

/// A page with my chicken at `level` (0: an egg) and `beaten` trainers.
fn chicken(coop: &CoopState<'_>, level: u8, beaten: i32) {
    let egg = level == 0;
    coop.set_solo_ready(true);
    coop.set_is_egg(egg);
    coop.set_name("Nugget".into());
    let hat = (level > 9).then_some(6);
    coop.set_sprite(sprite(FIRE.2, level, 0, hat, false));
    coop.set_portrait(portrait(FIRE.2, level, 0, hat, false));
    coop.set_type_name("Fire".into());
    coop.set_type_color(rgb(FIRE.1));
    coop.set_can_fight(!egg);
    coop.set_can_challenge(!egg);
    coop.set_league(league(beaten));
    coop.set_next_trainer(beaten);
    coop.set_badge_count(beaten);
    coop.set_players(players());
    coop.set_challenges(ModelRc::default());
    coop.set_challenge_count(0);
    coop.set_outgoing(false);
    coop.set_offer_open(false);
    if egg {
        coop.set_level_text("Egg".into());
        coop.set_progress(0.2);
        coop.set_progress_text("Hatches after 8 min more online".into());
        coop.set_fight_hint("Your egg hatches in 8 min".into());
        coop.set_challenge_hint("Your egg has to hatch before it can battle.".into());
        coop.set_wild(ModelRc::default());
        coop.set_moves(ModelRc::default());
        coop.set_stats(ModelRc::default());
        coop.set_features(ModelRc::default());
        coop.set_nature("".into());
        coop.set_next_feature("".into());
        coop.set_daily_ready(true);
        return;
    }
    coop.set_level_text(format!("Level {level}").into());
    coop.set_progress(0.5);
    coop.set_xp_text("68 / 136 XP".into());
    coop.set_progress_text(format!("68 / 136 XP to level {}", level + 1).into());
    coop.set_fight_hint("".into());
    coop.set_challenge_hint("".into());
    coop.set_wild(wild(level));
    coop.set_nature("Curious (+Sp. Atk, −Defense)".into());
    coop.set_stats(model(
        ["HP", "Attack", "Defense", "Sp. Atk", "Sp. Def", "Speed"]
            .iter()
            .zip([64, 51, 38, 72, 44, 58])
            .map(|(n, value)| CoopStat {
                name: (*n).into(),
                value,
                fraction: value as f32 / 255.0,
                nature: match *n {
                    "Sp. Atk" => 1,
                    "Defense" => -1,
                    _ => 0,
                },
            })
            .collect(),
    ));
    coop.set_features(model(vec!["Lv 3  Comb".into(), "Lv 5  Wattle".into()]));
    coop.set_next_feature("Next: tail feathers at level 8".into());
    coop.set_moves(moves(&[("Peck", ELECTRIC), ("Growl", NORMAL)]));
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}

/// Click down the column `x` from below the tab bar until `wanted` battles have started, and
/// expect exactly those, in that order. Where the buttons are depends on the system's fonts.
/// Returns the height of the last click.
fn sweep(window: &MinimalSoftwareWindow, x: f32, fought: &Fought, wanted: &[(&str, i32)]) -> f32 {
    let height = window.size().height as f32;
    let mut y = 130.;
    // Buttons are at least 24 px high.
    while y < height - 8. && (wanted.is_empty() || fought.borrow().len() < wanted.len()) {
        click(window, x, y);
        fought.borrow_mut().dedup();
        y += 8.;
    }
    assert_eq!(fought.take(), wanted, "clicking down x = {x}");
    y - 8.
}

/// Scroll the page under the pointer to its end.
fn scroll_down(window: &MinimalSoftwareWindow) {
    for _ in 0..40 {
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(200., 400.),
            delta_x: 0.,
            delta_y: -60.,
        });
    }
    platform::update_timers_and_animations();
}

fn shot(window: &MinimalSoftwareWindow, name: &str) {
    platform::update_timers_and_animations();
    let frame = window.take_snapshot().unwrap();
    if let Some(dir) = std::env::var_os("MUMINA_COOP_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(
            path,
            frame.as_bytes(),
            frame.width(),
            frame.height(),
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn battle_tab_starts_fights_and_fits_every_window() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_page(4);
    let coop = ui.global::<CoopState>();
    coop.set_connected(true);
    coop.set_ready(true);
    coop.set_subtitle("Nugget · Lv 12".into());
    assert_eq!(coop.get_tab(), 0, "the Battle tab opens first");
    let fought: Rc<Fought> = Rc::default();
    let (fw, ft) = (fought.clone(), fought.clone());
    coop.on_fight_wild(move |slot| fw.borrow_mut().push(("wild", slot)));
    coop.on_fight_trainer(move |id| ft.borrow_mut().push(("league", id)));
    ui.show().unwrap();

    let resize = |width, height, touch| {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
    };
    for (size, width, height, touch) in SIZES {
        // A phone page is dragged, not wheeled: show all of it on a tall one.
        let long = |name: &str| {
            if touch {
                resize(width, 2000, true);
            } else {
                scroll_down(&window);
            }
            shot(&window, name);
            resize(width, height, touch);
        };
        // Reopening the tab starts at its top again.
        let open = |tab| {
            coop.set_tab(2);
            shot(&window, "scratch");
            coop.set_tab(tab);
        };
        resize(width, height, touch);

        chicken(&coop, 0, 0);
        open(0);
        shot(&window, &format!("arena-egg-{size}"));
        open(1);
        shot(&window, &format!("mine-egg-{size}"));

        chicken(&coop, 1, 0);
        coop.set_streak(0);
        coop.set_best_streak(0);
        coop.set_solo_record("0W 0L".into());
        coop.set_daily_ready(true);
        coop.set_players(ModelRc::default());
        coop.set_progress(0.);
        coop.set_xp_text("0 / 48 XP".into());
        open(0);
        shot(&window, &format!("arena-fresh-{size}"));

        chicken(&coop, 12, 4);
        coop.set_streak(4);
        coop.set_best_streak(9);
        coop.set_solo_record("23W 7L".into());
        coop.set_wins(5);
        coop.set_losses(2);
        coop.set_challenges(challenges());
        coop.set_challenge_count(1);
        coop.set_offer_open(true);
        coop.set_offer_title("Level 12! Nugget can learn one move".into());
        coop.set_offer_moves(moves(&[("Wing Slap", NORMAL), ("Dust Bath", FIGHTING)]));
        open(0);
        shot(&window, &format!("arena-mid-{size}"));
        long(&format!("arena-mid-{size}-end"));
        open(1);
        shot(&window, &format!("mine-offer-{size}"));
        coop.set_offer_open(false);
        coop.set_challenges(ModelRc::default());
        coop.set_challenge_count(0);
        open(1);
        shot(&window, &format!("mine-{size}"));
        long(&format!("mine-{size}-end"));

        // A server without solo battles.
        coop.set_solo_ready(false);
        coop.set_daily_ready(false);
        coop.set_can_fight(false);
        coop.set_progress_text("Level 13 after 2 h 5 min more online".into());
        open(0);
        shot(&window, &format!("arena-old-{size}"));
    }
    assert!(fought.borrow().is_empty());

    // Fight and Rematch start that very battle.
    chicken(&coop, 12, 4);
    coop.set_tab(2);
    resize(1000, 660, false);
    shot(&window, "scratch");
    coop.set_tab(0);
    shot(&window, "arena-clicks-1000");
    sweep(&window, 165., &fought, &[("wild", 0)]);
    sweep(&window, 371., &fought, &[("wild", 1)]);
    sweep(&window, 577., &fought, &[("wild", 2), ("league", 4)]);
    sweep(&window, 282., &fought, &[("league", 0)]);
    // An egg can't fight.
    chicken(&coop, 0, 0);
    shot(&window, "scratch");
    sweep(&window, 577., &fought, &[]);

    chicken(&coop, 12, 4);
    coop.set_tab(2);
    resize(390, 1200, true);
    shot(&window, "scratch");
    coop.set_tab(0);
    shot(&window, "arena-clicks-touch");
    let wanted = [("wild", 0), ("wild", 1), ("wild", 2), ("league", 4)];
    let y = sweep(&window, 331., &fought, &wanted);
    // The ladder unfolds.
    click(&window, 100., y + 64.);
    resize(390, 2000, true);
    shot(&window, "arena-ladder-touch");
}
