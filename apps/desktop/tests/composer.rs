//! The chat composer's attachment previews, `@mention` completion keys and full-size emoji,
//! rendered headless (no display server).
use std::cell::RefCell;
use std::rc::Rc;

use mumina_desktop_ui::{
    AppWindow, ChatRow, EmojiItem, MentionItem, PendingAttachment, Store, Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize, Rgba8Pixel, SharedPixelBuffer, VecModel,
};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn picture(w: u32, h: u32, tint: [u8; 3]) -> slint::Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        *px = Rgba8Pixel {
            r: (tint[0] as u32 * x / w) as u8,
            g: (tint[1] as u32 * y / h) as u8,
            b: tint[2],
            a: 255,
        };
    }
    slint::Image::from_rgba8(buf)
}

fn key(window: &MinimalSoftwareWindow, text: Key) {
    let text: slint::SharedString = text.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
    platform::update_timers_and_animations();
}

#[test]
fn composer_previews_mentions_and_emoji() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    store.set_mobile_pane(1);
    store.set_selected_channel_name("Friends".into());

    let emoji = EmojiItem {
        key: ":party_cat:".into(),
        picture: picture(64, 64, [250, 200, 40]),
        ..Default::default()
    };
    let mut jumbo = ChatRow {
        id: "1".into(),
        author: "Nina".into(),
        header: true,
        game_channel: -1,
        body: ":party_cat: :party_cat:".into(),
        emoji_only: true,
        ..Default::default()
    };
    jumbo.body_emojis = Rc::new(VecModel::from(vec![emoji.clone(), emoji.clone()])).into();
    let mut reacted = ChatRow {
        id: "2".into(),
        author: "Alex".into(),
        header: true,
        game_channel: -1,
        body: "Shall we meet at six?".into(),
        ..Default::default()
    };
    reacted.rich = slint::StyledText::from_plain_text(&reacted.body);
    reacted.reactions = Rc::new(VecModel::from(vec![EmojiItem {
        count: 3,
        mine: true,
        ..emoji
    }]))
    .into();
    store.set_messages(Rc::new(VecModel::from(vec![jumbo, reacted])).into());

    store.set_pending_attachments(
        Rc::new(VecModel::from(vec![
            PendingAttachment {
                name: "holiday.jpg".into(),
                size: "2.1 MB".into(),
                kind: 1,
                preview: picture(256, 192, [90, 160, 230]),
                has_preview: true,
                warning: false,
            },
            PendingAttachment {
                name: "clip.mp4".into(),
                size: "14 MB".into(),
                kind: 2,
                preview: picture(256, 144, [230, 90, 120]),
                has_preview: true,
                warning: false,
            },
            PendingAttachment {
                name: "notes.zip".into(),
                size: "40 KB".into(),
                kind: 4,
                ..Default::default()
            },
        ]))
        .into(),
    );
    store.set_attachment_name("3 files (16 MB)".into());

    let mentions = Rc::new(VecModel::from(
        ["Alice", "Alba", "Malice"]
            .iter()
            .enumerate()
            .map(|(i, n)| MentionItem {
                nickname: (*n).into(),
                online: i < 2,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    ));
    let calls = Rc::new(RefCell::new(Vec::<String>::new()));
    let c = calls.clone();
    store.on_insert_mention(move |i| c.borrow_mut().push(format!("mention {i}")));
    let c = calls.clone();
    store.on_remove_attachment(move |i| c.borrow_mut().push(format!("remove {i}")));
    let c = calls.clone();
    store.on_send_message(move || c.borrow_mut().push("send".into()));
    ui.show().unwrap();

    for (width, height, touch) in [(960u32, 640u32, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        store.set_composer("hey @al".into());
        store.set_mention_autocomplete(mentions.clone().into());
        store.set_mention_index(0);
        store.set_composer_focus(store.get_composer_focus() + 1);
        for _ in 0..3 {
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap();
        }
        // The first tile's close button removes that attachment.
        let (x, y) = if touch { (104., 592.) } else { (351., 513.) };
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        platform::update_timers_and_animations();
        assert_eq!(calls.take(), ["remove 0"]);
        store.set_composer_focus(store.get_composer_focus() + 1);
        platform::update_timers_and_animations();

        // Down moves the highlight (wrapping), Tab or Enter picks it, Esc closes the list.
        key(&window, Key::DownArrow);
        assert_eq!(store.get_mention_index(), 1);
        key(&window, Key::UpArrow);
        key(&window, Key::UpArrow);
        assert_eq!(store.get_mention_index(), 2);
        key(&window, Key::Tab);
        key(&window, Key::Return);
        assert_eq!(calls.take(), ["mention 2", "mention 2"]);
        key(&window, Key::Escape);
        assert_eq!(store.get_mention_autocomplete().row_count(), 0);
        key(&window, Key::Return);
        assert_eq!(calls.take(), ["send"]);
    }
}
