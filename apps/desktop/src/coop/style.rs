//! The Style tab: the look draft (name, feathers, breed, egg style, pattern, hat; sent with
//! `Customize` on Save)
//! and the cluck recorder.

use std::rc::Rc;
use std::time::Duration;

use mumina_chicken::{
    BREEDS, Chicken, CoopRequest, EGG_STYLES, HatId, Look, MAX_CHICKEN_NAME_CHARS, PATTERN_PALETTE,
    Stage, breed_info, egg_style_info, element_of,
};
use mumina_games_client::{CLUCK_MAX, CluckRecording};

use super::{art, state, text, toast};
use crate::app::ArcadeMenu;

/// Level meter refresh while recording.
const METER_TICK: Duration = Duration::from_millis(50);

/// The editable part of a chicken's look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    pub name: String,
    pub color: u32,
    pub pattern: Vec<u8>,
    pub hat: Option<HatId>,
    pub breed: u8,
    pub egg_style: u8,
}

impl Fields {
    fn of(c: &Chicken) -> Self {
        Self {
            name: c.name.clone(),
            color: c.color & 0xFF_FFFF,
            pattern: c.pattern.clone(),
            hat: c.hat,
            breed: c.breed,
            egg_style: c.egg_style,
        }
    }

    /// The name as sent: trimmed and cut to the limit.
    fn clean_name(&self) -> String {
        self.name
            .trim()
            .chars()
            .take(MAX_CHICKEN_NAME_CHARS)
            .collect()
    }
}

/// Cached key of the look last rendered into `CoopState` (preview + pattern canvas).
#[derive(Clone, Debug, PartialEq, Eq)]
struct LookKey {
    color: u32,
    pattern: Vec<u8>,
    hat: Option<HatId>,
    breed: u8,
    egg_style: u8,
    stage: Option<StageKey>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum StageKey {
    Egg(u8),
    Chicken(u8),
}

impl StageKey {
    fn from_stage(stage: Option<Stage>) -> Option<Self> {
        stage.map(|s| match s {
            Stage::Egg { progress } => Self::Egg((progress * 100.0).round() as u8),
            Stage::Chicken { level } => Self::Chicken(level),
        })
    }
}

#[derive(Default)]
pub struct Draft {
    fields: Fields,
    /// The saved look the draft started from.
    base: Option<Fields>,
    /// My chicken's stage (the preview grows with it).
    stage: Option<Stage>,
    /// Last look rendered into `preview` / `pattern_canvas`, to skip redundant re-renders.
    rendered: Option<LookKey>,
    /// Owned hats, to drop a worn one that was lost.
    owned: Vec<HatId>,
    /// The cell painted last in the current stroke.
    stroke: Option<(usize, usize)>,
}

impl Draft {
    fn dirty(&self) -> bool {
        self.base.as_ref().is_some_and(|b| *b != self.fields)
    }
}

#[derive(Default)]
pub struct Cluck {
    recording: Option<CluckRecording>,
    take: Option<Vec<u8>>,
    finishing: bool,
}

/// Follow the saved chicken: an unchanged draft takes the new look; a lost hat comes off.
pub fn sync(l: &mut super::Local, me: &Chicken) {
    let d = &mut l.draft;
    let base = Fields::of(me);
    if d.base.as_ref() != Some(&base) {
        if !d.dirty() {
            d.fields = base.clone();
        }
        d.base = Some(base);
    }
    d.owned.clone_from(&me.hats);
    if d.fields.hat.is_some_and(|h| !me.hats.contains(&h)) {
        d.fields.hat = None;
    }
    d.stage = Some(Look::of(me).stage);
}

/// Everything the Style tab shows.
pub fn show(app: &Rc<ArcadeMenu>, l: &mut super::Local) {
    let st = state(app);
    let name = l.draft.fields.name.as_str();
    if st.get_draft_name() != name {
        st.set_draft_name(name.into());
    }
    st.set_draft_hat(l.draft.fields.hat.map_or(-1, i32::from));
    st.set_style_locked(
        l.view
            .battle
            .as_ref()
            .is_some_and(|b| !matches!(b.phase, mumina_chicken::BattlePhase::Over { .. })),
    );
    let c = &l.cluck;
    st.set_recording(c.recording.is_some());
    st.set_has_take(c.take.is_some());
    look(app, &mut l.draft);
}

/// The look-dependent parts: preview, pattern canvas, type text and dirty flag.
fn look(app: &Rc<ArcadeMenu>, d: &mut Draft) {
    let st = state(app);
    let f = &d.fields;
    let element = element_of(f.color);
    st.set_draft_color(text::color(f.color));
    st.set_draft_type_text(text::type_text(f.color).into());
    st.set_draft_type_color(text::color(element.color()));
    st.set_draft_dirty(d.dirty());
    let breed = breed_info(f.breed);
    st.set_draft_breed_name(breed.name.into());
    st.set_draft_breed_text(breed.description.into());
    st.set_draft_breed_count(count(f.breed, BREEDS.len()).into());
    let egg = egg_style_info(f.egg_style);
    st.set_draft_egg_name(egg.name.into());
    st.set_draft_egg_text(egg.description.into());
    st.set_draft_egg_count(count(f.egg_style, EGG_STYLES.len()).into());
    let key = LookKey {
        color: f.color,
        pattern: f.pattern.clone(),
        hat: f.hat,
        breed: f.breed,
        egg_style: f.egg_style,
        stage: StageKey::from_stage(d.stage),
    };
    if d.rendered.as_ref() != Some(&key) {
        let stage = d.stage.unwrap_or(Stage::Chicken { level: 1 });
        let look = Look {
            color: f.color,
            pattern: &f.pattern,
            hat: f.hat,
            stage,
            facing_left: false,
            breed: f.breed,
            egg_style: f.egg_style,
        };
        st.set_pattern_canvas(art::canvas(&f.pattern, f.color));
        st.set_preview(art::sprite(&look));
        st.set_breed_preview(art::sprite(&Look {
            hat: None,
            stage: Stage::Chicken {
                level: grown_level(stage),
            },
            ..look
        }));
        st.set_egg_preview(art::sprite(&Look {
            hat: None,
            stage: Stage::Egg { progress: 0.0 },
            ..look
        }));
        d.rendered = Some(key);
    }
}

/// "3 / 12" for catalog entry `id` (unknown ids show as the first entry, like the art).
fn count(id: u8, len: usize) -> String {
    let i = if usize::from(id) < len {
        usize::from(id)
    } else {
        0
    };
    format!("{} / {len}", i + 1)
}

/// The next catalog entry `delta` steps from `id`, wrapping around.
fn step(id: u8, delta: i32, len: usize) -> u8 {
    let len = len.clamp(1, 256) as i32;
    let i = if i32::from(id) < len {
        i32::from(id)
    } else {
        0
    };
    (i + delta).rem_euclid(len) as u8
}

/// The level the breed thumbnail shows: the chicken's own once grown, else a grown-up.
fn grown_level(stage: Stage) -> u8 {
    match stage {
        Stage::Chicken { level } => level.max(40),
        Stage::Egg { .. } => 40,
    }
}

/// Change the draft and refresh what depends on it.
fn edit(app: &Rc<ArcadeMenu>, change: impl FnOnce(&mut Draft) -> bool) {
    let mut l = app.model.coop.local.borrow_mut();
    if change(&mut l.draft) {
        look(app, &mut l.draft);
    }
}

pub fn install(app: &Rc<ArcadeMenu>) {
    let st = state(app);
    st.set_record_time(record_time(Duration::ZERO).into());
    let weak = Rc::downgrade(app);
    st.on_set_name(move |name| {
        if let Some(app) = weak.upgrade() {
            edit(&app, |d| {
                d.fields.name = name.to_string();
                true
            });
        }
    });
    let weak = Rc::downgrade(app);
    st.on_set_color(move |c| {
        if let Some(app) = weak.upgrade() {
            edit(&app, |d| {
                d.fields.color = text::rgb(c);
                true
            });
        }
    });
    let weak = Rc::downgrade(app);
    st.on_step_breed(move |delta| {
        if let Some(app) = weak.upgrade() {
            edit(&app, |d| {
                d.fields.breed = step(d.fields.breed, delta, BREEDS.len());
                true
            });
        }
    });
    let weak = Rc::downgrade(app);
    st.on_step_egg(move |delta| {
        if let Some(app) = weak.upgrade() {
            edit(&app, |d| {
                d.fields.egg_style = step(d.fields.egg_style, delta, EGG_STYLES.len());
                true
            });
        }
    });
    let weak = Rc::downgrade(app);
    st.on_paint(move |x, y, pressed| {
        if let Some(app) = weak.upgrade() {
            let value = state(&app)
                .get_paint_index()
                .clamp(0, PATTERN_PALETTE.len() as i32) as u8;
            edit(&app, |d| {
                if !pressed {
                    d.stroke = None;
                    return false;
                }
                let cell = art::cell_at(x, y);
                let changed = art::paint(&mut d.fields.pattern, d.stroke, cell, value);
                d.stroke = Some(cell);
                changed
            });
        }
    });
    let weak = Rc::downgrade(app);
    st.on_clear_pattern(move || {
        if let Some(app) = weak.upgrade() {
            edit(&app, |d| !std::mem::take(&mut d.fields.pattern).is_empty());
        }
    });
    let weak = Rc::downgrade(app);
    st.on_wear(move |hat| {
        if let Some(app) = weak.upgrade() {
            let hat = u8::try_from(hat).ok();
            edit(&app, |d| {
                if hat.is_some_and(|h| !d.owned.contains(&h)) {
                    return false;
                }
                d.fields.hat = hat;
                true
            });
            state(&app).set_draft_hat(hat.map_or(-1, i32::from));
        }
    });
    let weak = Rc::downgrade(app);
    st.on_save_style(move || {
        if let Some(app) = weak.upgrade() {
            let f = app.model.coop.local.borrow().draft.fields.clone();
            let name = f.clean_name();
            if name.is_empty() {
                toast(&app, "Give your chicken a name first.", 2);
                return;
            }
            super::send(
                &app,
                CoopRequest::Customize {
                    name,
                    color: f.color,
                    pattern: f.pattern,
                    hat: f.hat,
                    breed: f.breed,
                    egg_style: f.egg_style,
                },
            );
        }
    });
    let weak = Rc::downgrade(app);
    st.on_revert_style(move || {
        if let Some(app) = weak.upgrade() {
            let mut l = app.model.coop.local.borrow_mut();
            if let Some(base) = l.draft.base.clone() {
                l.draft.fields = base;
                show(&app, &mut l);
            }
        }
    });
    let weak = Rc::downgrade(app);
    st.on_record(move || {
        if let Some(app) = weak.upgrade() {
            record(&app);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_stop_record(move || {
        if let Some(app) = weak.upgrade() {
            stop(&app);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_play_cluck(move || {
        if let Some(app) = weak.upgrade() {
            let (take, me) = {
                let l = app.model.coop.local.borrow();
                (l.cluck.take.clone(), l.view.me.as_ref().map(|c| c.pubkey))
            };
            match (take, me) {
                (Some(take), _) => app.games().play_cluck(&take),
                (None, Some(me)) => super::play_cluck(&app, me),
                _ => {}
            }
        }
    });
    let weak = Rc::downgrade(app);
    st.on_save_cluck(move || {
        if let Some(app) = weak.upgrade() {
            let take = app.model.coop.local.borrow_mut().cluck.take.take();
            if let Some(data) = take {
                let saved = super::send(&app, CoopRequest::SetCluck { data: data.clone() });
                let st = state(&app);
                if saved {
                    st.set_cluck_text("Cluck saved.".into());
                } else {
                    app.model.coop.local.borrow_mut().cluck.take = Some(data);
                }
                st.set_has_take(!saved);
            }
        }
    });
    let weak = Rc::downgrade(app);
    st.on_remove_cluck(move || {
        if let Some(app) = weak.upgrade()
            && super::send(&app, CoopRequest::SetCluck { data: Vec::new() })
        {
            state(&app).set_cluck_text("Cluck removed.".into());
        }
    });
}

fn record_time(elapsed: Duration) -> String {
    format!(
        "{:.1} s / {:.1} s",
        elapsed.as_secs_f32(),
        CLUCK_MAX.as_secs_f32()
    )
}

/// Input level in dBFS as a 0..=1 meter reading (−60 dB and below is empty).
fn meter_level(db: f32) -> f32 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

fn record(app: &Rc<ArcadeMenu>) {
    {
        let l = app.model.coop.local.borrow();
        if l.cluck.recording.is_some() || l.cluck.finishing {
            return;
        }
    }
    let recording = match app.games().record_cluck() {
        Ok(r) => r,
        Err(e) => {
            toast(app, &e.to_string(), 2);
            return;
        }
    };
    app.model.coop.local.borrow_mut().cluck.recording = Some(recording);
    let st = state(app);
    st.set_recording(true);
    st.set_record_level(0.0);
    st.set_record_fraction(0.0);
    st.set_record_time(record_time(Duration::ZERO).into());
    st.set_cluck_text("Recording… cluck now!".into());
    let weak = Rc::downgrade(app);
    app.model
        .coop
        .meter
        .start(slint::TimerMode::Repeated, METER_TICK, move || {
            if let Some(app) = weak.upgrade() {
                meter(&app);
            }
        });
}

fn meter(app: &Rc<ArcadeMenu>) {
    let reading = {
        let l = app.model.coop.local.borrow();
        l.cluck
            .recording
            .as_ref()
            .map(|r| (r.level_db(), r.elapsed(), r.error()))
    };
    let Some((db, elapsed, error)) = reading else {
        app.model.coop.meter.stop();
        return;
    };
    if let Some(e) = error {
        cancel_recording(app);
        toast(app, &e, 2);
        return;
    }
    let st = state(app);
    st.set_record_level(meter_level(db));
    st.set_record_time(record_time(elapsed).into());
    st.set_record_fraction(elapsed.as_secs_f32() / CLUCK_MAX.as_secs_f32());
    if elapsed >= CLUCK_MAX {
        stop(app);
    }
}

/// Stop recording and encode the take off the UI thread.
fn stop(app: &Rc<ArcadeMenu>) {
    app.model.coop.meter.stop();
    let recording = {
        let mut l = app.model.coop.local.borrow_mut();
        let r = l.cluck.recording.take();
        l.cluck.finishing = r.is_some();
        r
    };
    let st = state(app);
    st.set_recording(false);
    st.set_record_level(0.0);
    let Some(recording) = recording else {
        return;
    };
    let secs = recording.elapsed().as_secs_f32();
    st.set_cluck_text("Encoding…".into());
    app.spawn(
        async move { tokio::task::spawn_blocking(move || recording.finish()).await },
        move |app, res| {
            app.model.coop.local.borrow_mut().cluck.finishing = false;
            let st = state(app);
            match res {
                Ok(Ok(data)) => {
                    app.model.coop.local.borrow_mut().cluck.take = Some(data);
                    st.set_has_take(true);
                    st.set_cluck_text(
                        format!("New take, {secs:.1} s. Play it, then Save to keep it.").into(),
                    );
                }
                Ok(Err(e)) => {
                    st.set_cluck_text("".into());
                    toast(app, &e.to_string(), 2);
                }
                Err(e) => {
                    st.set_cluck_text("".into());
                    toast(app, &format!("Couldn't finish the recording: {e}"), 2);
                }
            }
        },
    );
}

/// Drop a recording in progress (closing the window, a microphone error).
pub fn cancel_recording(app: &Rc<ArcadeMenu>) {
    app.model.coop.meter.stop();
    let dropped = app.model.coop.local.borrow_mut().cluck.recording.take();
    if dropped.is_some() {
        let st = state(app);
        st.set_recording(false);
        st.set_record_level(0.0);
        st.set_cluck_text("".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_and_time_text() {
        assert_eq!(meter_level(-100.0), 0.0);
        assert_eq!(meter_level(-30.0), 0.5);
        assert_eq!(meter_level(6.0), 1.0);
        assert_eq!(record_time(Duration::from_millis(1300)), "1.3 s / 2.0 s");
    }

    #[test]
    fn catalog_steps_wrap_and_count() {
        assert_eq!(step(0, -1, 12), 11);
        assert_eq!(step(11, 1, 12), 0);
        assert_eq!(step(3, 1, 12), 4);
        assert_eq!(
            step(200, 1, 12),
            1,
            "unknown ids start from the first entry"
        );
        assert_eq!(count(2, 12), "3 / 12");
        assert_eq!(count(99, 12), "1 / 12");
        assert_eq!(grown_level(Stage::Egg { progress: 0.5 }), 40);
        assert_eq!(grown_level(Stage::Chicken { level: 70 }), 70);
    }

    #[test]
    fn saved_breed_and_egg_style_seed_the_draft() {
        let c = Chicken {
            breed: 6,
            egg_style: 9,
            ..Chicken::default()
        };
        let f = Fields::of(&c);
        assert_eq!((f.breed, f.egg_style), (6, 9));
        let mut d = Draft {
            base: Some(f.clone()),
            fields: f,
            ..Draft::default()
        };
        assert!(!d.dirty());
        d.fields.breed = step(d.fields.breed, 1, BREEDS.len());
        assert!(d.dirty(), "changing the breed is an unsaved change");
    }

    #[test]
    fn drafts_follow_the_saved_look_until_edited() {
        let mut d = Draft::default();
        let base = Fields {
            name: "Nugget".into(),
            color: 0xD8352A,
            ..Fields::default()
        };
        d.base = Some(base.clone());
        d.fields = base.clone();
        assert!(!d.dirty());
        d.fields.name = "  Nugget the Great but far too long a name  ".into();
        assert!(d.dirty());
        assert_eq!(
            d.fields.clean_name().chars().count(),
            MAX_CHICKEN_NAME_CHARS
        );
        assert!(d.fields.clean_name().starts_with("Nugget"));
    }
}
