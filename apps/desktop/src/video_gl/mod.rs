//! Draws decoded video with the OpenGL context of the main window, so no picture is converted or
//! scaled by the CPU.
//!
//! ```text
//! viewer thread ── Feed ──> UI thread, before Slint draws ──> RGBA texture ──> `slint::Image`
//!   GpuSurface               Importer (one per kind of surface)
//!   NV12 bytes               Upload (copied by the viewer thread into mapped GL buffers)
//! ```
//!
//! Every viewer has one output texture, as large as its tile. A shader converts and scales into
//! it. If OpenGL is too old for that, [`Support`] says so and the viewers stay with RGBA pictures.
//!
//! A new kind of [`GpuSurface`] needs an [`Importer`] and a line in [`importer`].

#![allow(unsafe_code)] // OpenGL. Each `unsafe` states what it relies on.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use mumina_client_core::GpuSurface;

#[cfg(target_os = "android")]
mod android;
#[cfg(any(windows, test))]
mod compare;
mod context;
#[cfg(windows)]
mod d3d11;
#[cfg(target_os = "linux")]
mod dmabuf;
mod draw;
mod feed;
mod output;
mod upload;

#[cfg(all(test, target_os = "android"))]
mod android_tests;
#[cfg(all(test, target_os = "linux"))]
mod offscreen;
#[cfg(all(test, target_os = "linux"))]
mod tests;

pub use context::{Gl, ProcLoader};
pub use draw::{Draw, Sampled};
pub use feed::{Feed, Shown};
pub use output::OutputTexture;

/// Draws one kind of [`GpuSurface`]. Lives as long as the OpenGL context and serves all viewers.
/// Every call happens on the UI thread with the context current.
pub trait Importer {
    /// Draw `surface` over all of `to`, whose framebuffer and viewport are already set. Keep the
    /// surface until the GPU is done with it, without waiting here.
    ///
    /// [`Draw::draw`] does the drawing for textures that hold the picture. State covered by
    /// [`context::SavedState`] may be left changed.
    ///
    /// An error switches the viewer to pictures in CPU memory, so report anything that would
    /// show a wrong or black picture.
    fn draw(
        &mut self,
        gl: &Gl,
        shaders: &Draw,
        surface: GpuSurface,
        to: &OutputTexture,
    ) -> Result<(), String>;

    /// A viewer ended, so caches may hold more than is needed.
    fn viewer_gone(&mut self, _gl: &Gl) {}

    /// The context goes away. Nothing may touch it afterwards.
    fn destroy(&mut self, gl: &Gl);
}

/// The importer for the surfaces of this platform, if the context can do it.
#[cfg(target_os = "linux")]
fn importer(gl: &Gl, _load: ProcLoader<'_>) -> Result<Box<dyn Importer>, String> {
    dmabuf::DmaBufImporter::new(gl).map(|i| Box::new(i) as Box<dyn Importer>)
}

#[cfg(windows)]
fn importer(_gl: &Gl, load: ProcLoader<'_>) -> Result<Box<dyn Importer>, String> {
    d3d11::D3d11Importer::new(load).map(|i| Box::new(i) as Box<dyn Importer>)
}

#[cfg(target_os = "android")]
fn importer(gl: &Gl, _load: ProcLoader<'_>) -> Result<Box<dyn Importer>, String> {
    android::HardwareBufferImporter::new(gl).map(|i| Box::new(i) as Box<dyn Importer>)
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
fn importer(_gl: &Gl, _load: ProcLoader<'_>) -> Result<Box<dyn Importer>, String> {
    Err("this platform has no importer".into())
}

/// How pictures should reach a viewer, best last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Route {
    /// RGBA pictures, converted by the decoder.
    Rgba = 0,
    /// NV12 pictures in CPU memory.
    Bytes = 1,
    /// Surfaces that stay on the GPU.
    Surface = 2,
}

/// A [`Route`] that any thread can read.
#[derive(Debug)]
struct SharedRoute(AtomicU8);

impl SharedRoute {
    const fn new(route: Route) -> Self {
        Self(AtomicU8::new(route as u8))
    }

    fn get(&self) -> Route {
        match self.0.load(Ordering::Acquire) {
            2 => Route::Surface,
            1 => Route::Bytes,
            _ => Route::Rgba,
        }
    }

    fn set(&self, route: Route) {
        self.0.store(route as u8, Ordering::Release);
    }
}

/// What the OpenGL context can show.
pub struct Support(SharedRoute);

impl Default for Support {
    fn default() -> Self {
        Self(SharedRoute::new(Route::Rgba))
    }
}

impl Support {
    #[must_use]
    pub fn best(&self) -> Route {
        self.0.get()
    }
}

/// One viewer's side on the UI thread.
struct Viewer {
    feed: Arc<Feed>,
    upload: upload::Upload,
    output: Option<OutputTexture>,
}

/// Everything that lives in one OpenGL context.
struct Live {
    gl: Gl,
    shaders: Draw,
    importer: Option<Box<dyn Importer>>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FeedKey {
    Share(u16),
    Media(u32),
}

/// A viewer's picture changed in [`VideoGl::render`].
pub struct Drawn {
    pub id: FeedKey,
    pub shown: Shown,
    /// Set when the viewer has another texture than before.
    pub texture: Option<OutputTexture>,
}

/// Converts the newest pictures of all viewers. Lives on the UI thread.
#[derive(Default)]
pub struct VideoGl {
    support: Arc<Support>,
    live: Option<Live>,
    viewers: HashMap<FeedKey, Viewer>,
    /// Viewers whose OpenGL objects are deleted at the next chance.
    removed: Vec<Viewer>,
}

impl VideoGl {
    #[must_use]
    pub fn support(&self) -> Arc<Support> {
        Arc::clone(&self.support)
    }

    /// Start to show `feed` as viewer `id`.
    pub fn add(&mut self, id: FeedKey, feed: Arc<Feed>) {
        self.remove(id);
        self.viewers.insert(
            id,
            Viewer {
                feed,
                upload: upload::Upload::default(),
                output: None,
            },
        );
    }

    pub fn texture(&self, id: FeedKey) -> Option<OutputTexture> {
        self.viewers.get(&id)?.output
    }

    pub fn remove(&mut self, id: FeedKey) {
        if let Some(viewer) = self.viewers.remove(&id) {
            viewer.feed.close();
            self.removed.push(viewer);
        }
    }

    /// Whether [`Self::render`] would do something.
    #[must_use]
    pub fn has_work(&self) -> bool {
        self.live.is_some()
            && (!self.removed.is_empty() || self.viewers.values().any(|v| v.feed.has_work()))
    }

    /// The window has a new OpenGL context, and it is current.
    pub fn setup(&mut self, load: ProcLoader<'_>) {
        self.teardown();
        // SAFETY: the caller guarantees a current context and its own loader.
        let opened = unsafe { Gl::load(load) }.and_then(|gl| {
            let kept = context::SavedState::take(&gl);
            let shaders = Draw::new(&gl);
            kept.restore(&gl);
            Ok((shaders?, gl))
        });
        let (shaders, gl) = match opened {
            Ok(opened) => opened,
            Err(why) => {
                tracing::info!("video is converted by the CPU: {why}");
                return;
            }
        };
        let importer = importer(&gl, load)
            .inspect_err(|why| tracing::info!("decoded video is copied to the GPU: {why}"))
            .ok();
        self.support.0.set(if importer.is_some() {
            Route::Surface
        } else {
            Route::Bytes
        });
        self.live = Some(Live {
            gl,
            shaders,
            importer,
        });
        for viewer in self.viewers.values() {
            viewer.feed.repeat();
        }
    }

    /// The OpenGL context goes away, and it is still current.
    pub fn teardown(&mut self) {
        self.support.0.set(Route::Rgba);
        let Some(mut live) = self.live.take() else {
            self.removed.clear();
            return;
        };
        let kept = context::SavedState::take(&live.gl);
        for mut viewer in self.removed.drain(..) {
            viewer.free(&live.gl);
        }
        for viewer in self.viewers.values_mut() {
            viewer.free(&live.gl);
        }
        if let Some(importer) = &mut live.importer {
            importer.destroy(&live.gl);
        }
        live.shaders.destroy(&live.gl);
        kept.restore(&live.gl);
    }

    /// Draw what is new since the last call. The context is current, and Slint draws next.
    pub fn render(&mut self) -> Vec<Drawn> {
        if !self.has_work() {
            return Vec::new();
        }
        let Some(live) = &mut self.live else {
            return Vec::new();
        };
        let kept = context::SavedState::take(&live.gl);
        for mut viewer in self.removed.drain(..) {
            viewer.free(&live.gl);
            if let Some(importer) = &mut live.importer {
                importer.viewer_gone(&live.gl);
            }
        }
        let mut drawn = Vec::new();
        for (&id, viewer) in &mut self.viewers {
            if let Some((shown, texture)) = viewer.render(live) {
                drawn.push(Drawn { id, shown, texture });
            }
        }
        kept.restore(&live.gl);
        drawn
    }
}

impl Viewer {
    fn render(&mut self, live: &mut Live) -> Option<(Shown, Option<OutputTexture>)> {
        self.upload.serve(&live.gl, &self.feed);
        let picture = self.feed.take()?;
        let shown = picture.shown;
        let limit = match picture.content {
            feed::Content::Surface(_) => Route::Bytes,
            feed::Content::Staged(_) => Route::Rgba,
        };
        match self.draw(live, picture) {
            Ok(texture) => Some((shown, texture)),
            Err(why) => {
                tracing::warn!("cannot draw a decoded picture, going on with {limit:?}: {why}");
                self.feed.limit(limit);
                None
            }
        }
    }

    /// Returns the texture when it is not the one of the last picture.
    fn draw(
        &mut self,
        live: &mut Live,
        picture: feed::Picture,
    ) -> Result<Option<OutputTexture>, String> {
        let gl = &live.gl;
        let shown = picture.shown;
        let size = output::fit((shown.width, shown.height), self.feed.tile());
        let current = self.output.filter(|o| o.size() == size);
        let output = match current {
            Some(output) => output,
            None => OutputTexture::new(gl, size)?,
        };
        let drawn = match picture.content {
            feed::Content::Surface(surface) => match &mut live.importer {
                Some(importer) => {
                    output.bind(gl);
                    importer.draw(gl, &live.shaders, surface, &output)
                }
                None => Err("no importer".into()),
            },
            feed::Content::Staged(staged) => self
                .upload
                .upload(gl, &self.feed, staged, shown)
                .and_then(|sampled| {
                    output.bind(gl);
                    live.shaders.draw(gl, sampled, &output)
                }),
        };
        if let Err(why) = drawn {
            if current.is_none() {
                output.delete(gl);
            }
            return Err(why);
        }
        if current.is_some() {
            return Ok(None);
        }
        // Nothing draws the old one any more: Slint gets the new one before it draws.
        if let Some(old) = self.output.replace(output) {
            old.delete(gl);
        }
        Ok(Some(output))
    }

    fn free(&mut self, gl: &Gl) {
        self.upload.free(gl, &self.feed);
        if let Some(output) = self.output.take() {
            output.delete(gl);
        }
    }
}
