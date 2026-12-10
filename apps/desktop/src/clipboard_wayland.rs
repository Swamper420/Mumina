//! Wayland clipboard reader for files and images, over Mumina's own Wayland connection.
//!
//! Wayland only hands the clipboard to the focused client, so external tools (`wl-paste`) and
//! data-control based readers fail on some desktops. Instead a background thread keeps its own
//! event queue on the window's `wl_display` (the way Slint pastes text), creates a
//! `wl_data_device` per seat, and remembers the current selection offer and its MIME types. A
//! paste then asks the offer for the chosen type through a pipe; the copying app writes it.

use std::io::Read;
use std::os::fd::{AsFd, AsRawFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use mumina_client_core::{ClipboardAttachment, MAX_CLIPBOARD_IMAGE_BYTES, attachment_from_offers};
use slint::winit_030::winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use slint::winit_030::winit::window::Window;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};

/// How long the copying app gets to send the data.
const READ_TIMEOUT: Duration = Duration::from_secs(3);
/// How often the clipboard thread checks whether it should stop.
const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// MIME types announced by one offer (filled by its `offer` events).
type OfferTypes = Mutex<Vec<String>>;

#[derive(Default)]
struct Shared {
    selection: Option<(WlDataOffer, Vec<String>)>,
}

/// The clipboard thread of a running app; stops it when dropped.
pub struct WaylandClipboard {
    reader: Reader,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// A cheap, `Send` handle to read the clipboard from a blocking task.
#[derive(Clone)]
pub struct Reader {
    conn: Connection,
    shared: Arc<Mutex<Shared>>,
}

impl WaylandClipboard {
    /// Start watching the clipboard of `window`'s Wayland connection (`None` on X11).
    pub fn start(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(handle) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: winit's `wl_display` outlives this reader: the app drops it (stopping and
        // joining the thread) in `App::shutdown`, before the event loop and window go away.
        #[allow(unsafe_code)] // Sharing the window's Wayland connection needs the raw pointer.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(handle.display.as_ptr().cast())
        };
        let conn = Connection::from_backend(backend);
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (queue, state) = setup(&conn, Arc::clone(&shared))?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("mumina-clipboard".into())
            .spawn({
                let conn = conn.clone();
                let stop = Arc::clone(&stop);
                move || run(&conn, queue, state, &stop)
            })
            .ok()?;
        Some(Self {
            reader: Reader { conn, shared },
            stop,
            thread: Some(thread),
        })
    }

    pub fn reader(&self) -> Reader {
        self.reader.clone()
    }
}

impl Drop for WaylandClipboard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Reader {
    /// The copied file or image on the clipboard, if any. Blocking: run it off the UI thread.
    pub fn read_attachment(&self) -> Option<ClipboardAttachment> {
        let selection = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .selection
            .clone();
        let Some((offer, types)) = selection else {
            tracing::debug!("wayland clipboard: no selection offered to Mumina");
            return None;
        };
        tracing::debug!("wayland clipboard offers {types:?}");
        attachment_from_offers(&types, |mime| self.receive(&offer, mime))
    }

    fn receive(&self, offer: &WlDataOffer, mime: &str) -> Option<Vec<u8>> {
        if !offer.is_alive() {
            return None;
        }
        let (reader, writer) = std::io::pipe().ok()?;
        offer.receive(mime.to_string(), writer.as_fd());
        // The request carries a duplicate of the write end; ours must close for EOF to arrive.
        drop(writer);
        self.conn.flush().ok()?;
        let data = read_with_timeout(reader, MAX_CLIPBOARD_IMAGE_BYTES + 1);
        if data.is_none() {
            tracing::debug!("wayland clipboard: no {mime} data within {READ_TIMEOUT:?}");
        }
        data
    }
}

/// Read until EOF, `limit` bytes, or [`READ_TIMEOUT`] (a stuck sender must not hang a paste).
fn read_with_timeout(mut reader: std::io::PipeReader, limit: usize) -> Option<Vec<u8>> {
    let deadline = Instant::now() + READ_TIMEOUT;
    let mut data = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        if !poll_readable(reader.as_raw_fd(), left) {
            return None;
        }
        match reader.read(&mut buf) {
            Ok(0) => return Some(data),
            Ok(n) => {
                data.extend_from_slice(&buf[..n]);
                if data.len() >= limit {
                    return Some(data);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Wait until `fd` can be read (or has hung up), at most `timeout`.
fn poll_readable(fd: std::os::fd::RawFd, timeout: Duration) -> bool {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
    // SAFETY: one valid `pollfd` that lives across the call.
    #[allow(unsafe_code)] // poll(2) has no safe std wrapper.
    let ready = unsafe { libc::poll(&raw mut pfd, 1, ms) };
    ready > 0 && pfd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0
}

struct State {
    shared: Arc<Mutex<Shared>>,
    /// Drag-and-drop offer over our window (winit handles drops; we only clean it up).
    dnd: Option<WlDataOffer>,
}

fn setup(conn: &Connection, shared: Arc<Mutex<Shared>>) -> Option<(EventQueue<State>, State)> {
    let (globals, queue) = registry_queue_init::<State>(conn).ok()?;
    let qh = queue.handle();
    let manager: WlDataDeviceManager = globals.bind(&qh, 1..=3, ()).ok()?;
    let seats: Vec<(u32, u32)> = globals.contents().with_list(|list| {
        list.iter()
            .filter(|g| g.interface == WlSeat::interface().name)
            .map(|g| (g.name, g.version))
            .collect()
    });
    if seats.is_empty() {
        return None;
    }
    for (name, version) in seats {
        let seat: WlSeat = globals.registry().bind(name, version.min(5), &qh, ());
        manager.get_data_device(&seat, &qh, ());
    }
    Some((queue, State { shared, dnd: None }))
}

/// Dispatch our queue until `stop`, reading the shared connection with libwayland's
/// prepare/read protocol so Slint's own queues keep working.
fn run(conn: &Connection, mut queue: EventQueue<State>, mut state: State, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        if queue.dispatch_pending(&mut state).is_err() {
            break;
        }
        let _ = conn.flush();
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        // Dropping an unread guard cancels the read, leaving the events to other queues.
        let readable = poll_readable(guard.connection_fd().as_raw_fd(), POLL_INTERVAL);
        if readable
            && let Err(e) = guard.read()
            && !is_would_block(&e)
        {
            tracing::debug!("wayland clipboard thread stopped: {e}");
            break;
        }
    }
    let selection = state
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .selection
        .take();
    if let Some((offer, _)) = selection {
        offer.destroy();
    }
    let _ = conn.flush();
}

fn is_would_block(e: &wayland_client::backend::WaylandError) -> bool {
    matches!(e, wayland_client::backend::WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock)
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Seats plugged in later are rare for a desktop session; the next start picks them up.
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlDataDeviceManager, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlDataDeviceManager,
        _: <WlDataDeviceManager as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            // The offer's `offer` (MIME type) events all arrive before this.
            wl_data_device::Event::Selection { id } => {
                let next = id.map(|offer| {
                    let types = offer
                        .data::<OfferTypes>()
                        .map(|t| t.lock().unwrap_or_else(PoisonError::into_inner).clone())
                        .unwrap_or_default();
                    (offer, types)
                });
                let old = std::mem::replace(
                    &mut state
                        .shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .selection,
                    next,
                );
                if let Some((offer, _)) = old {
                    offer.destroy();
                }
            }
            wl_data_device::Event::Enter { id, .. } => {
                if let Some(old) = std::mem::replace(&mut state.dnd, id) {
                    old.destroy();
                }
            }
            wl_data_device::Event::Leave | wl_data_device::Event::Drop => {
                if let Some(old) = state.dnd.take() {
                    old.destroy();
                }
            }
            _ => {}
        }
    }

    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Mutex::new(Vec::new())),
    ]);
}

impl Dispatch<WlDataOffer, OfferTypes> for State {
    fn event(
        _: &mut Self,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        types: &OfferTypes,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            types
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(mime_type);
        }
    }
}
