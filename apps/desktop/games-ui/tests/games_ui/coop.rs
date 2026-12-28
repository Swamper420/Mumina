//! The Chickens window rendered headless (no display server): the move offer sends the picked
//! move, and the yard and style screens lay out in desktop and touch sizes (battles:
//! `coop_battle.rs`).
use std::cell::RefCell;
use std::rc::Rc;

use mumina_chicken::{Chicken, Look};
use mumina_games_ui::{
    CoopChallengeRow, CoopHat, CoopMove, CoopPlayerRow, CoopStat, CoopState, CoopWindow, Theme,
};
use slint::{ComponentHandle, Image, PhysicalSize};

use crate::harness::{click, coop_shot as shot, headless, model, picture, rgb};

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
    picture(&look)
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
    picture(&Look::of(&chicken))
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

#[test]
fn chickens_page_offers_yard_and_style() {
    let window = headless();
    let ui = CoopWindow::new().unwrap();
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
    coop.set_tab(1);
    let learned = Rc::new(RefCell::new(Vec::new()));
    let l = learned.clone();
    coop.on_learn(move |pick, replace| l.borrow_mut().push((pick, replace)));
    ui.show().unwrap();

    // The offer card: pick the second move, then Learn sends that pick (not a skip).
    window.set_size(PhysicalSize::new(1000, 660));
    shot(&window, "offer");
    click(&window, 493., 200.);
    assert_eq!(coop.get_offer_pick(), 1);
    click(&window, 910., 249.);
    assert_eq!(learned.take(), [(1, -1)]);

    coop.set_offer_open(false);
    coop.set_tab(0);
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

    for (width, height, touch) in [(1000u32, 660u32, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        shot(&window, &format!("yard-{width}"));
    }

    // Challenge count drives the tab bar label independently of the challenges model.
    coop.set_challenge_count(2);
    assert_eq!(coop.get_challenge_count(), 2);

    // Style tab: the breed and egg-style pickers step through the catalogs.
    coop.set_battle_phase(-1);
    coop.set_tab(2);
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
    coop.set_challenge_count(0);
    let colours = [
        0xF4F1EA, 0x8C8C96, 0x26222A, 0xD8352A, 0x8B5A2B, 0xF08A24, 0xF2C230, 0x4FA83D, 0x3FC1C9,
        0x3A6FD8, 0x50307A, 0xA45BD6, 0xC94FC0, 0xF07AAE,
    ];
    let colours: Vec<_> = colours.into_iter().map(rgb).collect();
    coop.set_swatches(model(colours.clone()));
    coop.set_pattern_palette(model(colours));
    coop.set_draft_color(rgb(0xD8352A));
    coop.set_draft_type_color(rgb(0xE0703A));
    coop.set_draft_type_text("Red feathers: Fire type".into());
    coop.set_draft_dirty(true);
    let hat = |id: i32, name: &str, rarity: &str| CoopHat {
        hat_id: id,
        name: name.into(),
        icon: sprite(0xFFFFFF, 40, Some(id as u8), false),
        count: 1,
        rarity: rarity.into(),
        rarity_color: rgb(0x5FAE5F),
    };
    coop.set_hats(model(vec![
        hat(6, "Top Hat", "Uncommon"),
        hat(18, "Crown", "Legendary"),
        hat(0, "Party Hat", "Common"),
    ]));
    coop.set_hat_count(3);
    coop.set_draft_hat(18);
    coop.set_record_time("0.0 s / 2.0 s".into());
    let steps = Rc::new(RefCell::new(Vec::new()));
    let (sb, se) = (steps.clone(), steps.clone());
    coop.on_step_breed(move |d| sb.borrow_mut().push(("breed", d)));
    coop.on_step_egg(move |d| se.borrow_mut().push(("egg", d)));
    for (width, height, touch) in [
        (1000u32, 660u32, false),
        (760, 520, false),
        (390, 800, true),
    ] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        shot(&window, &format!("style-{width}"));
        window.set_size(PhysicalSize::new(width, 1500));
        shot(&window, &format!("style-{width}-all"));
    }
    coop.invoke_step_breed(1);
    coop.invoke_step_egg(-1);
    assert_eq!(steps.take(), [("breed", 1), ("egg", -1)]);
}
