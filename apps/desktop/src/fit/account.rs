//! The Connect dialog, Account & Devices and Members & Invites, with the longest names a server
//! takes, on the smallest desktop window and on a phone.
use super::*;

const LONG: &str = "Maximiliana Featherstonehaugh-Wo";
const LINK: &str =
    "mumina://voice.example.org:7474?invite=5f0c8d1e5f0c8d1e5f0c8d1e5f0c8d1e5f0c8d1e";
const FINGERPRINT: &str =
    "sha256: 01234567 89abcdef 01234567 89abcdef 01234567 89abcdef 01234567 89abcdef";

fn fill(ui: &AppWindow) {
    let account = ui.global::<AccountState>();
    account.set_connected(true);
    account.set_server_name("The Friday Night Voice Server".into());
    account.set_username("maximiliana.featherstonehaugh-wo".into());
    account.set_display_name(LONG.into());
    account.set_display_name_draft(LONG.into());
    account.set_role(BadgeKind::Superuser);
    account.set_is_admin(true);
    account.set_can_invite(true);
    account.set_can_make_superusers(true);
    account.set_error("The server is busy. Try that again in a moment.".into());
    account.set_devices(model((0..4).map(|i| DeviceRow {
        id: i.to_string().into(),
        label: "A device label that is forty letters lon".into(),
        detail: "Last seen 2026-12-24 18:05 · linked 2026-11-02 09:30".into(),
        online: i == 0,
        current: i == 0,
    })));
    account.set_invite_roles(texts(&["Member", "Admin", "Bot"]));
    account.set_invite_use_names(texts(&["Once", "Without limit"]));
    account.set_invite_expiry_names(texts(&["1 hour", "1 day", "7 days"]));
    account.set_new_invite_title("New: Member invite".into());
    account.set_new_invite_link(LINK.into());
    account.set_new_invite_web_link(LINK.into());
    account.set_invites(model((0..3).map(|i| InviteRow {
        id: i.to_string().into(),
        title: "Recovery link for @maximiliana.featherstonehaugh-wo".into(),
        detail:
            "Used 2 of 25 · expires 2026-12-31 23:59 · by @maximiliana.featherstonehaugh-wo".into(),
    })));
    account.set_accounts(model((0..4).map(|i| AccountRow {
        id: i.to_string().into(),
        name: LONG.into(),
        username: "maximiliana.featherstonehaugh-wo".into(),
        detail: "3 devices · last seen 2026-12-24 18:05".into(),
        admin: true,
        superuser: i < 2,
        muted: true,
        online: i == 0,
        is_self: i == 0,
        ..AccountRow::default()
    })));
}

fn pairing(ui: &AppWindow) {
    let account = ui.global::<AccountState>();
    account.set_pairing_code("K7M9-P4X2".into());
    account.set_pairing_seconds(272);
    account.set_pairing_link(LINK.into());
    account.set_pairing_web_link(LINK.into());
}

fn the_tabs_fit(touch: bool, (width, height): (u32, u32), x: (i32, i32), y: (i32, i32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    let settings = ui.global::<SettingsState>();
    let account = ui.global::<AccountState>();
    settings.set_open(true);
    settings.set_tab("account".into());
    screen.shot("settings-account-offline", width, height);

    fill(&ui);
    screen.shot("settings-account", width, height);
    pairing(&ui);
    screen.shot("settings-account-code", width, height);
    let middle = ((x.0 + x.1) as f32 / 2., (y.0 + y.1) as f32 / 2.);
    let (revoked, raise) = flag();
    account.on_ask_revoke_device(move |_| raise());
    screen.scroll_down(middle.0, middle.1);
    screen.shot("settings-account-end", width, height);
    assert!(screen.reaches(&revoked, x, y), "revoke a device");

    account.set_confirm_title("Revoke Device".into());
    account.set_confirm_body("A device label that is forty letters lon is signed out at once and needs a new code to come back. Your messages and files stay.".into());
    account.set_confirm_text("Revoke".into());
    account.set_confirm_danger(true);
    account.set_confirm_open(true);
    let (confirmed, raise) = flag();
    account.on_confirm(raise);
    screen.shot("settings-account-confirm", width, height);
    assert!(screen.reaches(&confirmed, x, y), "confirm");
    account.set_confirm_open(false);

    settings.set_tab("members".into());
    screen.shot("settings-members", width, height);
    let (banned, raise) = flag();
    account.on_ask_set_disabled(move |_, _| raise());
    account.set_managed("3".into());
    account.set_rename_draft(LONG.into());
    screen.scroll_down(middle.0, middle.1);
    screen.shot("settings-members-end", width, height);
    assert!(screen.reaches(&banned, x, y), "ban an account");
    let (made, raise) = flag();
    account.on_ask_set_superuser(move |_, _| raise());
    assert!(screen.reaches(&made, x, y), "make a SuperUser");

    // A member who may invite sees only the invites.
    account.set_is_admin(false);
    account.set_new_invite_link("".into());
    account.set_invites(ModelRc::default());
    screen.shot("settings-members-invites-only", width, height);
}

#[test]
fn account_tabs_fit_the_main_window() {
    the_tabs_fit(false, (760, 500), (200, 745), (60, 440));
}

#[test]
fn account_tabs_fit_a_phone() {
    the_tabs_fit(true, (390, 800), (10, 380), (90, 740));
}

fn the_connect_dialog_fits(touch: bool, (width, height): (u32, u32), x: (i32, i32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    let cs = ui.global::<ConnectState>();
    cs.set_bookmarks(model((0..6).map(|i| BookmarkRow {
        id: i.to_string().into(),
        label: "The Friday Night Voice Server of Everyone We Know".into(),
        address: "a-rather-long-host-name.voice.example.org:47474".into(),
        pinned: i > 0,
    })));
    let (connected, raise) = flag();
    cs.on_connect(raise);
    // A click beside a short dialog closes it: open it again for the next row.
    let reaches = || {
        (1..height as i32 / 10 - 2).rev().any(|row| {
            cs.set_open(true);
            screen.settle();
            screen.reaches(&connected, x, (row * 10, row * 10 + 10))
        })
    };
    let end = || {
        cs.set_open(true);
        screen.shot("connect-end", width, height);
        screen.scroll_down(width as f32 / 2., height as f32 - 60.);
    };

    cs.set_address("voice.example.org".into());
    cs.set_open(true);
    cs.set_next_step("This server does not know this device. New here? Paste your invite link below. Already a member? Enter a code from a device you use there.".into());
    cs.set_show_code(true);
    screen.shot("connect-new-device", width, height);
    end();
    assert!(reaches(), "connect with a code");

    cs.set_address(LINK.into());
    cs.set_kind(ConnectKind::Invite);
    cs.set_next_step("".into());
    cs.set_username("maximiliana.featherstonehaugh-wo".into());
    cs.set_display_name(LONG.into());
    screen.shot("connect-invite", width, height);
    assert!(reaches(), "join with an invite");
    cs.set_open(true);
    cs.set_username_problem(
        "@maximiliana.featherstonehaugh-wo is already taken. Pick another username.".into(),
    );
    screen.shot("connect-username-taken", width, height);
    cs.set_username_problem("".into());

    // Everything at once.
    cs.set_show_more(true);
    cs.set_tofu_kind(2);
    cs.set_tofu_address("voice.example.org:7474".into());
    cs.set_tofu_fingerprint(FINGERPRINT.into());
    cs.set_tofu_previous(FINGERPRINT.into());
    cs.set_error(
        "This invite does not work: it was used up, revoked or has expired. Ask for a new one."
            .into(),
    );
    end();
    screen.shot("connect-certificate-end", width, height);
    assert!(reaches(), "connect below the certificate");

    cs.set_show_more(false);
    cs.set_tofu_kind(0);
    cs.set_error("".into());
    cs.set_kind(ConnectKind::Pair);
    cs.set_open(true);
    screen.shot("connect-pair", width, height);
    assert!(reaches(), "link this device");
}

#[test]
fn the_connect_dialog_fits_the_main_window() {
    the_connect_dialog_fits(false, (760, 500), (440, 615));
}

#[test]
fn the_connect_dialog_fits_a_phone() {
    the_connect_dialog_fits(true, (390, 800), (190, 375));
}

#[test]
fn the_welcome_orb_opens_connect() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_ready(true);
    let (opened, raise) = flag();
    store.on_open_connect(raise);
    screen.shot("welcome", 1040, 640);
    screen.0.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(585., 293.),
    });
    screen.settle();
    std::thread::sleep(std::time::Duration::from_millis(110));
    screen.shot("welcome-hover", 1040, 640);
    // Above the row of buttons, so only the orb can trigger the callback.
    assert!(screen.reaches(&opened, (560, 610), (260, 310)));
}

#[test]
fn welcome_with_bookmarks_fits_a_small_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_ready(true);
    let (settings, raise) = flag();
    store.on_open_settings(move |_| raise());
    ui.global::<ConnectState>()
        .set_bookmarks(model((0..6).map(|i| BookmarkRow {
            id: i.to_string().into(),
            label: format!("Voice server {i}").into(),
            address: "voice.example.org:47474".into(),
            pinned: i > 0,
        })));
    for (width, height) in [(390, 800), (320, 480), (640, 320)] {
        screen.shot("welcome-phone", width, height);
        let x = width as i32 / 2 + 60;
        assert!(screen.reaches(&settings, (x, x + 1), (height as i32 / 2, height as i32)));
    }
}

#[test]
fn connect_highlight_follows_the_pointer() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    ui.global::<Store>().set_ready(true);
    screen.0.set_size(PhysicalSize::new(760, 500));
    screen.settle();

    // Two points on the same button in the sidebar. Compare each patch with
    // itself to keep the test independent of the icon, font and exact palette.
    let hover = |x: usize, name| {
        screen.0.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x as f32, 78.),
        });
        screen.settle();
        std::thread::sleep(std::time::Duration::from_millis(110));
        screen.shot(name, 760, 500)
    };
    let brightness = |image: &[u8], x: usize| {
        (80..90)
            .map(|y| {
                let start = 4 * (y * 760 + x - 5);
                image[start..start + 40]
                    .iter()
                    .copied()
                    .map(u32::from)
                    .sum::<u32>()
            })
            .sum::<u32>()
    };
    let left = hover(30, "connect-left");
    let right = hover(100, "connect-right");
    assert!(brightness(&left, 30) > brightness(&right, 30));
    assert!(brightness(&left, 100) < brightness(&right, 100));
}
