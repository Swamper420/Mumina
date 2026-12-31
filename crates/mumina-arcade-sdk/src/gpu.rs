//! The graphics card, through the usual [`wgpu`] crate.
//!
//! [`open`] gives a [`wgpu::Device`] and [`wgpu::Queue`] that work as always, so renderers and
//! libraries written for `wgpu` run in a game as they are. There is no surface: draw into a
//! texture, such as that of a [`Canvas`], and [`present`] it.
//!
//! Mistakes don't come back as errors. Mumina ends the game and writes them to its log.

mod backend;
mod passes;

use mumina_arcade::gpu::Command;

use crate::{ClientStart, Screen};

pub(crate) use backend::finish_read;

/// The graphics card, or `None` when this device has none.
#[must_use]
pub fn open(start: &ClientStart) -> Option<(wgpu::Device, wgpu::Queue)> {
    let device = backend::Device::new(start.gpu.clone()?);
    let queue = wgpu::Queue::from_custom(backend::Queue);
    Some((wgpu::Device::from_custom(device), queue))
}

/// Show `texture`: 8-bit RGBA or BGRA, one sample, made with
/// [`wgpu::TextureUsages::RENDER_ATTACHMENT`]. Submit the drawing first.
///
/// # Panics
/// The texture is from another device than [`open`]'s.
pub fn present(texture: &wgpu::Texture) {
    let texture = texture
        .as_custom::<backend::Texture>()
        .expect("a texture of the arcade's device");
    backend::push(Command::Present(texture.id()));
    flush();
}

/// Send what is waiting to the graphics card. Happens by itself after every event.
pub(crate) fn flush() {
    let commands = backend::take_commands();
    if !commands.is_empty() {
        crate::host::gpu(&mumina_arcade::encode(&commands));
    }
}

/// A texture as large as the game's part of the screen, to draw into and present.
pub struct Canvas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Canvas {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    #[must_use]
    pub fn new(device: &wgpu::Device, screen: Screen) -> Self {
        Self::with_format(device, screen, Self::FORMAT)
    }

    /// [`Self::FORMAT`] mixes colours like light does. `Rgba8Unorm` mixes them like most picture
    /// editors, which suits flat drawings.
    #[must_use]
    pub fn with_format(device: &wgpu::Device, screen: Screen, format: wgpu::TextureFormat) -> Self {
        let max = device.limits().max_texture_dimension_2d;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: screen.width.clamp(1, max),
                height: screen.height.clamp(1, max),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }

    #[must_use]
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Width and height.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }

    pub fn present(&self) {
        present(&self.texture);
    }
}
