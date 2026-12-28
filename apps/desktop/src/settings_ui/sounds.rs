//! Settings > Sounds: the list of cues, recording and importing sounds, and sound packs.
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ClientError, SOUND_GROUPS, SOUND_MAX, SoundClip, SoundCue, SoundOrigin,
    SoundPack, SoundRecording, SoundView, SoundsView,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::{settings_error, strings};
use crate::app::SettingsPresenter;
use crate::view::meter_level;
use crate::{MakePhase, SoundDialog, SoundGroupRow, SoundRow, SoundsState};

/// Level meter and countdown refresh while recording.
const METER_TICK: Duration = Duration::from_millis(50);
/// Bars of the drawn waveform.
const PEAKS: usize = 72;

#[derive(Default)]
pub(super) struct SoundsUi {
    /// Ids behind the pack list, without "no pack".
    pub(super) packs: Vec<String>,
    /// The cue a sound is being made for.
    cue: Option<SoundCue>,
    recording: Option<SoundRecording>,
    clip: Option<SoundClip>,
    meter: slint::Timer,
    /// Counts dialogs, so that work for a closed one is dropped.
    pub(super) dialog: u32,
    /// The pack waiting for the user's answer.
    pub(super) pack: Option<SoundPack>,
    pub(super) exported: Option<PathBuf>,
}

pub(super) fn state(app: &SettingsPresenter) -> SoundsState<'_> {
    app.ui.global::<SoundsState>()
}

/// Connect a callback of `SoundsState` to code that gets the app.
macro_rules! on {
    ($app_rc:ident, $set:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
        let weak = Rc::downgrade($app_rc);
        state($app_rc).$set(move |$($arg),*| {
            if let Some($app) = weak.upgrade() {
                $body
            }
        });
    }};
}
pub(super) use on;

pub(super) fn install(app: &Rc<SettingsPresenter>) {
    on!(app, on_play, |app, cue| with_cue(cue, |c| app
        .ctrl
        .preview_sound(c)));
    on!(app, on_set_enabled, |app, cue, on| with_cue(cue, |c| run(
        &app,
        move |ctrl| async move { ctrl.set_sound_enabled(c, on).await }
    )));
    on!(app, on_set_volume, |app, cue, pct| with_cue(cue, |c| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0 to 200
        let pct = pct.round().max(0.0) as u16;
        run(&app, move |ctrl| async move {
            ctrl.set_sound_volume(c, pct).await?;
            ctrl.preview_sound(c);
            Ok(())
        });
    }));
    on!(app, on_reset, |app, cue| with_cue(cue, |c| run(
        &app,
        move |ctrl| async move { ctrl.reset_sound(c).await }
    )));
    on!(app, on_open_recorder, |app, cue| with_cue(cue, |c| {
        make(&app, c, false);
    }));
    on!(app, on_import_file, |app, cue| with_cue(cue, |c| {
        import_file(&app, c)
    }));
    on!(app, on_record, |app| record(&app));
    on!(app, on_stop, |app| finish(&app));
    on!(app, on_play_clip, |app| {
        if let Some(clip) = &app.model.borrow().sounds.clip {
            app.ctrl.preview_clip(clip);
        }
    });
    on!(app, on_keep_clip, |app| keep(&app));
    on!(app, on_reset_all, |app| {
        close(&app);
        run(&app, |ctrl| async move { ctrl.reset_all_sounds().await });
    });
    on!(app, on_close, |app| close(&app));
}

/// A cue as the UI numbers it.
fn with_cue(id: i32, f: impl FnOnce(SoundCue)) {
    if let Some(cue) = usize::try_from(id)
        .ok()
        .and_then(|i| SoundCue::ALL.get(i).copied())
    {
        f(cue);
    }
}

/// Change something about the sounds, then show how they are now.
pub(super) fn run<F>(
    app: &Rc<SettingsPresenter>,
    work: impl FnOnce(std::sync::Arc<ClientController>) -> F,
) where
    F: Future<Output = Result<(), ClientError>> + Send + 'static,
{
    state(app).set_busy(true);
    app.spawn(work(app.ctrl()), |app, res| {
        state(app).set_busy(false);
        if let Err(e) = res {
            settings_error(app, e.to_string());
        }
        load(app);
    });
}

/// Fetch the sounds and packs and show them.
pub(super) fn load(app: &Rc<SettingsPresenter>) {
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.sounds().await }, |app, view| {
        show(app, view);
    });
}

fn show(app: &Rc<SettingsPresenter>, view: SoundsView) {
    let st = state(app);
    let mut names = vec!["No sound pack".to_string()];
    names.extend(view.packs.iter().map(|p| {
        let by = if p.author.is_empty() {
            String::new()
        } else {
            format!(" by {}", p.author)
        };
        let s = if p.sounds == 1 { "" } else { "s" };
        format!("{}{by} ({} sound{s})", p.name, p.sounds)
    }));
    let active = view
        .packs
        .iter()
        .position(|p| Some(&p.id) == view.active_pack.as_ref())
        .map_or(0, |i| i + 1);
    st.set_packs(strings(names));
    st.set_pack_index(i32::try_from(active).unwrap_or(0));
    app.model.borrow_mut().sounds.packs = view.packs.into_iter().map(|p| p.id).collect();
    let custom = |s: &&SoundView| s.origin != SoundOrigin::Bundled;
    st.set_custom_count(count(view.sounds.iter().filter(custom).count()));
    let groups = st.get_groups();
    if groups.row_count() == SOUND_GROUPS.len() {
        update_groups(&groups, &view.sounds);
    } else {
        st.set_groups(ModelRc::new(VecModel::from(groups_of(&view.sounds))));
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn row(s: &SoundView) -> SoundRow {
    SoundRow {
        cue: s.cue as i32,
        name: s.cue.label().into(),
        enabled: s.enabled,
        volume: s.volume_pct.into(),
        origin: match s.origin {
            SoundOrigin::Bundled => 0,
            SoundOrigin::Pack => 1,
            SoundOrigin::Own => 2,
        },
    }
}

/// The rows of each group; `sounds` is in the order of the groups.
fn rows(sounds: &[SoundView]) -> impl Iterator<Item = (&'static str, Vec<SoundRow>)> {
    SOUND_GROUPS.iter().map(|g| {
        let rows = sounds
            .iter()
            .filter(|s| g.cues.contains(&s.cue))
            .map(row)
            .collect();
        (g.title, rows)
    })
}

fn customised(rows: &[SoundRow]) -> i32 {
    count(rows.iter().filter(|r| r.origin != 0).count())
}

fn groups_of(sounds: &[SoundView]) -> Vec<SoundGroupRow> {
    rows(sounds)
        .map(|(title, rows)| SoundGroupRow {
            title: title.into(),
            custom: customised(&rows),
            sounds: ModelRc::new(VecModel::from(rows)),
        })
        .collect()
}

/// Change only the rows that differ, so nothing under the pointer is built anew.
fn update_groups(groups: &ModelRc<SoundGroupRow>, sounds: &[SoundView]) {
    for (g, (_, rows)) in rows(sounds).enumerate() {
        let Some(mut group) = groups.row_data(g) else {
            continue;
        };
        let custom = customised(&rows);
        for (i, new) in rows.into_iter().enumerate() {
            if group.sounds.row_data(i).as_ref() != Some(&new) {
                group.sounds.set_row_data(i, new);
            }
        }
        if group.custom != custom {
            group.custom = custom;
            groups.set_row_data(g, group);
        }
    }
}

/// Open a dialog with nothing left from the last one. Returns its number.
pub(super) fn open_dialog(app: &SettingsPresenter, dialog: SoundDialog) -> u32 {
    let number = {
        let mut st = app.model.borrow_mut();
        let ui = &mut st.sounds;
        ui.meter.stop();
        ui.recording = None;
        ui.clip = None;
        ui.pack = None;
        ui.dialog += 1;
        ui.dialog
    };
    let st = state(app);
    st.set_dialog_error(SharedString::new());
    st.set_dialog(dialog);
    number
}

pub(super) fn is_open(app: &SettingsPresenter, number: u32) -> bool {
    app.model.borrow().sounds.dialog == number
}

/// Close the open dialog, dropping a take that isn't kept.
pub(super) fn close(app: &SettingsPresenter) {
    if state(app).get_dialog() != SoundDialog::None {
        open_dialog(app, SoundDialog::None);
    }
}

pub(super) fn dialog_error(app: &SettingsPresenter, e: &str) {
    app.sound(SoundCue::Fail);
    state(app).set_dialog_error(e.into());
}

/// Open the dialog that makes a sound for `cue`.
fn make(app: &Rc<SettingsPresenter>, cue: SoundCue, from_file: bool) -> u32 {
    let number = open_dialog(app, SoundDialog::Make);
    app.model.borrow_mut().sounds.cue = Some(cue);
    let st = state(app);
    st.set_from_file(from_file);
    st.set_cue_name(cue.label().into());
    st.set_phase(if from_file {
        MakePhase::Busy
    } else {
        MakePhase::Ready
    });
    st.set_in_call(
        app.snapshot()
            .is_some_and(|s| s.current_channel_id.is_some()),
    );
    number
}

fn record(app: &Rc<SettingsPresenter>) {
    let recording = match app.ctrl.record_sound() {
        Ok(r) => r,
        Err(e) => return dialog_error(app, &e.to_string()),
    };
    let st = state(app);
    st.set_dialog_error(SharedString::new());
    st.set_level(0.0);
    st.set_elapsed(0.0);
    st.set_left(SOUND_MAX.as_secs_f32());
    st.set_phase(MakePhase::Recording);
    let weak = Rc::downgrade(app);
    let mut state = app.model.borrow_mut();
    let ui = &mut state.sounds;
    ui.clip = None;
    ui.recording = Some(recording);
    ui.meter
        .start(slint::TimerMode::Repeated, METER_TICK, move || {
            if let Some(app) = weak.upgrade() {
                tick(&app);
            }
        });
}

/// Show how the recording goes, and stop it when time is up.
fn tick(app: &Rc<SettingsPresenter>) {
    let (level, elapsed, error) = {
        let st = app.model.borrow();
        let Some(r) = &st.sounds.recording else {
            return;
        };
        (r.level_db(), r.elapsed(), r.error())
    };
    if let Some(e) = error {
        let ui = &mut app.model.borrow_mut().sounds;
        ui.meter.stop();
        ui.recording = None;
        state(app).set_phase(MakePhase::Ready);
        return dialog_error(app, &e);
    }
    let st = state(app);
    st.set_level(meter_level(level));
    st.set_elapsed(elapsed.as_secs_f32() / SOUND_MAX.as_secs_f32());
    st.set_left(SOUND_MAX.saturating_sub(elapsed).as_secs_f32());
    // The recorder stops a few samples short of the limit.
    if elapsed + Duration::from_millis(5) >= SOUND_MAX {
        finish(app);
    }
}

fn finish(app: &Rc<SettingsPresenter>) {
    let (recording, number) = {
        let mut st = app.model.borrow_mut();
        let ui = &mut st.sounds;
        ui.meter.stop();
        (ui.recording.take(), ui.dialog)
    };
    let Some(recording) = recording else { return };
    state(app).set_phase(MakePhase::Busy);
    app.spawn(
        async move {
            tokio::task::spawn_blocking(move || recording.finish())
                .await
                .unwrap_or_else(|e| Err(ClientError::Sound(e.to_string())))
        },
        move |app, res| review(app, number, res),
    );
}

fn import_file(app: &Rc<SettingsPresenter>, cue: SoundCue) {
    app.spawn(
        crate::dialogs::pick_file("Choose an audio file"),
        move |app, picked| {
            let Some(path) = picked else { return };
            let number = make(app, cue, true);
            let ctrl = app.ctrl();
            app.spawn(
                async move { ctrl.import_sound(path).await },
                move |app, res| review(app, number, res),
            );
        },
    );
}

/// Let the user hear the new sound before keeping it.
fn review(app: &Rc<SettingsPresenter>, number: u32, res: Result<SoundClip, ClientError>) {
    if !is_open(app, number) {
        return;
    }
    let st = state(app);
    match res {
        Ok(clip) => {
            st.set_peaks(ModelRc::new(VecModel::from(clip.peaks(PEAKS))));
            st.set_clip_text(clip_text(&clip).into());
            st.set_phase(MakePhase::Review);
            app.ctrl.preview_clip(&clip);
            app.model.borrow_mut().sounds.clip = Some(clip);
        }
        Err(e) => {
            st.set_phase(MakePhase::Ready);
            dialog_error(app, &e.to_string());
        }
    }
}

fn clip_text(clip: &SoundClip) -> String {
    let cut = if clip.truncated() {
        " Only the beginning is used, because the file is longer."
    } else {
        ""
    };
    format!("{:.1} seconds.{cut}", clip.seconds())
}

fn keep(app: &Rc<SettingsPresenter>) {
    let (cue, clip) = {
        let mut st = app.model.borrow_mut();
        let ui = &mut st.sounds;
        (ui.cue, ui.clip.take())
    };
    close(app);
    if let (Some(cue), Some(clip)) = (cue, clip) {
        run(app, move |ctrl| async move {
            ctrl.set_custom_sound(cue, clip).await?;
            // Somebody who gives a silent cue a sound wants to hear it.
            ctrl.set_sound_enabled(cue, true).await
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(origin: SoundOrigin) -> Vec<SoundView> {
        SOUND_GROUPS
            .iter()
            .flat_map(|g| g.cues)
            .map(|&cue| SoundView {
                cue,
                enabled: true,
                volume_pct: 100,
                origin,
            })
            .collect()
    }

    #[test]
    fn every_sound_has_a_row_and_only_changed_rows_are_touched() {
        let groups = ModelRc::new(VecModel::from(groups_of(&view(SoundOrigin::Bundled))));
        let total: usize = groups.iter().map(|g| g.sounds.row_count()).sum();
        assert_eq!(total, SoundCue::COUNT - 1);
        let mut sounds = view(SoundOrigin::Bundled);
        sounds[1].origin = SoundOrigin::Own;
        sounds[1].volume_pct = 40;
        let before = groups.row_data(0).unwrap().sounds;
        update_groups(&groups, &sounds);
        let group = groups.row_data(0).unwrap();
        assert_eq!(group.sounds, before, "the same model, changed in place");
        let changed = group.sounds.row_data(1).unwrap();
        assert_eq!((changed.origin, changed.volume, group.custom), (2, 40.0, 1));
        assert_eq!(groups.row_data(1).unwrap().custom, 0);
    }

    #[test]
    fn row_numbers_lead_back_to_the_cue() {
        for s in view(SoundOrigin::Bundled) {
            let mut got = None;
            with_cue(row(&s).cue, |cue| got = Some(cue));
            assert_eq!(got, Some(s.cue));
        }
        with_cue(-1, |_| panic!("no such cue"));
        with_cue(9_999, |_| panic!("no such cue"));
    }
}
