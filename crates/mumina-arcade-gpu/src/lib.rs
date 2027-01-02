//! Runs the graphics commands of a sealed game (`mumina_arcade::gpu`).
//!
//! Every game gets a device of its own, so nothing it does reaches another game or Mumina's own
//! windows. `wgpu` checks each command and shader, the way browsers do for web pages, and the
//! first mistake ends the game with a message. Pictures are drawn off the screen and copied into
//! ordinary memory, which works with every graphics card and window.

mod commands;
mod convert;
mod picture;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};

use mumina_arcade::abi::GpuInfo;
use mumina_arcade::gpu::{Command, Id};
use thiserror::Error;

use picture::Pictures;
pub use picture::Shown;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("graphics: {0}")]
pub struct GpuError(String);

impl GpuError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// How much graphics memory a game may take.
const MAX_BYTES: u64 = if cfg!(target_os = "android") {
    512 * 1024 * 1024
} else {
    2 * 1024 * 1024 * 1024
};
/// Most things a game may have at once.
const MAX_THINGS: usize = 65_536;

/// Anything a game made and named.
enum Thing {
    Buffer(wgpu::Buffer),
    Texture(wgpu::Texture, u64),
    View(wgpu::TextureView),
    Sampler(wgpu::Sampler),
    Shader(wgpu::ShaderModule),
    BindGroupLayout(wgpu::BindGroupLayout),
    PipelineLayout(wgpu::PipelineLayout),
    BindGroup(wgpu::BindGroup),
    RenderPipeline(wgpu::RenderPipeline),
    ComputePipeline(wgpu::ComputePipeline),
}

impl Thing {
    fn bytes(&self) -> u64 {
        match self {
            Self::Buffer(buffer) => buffer.size(),
            Self::Texture(_, bytes) => *bytes,
            _ => 0,
        }
    }
}

type Failure = Arc<Mutex<Option<String>>>;

/// One game's graphics card.
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: GpuInfo,
    things: HashMap<Id, Thing>,
    bytes: u64,
    /// The first thing that went wrong.
    failure: Failure,
    pictures: Pictures,
    reads: Vec<commands::Read>,
}

impl Gpu {
    /// A device for one game, or `None` when this computer has no usable graphics card.
    #[must_use]
    pub fn open() -> Option<Self> {
        // Drivers are the least predictable code around. No graphics beats no Mumina.
        catch_unwind(|| pollster::block_on(Self::request()))
            .ok()
            .flatten()
    }

    async fn request() -> Option<Self> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .inspect_err(|e| tracing::info!("no graphics card for games: {e}"))
            .ok()?;
        let has = adapter.limits();
        let compute = has.max_compute_workgroups_per_dimension > 0
            && has.max_storage_buffers_per_shader_stage > 0;
        // The same for every game on every device, as far as the card goes along.
        let wanted = if compute {
            wgpu::Limits::downlevel_defaults()
        } else {
            wgpu::Limits::downlevel_webgl2_defaults()
        }
        .using_resolution(has);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("arcade"),
                required_limits: wanted.clone(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .inspect_err(|e| tracing::warn!("games can't use the graphics card: {e}"))
            .ok()?;
        let failure = Failure::default();
        let on_error = Arc::clone(&failure);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            fail(&on_error, error.to_string());
        }));
        let on_lost = Arc::clone(&failure);
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                fail(&on_lost, format!("the graphics card gave up: {message}"));
            }
        });
        let name = adapter.get_info().name;
        tracing::info!("a game draws with {name}");
        Some(Self {
            info: GpuInfo {
                name,
                max_texture: wanted.max_texture_dimension_2d,
                compute,
            },
            device,
            queue,
            things: HashMap::new(),
            bytes: 0,
            failure,
            pictures: Pictures::default(),
            reads: Vec::new(),
        })
    }

    #[must_use]
    pub fn info(&self) -> &GpuInfo {
        &self.info
    }

    /// Run a list of commands in CBOR.
    ///
    /// # Errors
    /// The first mistake in them. The game is over then.
    pub fn run(&mut self, commands: &[u8]) -> Result<(), GpuError> {
        let commands: Vec<Command> = mumina_arcade::decode(commands)
            .ok_or_else(|| GpuError::new("this Mumina doesn't know one of the game's commands"))?;
        // `wgpu` panics about a few mistakes instead of reporting them.
        let done = catch_unwind(AssertUnwindSafe(|| {
            commands.into_iter().try_for_each(|c| {
                self.failed()?;
                self.command(c)
            })
        }));
        done.unwrap_or_else(|panic| {
            let text = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied());
            Err(GpuError::new(text.unwrap_or("invalid command")))
        })?;
        self.failed()
    }

    fn failed(&self) -> Result<(), GpuError> {
        let failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
        failure.as_ref().map_or(Ok(()), |f| Err(GpuError::new(f)))
    }

    fn keep(&mut self, id: Id, thing: Thing) -> Result<(), GpuError> {
        self.let_go(id);
        self.bytes = self.bytes.saturating_add(thing.bytes());
        self.things.insert(id, thing);
        if self.things.len() > MAX_THINGS || self.bytes > MAX_BYTES {
            return Err(GpuError::new("the game needs too much graphics memory"));
        }
        Ok(())
    }

    fn let_go(&mut self, id: Id) {
        if let Some(thing) = self.things.remove(&id) {
            self.bytes = self.bytes.saturating_sub(thing.bytes());
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.things.clear();
        self.pictures.clear();
        self.reads.clear();
        self.device.destroy();
    }
}

fn fail(failure: &Failure, message: String) {
    failure
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert(message);
}
