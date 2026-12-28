//! Native OS desktop notifications for incoming chat messages.
//!
//! Respects `ClientSettings::desktop_notifications`, fires when a message arrives in another
//! channel or while the main window is unfocused, rate-limits per channel, and never blocks
//! the UI or Tokio worker threads.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::ChatMessageView;
#[cfg(not(target_os = "android"))]
use slint::ComponentHandle;
#[cfg(not(target_os = "android"))]
use slint::winit_030::WinitWindowAccessor;
#[cfg(not(target_os = "android"))]
use slint::winit_030::winit::window::UserAttentionType;

use crate::app::MainPresenter;

/// Minimum interval between desktop notifications for the same channel.
const CHANNEL_COOLDOWN: Duration = Duration::from_secs(2);
/// Maximum preview body length in characters.
const MAX_BODY_CHARS: usize = 180;

#[derive(Default)]
pub struct NotifyUi {
    last_sent: HashMap<u16, Instant>,
}

/// Potentially emit a desktop notification for a newly arrived chat message.
pub fn on_chat_message(app: &Rc<MainPresenter>, msg: &ChatMessageView, selected_channel: bool) {
    if msg.is_own || msg.deleted_at_unix_ms.is_some() {
        return;
    }
    let focused = app.store().get_focused();
    if selected_channel && focused {
        return;
    }
    let Some((enabled, channel_name)) = ({
        let st = app.model.st.borrow();
        st.snap.as_ref().map(|snap| {
            let name = snap
                .channels
                .iter()
                .find(|c| c.id == msg.channel_id)
                .map_or_else(|| format!("channel {}", msg.channel_id), |c| c.name.clone());
            (snap.settings.desktop_notifications, name)
        })
    }) else {
        return;
    };
    if !enabled {
        return;
    }

    let now = Instant::now();
    {
        let mut st = app.model.st.borrow_mut();
        if let Some(prev) = st.notify.last_sent.get(&msg.channel_id)
            && now.duration_since(*prev) < CHANNEL_COOLDOWN
        {
            return;
        }
        st.notify.last_sent.insert(msg.channel_id, now);
    }

    #[cfg(not(target_os = "android"))]
    if !focused {
        app.ui.window().with_winit_window(|w| {
            w.request_user_attention(Some(UserAttentionType::Informational));
        });
    }

    let summary = if msg.mentioned {
        format!("{} mentioned you in #{channel_name}", msg.sender_nickname)
    } else {
        format!("{} in #{channel_name}", msg.sender_nickname)
    };
    let body = format_preview(
        &msg.body,
        msg.attachments.first().map(|a| a.filename.as_str()),
    );
    app.rt.spawn(async move {
        let _ = tokio::task::spawn_blocking(move || send_os_notification(&summary, &body)).await;
    });
}

/// Format a concise single-line notification body from message text and optional attachment name.
pub fn format_preview(body: &str, attachment_name: Option<&str>) -> String {
    let cleaned =
        crate::chat::strip_invite(body).map_or_else(|| body.to_string(), |(text, _)| text);
    let single_line = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let raw = match (single_line.is_empty(), attachment_name) {
        (true, Some(name)) => format!("Sent attachment: {name}"),
        (false, Some(name)) => format!("{single_line} [{name}]"),
        (false, None) => single_line,
        (true, None) => "New message".to_string(),
    };
    truncate_chars(&raw, MAX_BODY_CHARS)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let prefix: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

#[cfg(target_os = "linux")]
fn send_os_notification(summary: &str, body: &str) {
    if send_dbus_notification(summary, body).is_ok() {
        return;
    }
    // Fallback when session D-Bus notification service is unavailable or proxied via CLI.
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "Mumina", "-t", "5000", "--", summary, body])
        .status();
}

#[cfg(target_os = "linux")]
fn send_dbus_notification(summary: &str, body: &str) -> Result<(), dbus::Error> {
    use dbus::arg::{RefArg, Variant};
    use dbus::blocking::Connection;

    let conn = Connection::new_session()?;
    let proxy = conn.with_proxy(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        Duration::from_secs(2),
    );
    let actions: Vec<&str> = Vec::new();
    let mut hints: HashMap<&str, Variant<Box<dyn RefArg>>> = HashMap::new();
    hints.insert("category", Variant(Box::new("im.received".to_string())));
    hints.insert("desktop-entry", Variant(Box::new("mumina".to_string())));
    let (_id,): (u32,) = proxy.method_call(
        "org.freedesktop.Notifications",
        "Notify",
        ("Mumina", 0u32, "", summary, body, actions, hints, 5000i32),
    )?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn send_os_notification(summary: &str, body: &str) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$appId = 'Mumina'
$reg = "HKCU:\Software\Classes\AppUserModelId\$appId"
if (-not (Test-Path $reg)) {
    New-Item -Path $reg -Force | Out-Null
    New-ItemProperty -Path $reg -Name 'DisplayName' -Value 'Mumina' -PropertyType String -Force | Out-Null
}
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$t = [System.Security.SecurityElement]::Escape($env:MUMINA_NOTIF_TITLE)
$b = [System.Security.SecurityElement]::Escape($env:MUMINA_NOTIF_BODY)
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml("<toast><visual><binding template='ToastText02'><text id='1'>$t</text><text id='2'>$b</text></binding></visual></toast>")
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($toast)
"#;
    let _ = std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            SCRIPT,
        ])
        .env("MUMINA_NOTIF_TITLE", summary)
        .env("MUMINA_NOTIF_BODY", body)
        .status();
}

#[cfg(target_os = "android")]
fn send_os_notification(summary: &str, body: &str) {
    crate::android::notify(summary, body);
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
fn send_os_notification(_summary: &str, _body: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_formats_text_attachments_and_truncates() {
        assert_eq!(format_preview("hello\n  world", None), "hello world");
        assert_eq!(
            format_preview("", Some("clip.mp4")),
            "Sent attachment: clip.mp4"
        );
        assert_eq!(
            format_preview("look at this", Some("pic.png")),
            "look at this [pic.png]"
        );
        let long = "a".repeat(250);
        let preview = format_preview(&long, None);
        assert_eq!(preview.chars().count(), MAX_BODY_CHARS + 1);
        assert!(preview.ends_with('…'));
    }
}
