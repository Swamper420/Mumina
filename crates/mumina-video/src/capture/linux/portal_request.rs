//! ScreenCast portal requests over D-Bus and parsing of their `Response` signals.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dbus::arg::{PropMap, RefArg};
use dbus::blocking::Connection as DbusConnection;
use dbus::message::MatchRule;

use crate::VideoError;

static PORTAL_TOKEN_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) fn next_token(prefix: &str) -> String {
    let n = PORTAL_TOKEN_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("mumina_{prefix}_{}_{}", std::process::id(), n)
}

pub(super) struct PortalResponseData {
    pub(super) session_handle: Option<String>,
    /// Parsed `streams` entry (`None` when the response carries no `streams` key).
    pub(super) stream: Option<Result<PortalStream, VideoError>>,
}

/// What the user picked. Position and size are in the desktop's own coordinates, which differ from
/// pixels on scaled monitors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PortalStream {
    /// PipeWire node.
    pub(super) node: u32,
    /// Only monitors have one.
    pub(super) position: Option<(i32, i32)>,
    pub(super) size: Option<(i32, i32)>,
}

pub(super) fn portal_call_and_wait<A: dbus::arg::AppendAll>(
    conn: &DbusConnection,
    sender_clean: &str,
    token: &str,
    method: &str,
    args: A,
    timeout: Duration,
) -> Result<PortalResponseData, VideoError> {
    let expected_path = format!("/org/freedesktop/portal/desktop/request/{sender_clean}/{token}");
    let rule = MatchRule::new_signal("org.freedesktop.portal.Request", "Response")
        .with_path(expected_path);

    let response_slot: Arc<Mutex<Option<(u32, PortalResponseData)>>> = Arc::new(Mutex::new(None));
    let slot_cb = Arc::clone(&response_slot);
    let match_token = conn
        .add_match(rule, move |(code, results): (u32, PropMap), _, _| {
            let parsed = PortalResponseData {
                session_handle: results
                    .get("session_handle")
                    .and_then(|v| v.as_str().map(ToString::to_string)),
                stream: results
                    .contains_key("streams")
                    .then(|| extract_portal_stream(&results)),
            };
            if let Ok(mut guard) = slot_cb.lock() {
                *guard = Some((code, parsed));
            }
            true
        })
        .map_err(|e| VideoError::CaptureFailed(format!("D-Bus add_match failed: {e}")))?;

    let proxy = conn.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_secs(10),
    );
    let call_res: Result<(dbus::Path<'static>,), dbus::Error> =
        proxy.method_call("org.freedesktop.portal.ScreenCast", method, args);

    if let Err(err) = call_res {
        let _ = conn.remove_match(match_token);
        return Err(VideoError::CaptureFailed(format!(
            "portal ScreenCast.{method} failed: {err}"
        )));
    }

    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(mut guard) = response_slot.lock()
            && let Some((code, data)) = guard.take()
        {
            let _ = conn.remove_match(match_token);
            return match code {
                0 => Ok(data),
                1 => Err(VideoError::Cancelled),
                other => Err(VideoError::CaptureFailed(format!(
                    "desktop portal {method} failed with response code {other}"
                ))),
            };
        }
        if Instant::now() >= deadline {
            let _ = conn.remove_match(match_token);
            return Err(VideoError::CaptureFailed(format!(
                "timed out waiting for desktop portal response to {method}"
            )));
        }
        let _ = conn.process(Duration::from_millis(50));
    }
}

/// Parse the `streams` (`a(ua{sv})`) entry of a ScreenCast `Start` response.
fn extract_portal_stream(results: &PropMap) -> Result<PortalStream, VideoError> {
    let streams_var = results.get("streams").ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal Start response contained no streams".into())
    })?;
    // `PropMap` values are `Variant`s, and `Variant::as_iter` yields the wrapped value itself, so
    // iterate the inner array (`.0`) to reach the stream structs. Iterating the variant directly
    // made the code read the first *struct* as the node id, and that parse failure was reported
    // as "cancelled by user".
    let mut outer = streams_var.0.as_iter().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal streams value is not an array".into())
    })?;
    let first_stream = outer.next().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal returned an empty stream list".into())
    })?;
    let mut fields = first_stream.as_iter().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal stream entry is not a struct".into())
    })?;
    let node_id = fields
        .next()
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .ok_or_else(|| {
            VideoError::CaptureFailed("missing PipeWire node_id in portal stream".into())
        })?;

    let mut stream = PortalStream {
        node: node_id,
        position: None,
        size: None,
    };
    if let Some(mut props) = fields.next().and_then(|p| p.as_iter()) {
        while let (Some(key), Some(value)) = (props.next(), props.next()) {
            match key.as_str() {
                Some("position") => stream.position = pair(value),
                Some("size") => stream.size = pair(value),
                _ => {}
            }
        }
    }
    Ok(stream)
}

/// An `(ii)` inside a variant.
fn pair(value: &dyn RefArg) -> Option<(i32, i32)> {
    let mut inner = value.as_iter()?;
    let mut numbers = inner.next()?.as_iter()?;
    let mut next = || numbers.next()?.as_i64()?.try_into().ok();
    Some((next()?, next()?))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use dbus::arg::Variant;

    use super::*;

    /// Build a ScreenCast `Start` response the way the portal sends it and read it back through
    /// the D-Bus wire format, so the parser sees the real nested `Variant` representation.
    fn start_response_roundtrip(streams: Vec<(u32, PropMap)>) -> PropMap {
        let mut results: PropMap = HashMap::new();
        results.insert("streams".to_string(), Variant(Box::new(streams)));
        let msg = dbus::Message::new_signal(
            "/org/freedesktop/portal/desktop/request/x/y",
            "org.freedesktop.portal.Request",
            "Response",
        )
        .expect("signal")
        .append2(0u32, results);
        let mut msg = msg;
        msg.set_serial(1); // libdbus refuses to marshal a message without a serial.
        let mut bytes = Vec::new();
        msg.marshal(|chunk| {
            bytes.extend_from_slice(chunk);
            Ok::<(), ()>(())
        })
        .expect("marshal");
        let msg = dbus::Message::demarshal(&bytes).expect("demarshal");
        let (_code, results): (u32, PropMap) = msg.read2().expect("read");
        results
    }

    #[test]
    fn portal_stream_parses_node_id_and_size() {
        let mut props: PropMap = HashMap::new();
        props.insert("size".to_string(), Variant(Box::new((2560i32, 1440i32))));
        props.insert("position".to_string(), Variant(Box::new((-1920i32, 0i32))));
        props.insert("source_type".to_string(), Variant(Box::new(1u32)));
        let results = start_response_roundtrip(vec![(73u32, props)]);

        let expected = PortalStream {
            node: 73,
            position: Some((-1920, 0)),
            size: Some((2560, 1440)),
        };
        assert_eq!(extract_portal_stream(&results).expect("parse"), expected);
    }

    #[test]
    fn portal_stream_without_size_still_yields_node() {
        let results = start_response_roundtrip(vec![(5u32, HashMap::new())]);
        let expected = PortalStream {
            node: 5,
            position: None,
            size: None,
        };
        assert_eq!(extract_portal_stream(&results).expect("parse"), expected);
    }

    #[test]
    fn portal_empty_stream_list_is_an_error_not_cancel() {
        let results = start_response_roundtrip(Vec::new());
        assert!(matches!(
            extract_portal_stream(&results),
            Err(VideoError::CaptureFailed(_))
        ));
    }
}
