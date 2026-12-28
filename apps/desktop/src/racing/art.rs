//! Racing art from `mumina-racing` as Slint images. Callers keep what they get, so each
//! picture is copied into a Slint buffer once.
use mumina_racing::render::art;
pub use mumina_racing::render::art::{BODY_H, BODY_W, SPRITE_SIZE};
use mumina_racing::render::{Canvas, Pixel, dents::Wear};
use mumina_racing::wire::{Paint, Prop};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Copy a row, or a whole buffer, of painted pixels into Slint's.
pub(super) fn copy(to: &mut [Rgba8Pixel], from: &[Pixel]) {
    debug_assert_eq!(to.len(), from.len());
    for (to, p) in to.iter_mut().zip(from) {
        *to = Rgba8Pixel::new(p.r, p.g, p.b, p.a);
    }
}

pub(super) fn image(width: usize, height: usize, px: &[Pixel]) -> Image {
    let mut buffer = SharedPixelBuffer::new(width as u32, height as u32);
    copy(buffer.make_mut_slice(), px);
    Image::from_rgba8(buffer)
}

fn finished(c: &Canvas) -> Image {
    image(c.width() as usize, c.height() as usize, &c.px)
}

/// The unrotated body, pointing east. GPU renderers rotate it per frame.
pub(super) fn car(paint: Paint, wear: Wear) -> Image {
    finished(&art::body(paint, wear))
}

/// The software renderer can't rotate images, so bake each heading into its own sprite.
pub(super) fn sprite(paint: Paint, wear: Wear, degrees: i32) -> Image {
    finished(&art::sprite(paint, wear, degrees))
}

/// Editor ghost and palette icon for a prop at a given rotation.
pub fn preview(kind: Prop, turns: u8) -> Image {
    finished(&art::preview(kind, turns))
}
