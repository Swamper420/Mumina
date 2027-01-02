//! The thread a game runs on: it hands over events, asks for pictures at the display's pace and
//! answers the game's calls.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_arcade::abi::{
    ClientCall, ClientEvent, ClientStart, MAX_RECORD_MS, Player, Reply, Screen,
};
use mumina_arcade::wire::PlayRequest;
use mumina_arcade::{MAX_MESSAGE_BYTES, Permission, encode};
use mumina_arcade_gpu::Gpu;
use mumina_arcade_host::{Host, Limits, Sandbox};
use tokio::sync::mpsc::UnboundedSender;

use crate::files::{Ready, Saves};
use crate::sound::Sound;

/// Pictures have at most this many pixels. A larger window shows them enlarged: copying more
/// than this around 60 times a second costs more than it shows.
pub const MAX_PICTURE_PIXELS: u32 = 2560 * 1600;
/// Shortest time between two pictures, for displays that don't set a pace.
const MIN_FRAME: Duration = Duration::from_micros(4_000);
/// How often to look whether the graphics card has read something back.
const READ_POLL: Duration = Duration::from_millis(2);
/// Time between two frames in which the game drew nothing.
const IDLE_FRAME: Duration = Duration::from_millis(16);
/// Lines a game may log in [`LOG_WINDOW`].
const MAX_LOG_LINES: u32 = 50;
const LOG_WINDOW: Duration = Duration::from_secs(10);
/// Pictures a game may ask to save in [`SAVE_WINDOW`].
const MAX_SAVED_PICTURES: u32 = 5;
const SAVE_WINDOW: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Opaque RGBA without gaps.
    pub rgba: Vec<u8>,
}

/// What a game asks of the app around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Show or hide the keyboard on the screen.
    Keyboard(bool),
    /// Put this on the clipboard.
    Copy(String),
    /// Answer with [`ClientEvent::Pasted`].
    Paste,
    /// Ask the player, record, and answer with [`ClientEvent::Recorded`].
    Record { ms: u32 },
}

/// The app around a game. Its functions are called on the game's threads and must not block,
/// except for [`Self::save_picture`].
pub trait Shell: Send + Sync {
    /// There is a new picture or another status.
    fn changed(&self);

    fn request(&self, request: Request);

    /// Save a PNG among the player's pictures.
    ///
    /// # Errors
    /// Why it couldn't, for the player to read.
    fn save_picture(&self, name: &str, png: &[u8]) -> Result<(), String>;
}

pub(crate) enum Input {
    Event(ClientEvent),
    /// The window took the last picture.
    Taken,
    /// The server or the connection ended the game.
    Over(String),
}

/// The newest picture, until the window takes it.
#[derive(Default)]
pub(crate) struct Slot(Mutex<Option<Picture>>);

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Option<Picture>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn take(&self) -> Option<Picture> {
        self.lock().take()
    }

    fn is_free(&self) -> bool {
        self.lock().is_none()
    }

    fn put(&self, picture: Picture) {
        *self.lock() = Some(picture);
    }
}

/// Everything a game needs to start.
pub(crate) struct Setup {
    pub(crate) ready: Ready,
    pub(crate) me: Player,
    pub(crate) room: Option<String>,
    pub(crate) activity: Option<u32>,
    pub(crate) screen: Screen,
    pub(crate) saves: Saves,
    pub(crate) sound: Sound,
    pub(crate) shell: Arc<dyn Shell>,
    pub(crate) slot: Arc<Slot>,
    pub(crate) outgoing: UnboundedSender<PlayRequest>,
}

struct ClientHost {
    saves: Saves,
    sound: Sound,
    shell: Arc<dyn Shell>,
    slot: Arc<Slot>,
    outgoing: UnboundedSender<PlayRequest>,
    gpu: Option<Arc<Mutex<Gpu>>>,
    microphone: bool,
    desk: Arc<Mutex<Desk>>,
    log_window: Instant,
    log_lines: u32,
    save_window: Instant,
    saved_pictures: u32,
}

/// What the thread has to know about the calls of the last event.
#[derive(Default)]
struct Desk {
    close: bool,
    /// It drew something without the graphics card.
    drew: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Host for ClientHost {
    fn call(&mut self, call: &[u8]) -> Reply {
        let Some(call) = mumina_arcade::decode::<ClientCall>(call) else {
            return Reply::Error("this Mumina doesn't know that call".into());
        };
        match call {
            ClientCall::Send(data) => {
                if data.len() > MAX_MESSAGE_BYTES {
                    let kib = MAX_MESSAGE_BYTES / 1024;
                    return Reply::Error(format!("messages may have at most {kib} KiB"));
                }
                let _ = self.outgoing.send(PlayRequest::Message(data));
            }
            ClientCall::Close => lock(&self.desk).close = true,
            ClientCall::Get { key } => return self.saves.get(&key),
            ClientCall::Put { key, value } => return self.saves.put(key, value.into_vec()),
            ClientCall::Delete { key } => return self.saves.delete(&key),
            ClientCall::Keys { prefix, after } => {
                return self.saves.keys(&prefix, after.as_deref());
            }
            ClientCall::Keyboard(show) => self.shell.request(Request::Keyboard(show)),
            ClientCall::Copy(text) => self.shell.request(Request::Copy(text)),
            ClientCall::Paste => self.shell.request(Request::Paste),
            ClientCall::SavePicture { name, png } => {
                if self.save_window.elapsed() > SAVE_WINDOW {
                    self.save_window = Instant::now();
                    self.saved_pictures = 0;
                }
                if self.saved_pictures >= MAX_SAVED_PICTURES {
                    return Reply::Error("too many pictures saved at once".into());
                }
                if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
                    return Reply::Error("that is not a PNG".into());
                }
                if let Err(e) = self.shell.save_picture(&safe_name(&name), &png) {
                    return Reply::Error(e);
                }
                self.saved_pictures += 1;
            }
            ClientCall::Record { ms } => {
                if !self.microphone {
                    return Reply::Error("the game has no microphone permission".into());
                }
                let ms = ms.clamp(100, MAX_RECORD_MS);
                self.shell.request(Request::Record { ms });
            }
        }
        Reply::Done
    }

    fn present(&mut self, picture: mumina_arcade_host::Picture<'_>) {
        lock(&self.desk).drew = true;
        self.slot.put(Picture {
            width: picture.width,
            height: picture.height,
            rgba: picture.rgba.to_vec(),
        });
        self.shell.changed();
    }

    fn gpu(&mut self, commands: &[u8]) -> Result<(), String> {
        let gpu = self.gpu.as_ref().ok_or("there is no graphics card")?;
        lock(gpu).run(commands).map_err(|e| e.to_string())
    }

    fn audio(&mut self, stereo: &[f32]) -> usize {
        self.sound.play(stereo)
    }

    fn log(&mut self, line: &str) {
        if self.log_window.elapsed() > LOG_WINDOW {
            self.log_window = Instant::now();
            self.log_lines = 0;
        }
        self.log_lines += 1;
        if self.log_lines <= MAX_LOG_LINES {
            tracing::info!("[game] {line}");
        }
    }
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

/// `name` as a file name anywhere, without an ending.
fn safe_name(name: &str) -> String {
    let name = name.strip_suffix(".png").unwrap_or(name);
    let clean = |c: char| match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
        c if c.is_control() => ' ',
        c => c,
    };
    let name: String = name.chars().map(clean).take(80).collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() || is_windows_reserved_name(name) {
        "Picture"
    } else {
        name
    }
    .to_owned()
}

/// `screen`, made small enough for a picture.
pub(crate) fn fit(screen: Screen) -> Screen {
    let (w, h) = (screen.width.max(1), screen.height.max(1));
    let pixels = f64::from(w) * f64::from(h);
    let side = f64::from(w.max(h));
    let most = f64::from(mumina_arcade::abi::MAX_PICTURE_SIDE);
    let factor = (f64::from(MAX_PICTURE_PIXELS) / pixels)
        .sqrt()
        .min(most / side)
        .min(1.);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Smaller than before.
    let scaled = |n: u32| ((f64::from(n) * factor) as u32).max(1);
    #[allow(clippy::cast_possible_truncation)]
    let scale = (f64::from(screen.scale) * factor) as f32;
    Screen {
        width: scaled(w),
        height: scaled(h),
        scale,
        touch: screen.touch,
    }
}

struct Running {
    sandbox: Sandbox,
    gpu: Option<Arc<Mutex<Gpu>>>,
    desk: Arc<Mutex<Desk>>,
    slot: Arc<Slot>,
    shell: Arc<dyn Shell>,
    began: Instant,
    /// When it wants to draw again.
    wake: Option<Instant>,
    last_frame: Instant,
}

/// The game ended by itself or by a mistake of its own.
enum End {
    Closed,
    Failed(String),
}

impl Running {
    fn event(&mut self, event: &ClientEvent) -> Result<(), End> {
        let failed = |e: String| End::Failed(format!("The game stopped working: {e}."));
        let is_frame = matches!(event, ClientEvent::Frame { .. });
        let wake = self
            .sandbox
            .event(&encode(event))
            .map_err(|e| failed(e.to_string()))?;
        let mut drew = std::mem::take(&mut lock(&self.desk).drew);
        if let Some(gpu) = &self.gpu {
            // After a frame the picture is worth waiting for. The game has nothing else to do.
            let shown = lock(gpu).take_picture(is_frame);
            if let Some(shown) = shown.map_err(|e| failed(e.to_string()))? {
                self.slot.put(Picture {
                    width: shown.width,
                    height: shown.height,
                    rgba: shown.rgba,
                });
                self.shell.changed();
                drew = true;
            }
        }
        if lock(&self.desk).close {
            return Err(End::Closed);
        }
        let now = Instant::now();
        let wanted = u64::try_from(wake).ok().map(|ms| {
            // Without a picture, nothing else keeps a game from spinning.
            let least = if is_frame && !drew {
                IDLE_FRAME
            } else {
                MIN_FRAME
            };
            let ms = Duration::from_millis(ms);
            (now + ms).max(self.last_frame + least)
        });
        self.wake = if is_frame {
            wanted
        } else {
            // An event may ask for a picture sooner, but doesn't call off one.
            self.wake.into_iter().chain(wanted).min()
        };
        self.answer_reads()
    }

    /// Hand over what the graphics card has read back by now.
    fn answer_reads(&mut self) -> Result<(), End> {
        let Some(gpu) = &self.gpu else { return Ok(()) };
        let reads = lock(gpu).take_reads();
        let reads = reads.map_err(|e| End::Failed(format!("The game stopped working: {e}.")))?;
        for (ticket, data) in reads {
            let data = data.into();
            self.event(&ClientEvent::GpuRead { ticket, data })?;
        }
        Ok(())
    }

    fn is_reading(&self) -> bool {
        self.gpu.as_ref().is_some_and(|gpu| lock(gpu).is_reading())
    }

    fn frame(&mut self) -> Result<(), End> {
        let due = self.wake.is_some_and(|wake| wake <= Instant::now());
        // While the window hasn't shown the last picture, another one would be for nothing.
        if !due || !self.slot.is_free() {
            return Ok(());
        }
        self.last_frame = Instant::now();
        self.wake = None;
        let now_ms = self.began.elapsed().as_secs_f64() * 1000.;
        self.event(&ClientEvent::Frame { now_ms })
    }

    fn run(&mut self, inputs: &Receiver<Input>) -> Result<String, End> {
        loop {
            self.frame()?;
            // While a picture waits for the window, `Taken` tells when it goes on.
            let wake = self.wake.filter(|_| self.slot.is_free());
            let mut wait = wake.map(|wake| wake.saturating_duration_since(Instant::now()));
            if self.is_reading() {
                self.answer_reads()?;
                wait = Some(wait.map_or(READ_POLL, |wait| wait.min(READ_POLL)));
            }
            let first = match wait {
                Some(wait) => inputs.recv_timeout(wait),
                None => inputs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let first = match first {
                Ok(input) => input,
                Err(RecvTimeoutError::Timeout) => continue,
                // The window is gone.
                Err(RecvTimeoutError::Disconnected) => return Ok(String::new()),
            };
            for input in std::iter::once(first).chain(inputs.try_iter()) {
                match input {
                    Input::Event(event) => self.event(&event)?,
                    Input::Taken => {}
                    Input::Over(reason) => return Ok(reason),
                }
            }
        }
    }
}

/// Run a game until it is over. Returns why, for the player to read, or nothing when the player
/// or the game closed it.
pub(crate) fn run(setup: Setup, inputs: &Receiver<Input>) -> Option<String> {
    let Setup {
        ready,
        me,
        room,
        activity,
        screen,
        saves,
        sound,
        shell,
        slot,
        outgoing,
    } = setup;
    let gpu = ready.module.uses_gpu().then(Gpu::open).flatten();
    if ready.manifest.gpu && gpu.is_none() {
        return Some("This game needs a graphics card that this device doesn't have.".into());
    }
    let info = gpu.as_ref().map(|gpu| gpu.info().clone());
    let gpu = gpu.map(|gpu| Arc::new(Mutex::new(gpu)));
    let desk = Arc::<Mutex<Desk>>::default();
    let now = Instant::now();
    let host = ClientHost {
        saves,
        sound,
        shell: Arc::clone(&shell),
        slot: Arc::clone(&slot),
        outgoing,
        gpu: gpu.clone(),
        microphone: ready.manifest.may(Permission::Microphone),
        desk: Arc::clone(&desk),
        log_window: now,
        log_lines: 0,
        save_window: now,
        saved_pictures: 0,
    };
    let sandbox = match Sandbox::new(&ready.module, Limits::CLIENT, host) {
        Ok(sandbox) => sandbox,
        Err(e) => return Some(format!("The game could not start: {e}.")),
    };
    drop(ready);
    let mut running = Running {
        sandbox,
        gpu,
        desk,
        slot,
        shell,
        began: now,
        wake: Some(now),
        last_frame: now.checked_sub(IDLE_FRAME).unwrap_or(now),
    };
    let start = ClientEvent::Start(ClientStart {
        me,
        room,
        activity,
        screen: fit(screen),
        gpu: info,
    });
    let end = running.event(&start).and_then(|()| running.run(inputs));
    match end {
        Err(End::Failed(reason)) => Some(reason),
        ended => {
            let _ = running.event(&ClientEvent::Stop);
            ended.ok().filter(|reason| !reason.is_empty())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_windows_get_smaller_pictures_of_the_same_shape() {
        let screen = |width, height| Screen {
            width,
            height,
            scale: 2.,
            touch: false,
        };
        assert_eq!(fit(screen(1280, 720)), screen(1280, 720));
        let small = fit(screen(5120, 2880));
        assert!(small.width * small.height <= MAX_PICTURE_PIXELS);
        assert!((small.width * 9).abs_diff(small.height * 16) < 32);
        assert!(small.scale < 1.1 && small.scale > 0.9);
        assert_eq!(fit(screen(0, 0)).width, 1);
        assert_eq!(fit(screen(8192, 10)).width, 4096);
    }

    #[test]
    fn picture_names_can_not_leave_their_folder() {
        assert_eq!(safe_name("My: art.png"), "My- art");
        assert_eq!(safe_name("../../x"), "-..-x");
        assert_eq!(safe_name(" .. "), "Picture");
        assert_eq!(safe_name("CON.png"), "Picture");
        assert_eq!(safe_name("nul"), "Picture");
        assert_eq!(safe_name("com1.txt"), "Picture");
    }
}
