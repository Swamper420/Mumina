//! Settings > Sounds and its dialogs rendered headless (no display server) on a normal, a small
//! and a phone-sized window. Clicking a row's buttons names the right sound.
//! `MUMINA_SOUND_SHOTS=<dir>` saves each screen as a PNG for a visual check.
use std::cell::RefCell;
use std::rc::Rc;

use mumina_desktop_ui::{
    AppWindow, MakePhase, SettingsState, SoundDialog, SoundGroupRow, SoundRow, SoundsState, Store,
    Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, VecModel};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const SIZES: [(&str, u32, u32, bool); 3] = [
    ("1000", 1000, 700, false),
    ("640", 640, 480, false),
    ("touch", 390, 800, true),
];

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

fn group(title: &str, first: i32, names: &[&str]) -> SoundGroupRow {
    let rows: Vec<SoundRow> = names
        .iter()
        .enumerate()
        .map(|(i, name)| SoundRow {
            cue: first + i as i32,
            name: (*name).into(),
            enabled: i != 4,
            volume: if i == 1 { 145.0 } else { 100.0 },
            origin: [0, 2, 0, 1][i % 4],
        })
        .collect();
    SoundGroupRow {
        title: title.into(),
        custom: rows.iter().filter(|r| r.origin != 0).count() as i32,
        sounds: model(rows),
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
    if let Some(dir) = std::env::var_os("MUMINA_SOUND_SHOTS") {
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
fn sounds_can_be_changed_on_every_window() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    let settings = ui.global::<SettingsState>();
    let mut draft = settings.get_draft();
    draft.sound_cues = true;
    settings.set_draft(draft);
    settings.set_tab("sounds".into());
    settings.set_open(true);
    let sounds = ui.global::<SoundsState>();
    sounds.set_packs(model(vec![
        "No sound pack".into(),
        "Farm life by Aino (14 sounds)".into(),
    ]));
    sounds.set_pack_index(1);
    sounds.set_custom_count(5);
    let voice = [
        "I join a voice channel",
        "I leave a voice channel",
        "Somebody joins my voice channel",
        "Somebody leaves my voice channel",
        "Microphone off",
        "Microphone on",
        "Sound off (deafen)",
        "Sound on (undeafen)",
    ];
    let racing = ["Somebody opens a race room", "Countdown", "Start"];
    sounds.set_groups(model(vec![
        group("Voice", 0, &voice),
        group("People and server", 20, &["Connected", "Disconnected"]),
        group("Racing", 40, &racing),
    ]));
    let asked: Rc<RefCell<Vec<(&str, i32)>>> = Rc::default();
    let note = |what: &'static str| {
        let asked = asked.clone();
        move |cue| asked.borrow_mut().push((what, cue))
    };
    sounds.on_play(note("play"));
    sounds.on_open_recorder(note("record"));
    sounds.on_import_file(note("file"));
    sounds.on_reset(note("reset"));
    ui.show().unwrap();

    for (size, width, height, touch) in SIZES {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        shot(&window, &format!("list-{size}"));

        let dialog = |dialog, name: &str| {
            sounds.set_dialog(dialog);
            shot(&window, &format!("{name}-{size}"));
        };
        sounds.set_cue_name("Somebody joins my voice channel".into());
        sounds.set_in_call(true);
        sounds.set_phase(MakePhase::Ready);
        dialog(SoundDialog::Make, "make");
        sounds.set_phase(MakePhase::Recording);
        sounds.set_level(0.7);
        sounds.set_elapsed(0.36);
        sounds.set_left(3.2);
        dialog(SoundDialog::Make, "recording");
        sounds.set_phase(MakePhase::Review);
        let peak = |i: u8| (f32::from(i) * 0.37).sin().abs() * (1.0 - f32::from(i) / 80.0);
        sounds.set_peaks(model((0..72).map(peak).collect()));
        sounds.set_clip_text("1.4 seconds.".into());
        dialog(SoundDialog::Make, "review");
        sounds.set_pack_name("Farm life".into());
        sounds.set_author("Aino".into());
        dialog(SoundDialog::Export, "export");
        sounds.set_exported_path("/home/aino/Downloads/Farm life.muminasounds".into());
        sounds.set_can_attach(true);
        dialog(SoundDialog::Exported, "exported");
        sounds.set_import_name("Farm life".into());
        sounds.set_import_author("Aino".into());
        sounds.set_import_text(
            "14 sounds. One more doesn't work in this version of Mumina and is left out.".into(),
        );
        sounds.set_import_sounds("Somebody joins my voice channel, Somebody leaves my voice channel, Countdown, Start and 10 more".into());
        sounds.set_import_asks(true);
        dialog(SoundDialog::Import, "import");
        dialog(SoundDialog::Reset, "reset");
        dialog(SoundDialog::RemovePack, "remove");
        sounds.set_dialog(SoundDialog::None);
    }

    // Down the button columns of the first window, every row answers with its own sound.
    sounds.set_groups(model(vec![group("Voice", 0, &voice)]));
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(1000, 700));
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    let mut y = 304.0;
    while y < 560.0 {
        for back in 0..4_u8 {
            click(&window, 862.0 - 31.0 * f32::from(back), y);
        }
        y += 13.0;
    }
    let mut asked = asked.take();
    asked.sort_unstable();
    asked.dedup();
    let rows = |what| asked.iter().filter(|a| a.0 == what).map(|a| a.1).collect();
    let all: Vec<i32> = (0..8).collect();
    assert_eq!(
        [rows("play"), rows("record"), rows("file")],
        [&all; 3].map(Clone::clone)
    );
    let custom: Vec<i32> = rows("reset");
    assert_eq!(custom, [1, 3, 5, 7], "only changed sounds can be reset");
}
