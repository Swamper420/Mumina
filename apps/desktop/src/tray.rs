//! Native tray hosts send commands back to the Slint thread. Only hide the
//! window while a host is present, and restore it if the host goes away.
use std::rc::Rc;

use slint::ComponentHandle;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::{SettingsState, app::MainPresenter};

enum Command {
    Available(bool),
    Show,
    Quit,
}

fn show(app: &MainPresenter) {
    if let Err(e) = app.ui.show() {
        tracing::error!("Could not restore Mumina: {e}");
        return;
    }
    app.ui.window().set_minimized(false);
    crate::window::focus_native(app.ui.window());
}

#[cfg(target_os = "linux")]
pub type Tray = tokio::task::JoinHandle<()>;
#[cfg(target_os = "windows")]
pub type Tray = tray_icon::TrayIcon;

pub fn install(app: &Rc<MainPresenter>) -> Option<Tray> {
    let (tx, mut rx) = unbounded_channel();
    let weak = Rc::downgrade(app);
    let Ok(_task) = slint::spawn_local(async move {
        while let Some(cmd) = rx.recv().await {
            let Some(app) = weak.upgrade() else { break };
            match cmd {
                Command::Available(ready) => {
                    app.ui.global::<SettingsState>().set_tray_ready(ready);
                    if !ready && !app.ui.window().is_visible() {
                        show(&app);
                    }
                }
                Command::Show => show(&app),
                Command::Quit => {
                    // A failed save can leave the settings dialog open with an error.
                    if app.ui.global::<SettingsState>().get_open() {
                        show(&app);
                    }
                    crate::settings_ui::quit(&app.model.settings);
                }
            }
        }
    }) else {
        return None;
    };
    #[cfg(target_os = "linux")]
    {
        Some(app.rt.spawn(linux::start(tx)))
    }
    #[cfg(target_os = "windows")]
    match windows::start(tx.clone()) {
        Ok(icon) => {
            let _ = tx.send(Command::Available(true));
            // Keep the native message window alive on its creating UI thread.
            Some(icon)
        }
        Err(e) => {
            tracing::warn!("System tray unavailable: {e}");
            None
        }
    }
}

fn pixels() -> Vec<u8> {
    image::load_from_memory(include_bytes!("../icons/32x32.png"))
        .expect("bundled Mumina icon")
        .into_rgba8()
        .into_vec()
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use ksni::{TrayMethods, menu::StandardItem};

    struct Icon(UnboundedSender<Command>);

    impl ksni::Tray for Icon {
        fn id(&self) -> String {
            "mumina".into()
        }
        fn title(&self) -> String {
            "Mumina".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let mut data = pixels();
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1);
            }
            vec![ksni::Icon {
                width: 32,
                height: 32,
                data,
            }]
        }
        fn activate(&mut self, _: i32, _: i32) {
            let _ = self.0.send(Command::Show);
        }
        fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
            let _ = self.0.send(Command::Available(false));
            true
        }
        fn watcher_online(&self) {
            let _ = self.0.send(Command::Available(true));
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            vec![
                StandardItem {
                    label: "Show Mumina".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.0.send(Command::Show);
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Quit Mumina".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.0.send(Command::Quit);
                    }),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    pub(super) async fn start(tx: UnboundedSender<Command>) {
        // At login the panel may still be starting.
        for attempt in 0..=5 {
            match Icon(tx.clone()).spawn().await {
                Ok(_handle) => {
                    let _ = tx.send(Command::Available(true));
                    tx.closed().await;
                    return;
                }
                Err(e) if attempt == 5 => tracing::info!("System tray unavailable: {e}"),
                Err(_) => tokio::time::sleep(std::time::Duration::from_secs(3)).await,
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use std::sync::Arc;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    pub(super) fn start(
        tx: UnboundedSender<Command>,
    ) -> Result<TrayIcon, Box<dyn std::error::Error>> {
        let menu = Menu::new();
        let show = MenuItem::new("Show Mumina", true, None);
        let quit = MenuItem::new("Quit Mumina", true, None);
        menu.append_items(&[&show, &quit])?;
        let icon = TrayIconBuilder::new()
            .with_tooltip("Mumina")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_icon(Icon::from_rgba(pixels(), 32, 32)?)
            .build()?;
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();
        let clicks = tx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if event.id == show_id {
                let _ = clicks.send(Command::Show);
            }
            if event.id == quit_id {
                let _ = clicks.send(Command::Quit);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = tx.send(Command::Show);
            }
        }));
        Ok(icon)
    }
}
