//! What the client half of a game can do.

use mumina_arcade::abi::ClientCall;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::host;

fn tell(call: &ClientCall) {
    if let Err(e) = host::done(host::ask(call)) {
        eprintln!("{e}");
    }
}

/// Send a message to the server half, packed with [`crate::pack`].
pub fn send<T: Serialize>(message: &T) {
    send_bytes(crate::pack(message));
}

pub fn send_bytes(data: Vec<u8>) {
    tell(&ClientCall::Send(data.into()));
}

/// Show a picture that the game drew itself: opaque RGBA, row by row.
///
/// # Panics
/// `rgba` is not `width * height * 4` bytes long.
pub fn present(rgba: &[u8], width: u32, height: u32) {
    assert_eq!(
        rgba.len(),
        width as usize * height as usize * 4,
        "picture size"
    );
    host::present(rgba, width, height);
}

/// Queue interleaved stereo sound at 48 kHz. Returns how many frames wait to be heard, so
/// `queue_sound(&[])` asks. Keep about 50 ms queued: less stutters, more comes late.
pub fn queue_sound(stereo: &[f32]) -> u32 {
    host::audio(stereo)
}

/// A value the game keeps on this device, for this server.
#[must_use]
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    load_bytes(key).and_then(|bytes| crate::unpack(&bytes))
}

#[must_use]
pub fn load_bytes(key: &str) -> Option<Vec<u8>> {
    host::value(host::ask(&ClientCall::Get { key: key.into() }))
}

/// # Errors
/// It is too large, or the device has no room left.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    save_bytes(key, crate::pack(value))
}

/// # Errors
/// See [`save`].
pub fn save_bytes(key: &str, value: Vec<u8>) -> Result<(), String> {
    host::done(host::ask(&ClientCall::Put {
        key: key.into(),
        value: value.into(),
    }))
}

pub fn delete(key: &str) {
    tell(&ClientCall::Delete { key: key.into() });
}

/// All saved keys that start with `prefix`, in order.
#[must_use]
pub fn keys(prefix: &str) -> Vec<String> {
    host::all_keys(|after| {
        host::ask(&ClientCall::Keys {
            prefix: prefix.into(),
            after,
        })
    })
}

/// Leave and close the game.
pub fn close() {
    tell(&ClientCall::Close);
}

/// Show or hide the keyboard on the screen.
pub fn show_keyboard(show: bool) {
    tell(&ClientCall::Keyboard(show));
}

/// Put text on the clipboard.
pub fn copy(text: impl Into<String>) {
    tell(&ClientCall::Copy(text.into()));
}

/// Ask for the clipboard's text, which arrives as `ClientEvent::Pasted`.
pub fn paste() {
    tell(&ClientCall::Paste);
}

/// Save a PNG among the player's pictures.
///
/// # Errors
/// It could not be written.
pub fn save_picture(name: &str, png: Vec<u8>) -> Result<(), String> {
    host::done(host::ask(&ClientCall::SavePicture {
        name: name.into(),
        png: png.into(),
    }))
}

/// Record the player's microphone, if the manifest has that permission and the player agrees. It
/// arrives as `ClientEvent::Recorded`.
pub fn record(ms: u32) {
    tell(&ClientCall::Record { ms });
}
