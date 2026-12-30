//! The file browser on every screen it has, and the things done with a pointer and with keys:
//! going through folders, picking, and dragging files onto a folder.
use super::*;
use crate::files::testing::{Browser, library};
use mumina_client_core::SharedFilesView;
use slint::Model;
use slint::platform::Key;
use std::time::{Duration, Instant};

const PHONE: (u32, u32) = (390, 780);
const PHONE_FLAT: (u32, u32) = (800, 390);
const EMBEDDED: (u32, u32) = (760, 500);
const LARGE: (u32, u32) = (1280, 800);

struct Stage {
    screen: Screen,
    browser: Browser,
    size: (u32, u32),
}

impl Stage {
    fn new(size: (u32, u32), touch: bool) -> Self {
        Self::over(library(), size, touch)
    }

    fn over(view: SharedFilesView, size: (u32, u32), touch: bool) -> Self {
        let screen = Screen::new();
        let browser = Browser::new(view);
        browser.main.ui.global::<Theme>().set_touch(touch);
        browser.main.ui.show().unwrap();
        browser.main.store().set_connected(true);
        browser.main.store().set_ready(true);
        screen
            .0
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let stage = Self {
            screen,
            browser,
            size,
        };
        stage.look();
        stage
    }

    fn state(&self) -> FilesState<'_> {
        self.browser.main.ui.global::<FilesState>()
    }

    fn look(&self) {
        self.screen
            .0
            .set_size(PhysicalSize::new(self.size.0, self.size.1));
        for _ in 0..3 {
            self.screen.settle();
            self.screen.0.take_snapshot().unwrap();
        }
    }

    fn shot(&self, name: &str) {
        self.look();
        self.screen
            .shot(&format!("files-{name}"), self.size.0, self.size.1);
    }

    fn wait(&self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(4));
            self.screen.settle();
        }
    }

    fn send(&self, event: WindowEvent) {
        self.screen.0.dispatch_event(event);
        self.screen.settle();
    }

    fn hover(&self, (x, y): (f32, f32)) {
        self.send(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    }

    fn button(&self, (x, y): (f32, f32), button: PointerEventButton, down: bool) {
        let position = LogicalPosition::new(x, y);
        self.send(if down {
            WindowEvent::PointerPressed { position, button }
        } else {
            WindowEvent::PointerReleased { position, button }
        });
    }

    fn click(&self, at: (f32, f32)) {
        self.hover(at);
        self.button(at, PointerEventButton::Left, true);
        self.button(at, PointerEventButton::Left, false);
        self.look();
    }

    fn key(&self, text: impl Into<SharedString>) {
        let text = text.into();
        self.send(WindowEvent::KeyPressed { text: text.clone() });
        self.send(WindowEvent::KeyReleased { text });
    }

    fn with(&self, key: Key, text: impl Into<SharedString>) {
        let held: SharedString = key.into();
        self.send(WindowEvent::KeyPressed { text: held.clone() });
        self.key(text);
        self.send(WindowEvent::KeyReleased { text: held });
    }

    fn go(&self, place: &str) {
        self.state().invoke_go(place.into());
        self.look();
    }

    fn names(&self) -> Vec<String> {
        let items = self.state().get_items();
        items.iter().map(|t| t.name.to_string()).collect()
    }

    /// Where an item is on screen, found by clicking around.
    fn find(&self, name: &str) -> (f32, f32) {
        let items = self.state().get_items();
        let id = items.iter().find(|t| t.name == name);
        let id = id.unwrap_or_else(|| panic!("{name} is not listed")).id;
        self.look();
        // Only the files: not the side bar, the bars above or the strip below.
        for y in (150..self.size.1 - 40).step_by(20) {
            for x in (200..self.size.0 - 20).step_by(70) {
                let at = (x as f32, y as f32);
                self.hover(at);
                self.button(at, PointerEventButton::Left, true);
                self.button(at, PointerEventButton::Left, false);
                if self.browser.selected() == [id.to_string()] {
                    // The next click is not the second of a double click.
                    self.wait(520);
                    return at;
                }
            }
        }
        panic!("{name} cannot be clicked");
    }
}

/// Every screen of the browser at one size.
fn tour(stage: &Stage, prefix: &str) {
    let shot = |name: &str| stage.shot(&format!("{prefix}-{name}"));
    let state = stage.state();
    shot("home");
    for (place, name) in [
        ("c1", "channel"),
        ("f1", "folder"),
        ("f8", "deep"),
        ("f9", "empty"),
        ("mine", "mine"),
        ("opened", "opened"),
    ] {
        stage.go(place);
        shot(name);
    }
    stage.go("c1");
    state.set_view_mode(1);
    shot("list");
    stage.go("all");
    state.set_query("harbor".into());
    state.set_search_open(true);
    state.invoke_filters_changed();
    shot("search");
    state.set_query("no such thing".into());
    state.invoke_filters_changed();
    shot("no-match");
    state.invoke_clear_filters();
    state.set_view_mode(0);
    state.set_category(2);
    state.invoke_filters_changed();
    shot("videos");
    state.invoke_clear_filters();

    stage.go("f1");
    let items: Vec<_> = state.get_items().iter().collect();
    let photo = items.iter().find(|t| t.kind == 1).unwrap().id.clone();
    state.invoke_choose(photo.clone(), false, false);
    shot("one");
    state.invoke_place_menu("".into());
    state.invoke_open_menu(FilesMenu::Items, 400., 200.);
    shot("file-menu");
    state.set_menu(FilesMenu::None);
    state.invoke_choose(items[0].id.clone(), true, false);
    state.invoke_choose(items[1].id.clone(), true, false);
    shot("many");
    state.invoke_act(FileAction::Delete);
    shot("delete");
    state.set_confirm_open(false);
    state.invoke_act(FileAction::Move);
    shot("move");
    state.invoke_move_pick("f6".into());
    state.set_move_open(false);
    state.invoke_place_menu("f1".into());
    state.invoke_open_menu(FilesMenu::Items, 60., 260.);
    shot("folder-menu");
    state.invoke_open_menu(FilesMenu::More, 500., 100.);
    shot("more-menu");
    state.set_menu(FilesMenu::None);
    state.invoke_act(FileAction::NewFolder);
    shot("new-folder");
    state.set_prompt(FilesPrompt::None);
    state.set_limits_open(true);
    shot("limits");
    state.set_limits_open(false);
    state.invoke_choose(photo, false, false);
    state.set_details_page(true);
    shot("details");
    state.set_details_page(false);
    state.set_notice("Moved 3 items to #Lobby / Trip 2026.".into());
    stage.browser.transfers(6);
    shot("transfers");
    state.set_transfers_open(false);
    state.set_notice("".into());
    stage.browser.fail(Some("the connection was lost"));
    shot("failed");
    stage.browser.fail(None);
    stage.go("all");
}

#[test]
fn files_fit_the_main_window() {
    let mut stage = Stage::new(EMBEDDED, false);
    tour(&stage, "page");
    stage.size = LARGE;
    tour(&stage, "large");
}

#[test]
fn files_fit_their_own_window() {
    let screen = Screen::new();
    let browser = Browser::new(library());
    let own = browser.window();
    own.show().unwrap();
    let state = own.global::<FilesState>();
    for (w, h) in [(760, 480), (1120, 720)] {
        for place in ["all", "f1"] {
            state.invoke_go(place.into());
            screen.shot(&format!("files-window-{place}"), w, h);
        }
    }
}

#[test]
fn files_fit_a_phone() {
    let mut stage = Stage::new(PHONE, true);
    tour(&stage, "phone");
    stage.state().set_nav_open(true);
    stage.shot("phone-folders");
    stage.state().set_nav_open(false);
    stage.state().set_menu(FilesMenu::Sort);
    stage.shot("phone-sort");
    stage.state().set_menu(FilesMenu::None);
    stage.size = (360, 640);
    stage.go("f1");
    stage.shot("phone-folder");
    stage.size = PHONE_FLAT;
    tour(&stage, "flat");
}

#[test]
fn folders_open_and_lead_back() {
    let stage = Stage::new(EMBEDDED, false);
    let state = stage.state();
    stage.go("c1");
    assert_eq!(
        stage.names()[..4],
        ["Bob's drafts", "Empty", "Trip 2026", "Posted in chat"]
    );
    let trip = stage.find("Trip 2026");
    // Without drawing in between, which could take longer than a double click may.
    for down in [true, false, true, false] {
        stage.button(trip, PointerEventButton::Left, down);
    }
    stage.look();
    assert_eq!(state.get_place(), "f1");
    // Folders are in the order people count.
    assert_eq!(stage.names()[..3], ["Day 1", "Day 2", "Day 10"]);
    // Up selects the folder one comes from.
    stage.with(Key::Alt, Key::UpArrow);
    assert_eq!(state.get_place(), "c1");
    assert_eq!(stage.browser.selected(), ["f1"]);
    stage.key(Key::Return);
    assert_eq!(state.get_place(), "f1");
    stage.with(Key::Alt, Key::LeftArrow);
    stage.with(Key::Alt, Key::LeftArrow);
    assert_eq!(state.get_place(), "f1");
    stage.key(Key::Backspace);
    stage.key(Key::Backspace);
    assert_eq!(state.get_place(), "all");
    // When the open folder is deleted, the one it was in opens.
    stage.go("f8");
    stage
        .browser
        .change(|v| v.folders.retain(|f| f.folder_id < 7));
    assert_eq!(state.get_place(), "f6");
}

#[test]
fn arrow_keys_go_through_folders_and_files() {
    let stage = Stage::new(EMBEDDED, false);
    let state = stage.state();
    stage.go("f1");
    let folders = state.get_folder_count();
    let total = state.get_items().row_count() as i32;
    stage.key(Key::DownArrow);
    assert_eq!(state.get_cursor(), 0);
    stage.key(Key::RightArrow);
    assert_eq!(state.get_cursor(), 1);
    for _ in 0..folders {
        stage.key(Key::DownArrow);
    }
    assert!(state.get_cursor() >= folders);
    stage.with(Key::Shift, Key::RightArrow);
    assert_eq!(stage.browser.selected().len(), 2);
    stage.key(Key::End);
    assert_eq!(state.get_cursor(), total - 1);
    for _ in 0..total {
        stage.key(Key::UpArrow);
    }
    assert!(state.get_cursor() < folders);
    stage.with(Key::Control, "a");
    assert_eq!(stage.browser.selected().len(), total as usize);
    stage.key(Key::Escape);
    assert!(stage.browser.selected().is_empty());
}

#[test]
fn files_are_dragged_onto_folders() {
    let stage = Stage::new(LARGE, false);
    let state = stage.state();
    stage.go("f1");
    let mine = state.get_items();
    let mut mine = mine.iter().filter(|t| t.kind > 0 && t.uploader == "Alice");
    let name = mine.next().expect("a file of ours").name;
    let folder = stage.find("Day 2");
    let file = stage.find(&name);
    stage.click(file);

    stage.hover(file);
    stage.button(file, PointerEventButton::Left, true);
    stage.hover((file.0 + 12., file.1));
    assert!(state.get_drag_active());
    assert_eq!(state.get_drag_count(), 1);
    stage.hover(folder);
    stage.look();
    assert_eq!(state.get_drag_target(), "f3");
    assert!(state.invoke_can_drop("f3".into()));
    // Where it is already, and what is no folder.
    assert!(!state.invoke_can_drop("f1".into()));
    assert!(!state.invoke_can_drop("all".into()));
    stage.shot("large-drag");

    // Over the side bar the folder there takes it.
    let tree: Vec<_> = state.get_tree().iter().collect();
    let row = tree.iter().position(|r| r.key == "c2").unwrap();
    let mut seen = false;
    for y in (150..500).step_by(10) {
        stage.hover((80., y as f32));
        stage.look();
        seen |= state.get_drag_target() == "c2";
    }
    assert!(seen, "row {row} takes files");
    stage.hover((700., 60.));
    stage.look();
    assert_ne!(state.get_drag_target(), "c2");
    stage.key(Key::Escape);
    assert!(!state.get_drag_active());
    stage.button((700., 60.), PointerEventButton::Left, false);
    assert_eq!(state.get_place(), "f1");
}

#[test]
fn a_right_click_offers_what_fits() {
    let stage = Stage::new(LARGE, false);
    let state = stage.state();
    stage.go("c1");
    let drafts = stage.find("Bob's drafts");
    stage.button(drafts, PointerEventButton::Right, true);
    stage.button(drafts, PointerEventButton::Right, false);
    assert_eq!(state.get_menu(), FilesMenu::Items);
    let subject = state.get_menu_subject();
    assert_eq!(subject.title, "Bob's drafts");
    assert!(subject.can_open && subject.can_fill);
    assert!(!subject.can_rename && !subject.can_delete && !subject.can_move);
    stage.key(Key::Escape);
    stage.click(drafts);
    // Channels can be filled, but not changed.
    state.invoke_place_menu("c1".into());
    let subject = state.get_menu_subject();
    assert!(subject.can_fill && !subject.can_rename && !subject.can_delete);
    // A new folder goes where the menu was opened.
    state.invoke_act_menu(FileAction::NewFolder);
    assert_eq!(state.get_prompt_title(), "New folder in #Lobby");
}

#[test]
fn a_tap_opens_and_a_long_press_picks() {
    let stage = Stage::new(PHONE, true);
    let state = stage.state();
    stage.go("c1");
    let mut at = None;
    'found: for y in (120..400).step_by(10) {
        for x in [60., 250.] {
            stage.click((x, y as f32));
            if state.get_place() == "f1" {
                at = Some((x, y as f32 + 4.));
                break 'found;
            }
            stage.go("c1");
        }
    }
    let at = at.expect("a tap opens the folder");
    stage.go("c1");
    stage.wait(520);
    stage.hover(at);
    stage.button(at, PointerEventButton::Left, true);
    stage.wait(800);
    stage.button(at, PointerEventButton::Left, false);
    stage.look();
    assert_eq!(stage.browser.selected(), ["f1"]);
    assert_eq!(state.get_place(), "c1");
    // Back gives the selection up, then leads out of the folder, then closes the page.
    assert!(state.invoke_escape());
    assert!(stage.browser.selected().is_empty());
    assert!(state.invoke_escape());
    assert_eq!(state.get_place(), "all");
    assert!(!state.invoke_escape());
}

#[test]
fn the_side_bar_folds() {
    let stage = Stage::new(EMBEDDED, false);
    let state = stage.state();
    assert_eq!(state.get_tree().row_count(), 3);
    // Opening a folder folds the tree out as far as it.
    stage.go("f8");
    let keys: Vec<_> = state.get_tree().iter().map(|r| r.key).collect();
    assert_eq!(keys, ["c1", "c2", "f6", "f7", "f8", "c3"]);
    state.invoke_fold("c2".into());
    assert_eq!(state.get_tree().row_count(), 3);
    let crumbs: Vec<_> = state.get_crumbs().iter().map(|c| c.key).collect();
    assert_eq!(crumbs, ["all", "c2", "f6", "f7", "f8"]);
}

#[test]
fn the_side_buttons_walk_through_the_folders() {
    use crate::pages::{Side, side_button};
    let stage = Stage::new(LARGE, false);
    let state = stage.state();
    let store = stage.browser.main.store();
    let press = |side| {
        side_button(&stage.browser.main, side);
        stage.look();
    };
    crate::pages::show(&stage.browser.main, crate::PageId::Files);
    let first = state.get_place();
    stage.go("c1");
    stage.go("f1");
    let item = state.get_items().row_data(0).unwrap().id;
    state.invoke_choose(item, false, false);
    // What is selected comes first.
    press(Side::Back);
    assert_eq!(
        (state.get_place().as_str(), state.get_selection_count()),
        ("f1", 0)
    );
    press(Side::Back);
    assert_eq!(state.get_place(), "c1");
    press(Side::Forward);
    assert_eq!(state.get_place(), "f1");
    press(Side::Forward);
    assert_eq!(state.get_place(), "f1", "nothing further ahead");
    // A search is a step too, and going back and forth between the two ends.
    state.set_query("a".into());
    state.set_search_open(true);
    state.invoke_filters_changed();
    press(Side::Back);
    assert_eq!(
        (state.get_place().as_str(), state.get_query().as_str()),
        ("f1", "")
    );
    press(Side::Back);
    press(Side::Back);
    assert_eq!(state.get_place(), first);
    // Out of the page, and in again where it was left.
    press(Side::Back);
    assert_eq!(store.get_page(), crate::PageId::None);
    press(Side::Back);
    assert_eq!(store.get_page(), crate::PageId::None);
    press(Side::Forward);
    assert_eq!(store.get_page(), crate::PageId::Files);
    press(Side::Forward);
    assert_eq!(state.get_place(), "c1");
    // Forward does nothing behind a dialog.
    press(Side::Back);
    state.set_limits_open(true);
    press(Side::Forward);
    assert_eq!(state.get_place(), first);
}

#[test]
fn files_posted_in_chat_can_be_deleted() {
    let mut view = library();
    let post = view.files.iter().position(|f| !f.in_library).unwrap();
    let kept = view
        .files
        .iter()
        .position(|f| f.in_library && f.message_id.is_some());
    let kept = kept.unwrap();
    for (n, file) in view.files.iter_mut().enumerate() {
        file.can_manage = n == post || n == kept;
    }
    let id = |n: usize| view.files[n].media_id.clone();
    let (post, kept) = (id(post), id(kept));
    let other = view.files.iter().find(|f| !f.can_manage && !f.in_library);
    let other = other.unwrap().media_id.clone();
    let stage = Stage::over(view, LARGE, false);
    let state = stage.state();
    state.set_query("".into());
    let ask = |id: &str| {
        // Every file, whatever folder it is in.
        state.invoke_go("all".into());
        state.set_query(".".into());
        state.invoke_filters_changed();
        state.invoke_choose(id.into(), false, false);
        stage.look();
        assert_eq!(state.get_selection_count(), 1);
        state.invoke_act(FileAction::Delete);
        state.get_subject().can_delete
    };
    assert!(ask(&post));
    assert!(state.get_confirm_open());
    let text = state.get_confirm_text();
    assert!(text.ends_with("It disappears from the chat too."), "{text}");
    assert_eq!(state.get_confirm_option(), "");
    stage.shot("large-delete-post");
    state.set_confirm_open(false);

    // A library file may stay in the chat.
    assert!(ask(&kept));
    let text = state.get_confirm_text();
    assert!(
        text.ends_with("It stays in the chat it was posted in."),
        "{text}"
    );
    assert_eq!(state.get_confirm_option(), "Also delete from the chat");
    state.set_confirm_open(false);

    assert!(!ask(&other));
    assert!(!state.get_confirm_open());
}
