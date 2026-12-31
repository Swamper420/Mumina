//! Settings → Server with everything on, on the smallest desktop window and on a phone.
use super::*;

const PAGES: [(ServerPage, &str); 10] = [
    (ServerPage::Overview, "overview"),
    (ServerPage::Settings, "settings"),
    (ServerPage::Memory, "memory"),
    (ServerPage::Storage, "storage"),
    (ServerPage::Backups, "backups"),
    (ServerPage::Updates, "updates"),
    (ServerPage::Bot, "bot"),
    (ServerPage::Arcade, "arcade"),
    (ServerPage::Statistics, "statistics"),
    (ServerPage::Changes, "changes"),
];

fn the_pages_fit(touch: bool, (width, height): (u32, u32), x: (i32, i32), y: (i32, i32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    let settings = ui.global::<SettingsState>();
    let server = ui.global::<ServerState>();
    settings.set_open(true);
    settings.set_tab("general".into());
    crate::server::sample::fill(&ui);
    screen.shot("server-entry", width, height);
    settings.set_tab("server".into());

    let middle = ((x.0 + x.1) as f32 / 2., (y.0 + y.1) as f32 / 2.);
    // The last button or check box of each page.
    let (hit, raise) = flag();
    let raise = Rc::new(raise);
    let r = raise.clone();
    server.on_cancel_restart(move || r());
    let r = raise.clone();
    server.on_choose_unlisted(move |_, _| r());
    let r = raise.clone();
    server.on_edited(move || r());
    let r = raise.clone();
    server.on_remove_cookies(move || r());
    let r = raise.clone();
    server.on_load_more_changes(move || r());
    let r = raise.clone();
    server.on_check_updates(move || r());
    for (page, name) in PAGES {
        server.set_page(page);
        screen.shot(&format!("server-{name}"), width, height);
        // These end with something to read.
        let only_text = matches!(page, ServerPage::Memory | ServerPage::Statistics);
        if page == ServerPage::Memory {
            assert!(screen.reaches(&hit, x, y), "a check box of {name}");
        }
        screen.scroll_down(middle.0, middle.1);
        screen.shot(&format!("server-{name}-end"), width, height);
        if !only_text {
            assert!(screen.reaches(&hit, x, y), "the end of {name}");
        }
    }

    // Tapping a day shows its numbers.
    server.set_page(ServerPage::Statistics);
    let before = screen.shot("server-statistics", width, height);
    let chart = if touch { 330 } else { 170 };
    screen.reaches(&flag().0, (x.1 - 100, x.1 - 80), (chart, chart + 10));
    assert_ne!(before, screen.shot("server-statistics-day", width, height));

    // Something typed that cannot be saved, and an error, take room from the page.
    server.set_page(ServerPage::Settings);
    server.set_dirty(true);
    server.set_problem("Largest upload: write an amount like 500 MB or 4 GB.".into());
    server.set_error(
        "The settings were changed somewhere else. Discard what you typed to see them.".into(),
    );
    screen.shot("server-problem", width, height);
    let (discarded, raise) = flag();
    server.on_discard(raise);
    assert!(screen.reaches(&discarded, x, (y.1 - 60, y.1)), "discard");
    server.set_confirm_title("Update Server".into());
    server.set_confirm_body("A backup is made first. The new release is downloaded, and then the server restarts. Everyone is disconnected for a moment, also people in voice.".into());
    server.set_confirm_text("Update".into());
    server.set_confirm_open(true);
    let (confirmed, raise) = flag();
    server.on_confirm(raise);
    screen.shot("server-confirm", width, height);
    assert!(screen.reaches(&confirmed, x, y), "confirm");
}

#[test]
fn server_pages_fit_the_main_window() {
    the_pages_fit(false, (760, 500), (200, 745), (60, 490));
}

#[test]
fn server_pages_fit_a_phone() {
    the_pages_fit(true, (390, 800), (10, 380), (90, 705));
}

#[test]
fn everyone_sees_when_the_server_restarts() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    let before = screen.shot("server-notice-none", 760, 500);
    store.set_server_notice("The server is about to restart.".into());
    store.set_server_notice_seconds(45);
    assert_ne!(before, screen.shot("server-notice", 760, 500));
}
