//! `wgpu`'s calls, written down as commands for the host.

use std::cell::RefCell;
use std::future::ready;
use std::ops::Range;
use std::pin::Pin;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mumina_arcade::gpu::{Binding, BufferPlace, Command, Id, Part, TexturePlace, VertexBuffer};
use mumina_arcade::gpu::{RenderPipeline, Stage};
use wgpu::custom::*;

mod device;

pub(crate) use device::{Device, Queue};

static COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());
static NEXT: AtomicU32 = AtomicU32::new(1);
thread_local! {
    /// Buffers being read, by ticket.
    static READS: RefCell<Vec<(u32, Waiting)>> = const { RefCell::new(Vec::new()) };
}

type Mapped = Arc<Mutex<Option<Mapping>>>;

struct Waiting {
    into: Mapped,
    start: u64,
    done: BufferMapCallback,
}

/// The game's copy of a mapped part of a buffer.
struct Mapping {
    start: u64,
    bytes: Vec<u8>,
    write: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn push(command: Command) {
    lock(&COMMANDS).push(command);
}

pub(crate) fn take_commands() -> Vec<Command> {
    std::mem::take(&mut *lock(&COMMANDS))
}

fn new_id() -> Id {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn finish_read(ticket: u32, bytes: Vec<u8>) {
    let waiting = READS.with_borrow_mut(|reads| {
        let found = reads.iter().position(|(t, _)| *t == ticket);
        found.map(|i| reads.swap_remove(i).1)
    });
    if let Some(waiting) = waiting {
        *lock(&waiting.into) = Some(Mapping {
            start: waiting.start,
            bytes,
            write: false,
        });
        (waiting.done)(Ok(()));
    }
}

fn unsupported(what: &str) -> ! {
    panic!("arcade games can't use {what}");
}

/// Something the host keeps for the game until this is dropped.
#[derive(Debug)]
pub(crate) struct Handle(Id);

impl Handle {
    fn new() -> Self {
        Self(new_id())
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        push(Command::Drop(self.0));
    }
}

macro_rules! plain {
    ($($name:ident: $interface:ident),*) => {$(
        #[derive(Debug)]
        pub(crate) struct $name(Handle);
        impl $interface for $name {}
        impl $name {
            pub(crate) fn id(&self) -> Id {
                self.0.0
            }
        }
    )*};
}

plain! {
    BindGroupLayout: BindGroupLayoutInterface,
    BindGroup: BindGroupInterface,
    TextureView: TextureViewInterface,
    Sampler: SamplerInterface,
    PipelineLayout: PipelineLayoutInterface
}

const OTHER_DEVICE: &str = "something of the arcade's own device";

macro_rules! ids {
    ($($name:ident($api:ty) = $ours:ty;)*) => {$(
        pub(crate) fn $name(thing: &$api) -> Id {
            thing.as_custom::<$ours>().expect(OTHER_DEVICE).id()
        }
    )*};
}

ids! {
    texture_id(wgpu::Texture) = Texture;
    view_id(wgpu::TextureView) = TextureView;
    buffer_id(wgpu::Buffer) = Buffer;
    any_buffer_id(DispatchBuffer) = Buffer;
    sampler_id(wgpu::Sampler) = Sampler;
    shader_id(wgpu::ShaderModule) = Shader;
    layout_id(wgpu::BindGroupLayout) = BindGroupLayout;
    pipeline_layout_id(wgpu::PipelineLayout) = PipelineLayout;
    bind_group_id(DispatchBindGroup) = BindGroup;
    render_pipeline_id(DispatchRenderPipeline) = Pipeline;
    compute_pipeline_id(DispatchComputePipeline) = Pipeline;
}

pub(crate) fn texture_place(place: &wgpu::TexelCopyTextureInfo<'_>) -> TexturePlace {
    TexturePlace {
        texture: texture_id(place.texture),
        mip_level: place.mip_level,
        origin: place.origin,
        aspect: place.aspect,
    }
}

pub(crate) fn buffer_place(place: &wgpu::TexelCopyBufferInfo<'_>) -> BufferPlace {
    BufferPlace {
        buffer: buffer_id(place.buffer),
        layout: place.layout,
    }
}

#[derive(Debug)]
pub(crate) struct Shader(Handle);

impl Shader {
    fn id(&self) -> Id {
        self.0.0
    }
}

impl ShaderModuleInterface for Shader {
    fn get_compilation_info(&self) -> Pin<Box<dyn ShaderCompilationInfoFuture>> {
        Box::pin(ready(wgpu::CompilationInfo {
            messages: Vec::new(),
        }))
    }
}

#[derive(Debug)]
pub(crate) struct Pipeline(Handle);

impl Pipeline {
    fn id(&self) -> Id {
        self.0.0
    }

    fn layout(&self, index: u32) -> DispatchBindGroupLayout {
        let handle = Handle::new();
        push(Command::BindGroupLayoutOf {
            id: handle.0,
            pipeline: self.0.0,
            index,
        });
        DispatchBindGroupLayout::custom(BindGroupLayout(handle))
    }
}

impl RenderPipelineInterface for Pipeline {
    fn get_bind_group_layout(&self, index: u32) -> DispatchBindGroupLayout {
        self.layout(index)
    }
}

impl ComputePipelineInterface for Pipeline {
    fn get_bind_group_layout(&self, index: u32) -> DispatchBindGroupLayout {
        self.layout(index)
    }

    fn get_subgroup_size(&self) -> Option<u32> {
        None
    }
}

#[derive(Debug)]
pub(crate) struct Texture {
    handle: Handle,
    size: wgpu::Extent3d,
    mips: u32,
    samples: u32,
    dimension: wgpu::TextureDimension,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
    binding: Option<wgpu::TextureViewDimension>,
}

impl Texture {
    pub(crate) fn id(&self) -> Id {
        self.handle.0
    }
}

impl TextureInterface for Texture {
    fn create_view(&self, desc: &wgpu::TextureViewDescriptor<'_>) -> DispatchTextureView {
        let handle = Handle::new();
        push(Command::CreateView {
            id: handle.0,
            texture: self.handle.0,
            view: mumina_arcade::gpu::View {
                label: (),
                format: desc.format,
                dimension: desc.dimension,
                usage: desc.usage,
                aspect: desc.aspect,
                base_mip_level: desc.base_mip_level,
                mip_level_count: desc.mip_level_count,
                base_array_layer: desc.base_array_layer,
                array_layer_count: desc.array_layer_count,
                swizzle: desc.swizzle,
            },
        });
        DispatchTextureView::custom(TextureView(handle))
    }

    fn destroy(&self) {}

    fn size(&self) -> wgpu::Extent3d {
        self.size
    }

    fn mip_level_count(&self) -> u32 {
        self.mips
    }

    fn sample_count(&self) -> u32 {
        self.samples
    }

    fn dimension(&self) -> wgpu::TextureDimension {
        self.dimension
    }

    fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    fn usage(&self) -> wgpu::TextureUsages {
        self.usage
    }

    fn texture_binding_view_dimension(&self) -> Option<wgpu::TextureViewDimension> {
        self.binding
    }
}

pub(crate) struct Buffer {
    handle: Handle,
    size: u64,
    usage: wgpu::BufferUsages,
    mapped: Mapped,
}

impl std::fmt::Debug for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Buffer").field(&self.handle.0).finish()
    }
}

impl Buffer {
    fn id(&self) -> Id {
        self.handle.0
    }
}

impl BufferInterface for Buffer {
    fn map_async(&self, mode: wgpu::MapMode, range: Range<u64>, done: BufferMapCallback) {
        if mode == wgpu::MapMode::Write {
            // Nothing to wait for: the host gets the bytes when the game is done with them.
            *lock(&self.mapped) = Some(Mapping {
                start: range.start,
                bytes: vec![0; (range.end - range.start) as usize],
                write: true,
            });
            done(Ok(()));
            return;
        }
        let ticket = new_id();
        push(Command::Read {
            ticket,
            from: Part {
                buffer: self.handle.0,
                offset: range.start,
                size: Some(range.end - range.start),
            },
        });
        let waiting = Waiting {
            into: Arc::clone(&self.mapped),
            start: range.start,
            done,
        };
        READS.with_borrow_mut(|reads| reads.push((ticket, waiting)));
    }

    fn get_mapped_range(
        &self,
        range: Range<u64>,
    ) -> Result<DispatchBufferMappedRange, wgpu::MapRangeError> {
        let mapped = lock(&self.mapped);
        let mapping = mapped.as_ref().expect("wgpu checks that it is mapped");
        let start = (range.start - mapping.start) as usize;
        let bytes = mapping.bytes[start..start + (range.end - range.start) as usize].to_vec();
        Ok(DispatchBufferMappedRange::custom(MappedRange {
            bytes,
            into: mapping.write.then(|| (Arc::clone(&self.mapped), start)),
        }))
    }

    fn unmap(&self) {
        if let Some(mapping) = lock(&self.mapped).take()
            && mapping.write
        {
            push(Command::WriteBuffer {
                buffer: self.handle.0,
                offset: mapping.start,
                data: mapping.bytes.into(),
            });
        }
    }

    fn destroy(&self) {}

    fn size(&self) -> u64 {
        self.size
    }

    fn usage(&self) -> wgpu::BufferUsages {
        self.usage
    }
}

/// A copy, which goes back into the mapping once the game lets go of it.
struct MappedRange {
    bytes: Vec<u8>,
    into: Option<(Mapped, usize)>,
}

impl std::fmt::Debug for MappedRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MappedRange({})", self.bytes.len())
    }
}

impl Drop for MappedRange {
    fn drop(&mut self) {
        if let Some((mapped, start)) = &self.into
            && let Some(mapping) = lock(mapped).as_mut()
        {
            mapping.bytes[*start..*start + self.bytes.len()].copy_from_slice(&self.bytes);
        }
    }
}

#[allow(unsafe_code)] // The trait's own; there is only ordinary memory here.
impl BufferMappedRangeInterface for MappedRange {
    unsafe fn read_slice(&self) -> &[u8] {
        &self.bytes
    }

    unsafe fn write_slice(&mut self) -> wgpu::WriteOnly<'_, [u8]> {
        wgpu::WriteOnly::from_mut(&mut self.bytes)
    }
}
