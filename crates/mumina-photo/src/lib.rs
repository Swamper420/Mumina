//! Photo editing without any I/O or UI: what the client does to a picture before it is sent.
//!
//! - [`metadata`] removes hidden data (GPS location, camera details, previews) from picture and
//!   video files without touching the picture itself.
//! - [`document`] holds the changes someone made, with undo. [`paint`] draws them.
//! - [`editor`] turns pointer movements into changes, for any UI on top.
//! - [`source`] opens a picture upright, and [`output`] writes the result.

pub mod avif;
pub mod document;
pub mod editor;
pub mod metadata;
pub mod output;
pub mod paint;
pub mod source;
pub mod text;

pub use document::{Document, Frame, HideStyle, Look, Mark, Point, Rect, ShapeKind};
pub use editor::{Editor, Options, Ratio, Styles, Tool, finish};
pub use output::{Encoded, encode};
pub use source::{Picture, can_edit, decode_upright, open};

/// Why a picture could not be opened or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoError(pub String);

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PhotoError {}

impl From<image::ImageError> for PhotoError {
    fn from(e: image::ImageError) -> Self {
        Self(e.to_string())
    }
}
