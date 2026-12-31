use super::look::{MAX_IMAGE_PREVIEW_BYTES, preview_job};
use super::*;
use slint::Model as _;

#[test]
fn tiles_kinds_and_summaries() {
    assert_eq!(kind_of("IMAGE/PNG"), 1);
    assert_eq!(kind_of("video/mp4"), 2);
    assert_eq!(kind_of("audio/ogg"), 3);
    assert_eq!(kind_of("application/zip"), 4);

    let a = Pending::bytes("a.png".into(), "image/png".into(), vec![0; 1024]);
    let b = Pending::file(
        "b.zip".into(),
        "b.zip".into(),
        "application/zip".into(),
        1024,
    );
    assert_ne!(a.id, b.id);
    assert!(summary(&[]).is_empty());
    assert!(summary(std::slice::from_ref(&a)).starts_with("a.png ("));
    assert!(summary(&[a, b]).starts_with("2 files ("));
}

#[test]
fn previews_only_for_pictures_and_local_videos() {
    let image = Pending::bytes("a.png".into(), "image/png".into(), vec![1, 2, 3]);
    let huge = Pending::file(
        "big.png".into(),
        "big.png".into(),
        "image/png".into(),
        MAX_IMAGE_PREVIEW_BYTES + 1,
    );
    let video = Pending::file("v.mp4".into(), "v.mp4".into(), "video/mp4".into(), 10);
    let pasted_video = Pending::bytes("v.mp4".into(), "video/mp4".into(), vec![0; 10]);
    let other = Pending::file("x.zip".into(), "x.zip".into(), "application/zip".into(), 1);
    assert!(preview_job(&image.file).is_some());
    assert!(preview_job(&huge.file).is_none());
    assert!(preview_job(&video.file).is_some());
    assert!(preview_job(&pasted_video.file).is_none());
    assert!(preview_job(&other.file).is_none());
    // A bogus picture fails cleanly instead of panicking.
    assert!(preview_job(&image.file).unwrap()().is_err());
}

#[test]
fn warnings_flag_oversized_files() {
    let p = Pending::bytes("a.png".into(), "image/png".into(), vec![0; 2048]);
    assert!(p.warning(Some(1024)).is_some());
    assert!(p.warning(Some(4096)).is_none());
    assert!(p.warning(None).is_none());
}

/// The main window without a server, and clips made by the `ffmpeg` program.
struct Desk {
    app: Rc<MainPresenter>,
    rt: tokio::runtime::Runtime,
    dir: tempfile::TempDir,
}

impl Desk {
    fn new() -> Self {
        crate::fit::headless();
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let app = {
            let _in = rt.enter();
            let ctrl = mumina_client_core::ClientController::open_in_dir(dir.path()).unwrap();
            let filter = tracing_subscriber::EnvFilter::new("off");
            let log = tracing_subscriber::reload::Layer::new(filter).1;
            let ui = crate::AppWindow::new().unwrap();
            MainPresenter::new(ui, rt.handle().clone(), Arc::new(ctrl), log)
        };
        super::install(&app);
        crate::photo_editor::install(&app);
        crate::video_editor::install(&app);
        crate::media::install(&app);
        Self { app, rt, dir }
    }

    /// Run the UI until `done`, or fail.
    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let _in = self.rt.enter();
        let began = std::time::Instant::now();
        while !done() {
            assert!(began.elapsed().as_secs() < 30, "waited for: {what}");
            crate::fit::run_events();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn tile(&self) -> PendingAttachment {
        self.app
            .store()
            .get_pending_attachments()
            .row_data(0)
            .unwrap()
    }

    fn until_tile(&self, what: &str, done: impl Fn(&PendingAttachment) -> bool) {
        let app = Rc::clone(&self.app);
        self.until(what, move || {
            let tiles = app.store().get_pending_attachments();
            tiles.row_data(0).is_some_and(|t| done(&t))
        });
    }

    fn file(&self) -> (Upload, bool) {
        let st = self.app.model.st.borrow();
        let p = &st.media.pending[0];
        (p.file.clone(), p.original.is_some())
    }
}

#[test]
fn a_photo_is_drawn_on_and_turned_back() {
    use slint::ComponentHandle as _;
    let desk = Desk::new();
    let _in = desk.rt.enter();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(200, 100, image::Rgb([255; 3]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let app = &desk.app;
    add(
        app,
        Pending::bytes("shot.png".into(), "image/png".into(), png.into_inner()),
    );
    desk.until_tile("the pencil", |t| t.can_edit && t.has_preview);
    let store = app.store();
    let state = app.ui.global::<crate::PhotoEditState>();
    let edit = || {
        store.invoke_edit_attachment(0, false);
        let weak = app.ui.as_weak();
        desk.until("the editor", move || {
            !weak
                .unwrap()
                .global::<crate::PhotoEditState>()
                .get_loading()
        });
        assert_eq!(state.get_error(), "");
    };
    edit();
    state.invoke_view_sized(400, 300);
    state.invoke_pick_tool(crate::PhotoTool::BlackOut);
    state.invoke_press(0.1, 0.1, 0.05, 0.05);
    state.invoke_drag(0.6, 0.6, false);
    state.invoke_release();
    assert!(state.get_can_undo());
    // Leaving now asks first.
    state.invoke_cancel();
    assert!(state.get_open() && state.get_confirm_open());
    state.set_confirm_open(false);
    state.invoke_done();
    desk.until_tile("the edited photo", |t| t.edited && t.has_preview);
    assert!(!state.get_open());
    let (file, _) = desk.file();
    assert_eq!(
        (file.name.as_str(), file.mime.as_str()),
        ("shot.png", "image/png")
    );
    let sent = image::load_from_memory(&file.source.read().unwrap())
        .unwrap()
        .into_rgb8();
    assert_eq!(sent.dimensions(), (200, 100));
    assert_eq!(sent.get_pixel(60, 30).0, [0; 3]);
    assert_eq!(sent.get_pixel(180, 90).0, [255; 3]);

    // A look at it shows what is sent, with the change.
    let media = app.ui.global::<crate::MediaState>();
    store.invoke_preview_attachment(0);
    assert!(media.get_lightbox_open() && !media.get_lightbox_can_save());
    let weak = app.ui.as_weak();
    desk.until("the full picture", move || {
        let ui = weak.unwrap();
        !ui.global::<crate::MediaState>().get_lightbox_loading()
    });
    assert_eq!(media.get_lightbox_error(), "");
    let shown = media.get_lightbox_image().to_rgba8().unwrap();
    assert_eq!((shown.width(), shown.height()), (200, 100));
    let pixel = shown.as_slice()[30 * 200 + 60];
    assert_eq!((pixel.r, pixel.g, pixel.b), (0, 0, 0));
    media.set_lightbox_open(false);

    // The keys do the same as the buttons.
    edit();
    let key = |text: &str| state.invoke_key(text.into(), false, false, false);
    let control = |text: &str| state.invoke_key(text.into(), true, false, false);
    let draw = |from: f32, to: f32| {
        state.invoke_press(from, from, 0.02, 0.02);
        state.invoke_drag(to, to, false);
        state.invoke_release();
    };
    assert!(key("b") && state.get_tool() == crate::PhotoTool::Box);
    assert!(key("6") && state.get_hex() == "#2B8CF0");
    draw(0.7, 0.9);
    let marks = || {
        let st = app.model.st.borrow();
        let s = st.media.photo_editor.as_ref().unwrap();
        s.editor.document().mark_count()
    };
    assert_eq!(marks(), 2);
    assert!(control("z") && marks() == 1);
    assert!(control("y") && marks() == 2);
    assert!(key("v") && !state.get_has_selection());
    state.invoke_press(0.7, 0.8, 0.02, 0.02);
    state.invoke_release();
    assert!(state.get_has_selection() && state.get_has_fill());
    assert!(control("d") && marks() == 3);
    let delete: slint::SharedString = slint::platform::Key::Delete.into();
    assert!(key(&delete) && marks() == 2 && !state.get_has_selection());
    assert!(!key(&delete), "nothing is selected");
    // A colour from the picture, and one from its code, are offered again.
    assert!(key("p") && key("i") && state.get_picking());
    state.invoke_press(0.95, 0.2, 0.02, 0.02);
    assert!(!state.get_picking() && state.get_hex() == "#FFFFFF");
    state.invoke_enter_hex("#123456".into());
    assert_eq!(state.get_hex(), "#123456");
    assert_eq!(state.get_used_colors().row_count(), 1);
    state.invoke_enter_hex("nonsense".into());
    assert_eq!(state.get_hex(), "#123456");
    state.invoke_step_out();
    assert!(state.get_confirm_open());
    state.invoke_discard();
    assert!(!state.get_open());

    // Opened again, the change can still be taken back, and then it is the old file.
    edit();
    assert!(state.get_can_undo());
    state.invoke_undo();
    state.invoke_done();
    assert!(!desk.tile().edited);
    assert!(!desk.file().1);
}

#[test]
fn a_video_is_converted_while_the_draft_waits() {
    use slint::ComponentHandle as _;
    let desk = Desk::new();
    let _in = desk.rt.enter();
    let path = desk.dir.path().join("lake.mp4");
    let made = mumina_client_core::media_playback_status().is_ok()
        && std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .args([
                "testsrc2=s=1280x720:r=30:d=4",
                "-c:v",
                "mpeg4",
                "-b:v",
                "20M",
            ])
            .arg(&path)
            .status()
            .is_ok_and(|s| s.success());
    if !made {
        eprintln!("skipping: this machine cannot make the clip");
        return;
    }
    let size = path.metadata().unwrap().len();
    let app = &desk.app;
    add(
        app,
        Pending::file(path, "lake.mp4".into(), "video/mp4".into(), size),
    );
    desk.until_tile("the pencil", |t| t.can_edit && t.has_preview);
    let store = app.store();
    // It can be watched before it is sent.
    let media = app.ui.global::<crate::MediaState>();
    store.invoke_preview_attachment(0);
    assert!(media.get_player_open() && !media.get_player_can_party());
    let weak = app.ui.as_weak();
    desk.until("the player", move || {
        let ui = weak.unwrap();
        let media = ui.global::<crate::MediaState>();
        !media.get_player_loading() && media.get_player_position() > 0.0
    });
    assert_eq!(media.get_player_title(), "lake.mp4");
    assert!((3_900.0..4_200.0).contains(&media.get_player_duration()));
    media.invoke_close_player();
    assert!(!media.get_player_open());

    let state = app.ui.global::<crate::VideoEditState>();
    store.invoke_edit_attachment(0, true);
    assert!(state.get_open());
    if state.get_sizes().row_count() < 2 {
        eprintln!("skipping: no encoder");
        return;
    }
    let weak = app.ui.as_weak();
    desk.until("the timeline", move || {
        let ui = weak.unwrap();
        let state = ui.global::<crate::VideoEditState>();
        let strip = state.get_strip();
        !state.get_loading() && strip.iter().all(|p| p.size().width > 0)
    });
    assert_eq!(state.get_error(), "");
    assert!(
        state.get_estimate().starts_with("About "),
        "{}",
        state.get_estimate()
    );
    state.set_start(1_000.0);
    state.set_end(3_000.0);
    state.invoke_choose();
    assert!(state.get_time_text().contains("0:02.0 stays"));
    // Every size says what it comes to, and the keys cut at the picture on screen.
    assert!(state.get_size_notes().row_data(0).unwrap().starts_with('~'));
    let key = |text: &str, control| state.invoke_key(text.into(), control, false, false);
    state.invoke_seek(2_000.0);
    assert!(key("i", false));
    assert_eq!((state.get_start(), state.get_end()), (2_000.0, 3_000.0));
    let before = state.get_position();
    assert!(key(".", false) && state.get_position() > before + 30.0);
    assert!(key("m", false) || !state.get_has_sound());
    assert!(key("z", true) && key("z", true));
    assert_eq!(
        (state.get_start(), state.get_end()),
        (0.0, state.get_duration())
    );
    assert!(state.get_can_redo() && key("y", true));
    assert_eq!((state.get_start(), state.get_end()), (1_000.0, 3_000.0));
    state.invoke_cancel();
    assert!(state.get_open() && state.get_confirm_open());
    state.set_confirm_open(false);
    state.invoke_done();
    assert!(!state.get_open());
    assert!(desk.tile().busy);
    assert!(
        store
            .get_attachment_status()
            .starts_with("Converting lake.mp4")
    );

    // Send waits. Another channel's draft may be on screen when the video is done.
    assert!(wait_for_edits(app));
    assert!(
        store
            .get_attachment_status()
            .ends_with("sent when it is done.")
    );
    let draft = app.model.chat.replace_pending(Vec::new());
    let job = draft[0].job.clone().unwrap();
    desk.until("the conversion", move || job.result.borrow().is_some());
    app.model.chat.replace_pending(draft);
    let tile = desk.tile();
    assert!(tile.edited && !tile.busy, "{:?}", store.get_error_text());
    let (file, _) = desk.file();
    assert_eq!(file.name, "lake.mp4");
    let made = file.source.path().unwrap().to_owned();
    assert_eq!(made.metadata().unwrap().len(), file.size);
    assert!(file.size < size / 2);

    // Back to the original; the made file goes away with the last one who needs it.
    store.invoke_stop_attachment_edit(0);
    assert!(made.exists());
    drop(file);
    assert!(!made.exists());
}
