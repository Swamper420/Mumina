//! VAD auto-calibration: samples 3 s of background noise and 4 s of speech from the live mic
//! meter (with a silent mic test running), then asks `suggest_vad_thresholds` for open / close
//! thresholds the user can apply to the draft.

use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{VadCalibrationQuality, suggest_vad_thresholds};
use slint::ComponentHandle;

use crate::SettingsState;
use crate::app::App;

const NOISE_SECS: f32 = 3.0;
const SPEECH_SECS: f32 = 4.0;

#[derive(Default)]
pub(super) struct Calibration {
    phase: i32,
    started: Option<Instant>,
    noise: Vec<f32>,
    speech: Vec<f32>,
    result: Option<(f32, f32)>,
    /// The mic test was already running before calibration started.
    test_was_on: bool,
    timer: Option<slint::Timer>,
}

pub(super) fn install(app: &Rc<App>) {
    let ss = app.ui.global::<SettingsState>();
    let a = Rc::clone(app);
    ss.on_start_calibration(move || start(&a));
    let a = Rc::clone(app);
    ss.on_cancel_calibration(move || stop(&a, 0));
    let a = Rc::clone(app);
    ss.on_apply_calibration(move || {
        let result = a.st.borrow().settings.calib.result;
        if let Some((open, close)) = result {
            let ss = a.ui.global::<SettingsState>();
            let mut d = ss.get_draft();
            d.vad_open = open;
            d.vad_close = close;
            d.vad_sensitivity = open;
            ss.set_draft(d);
            ss.set_calib_text(
                format!("Applied: open {open:.1} dBFS, close {close:.1} dBFS. Save to keep.")
                    .into(),
            );
        }
    });
}

/// Record one post-denoise level sample while calibrating.
pub(super) fn sample(app: &App, level_db: f32) {
    let mut st = app.st.borrow_mut();
    let c = &mut st.settings.calib;
    match c.phase {
        1 => c.noise.push(level_db),
        2 => c.speech.push(level_db),
        _ => {}
    }
}

fn start(app: &Rc<App>) {
    let ss = app.ui.global::<SettingsState>();
    let test_was_on = ss.get_loopback_active();
    {
        let mut st = app.st.borrow_mut();
        st.settings.calib = Calibration {
            phase: 1,
            started: Some(Instant::now()),
            test_was_on,
            ..Calibration::default()
        };
    }
    ss.set_calib_phase(1);
    ss.set_calib_progress(0.0);
    ss.set_calib_text("Step 1/2: stay quiet so Mumina can measure background noise...".into());
    if !test_was_on {
        let ctrl = app.ctrl();
        app.spawn_snapshot(async move { ctrl.set_mic_test(true, false).await });
    }
    let timer = slint::Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            if let Some(app) = weak.upgrade() {
                tick(&app);
            }
        },
    );
    app.st.borrow_mut().settings.calib.timer = Some(timer);
}

fn tick(app: &Rc<App>) {
    let ss = app.ui.global::<SettingsState>();
    let (phase, elapsed) = {
        let st = app.st.borrow();
        let c = &st.settings.calib;
        (
            c.phase,
            c.started.map_or(0.0, |s| s.elapsed().as_secs_f32()),
        )
    };
    match phase {
        1 => {
            ss.set_calib_progress((elapsed / NOISE_SECS).min(1.0));
            if elapsed >= NOISE_SECS {
                {
                    let mut st = app.st.borrow_mut();
                    st.settings.calib.phase = 2;
                    st.settings.calib.started = Some(Instant::now());
                }
                ss.set_calib_phase(2);
                ss.set_calib_progress(0.0);
                ss.set_calib_text(
                    "Step 2/2: now talk normally (count to ten) until the bar fills...".into(),
                );
            }
        }
        2 => {
            ss.set_calib_progress((elapsed / SPEECH_SECS).min(1.0));
            if elapsed >= SPEECH_SECS {
                finish(app);
            }
        }
        _ => {}
    }
}

fn finish(app: &Rc<App>) {
    let (noise, speech) = {
        let st = app.st.borrow();
        (
            st.settings.calib.noise.clone(),
            st.settings.calib.speech.clone(),
        )
    };
    let ss = app.ui.global::<SettingsState>();
    match suggest_vad_thresholds(&noise, &speech) {
        Ok(r) => {
            let quality = match r.quality {
                VadCalibrationQuality::Good => "Good separation.",
                VadCalibrationQuality::LowSeparation => {
                    "Speech is only slightly louder than the background; VAD may chop or leak."
                }
                VadCalibrationQuality::NoSpeechDetected => {
                    "No speech detected: check the input device and that the mic is not muted."
                }
            };
            ss.set_calib_text(
                format!(
                    "Noise {:.1} dBFS, speech {:.1} dBFS -> open {:.1} / close {:.1} dBFS. {quality}",
                    r.noise_floor_db, r.speech_level_db, r.open_threshold_db, r.close_threshold_db
                )
                .into(),
            );
            app.st.borrow_mut().settings.calib.result =
                Some((r.open_threshold_db, r.close_threshold_db));
            stop(app, 3);
        }
        Err(e) => {
            ss.set_calib_text(format!("Calibration failed: {e}").into());
            stop(app, 0);
        }
    }
}

/// End sampling, leaving the dialog in `phase` (0 idle, 3 result shown).
pub(super) fn stop(app: &Rc<App>, phase: i32) {
    let (was_running, test_was_on) = {
        let mut st = app.st.borrow_mut();
        let c = &mut st.settings.calib;
        let running = c.phase == 1 || c.phase == 2;
        c.timer = None;
        c.phase = phase;
        (running, c.test_was_on)
    };
    app.ui.global::<SettingsState>().set_calib_phase(phase);
    if was_running && !test_was_on {
        let ctrl = app.ctrl();
        app.spawn_snapshot(async move { ctrl.set_mic_test(false, false).await });
    }
}
