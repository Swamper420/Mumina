//! Videos that fill a phone: only the picture, turned sideways when it is wide.
use super::*;
use std::cell::RefCell;

type Views = Rc<RefCell<Vec<FullView>>>;

fn phone(ui: &AppWindow) -> Views {
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_mobile_pane(1);
    store.set_selected_channel(1);
    store.set_current_channel(1);
    store.set_current_channel_name("Voice 1".into());
    // What `share.rs` and `video.rs` do.
    let weak = ui.as_weak();
    store.on_set_share_fullscreen(move |on| {
        weak.unwrap().global::<Store>().set_share_fullscreen(on);
    });
    let weak = ui.as_weak();
    store.on_focus_share(move |sid| {
        let ui = weak.unwrap();
        let store = ui.global::<Store>();
        store.set_share_focus(sid);
        store.set_share_focus_index(sid.max(0) - 1);
    });
    let views = Views::default();
    let seen = views.clone();
    ui.global::<FullVideo>()
        .on_view_changed(move |view| seen.borrow_mut().push(view));
    views
}

/// A picture of one bright colour.
fn picture(width: u32, height: u32) -> slint::Image {
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    pixels.make_mut_slice().fill([0, 255, 0, 255].into());
    slint::Image::from_rgba8(pixels)
}

fn share(id: i32, frame: slint::Image) -> ShareTile {
    ShareTile {
        session_id: id,
        name: "Robin".into(),
        source: "Front camera 1, 4.38 mm".into(),
        has_frame: frame.size().width > 0,
        frame,
        ..ShareTile::default()
    }
}

/// How much of the screen shows the picture.
fn covered(shot: &[u8]) -> f32 {
    let (pixels, _) = shot.as_chunks::<4>();
    let green = pixels.iter().filter(|p| p[0] < 40 && p[1] > 200);
    green.count() as f32 / pixels.len() as f32
}

fn tap(screen: &Screen, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for e in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        screen.0.dispatch_event(e);
    }
    screen.settle();
}

fn last(views: &Views) -> FullView {
    *views.borrow().last().unwrap()
}

#[test]
fn a_wide_share_fills_a_phone_sideways() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    let views = phone(&ui);
    let store = ui.global::<Store>();
    store.set_shares(model([share(1, slint::Image::default())]));
    screen.shot("phone-share-docked", 390, 800);
    assert!(views.borrow().is_empty());

    store.invoke_set_share_fullscreen(true);
    screen.shot("phone-share-waiting", 390, 800);
    assert_eq!(last(&views), FullView::AsHeld, "no picture yet");
    store.set_shares(model([share(1, picture(1600, 900))]));
    screen.shot("phone-share-controls", 800, 450);
    assert_eq!(last(&views), FullView::Landscape);

    // Muting is a tap away.
    let (muted, raise) = flag();
    store.on_toggle_mute(raise);
    assert!(screen.reaches(&muted, (640, 795), (5, 50)));
    // Without the controls nothing but the picture is left.
    ui.global::<FullVideo>().set_controls_of(0);
    let shot = screen.shot("phone-share-full", 800, 450);
    assert!(covered(&shot) > 0.99, "{}", covered(&shot));
    muted.set(false);
    tap(&screen, 720., 30.);
    assert!(!muted.get(), "the first tap only brings the controls back");
    assert_eq!(ui.global::<FullVideo>().get_controls_of(), 1);

    // No picture for a moment does not turn the phone.
    let turns = views.borrow().len();
    store.set_shares(model([share(1, slint::Image::default())]));
    screen.shot("phone-share-waiting", 800, 450);
    assert_eq!(views.borrow().len(), turns);

    ui.invoke_handle_back();
    screen.shot("phone-share-docked", 390, 800);
    assert!(!store.get_share_fullscreen());
    assert_eq!(last(&views), FullView::Off);
}

#[test]
fn a_tall_share_stays_upright() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    let views = phone(&ui);
    let store = ui.global::<Store>();
    store.set_shares(model([share(1, picture(450, 1000))]));
    store.invoke_set_share_fullscreen(true);
    // The name leaves room for the talk button.
    store.set_push_to_talk(true);
    screen.shot("phone-tall-share", 360, 800);
    ui.global::<FullVideo>().set_controls_of(0);
    let shot = screen.shot("phone-tall-share-full", 360, 800);
    assert!(covered(&shot) > 0.99, "{}", covered(&shot));
    assert_eq!(*views.borrow(), [FullView::AsHeld]);
}

#[test]
fn one_of_several_shares_fills_a_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    let views = phone(&ui);
    let store = ui.global::<Store>();
    store.set_shares(model([
        share(1, picture(450, 1000)),
        share(2, picture(1600, 900)),
    ]));
    store.set_stage_expanded(true);
    screen.shot("phone-shares", 390, 800);
    // The right one of the two: its controls, then its fullscreen button.
    tap(&screen, 300., 300.);
    let full = Rc::new(Cell::new(false));
    let (raise, weak) = (full.clone(), ui.as_weak());
    store.on_set_share_fullscreen(move |on| {
        weak.unwrap().global::<Store>().set_share_fullscreen(on);
        raise.set(on);
    });
    screen.shot("phone-shares-tapped", 390, 800);
    assert!(screen.reaches(&full, (312, 330), (650, 680)));
    assert_eq!(store.get_share_focus(), 2);
    ui.global::<FullVideo>().set_controls_of(0);
    let shot = screen.shot("phone-shares-one", 800, 450);
    assert!(covered(&shot) > 0.99, "{}", covered(&shot));
    assert_eq!(last(&views), FullView::Landscape);

    ui.invoke_handle_back();
    screen.shot("phone-shares", 390, 800);
    assert_eq!(store.get_share_focus(), -1, "side by side again");
}

#[test]
fn every_player_fills_a_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    let views = phone(&ui);
    let store = ui.global::<Store>();
    let full = ui.global::<FullVideo>();
    let frame = picture(1600, 900);

    let chat = ui.global::<MediaState>();
    let files = ui.global::<FilesState>();
    let party = ui.global::<PartyState>();
    for source in [
        FullVideoSource::Chat,
        FullVideoSource::Files,
        FullVideoSource::Party,
    ] {
        match source {
            FullVideoSource::Chat => {
                chat.set_player_open(true);
                chat.set_player_has_video(true);
                chat.set_player_has_frame(true);
                chat.set_player_playing(true);
                chat.set_player_duration(60_000.);
                chat.set_player_time("0:10 / 1:00".into());
                chat.set_player_frame(frame.clone());
            }
            FullVideoSource::Files => {
                store.set_page(PageId::Files);
                files.set_player_open(true);
                files.set_player_is_video(true);
                files.set_player_has_frame(true);
                files.set_player_playing(true);
                files.set_player_duration(60_000.);
                files.set_player_time("0:10 / 1:00".into());
                files.set_player_frame(frame.clone());
            }
            _ => {
                party.set_active(true);
                party.set_joined(true);
                party.set_has_video(true);
                party.set_has_frame(true);
                party.set_playing(true);
                party.set_duration(60_000.);
                party.set_time("0:10 / 1:00".into());
                party.set_frame(frame.clone());
            }
        }
        let name = format!("phone-{source:?}").to_lowercase();
        screen.shot(&name, 390, 800);
        // The button at the end of the transport bar.
        let opened = Rc::new(Cell::new(false));
        for y in (60..700).rev().step_by(10) {
            tap(&screen, 355., y as f32);
            if full.get_source() == source {
                opened.set(true);
                break;
            }
        }
        assert!(opened.get(), "{source:?} has a fullscreen button");
        screen.shot(&format!("{name}-controls"), 800, 450);
        assert_eq!(last(&views), FullView::Landscape, "{source:?}");
        full.set_controls_of(0);
        let shot = screen.shot(&format!("{name}-full"), 800, 450);
        assert!(covered(&shot) > 0.99, "{source:?}: {}", covered(&shot));

        // Back leads to the player, not out of it.
        ui.invoke_handle_back();
        screen.shot(&name, 390, 800);
        assert_eq!(full.get_source(), FullVideoSource::None);
        assert_eq!(last(&views), FullView::Off);
        match source {
            FullVideoSource::Chat => {
                assert!(chat.get_player_open());
                chat.set_player_open(false);
            }
            FullVideoSource::Files => {
                assert!(files.get_player_open());
                files.set_player_open(false);
                store.set_page(PageId::None);
            }
            _ => assert!(party.get_active()),
        }
    }
}

#[test]
fn the_seek_bar_follows_playback_after_seeking() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    phone(&ui);
    let chat = ui.global::<MediaState>();
    chat.set_player_open(true);
    chat.set_player_has_video(true);
    chat.set_player_playing(true);
    chat.set_player_duration(100_000.);
    ui.global::<FullVideo>().set_source(FullVideoSource::Chat);
    let sought = Rc::new(Cell::new(0.));
    let to = sought.clone();
    chat.on_seek(move |v| to.set(v));
    let before = screen.shot("phone-seek", 800, 450);
    tap(&screen, 300., 415.);
    assert!(sought.get() > 10_000., "{}", sought.get());
    let held = screen.shot("phone-seek", 800, 450);
    assert_ne!(before, held, "stays where it was let go");
    chat.set_player_position(90_000.);
    assert_ne!(held, screen.shot("phone-seek", 800, 450), "moves on");
}
