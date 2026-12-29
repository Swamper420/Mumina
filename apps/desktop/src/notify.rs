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
    let _ = send_windows_toast(summary, body);
}

#[cfg(target_os = "windows")]
fn ensure_windows_aumid() {
    use std::sync::Once;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegSetValueExW,
    };
    use windows::core::{PCWSTR, w};

    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        let mut hkey = HKEY::default();
        // Justification: Win32 registry calls with static UTF-16 literals and valid out-pointer.
        #[allow(unsafe_code)]
        let created = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                w!(r"Software\Classes\AppUserModelId\Mumina"),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
        };
        if created.is_err() {
            return;
        }
        let display: Vec<u16> = "Mumina\0".encode_utf16().collect();
        // Justification: `display` is a NUL-terminated UTF-16 slice; byte length is `len * 2`.
        #[allow(unsafe_code)]
        unsafe {
            let bytes =
                std::slice::from_raw_parts(display.as_ptr().cast::<u8>(), display.len() * 2);
            let _ = RegSetValueExW(hkey, w!("DisplayName"), None, REG_SZ, Some(bytes));
            let _ = RegCloseKey(hkey);
        }
    });
}

#[cfg(target_os = "windows")]
fn send_windows_toast(summary: &str, body: &str) -> windows::core::Result<()> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    use windows::core::HSTRING;

    ensure_windows_aumid();

    struct RoGuard(bool);
    impl Drop for RoGuard {
        fn drop(&mut self) {
            if self.0 {
                // Justification: balanced with a successful `RoInitialize` on this thread.
                #[allow(unsafe_code)]
                unsafe {
                    RoUninitialize();
                }
            }
        }
    }

    // Justification: initialize WinRT apartment on the `spawn_blocking` worker thread.
    #[allow(unsafe_code)]
    let ro_init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let _ro_guard = RoGuard(ro_init.is_ok());

    let xml_text = format!(
        "<toast><visual><binding template='ToastText02'><text id='1'>{}</text><text id='2'>{}</text></binding></visual></toast>",
        escape_xml(summary),
        escape_xml(body),
    );
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(xml_text))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Mumina"))?;
    notifier.Show(&toast)
}

#[cfg(any(test, target_os = "windows"))]
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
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

    #[test]
    fn toast_text_cannot_break_out_of_its_xml() {
        assert_eq!(
            escape_xml(r#"</text> Tom & "Zoë's" <b>"#),
            "&lt;/text&gt; Tom &amp; &quot;Zoë&apos;s&quot; &lt;b&gt;"
        );
    }
}
