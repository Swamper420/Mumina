//! The personal car creator: choices, saved builds and what a build can do.
use super::{Game, art, color, dents, on};
use crate::app::ArcadeMenu;
use mumina_games_client::racing::stats;
use mumina_games_ui::RaceState;
use mumina_racing::wire::*;
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;

const COLORS: [u32; 10] = [
    0xf54232, 0xff9633, 0xffd92e, 0x68db47, 0x1be0cc, 0x2989ff, 0xa96cff, 0xfe67bf, 0xe3e9ee,
    0x34394d,
];

const ACCENT_COLORS: [u32; 8] = [
    0xf0f4f8, 0x181c24, 0xffd92e, 0xf54232, 0x1be0cc, 0x2989ff, 0xff9633, 0xa96cff,
];

const WHEEL_COLORS: [u32; 6] = [0x2a2f3d, 0xbfc7d2, 0xf0f4f8, 0xd4a63a, 0x996540, 0xb82e2e];

const LIVERIES: [Livery; 6] = [
    Livery::Solid,
    Livery::TwinStripe,
    Livery::CenterStripe,
    Livery::TwoTone,
    Livery::SideFlash,
    Livery::Checkered,
];

/// Each option with its name in the menu and its trade-off.
const SPOILERS: [(Spoiler, &str, &str); 7] = [
    (Spoiler::None, "None", "no drag, light tail"),
    (Spoiler::Lip, "Lip", "a little rear grip, hardly any drag"),
    (Spoiler::Ducktail, "Ducktail", "some rear grip, some drag"),
    (
        Spoiler::LowDrag,
        "Low-drag blade",
        "steady tail, made for long straights",
    ),
    (
        Spoiler::GtWing,
        "GT wing",
        "strong rear grip, costs top speed",
    ),
    (
        Spoiler::SwanNeck,
        "Swan-neck wing",
        "more rear grip than a GT, more drag",
    ),
    (Spoiler::Biplane, "Biplane", "most rear grip, most drag"),
];

const FRONT_WINGS: [(FrontWing, &str, &str); 5] = [
    (FrontWing::None, "None", "no drag, lazy nose"),
    (FrontWing::Splitter, "Splitter", "sharper nose, little drag"),
    (FrontWing::Canards, "Canards", "good bite, some drag"),
    (
        FrontWing::LowDrag,
        "Low-drag wing",
        "steady nose, made for long straights",
    ),
    (
        FrontWing::HighDownforce,
        "High-downforce wing",
        "most bite, suffers in dirty air",
    ),
];

const TIRES: [(Tires, &str, &str); 2] = [
    (
        Tires::Road,
        "Road",
        "Road tires: the most grip on asphalt, little on loose ground.",
    ),
    (
        Tires::OffRoad,
        "Off-road",
        "Off-road tires: bite on grass, dirt, mud and snow, less grip on asphalt.",
    ),
];

const MODELS: [Model; 4] = [Model::Korolla, Model::Nauris, Model::Vipera, Model::Brawler];

/// The car a new driver starts with.
pub(super) fn stock() -> Paint {
    Paint::basic(Model::Korolla, COLORS[0])
}

fn pick<T: Copy>(options: &[T], index: i32) -> T {
    options[index.clamp(0, options.len() as i32 - 1) as usize]
}

fn find<T>(options: &[T], matches: impl Fn(&T) -> bool) -> i32 {
    options.iter().position(matches).unwrap_or(0) as i32
}

/// `tune` with one stat (engine, handling, drift) at `value`. Points it needs beyond the
/// budget come off the other two, the higher one first.
fn retune(tune: Tune, stat: i32, value: i32) -> Tune {
    let value = value.clamp(0, i32::from(TUNE_MAX)) as u8;
    let (mut a, mut b) = match stat {
        0 => (tune.handling, tune.drift),
        1 => (tune.engine, tune.drift),
        _ => (tune.engine, tune.handling),
    };
    while value + a + b > TUNE_BUDGET {
        if a >= b {
            a -= 1;
        } else {
            b -= 1;
        }
    }
    let (engine, handling, drift) = match stat {
        0 => (value, a, b),
        1 => (a, value, b),
        _ => (a, b, value),
    };
    Tune {
        engine,
        handling,
        drift,
    }
}

/// Swatches and menus.
pub(super) fn palettes(s: &RaceState<'_>) {
    let swatches =
        |rgb: &[u32]| ModelRc::new(VecModel::from_iter(rgb.iter().map(|&rgb| color(rgb))));
    s.set_palette(swatches(&COLORS));
    s.set_accent_palette(swatches(&ACCENT_COLORS));
    s.set_wheel_palette(swatches(&WHEEL_COLORS));
    s.set_spoilers(ModelRc::new(VecModel::from_iter(
        SPOILERS.iter().map(|o| SharedString::from(o.1)),
    )));
    s.set_front_wings(ModelRc::new(VecModel::from_iter(
        FRONT_WINGS.iter().map(|o| SharedString::from(o.1)),
    )));
    s.set_tire_options(ModelRc::new(VecModel::from_iter(
        TIRES.iter().map(|o| SharedString::from(o.1)),
    )));
    s.set_tune_max(TUNE_MAX.into());
    s.set_tune_budget(TUNE_BUDGET.into());
}

pub(super) fn refresh(app: &Rc<ArcadeMenu>, game: &Rc<Game>) {
    let games = app.games();
    let weak = Rc::downgrade(game);
    app.spawn(async move { games.saved_cars().await }, move |_, result| {
        let Some(g) = weak.upgrade() else {
            return;
        };
        if let Ok(cars) = result {
            let names: Vec<slint::SharedString> =
                cars.iter().map(|c| c.name.clone().into()).collect();
            g.state()
                .set_saved_cars(ModelRc::new(VecModel::from(names)));
            *g.saved_cars.borrow_mut() = cars;
        }
    });
}

pub(super) fn wire(app: &Rc<ArcadeMenu>, game: &Rc<Game>) {
    on!(game, on_garage, |g| {
        let paint = g.paint();
        g.show_build(paint);
        g.send(Request::Garage(paint));
    });
    // A drag works from the tune it started with, so passing 10 on the way to 7 doesn't
    // cost the other stats anything.
    let grabbed = std::cell::Cell::new(Tune::default());
    on!(game, on_set_tune, |g, stat, value, start| {
        if start {
            grabbed.set(g.paint().tune);
        }
        let tune = retune(grabbed.get(), stat, value);
        if tune != g.paint().tune {
            show_tune(&g.state(), tune);
            let paint = g.paint();
            g.show_build(paint);
            g.send(Request::Garage(paint));
        }
    });
    on!(game, on_pick_preset_color, |g, i| {
        let idx = i.clamp(0, COLORS.len() as i32 - 1) as usize;
        let rgb = COLORS[idx];
        let s = g.state();
        s.set_paint(idx as i32);
        s.set_primary_r(((rgb >> 16) & 255) as f32);
        s.set_primary_g(((rgb >> 8) & 255) as f32);
        s.set_primary_b((rgb & 255) as f32);
        let paint = g.paint();
        g.show_build(paint);
        g.send(Request::Garage(paint));
    });
    on!(game, on_load_car, |g, idx| {
        if let Ok(i) = usize::try_from(idx)
            && let Some(saved) = g.saved_cars.borrow().get(i).cloned()
        {
            g.apply_paint_to_ui(saved.paint);
            g.state().set_car_name(saved.name.clone().into());
            g.state()
                .set_message(format!("Loaded car {}.", saved.name).into());
            g.send(Request::Garage(saved.paint));
        }
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_save_car(move |name| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        let car = SavedCar {
            name: name.to_string(),
            paint: g.paint(),
        };
        let games = app.games();
        let target = weak.clone();
        app.spawn(
            async move { games.save_car(car).await },
            move |app, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        g.state().set_message("Saved car to your garage.".into());
                        refresh(app, &g);
                    }
                    Err(e) => g.state().set_message(e.into()),
                }
            },
        );
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_delete_car(move |idx| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        let Ok(i) = usize::try_from(idx) else {
            return;
        };
        let Some(name) = g.saved_cars.borrow().get(i).map(|c| c.name.clone()) else {
            return;
        };
        let games = app.games();
        let target = weak.clone();
        app.spawn(
            async move { games.delete_car(name).await },
            move |app, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        g.state().set_message("Deleted car from garage.".into());
                        refresh(app, &g);
                    }
                    Err(e) => g.state().set_message(e.into()),
                }
            },
        );
    });
}

/// Where `value` lies between `low` and `high`, as a percentage.
fn share(value: f32, low: f32, high: f32) -> f32 {
    ((value - low) / (high - low) * 100.).clamp(0., 100.)
}

/// How the car behaves at speed for the front axle's share of the grip there.
fn balance(front: f32) -> &'static str {
    match front {
        f if f < 0.3 => "won't turn at speed",
        f if f < 0.42 => "understeers",
        f if f > 0.6 => "spins at speed",
        f if f > 0.5 => "oversteers",
        _ => "neutral",
    }
}

impl Game {
    pub(super) fn paint(&self) -> Paint {
        let s = self.state();
        let r = s.get_primary_r().round().clamp(0., 255.) as u32;
        let g = s.get_primary_g().round().clamp(0., 255.) as u32;
        let b = s.get_primary_b().round().clamp(0., 255.) as u32;
        Paint {
            model: pick(&MODELS, s.get_vehicle()),
            rgb: (r << 16) | (g << 8) | b,
            accent: pick(&ACCENT_COLORS, s.get_accent_index()),
            livery: pick(&LIVERIES, s.get_livery()),
            spoiler: pick(&SPOILERS, s.get_spoiler()).0,
            front_wing: pick(&FRONT_WINGS, s.get_front_wing()).0,
            wheel_rgb: pick(&WHEEL_COLORS, s.get_wheel_index()),
            number: s.get_car_number().clamp(0, 99) as u8,
            tune: Tune {
                engine: s.get_tune_engine().clamp(0, TUNE_MAX as i32) as u8,
                handling: s.get_tune_handling().clamp(0, TUNE_MAX as i32) as u8,
                drift: s.get_tune_drift().clamp(0, TUNE_MAX as i32) as u8,
            },
            tires: pick(&TIRES, s.get_tire_choice()).0,
        }
        .normalized()
    }

    fn apply_paint_to_ui(&self, paint: Paint) {
        let paint = paint.normalized();
        let s = self.state();
        s.set_vehicle(find(&MODELS, |v| *v == paint.model));
        s.set_paint(
            COLORS
                .iter()
                .position(|&c| c == paint.rgb)
                .map_or(-1, |i| i as i32),
        );
        s.set_primary_r(((paint.rgb >> 16) & 255) as f32);
        s.set_primary_g(((paint.rgb >> 8) & 255) as f32);
        s.set_primary_b((paint.rgb & 255) as f32);
        s.set_accent_index(find(&ACCENT_COLORS, |v| *v == paint.accent));
        s.set_wheel_index(find(&WHEEL_COLORS, |v| *v == paint.wheel_rgb));
        s.set_livery(find(&LIVERIES, |v| *v == paint.livery));
        s.set_spoiler(find(&SPOILERS, |v| v.0 == paint.spoiler));
        s.set_front_wing(find(&FRONT_WINGS, |v| v.0 == paint.front_wing));
        s.set_car_number(paint.number as i32);
        s.set_tire_choice(find(&TIRES, |v| v.0 == paint.tires));
        show_tune(&s, paint.tune);
        self.show_build(paint);
    }

    /// Preview the car and measure it with the simulation's own numbers.
    pub(super) fn show_build(&self, paint: Paint) {
        let paint = paint.normalized();
        self.state()
            .set_preview(art::car(paint, dents::Wear::default()));
        describe(&self.state(), paint);
    }
}

fn show_tune(s: &RaceState<'_>, tune: Tune) {
    s.set_tune_engine(tune.engine.into());
    s.set_tune_handling(tune.handling.into());
    s.set_tune_drift(tune.drift.into());
}

pub(super) fn describe(s: &RaceState<'_>, paint: Paint) {
    let now = stats(paint);
    s.set_stat_speed(share(now.top_speed, 112., 142.));
    s.set_speed_text(format!("Top  {:.0} km/h", now.top_speed * 3.6).into());
    s.set_stat_accel(share(now.sprint, 1.3, 0.6));
    s.set_accel_text(format!("0–100  {:.1} s", now.sprint).into());
    s.set_stat_grip(share(now.cornering, 60., 135.));
    s.set_grip_text(format!("Grip  {:.1} g", now.cornering / 9.81).into());
    s.set_stat_drift(share(now.drift, 0.4, 1.45));
    s.set_drift_text(format!("Drift  {:.0}%", now.drift * 100.).into());
    s.set_balance(now.balance);
    s.set_balance_text(balance(now.balance).into());
    let rear = pick(&SPOILERS, find(&SPOILERS, |o| o.0 == paint.spoiler));
    let front = pick(
        &FRONT_WINGS,
        find(&FRONT_WINGS, |o| o.0 == paint.front_wing),
    );
    let tires = pick(&TIRES, find(&TIRES, |o| o.0 == paint.tires));
    s.set_tire_note(tires.2.into());
    s.set_spoiler_note(format!("Rear: {}", rear.2).into());
    s.set_front_wing_note(format!("Front: {}", front.2).into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wing_can_be_picked_and_shown_again() {
        use FrontWing as F;
        use Spoiler as S;
        for v in [
            S::None,
            S::Lip,
            S::GtWing,
            S::Ducktail,
            S::LowDrag,
            S::SwanNeck,
            S::Biplane,
        ] {
            assert_eq!(pick(&SPOILERS, find(&SPOILERS, |o| o.0 == v)).0, v);
        }
        for v in [
            F::None,
            F::Splitter,
            F::Canards,
            F::LowDrag,
            F::HighDownforce,
        ] {
            assert_eq!(pick(&FRONT_WINGS, find(&FRONT_WINGS, |o| o.0 == v)).0, v);
        }
    }

    #[test]
    fn raising_a_stat_takes_points_from_the_others() {
        let tune = |engine, handling, drift| Tune {
            engine,
            handling,
            drift,
        };
        let stock = Tune::default();
        assert_eq!(retune(stock, 0, 10), tune(10, 4, 4));
        assert_eq!(retune(stock, 1, 7), tune(5, 7, 6));
        assert_eq!(retune(stock, 2, 99), tune(4, 4, 10));
        assert_eq!(retune(stock, 2, -3), tune(6, 6, 0));
        assert_eq!(retune(tune(10, 8, 0), 2, 1), tune(9, 8, 1));
        assert_eq!(retune(tune(2, 3, 4), 0, 10), tune(10, 3, 4));
        for stat in 0..3 {
            for value in 0..=i32::from(TUNE_MAX) {
                let paint = Paint {
                    tune: retune(tune(10, 4, 4), stat, value),
                    ..self::stock()
                };
                assert_eq!(paint.normalized(), paint, "always a legal build");
            }
        }
    }

    #[test]
    fn both_tires_can_be_picked_and_shown_again() {
        for tires in [Tires::Road, Tires::OffRoad] {
            assert_eq!(pick(&TIRES, find(&TIRES, |o| o.0 == tires)).0, tires);
        }
    }

    #[test]
    fn gauges_read_better_as_full() {
        assert!(share(1.5, 4., 1.3) > share(3., 4., 1.3));
        assert_eq!((share(200., 75., 105.), share(0., 75., 105.)), (100., 0.));
        assert_eq!(balance(0.45), "neutral");
        let verdict = |spoiler, front_wing| {
            balance(
                stats(Paint {
                    spoiler,
                    front_wing,
                    ..stock()
                })
                .balance,
            )
        };
        use {FrontWing as F, Spoiler as S};
        assert_eq!(verdict(S::None, F::None), "neutral");
        assert_eq!(verdict(S::Biplane, F::HighDownforce), "neutral");
        assert_eq!(verdict(S::None, F::HighDownforce), "spins at speed");
        assert_eq!(verdict(S::Biplane, F::None), "won't turn at speed");
    }
}
