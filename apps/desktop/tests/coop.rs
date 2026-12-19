//! The chickens page rendered headless (no display server): the move offer sends the picked
//! move, and the yard, battle, claim, result and style screens lay out in desktop and touch
//! sizes.
//! `MUMINA_COOP_SHOTS=<dir>` saves each screen as a PNG for a visual check.
use std::cell::RefCell;
use std::rc::Rc;

use mumina_client_core::chicken::{Chicken, Look, SPRITE_SIDE, render};
use mumina_desktop_ui::{
    AppWindow, CoopBattleMove, CoopChallengeRow, CoopFighter, CoopHat, CoopMove, CoopPlayerRow,
    CoopStat, CoopState, MenuState, RoamChickenRow, RoamItemRow, Store, Theme,
};
use slint::Model;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    Color, ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, Rgba8Pixel,
    SharedPixelBuffer, VecModel,
};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn sprite(color: u32, level: u8, hat: Option<u8>, facing_left: bool) -> Image {
    let chicken = Chicken {
        color,
        hat,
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

/// A chicken of a breed and egg style (`level` 0: still an egg).
fn styled(color: u32, level: u8, breed: u8, egg_style: u8) -> Image {
    let chicken = Chicken {
        color,
        breed,
        egg_style,
        online_secs: 3 * 3600 * u64::from(level),
        ..Chicken::default()
    };
    let side = SPRITE_SIDE as u32;
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &render(&Look::of(&chicken)),
        side,
        side,
    ))
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

fn rgb(v: u32) -> Color {
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn offered(name: &str, type_name: &str, color: u32) -> CoopMove {
    CoopMove {
        name: name.into(),
        type_name: type_name.into(),
        type_color: rgb(color),
        category: "Physical".into(),
        power: "40".into(),
        accuracy: "100%".into(),
        pp: "35".into(),
        description: "A test move.".into(),
    }
}

fn fighter(name: &str, color: u32, hp: i32, facing_left: bool) -> CoopFighter {
    CoopFighter {
        session_id: 2,
        nickname: format!("{name}'s owner").into(),
        name: name.into(),
        sprite: sprite(color, 20, Some(6), facing_left),
        level: "Lv 20".into(),
        type_name: "Water".into(),
        type_color: rgb(0x4A7DDB),
        hp,
        max_hp: 64,
        status: if hp < 30 { "BRN".into() } else { "".into() },
        status_color: rgb(0xE0703A),
        stages: "Atk +2".into(),
        has_cluck: true,
    }
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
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
fn chickens_page_offers_yard_and_battle() {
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
    coop.set_subtitle("Nugget · Lv 30".into());
    coop.set_sprite(sprite(0xD23C2A, 30, None, false));
    coop.set_name("Nugget".into());
    coop.set_level_text("Level 30".into());
    coop.set_progress(0.3);
    coop.set_progress_text("Level 31 after 2 h 5 min more online".into());
    coop.set_type_name("Fire".into());
    coop.set_type_color(rgb(0xE0703A));
    coop.set_nature("Curious (+Sp. Atk, −Defense)".into());
    coop.set_stats(model(
        ["HP", "Attack", "Defense", "Sp. Atk", "Sp. Def", "Speed"]
            .iter()
            .map(|n| CoopStat {
                name: (*n).into(),
                value: 50,
                fraction: 0.3,
                nature: 0,
            })
            .collect(),
    ));
    coop.set_moves(model(vec![offered("Peck", "Flying", 0x9C8CE0)]));
    coop.set_offer_open(true);
    coop.set_offer_title("Level 2! Nugget can learn one move".into());
    coop.set_offer_moves(model(vec![
        offered("Wing Slap", "Normal", 0xA8A878),
        offered("Dust Bath", "Ground", 0xE0C068),
    ]));
    coop.set_offer_queued(3);
    coop.set_offer_pick(-1);
    let learned = Rc::new(RefCell::new(Vec::new()));
    let l = learned.clone();
    coop.on_learn(move |pick, replace| l.borrow_mut().push((pick, replace)));
    ui.show().unwrap();

    // The offer card: pick the second move, then Learn sends that pick (not a skip).
    window.set_size(PhysicalSize::new(1000, 660));
    shot(&window, "offer");
    click(&window, 493., 230.);
    assert_eq!(coop.get_offer_pick(), 1);
    click(&window, 720., 279.);
    assert_eq!(learned.take(), [(1, -1)]);

    let hat = |id: i32, name: &str, rarity: &str| CoopHat {
        hat_id: id,
        name: name.into(),
        icon: sprite(0xFFFFFF, 40, Some(id as u8), false),
        count: 1,
        rarity: rarity.into(),
        rarity_color: rgb(0x5FAE5F),
    };
    coop.set_offer_open(false);
    coop.set_tab(2);
    coop.set_can_challenge(true);
    coop.set_players(model(vec![
        CoopPlayerRow {
            session_id: 2,
            nickname: "Alice".into(),
            chicken_name: "Blue Bea".into(),
            sprite: sprite(0x3B6FD6, 12, Some(1), false),
            level: "Lv 12".into(),
            type_name: "Water".into(),
            type_color: rgb(0x4A7DDB),
            record: "3W 1L".into(),
            has_cluck: true,
            ..Default::default()
        },
        CoopPlayerRow {
            session_id: 3,
            nickname: "Bob".into(),
            chicken_name: "Chick".into(),
            sprite: sprite(0xF2E8D5, 0, None, false),
            level: "Egg".into(),
            egg: true,
            ..Default::default()
        },
    ]));
    coop.set_challenges(model(vec![CoopChallengeRow {
        session_id: 2,
        nickname: "Alice".into(),
        chicken_name: "Blue Bea".into(),
        sprite: sprite(0x3B6FD6, 12, Some(1), false),
        level: "Lv 12".into(),
        type_name: "Water".into(),
        type_color: rgb(0x4A7DDB),
        time: "0:42".into(),
        fraction: 0.7,
    }]));

    let moves = model(
        [
            ("Peck", "Flying", 0x9C8CE0, 35),
            ("Cinder Peck", "Fire", 0xE0703A, 0),
            ("Growl", "Normal", 0xA8A878, 12),
            ("Hunker Down", "Normal", 0xA8A878, 4),
        ]
        .iter()
        .map(|&(name, t, c, pp)| CoopBattleMove {
            name: name.into(),
            type_name: t.into(),
            type_color: rgb(c),
            category: "Physical".into(),
            power: "35".into(),
            accuracy: "100%".into(),
            description: "A test move.".into(),
            pp,
            max_pp: 35,
        })
        .collect(),
    );
    let acted = Rc::new(RefCell::new(Vec::new()));
    let a = acted.clone();
    coop.on_act(move |slot| a.borrow_mut().push(slot));
    for (width, height, touch) in [(1000u32, 660u32, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        coop.set_battle_phase(-1);
        shot(&window, &format!("yard-{width}"));

        coop.set_battle_phase(0);
        coop.set_foe(fighter("Blue Bea", 0x3B6FD6, 22, true));
        coop.set_mine(fighter("Nugget", 0xD23C2A, 51, false));
        coop.set_battle_turn("Turn 4".into());
        coop.set_battle_log(model(
            [
                "Nugget used Cinder Peck!",
                "It's super effective!",
                "Blue Bea took 19 damage.",
                "Blue Bea was burned!",
                "Blue Bea used Puddle Splash!",
                "It's not very effective…",
                "Nugget took 6 damage.",
            ]
            .iter()
            .map(|s| (*s).into())
            .collect(),
        ));
        coop.set_battle_moves(moves.clone());
        coop.set_chosen(false);
        coop.set_battle_timer("0:32".into());
        coop.set_battle_timer_fraction(0.7);
        shot(&window, &format!("battle-{width}"));

        coop.set_chosen(true);
        coop.set_chosen_slot(0);
        coop.set_waiting_text("Waiting for Alice…".into());
        shot(&window, &format!("battle-waiting-{width}"));

        coop.set_battle_phase(1);
        coop.set_claim_mine(true);
        coop.set_claim_hats(model(vec![
            hat(6, "Top Hat", "Uncommon"),
            hat(18, "Crown", "Legendary"),
            hat(0, "Party Hat", "Common"),
        ]));
        shot(&window, &format!("claim-{width}"));

        coop.set_battle_phase(2);
        coop.set_result_title("You won!".into());
        coop.set_result_detail("Nugget claimed the Crown!".into());
        coop.set_result_kind(1);
        coop.set_battle_timer("".into());
        shot(&window, &format!("over-{width}"));
    }
    assert!(acted.borrow().is_empty());

    // Roaming overlay on the main desktop window.
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(1000, 660));
    store.set_page(0);
    store.set_share_fullscreen(false);
    coop.set_roam_enabled(true);
    let my_sprite = sprite(0xD23C2A, 30, Some(6), false);
    coop.set_roam_chickens(model(vec![RoamChickenRow {
        session_id: 1,
        name: "Nugget".into(),
        owner: "You".into(),
        x: 0.5,
        y: 0.7,
        bob: -2.0,
        sprite: my_sprite.clone(),
        emote: "♥".into(),
        emote_color: rgb(0xFF6E92),
        sleeping: false,
    }]));
    coop.set_roam_items(model(vec![RoamItemRow {
        id: 1,
        x: 0.55,
        y: 0.72,
        sprite: my_sprite,
        charges: 4,
    }]));
    assert_eq!(coop.get_roam_chickens().row_count(), 1);
    assert_eq!(coop.get_roam_items().row_count(), 1);

    let petted = Rc::new(RefCell::new(Vec::new()));
    let p = petted.clone();
    coop.on_roam_pet(move |sid| p.borrow_mut().push(sid));
    let placed = Rc::new(RefCell::new(Vec::new()));
    let pl = placed.clone();
    coop.on_roam_place(move |kind, x, y| pl.borrow_mut().push((kind, x, y)));
    let called = Rc::new(RefCell::new(0));
    let ca = called.clone();
    coop.on_roam_call(move |_, _| *ca.borrow_mut() += 1);
    let scattered = Rc::new(RefCell::new(0));
    let sc = scattered.clone();
    coop.on_roam_scatter(move |_, _| *sc.borrow_mut() += 1);
    let cleared = Rc::new(RefCell::new(0));
    let cl = cleared.clone();
    coop.on_roam_clear(move || *cl.borrow_mut() += 1);
    let toggles = Rc::new(RefCell::new(Vec::new()));
    let tg = toggles.clone();
    coop.on_set_roam_enabled(move |on| tg.borrow_mut().push(on));

    let menu = ui.global::<MenuState>();
    let menu_ui = ui.as_weak();
    coop.on_roam_open_menu(move |sid, lx, ly| {
        let ui = menu_ui.unwrap();
        let m = ui.global::<MenuState>();
        m.set_title("Nugget".into());
        m.set_x(lx);
        m.set_y(ly);
        m.set_roam_x(0.5);
        m.set_roam_y(0.7);
        m.set_roam_session(sid);
        m.set_roam_chicken_name("Nugget".into());
        m.set_kind(4);
    });

    // RoamLayer sits below the 30px titlebar (height 628px); chicken at (0.5, 0.7) -> (500, 470).
    click(&window, 500.0, 450.0);
    assert_eq!(petted.take(), vec![1]);

    // Trigger right-click menu programmatically and verify MenuState.kind == 4.
    coop.invoke_roam_open_menu(1, 500.0, 450.0);
    assert_eq!(menu.get_kind(), 4);
    assert_eq!(menu.get_roam_session(), 1);
    assert_eq!(menu.get_title(), "Nugget");
    assert_eq!(menu.get_roam_x(), 0.5);
    assert_eq!(menu.get_roam_y(), 0.7);
    shot(&window, "roam-menu");

    coop.invoke_roam_place(0, 0.5, 0.7);
    coop.invoke_roam_call(0.5, 0.7);
    coop.invoke_roam_scatter(0.5, 0.7);
    coop.invoke_roam_clear();
    coop.invoke_set_roam_enabled(false);
    assert_eq!(placed.take(), vec![(0, 0.5, 0.7)]);
    assert_eq!(*called.borrow(), 1);
    assert_eq!(*scattered.borrow(), 1);
    assert_eq!(*cleared.borrow(), 1);
    assert_eq!(toggles.take(), vec![false]);

    // Opening Chickens from the roaming context menu clears the menu and opens page 4.
    let opened = Rc::new(RefCell::new(false));
    let op = opened.clone();
    let op_ui = ui.as_weak();
    coop.on_open(move || {
        *op.borrow_mut() = true;
        if let Some(ui) = op_ui.upgrade() {
            ui.global::<Store>().set_page(4);
        }
    });
    coop.set_roam_enabled(true);
    coop.invoke_roam_open_menu(1, 500.0, 450.0);
    assert_eq!(menu.get_kind(), 4);
    menu.set_kind(0);
    coop.invoke_open();
    assert!(*opened.borrow());
    assert_eq!(store.get_page(), 4);
    assert_eq!(menu.get_kind(), 0);

    // Challenge count drives the tab bar label independently of the challenges model.
    coop.set_challenge_count(2);
    assert_eq!(coop.get_challenge_count(), 2);

    // Style tab: the breed and egg-style pickers step through the catalogs.
    store.set_page(4);
    coop.set_roam_enabled(false);
    coop.set_battle_phase(-1);
    coop.set_tab(1);
    coop.set_draft_name("Nugget".into());
    coop.set_preview(styled(0xD23C2A, 40, 6, 9));
    coop.set_breed_preview(styled(0xD23C2A, 40, 6, 9));
    coop.set_egg_preview(styled(0xD23C2A, 0, 6, 9));
    coop.set_draft_breed_name("Polish".into());
    coop.set_draft_breed_text("A huge pom-pom crest flops over the eyes.".into());
    coop.set_draft_breed_count("7 / 12".into());
    coop.set_draft_egg_name("Galaxy".into());
    coop.set_draft_egg_text("Deep purple with tiny stars.".into());
    coop.set_draft_egg_count("10 / 16".into());
    let steps = Rc::new(RefCell::new(Vec::new()));
    let (sb, se) = (steps.clone(), steps.clone());
    coop.on_step_breed(move |d| sb.borrow_mut().push(("breed", d)));
    coop.on_step_egg(move |d| se.borrow_mut().push(("egg", d)));
    for (width, height, touch) in [(1000u32, 660u32, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        shot(&window, &format!("style-{width}"));
    }
    coop.invoke_step_breed(1);
    coop.invoke_step_egg(-1);
    assert_eq!(steps.take(), [("breed", 1), ("egg", -1)]);
}
