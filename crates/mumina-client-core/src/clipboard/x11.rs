//! Native X11 clipboard reader (`x11rb`, pure Rust): asks the `CLIPBOARD` owner for its
//! `TARGETS`, then for the chosen file list or image, including incremental (`INCR`) transfers.

use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, Property, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

use super::{ClipboardAttachment, MAX_CLIPBOARD_IMAGE_BYTES, attachment_from_offers};

/// How long the clipboard owner gets to answer one request (or send one `INCR` chunk).
const STEP_TIMEOUT: Duration = Duration::from_secs(2);

pub(super) fn read_clipboard_attachment() -> Option<ClipboardAttachment> {
    let reader = Reader::connect()?;
    let targets = reader.targets()?;
    attachment_from_offers(&targets, |mime| reader.fetch(mime))
}

struct Reader {
    conn: RustConnection,
    window: Window,
    clipboard: Atom,
    property: Atom,
    incr: Atom,
}

impl Reader {
    fn connect() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let window = conn.generate_id().ok()?;
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .ok()?;
        let clipboard = intern(&conn, "CLIPBOARD")?;
        let property = intern(&conn, "MUMINA_CLIPBOARD")?;
        let incr = intern(&conn, "INCR")?;
        Some(Self {
            conn,
            window,
            clipboard,
            property,
            incr,
        })
    }

    /// Names of the formats the clipboard owner offers.
    fn targets(&self) -> Option<Vec<String>> {
        let targets = intern(&self.conn, "TARGETS")?;
        let raw = self.convert(targets, 64 * 1024)?;
        let atoms: Vec<Atom> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_ne_bytes(*b))
            .collect();
        let cookies: Vec<_> = atoms
            .iter()
            .filter_map(|&a| self.conn.get_atom_name(a).ok())
            .collect();
        Some(
            cookies
                .into_iter()
                .filter_map(|c| c.reply().ok())
                .map(|r| String::from_utf8_lossy(&r.name).into_owned())
                .collect(),
        )
    }

    fn fetch(&self, mime: &str) -> Option<Vec<u8>> {
        let target = intern(&self.conn, mime)?;
        self.convert(target, MAX_CLIPBOARD_IMAGE_BYTES + 1)
    }

    /// Ask the owner to convert the clipboard to `target` and read the result (at most `limit`
    /// bytes; a longer transfer is abandoned).
    fn convert(&self, target: Atom, limit: usize) -> Option<Vec<u8>> {
        self.conn
            .convert_selection(
                self.window,
                self.clipboard,
                target,
                self.property,
                x11rb::CURRENT_TIME,
            )
            .ok()?;
        self.conn.flush().ok()?;
        let notified = self.wait(|e| match e {
            Event::SelectionNotify(n) if n.requestor == self.window => Some(n.property),
            _ => None,
        })?;
        if notified == u32::from(AtomEnum::NONE) {
            return None; // No owner, or it cannot provide `target`.
        }
        let (kind, first) = self.take_property()?;
        if kind != self.incr {
            return (first.len() <= limit).then_some(first);
        }
        // INCR: deleting the property (done by `take_property`) asks for the next chunk; an
        // empty chunk ends the transfer.
        let mut data = Vec::new();
        loop {
            self.wait(|e| match e {
                Event::PropertyNotify(p)
                    if p.window == self.window
                        && p.atom == self.property
                        && p.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let (_, chunk) = self.take_property()?;
            if chunk.is_empty() {
                return Some(data);
            }
            data.extend_from_slice(&chunk);
            if data.len() > limit {
                return None;
            }
        }
    }

    /// Read and delete our transfer property: (type, bytes).
    fn take_property(&self) -> Option<(Atom, Vec<u8>)> {
        let reply = self
            .conn
            .get_property(
                true,
                self.window,
                self.property,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .ok()?
            .reply()
            .ok()?;
        Some((reply.type_, reply.value))
    }

    /// Wait for the first event `pick` accepts, giving up after [`STEP_TIMEOUT`].
    fn wait<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + STEP_TIMEOUT;
        loop {
            match self.conn.poll_for_event() {
                Ok(Some(event)) => {
                    if let Some(found) = pick(&event) {
                        return Some(found);
                    }
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Ok(None) | Err(_) => return None,
            }
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

fn intern(conn: &RustConnection, name: &str) -> Option<Atom> {
    Some(
        conn.intern_atom(false, name.as_bytes())
            .ok()?
            .reply()
            .ok()?
            .atom,
    )
}

#[cfg(test)]
mod tests {
    /// Manual check against the live session clipboard (prints format names only):
    /// `cargo test -p mumina-client-core clipboard::x11 -- --ignored --nocapture`
    #[test]
    #[ignore = "needs an X11 display and something on the clipboard"]
    fn lists_live_clipboard_formats() {
        let reader = super::Reader::connect().expect("X11 display");
        // On Wayland desktops XWayland only sees the clipboard while an X11 app has focus.
        let targets = reader
            .targets()
            .expect("no X11 clipboard owner (copy something in an X11 app first)");
        println!("clipboard offers: {targets:?}");
        assert!(!targets.is_empty());
    }
}
