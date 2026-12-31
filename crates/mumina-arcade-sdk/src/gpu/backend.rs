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

use super::passes;
use crate::GpuInfo;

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

/// Bytes for `Queue::write_buffer_with`.
#[derive(Debug)]
struct Staging(Vec<u8>);

#[allow(unsafe_code)] // The trait's own; there is only ordinary memory here.
impl QueueWriteBufferInterface for Staging {
    fn len(&self) -> usize {
        self.0.len()
    }

    unsafe fn write_slice(&mut self) -> wgpu::WriteOnly<'_, [u8]> {
        wgpu::WriteOnly::from_mut(&mut self.0)
    }
}

#[derive(Debug)]
pub(crate) struct Device {
    info: GpuInfo,
}

impl Device {
    pub(crate) fn new(info: GpuInfo) -> Self {
        Self { info }
    }
}

fn stage(shader: &wgpu::ShaderModule, entry: Option<&str>, constants: &[(&str, f64)]) -> Stage {
    Stage {
        shader: shader_id(shader),
        entry: entry.map(Into::into),
        constants: constants
            .iter()
            .map(|(name, value)| ((*name).into(), *value))
            .collect(),
    }
}

#[allow(unsafe_code)] // Some of the trait's functions are unsafe to call. None of them do anything here.
impl DeviceInterface for Device {
    fn features(&self) -> wgpu::Features {
        wgpu::Features::empty()
    }

    fn limits(&self) -> wgpu::Limits {
        let limits = if self.info.compute {
            wgpu::Limits::downlevel_defaults()
        } else {
            wgpu::Limits::downlevel_webgl2_defaults()
        };
        wgpu::Limits {
            max_texture_dimension_1d: self.info.max_texture,
            max_texture_dimension_2d: self.info.max_texture,
            ..limits
        }
    }

    fn is_surface_supported(&self, _surface: &DispatchSurface) -> bool {
        false
    }

    fn adapter_info(&self) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo {
            name: self.info.name.clone(),
            ..wgpu::AdapterInfo::new(wgpu::DeviceType::Other, wgpu::Backend::BrowserWebGpu)
        }
    }

    fn queue(&self) -> DispatchQueue {
        DispatchQueue::custom(Queue)
    }

    fn create_shader_module(
        &self,
        desc: wgpu::ShaderModuleDescriptor<'_>,
        _checks: wgpu::ShaderRuntimeChecks,
    ) -> DispatchShaderModule {
        let wgpu::ShaderSource::Wgsl(wgsl) = desc.source else {
            unsupported("shaders other than WGSL");
        };
        let handle = Handle::new();
        push(Command::CreateShader {
            id: handle.0,
            wgsl: wgsl.into_owned(),
        });
        DispatchShaderModule::custom(Shader(handle))
    }

    unsafe fn create_shader_module_passthrough(
        &self,
        _desc: &wgpu::ShaderModuleDescriptorPassthrough<'_>,
    ) -> DispatchShaderModule {
        unsupported("shaders other than WGSL")
    }

    fn create_bind_group_layout(
        &self,
        desc: &wgpu::BindGroupLayoutDescriptor<'_>,
    ) -> DispatchBindGroupLayout {
        let handle = Handle::new();
        push(Command::CreateBindGroupLayout {
            id: handle.0,
            entries: desc.entries.to_vec(),
        });
        DispatchBindGroupLayout::custom(BindGroupLayout(handle))
    }

    fn create_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> DispatchBindGroup {
        let handle = Handle::new();
        let entries = desc.entries.iter().map(|entry| {
            let binding = match &entry.resource {
                wgpu::BindingResource::Buffer(b) => Binding::Buffer(Part {
                    buffer: buffer_id(b.buffer),
                    offset: b.offset,
                    size: b.size.map(std::num::NonZero::get),
                }),
                wgpu::BindingResource::Sampler(s) => Binding::Sampler(sampler_id(s)),
                wgpu::BindingResource::TextureView(v) => Binding::View(view_id(v)),
                _ => unsupported("arrays of bindings"),
            };
            (entry.binding, binding)
        });
        push(Command::CreateBindGroup {
            id: handle.0,
            layout: layout_id(desc.layout),
            entries: entries.collect(),
        });
        DispatchBindGroup::custom(BindGroup(handle))
    }

    fn create_pipeline_layout(
        &self,
        desc: &wgpu::PipelineLayoutDescriptor<'_>,
    ) -> DispatchPipelineLayout {
        if desc.immediate_size > 0 {
            unsupported("immediates");
        }
        let handle = Handle::new();
        push(Command::CreatePipelineLayout {
            id: handle.0,
            groups: desc
                .bind_group_layouts
                .iter()
                .map(|layout| layout.map(layout_id))
                .collect(),
        });
        DispatchPipelineLayout::custom(PipelineLayout(handle))
    }

    fn create_render_pipeline(
        &self,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> DispatchRenderPipeline {
        let handle = Handle::new();
        let vertex = &desc.vertex;
        let buffers = vertex.buffers.iter().map(|buffer| {
            buffer.as_ref().map(|b| VertexBuffer {
                stride: b.array_stride,
                step: b.step_mode,
                attributes: b.attributes.to_vec(),
            })
        });
        let fragment = desc.fragment.as_ref().map(|f| {
            let stage = stage(f.module, f.entry_point, f.compilation_options.constants);
            (stage, f.targets.to_vec())
        });
        push(Command::CreateRenderPipeline {
            id: handle.0,
            pipeline: Box::new(RenderPipeline {
                layout: desc.layout.map(pipeline_layout_id),
                vertex: stage(
                    vertex.module,
                    vertex.entry_point,
                    vertex.compilation_options.constants,
                ),
                buffers: buffers.collect(),
                primitive: desc.primitive,
                depth_stencil: desc.depth_stencil.clone(),
                multisample: desc.multisample,
                fragment,
            }),
        });
        DispatchRenderPipeline::custom(Pipeline(handle))
    }

    fn create_mesh_pipeline(
        &self,
        _desc: &wgpu::MeshPipelineDescriptor<'_>,
    ) -> DispatchRenderPipeline {
        unsupported("mesh shaders")
    }

    fn create_compute_pipeline(
        &self,
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> DispatchComputePipeline {
        let handle = Handle::new();
        push(Command::CreateComputePipeline {
            id: handle.0,
            layout: desc.layout.map(pipeline_layout_id),
            stage: stage(
                desc.module,
                desc.entry_point,
                desc.compilation_options.constants,
            ),
        });
        DispatchComputePipeline::custom(Pipeline(handle))
    }

    fn create_ray_tracing_pipeline(
        &self,
        _desc: &wgpu::RayTracingPipelineDescriptor<'_>,
    ) -> DispatchRayTracingPipeline {
        unsupported("ray tracing")
    }

    unsafe fn create_pipeline_cache(
        &self,
        _desc: &wgpu::PipelineCacheDescriptor<'_>,
    ) -> DispatchPipelineCache {
        unsupported("pipeline caches")
    }

    fn create_buffer(&self, desc: &wgpu::BufferDescriptor<'_>) -> DispatchBuffer {
        let handle = Handle::new();
        push(Command::CreateBuffer {
            id: handle.0,
            size: desc.size,
            usage: desc.usage,
        });
        let mapping = desc.mapped_at_creation.then(|| Mapping {
            start: 0,
            bytes: vec![0; desc.size as usize],
            write: true,
        });
        DispatchBuffer::custom(Buffer {
            handle,
            size: desc.size,
            usage: desc.usage,
            mapped: Arc::new(Mutex::new(mapping)),
        })
    }

    fn create_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> DispatchTexture {
        let handle = Handle::new();
        push(Command::CreateTexture {
            id: handle.0,
            texture: mumina_arcade::gpu::Texture {
                label: (),
                size: desc.size,
                mip_level_count: desc.mip_level_count,
                sample_count: desc.sample_count,
                dimension: desc.dimension,
                format: desc.format,
                usage: desc.usage,
                view_formats: desc.view_formats.to_vec(),
                texture_binding_view_dimension: desc.texture_binding_view_dimension,
            },
        });
        DispatchTexture::custom(Texture {
            handle,
            size: desc.size,
            mips: desc.mip_level_count,
            samples: desc.sample_count,
            dimension: desc.dimension,
            format: desc.format,
            usage: desc.usage,
            binding: desc.texture_binding_view_dimension,
        })
    }

    fn create_external_texture(
        &self,
        _desc: &wgpu::ExternalTextureDescriptor<'_>,
        _planes: &[&wgpu::TextureView],
    ) -> DispatchExternalTexture {
        unsupported("external textures")
    }

    fn create_blas(
        &self,
        _desc: &wgpu::CreateBlasDescriptor<'_>,
        _sizes: wgpu::BlasGeometrySizeDescriptors,
    ) -> (Option<u64>, DispatchBlas) {
        unsupported("ray tracing")
    }

    fn create_tlas(&self, _desc: &wgpu::CreateTlasDescriptor<'_>) -> DispatchTlas {
        unsupported("ray tracing")
    }

    fn create_sampler(&self, desc: &wgpu::SamplerDescriptor<'_>) -> DispatchSampler {
        let handle = Handle::new();
        push(Command::CreateSampler {
            id: handle.0,
            sampler: mumina_arcade::gpu::Sampler {
                label: (),
                address_mode_u: desc.address_mode_u,
                address_mode_v: desc.address_mode_v,
                address_mode_w: desc.address_mode_w,
                mag_filter: desc.mag_filter,
                min_filter: desc.min_filter,
                mipmap_filter: desc.mipmap_filter,
                lod_min_clamp: desc.lod_min_clamp,
                lod_max_clamp: desc.lod_max_clamp,
                compare: desc.compare,
                anisotropy_clamp: desc.anisotropy_clamp,
                border_color: desc.border_color,
            },
        });
        DispatchSampler::custom(Sampler(handle))
    }

    fn create_query_set(&self, _desc: &wgpu::QuerySetDescriptor<'_>) -> DispatchQuerySet {
        unsupported("queries")
    }

    fn create_command_encoder(
        &self,
        _desc: &wgpu::CommandEncoderDescriptor<'_>,
    ) -> DispatchCommandEncoder {
        DispatchCommandEncoder::custom(passes::Encoder::default())
    }

    fn create_render_bundle_encoder(
        &self,
        _desc: &wgpu::RenderBundleEncoderDescriptor<'_>,
    ) -> DispatchRenderBundleEncoder {
        DispatchRenderBundleEncoder::custom(passes::BundleEncoder::default())
    }

    fn set_device_lost_callback(&self, _callback: BoxDeviceLostCallback) {}

    fn on_uncaptured_error(&self, _handler: Arc<dyn wgpu::UncapturedErrorHandler>) {}

    fn push_error_scope(&self, _filter: wgpu::ErrorFilter) -> u32 {
        0
    }

    fn pop_error_scope(&self, _index: u32) -> Pin<Box<dyn PopErrorScopeFuture>> {
        Box::pin(ready(None))
    }

    unsafe fn start_graphics_debugger_capture(&self) {}

    unsafe fn stop_graphics_debugger_capture(&self) {}

    /// Reading back takes until a later event, so nothing ever becomes ready in here.
    fn poll(&self, _poll: wgpu::wgt::PollType<u64>) -> Result<wgpu::PollStatus, wgpu::PollError> {
        super::flush();
        Ok(wgpu::PollStatus::QueueEmpty)
    }

    fn get_internal_counters(&self) -> wgpu::InternalCounters {
        wgpu::InternalCounters::default()
    }

    fn generate_allocator_report(&self) -> Option<wgpu::AllocatorReport> {
        None
    }

    fn destroy(&self) {}
}

#[derive(Debug)]
pub(crate) struct Queue;

impl QueueInterface for Queue {
    fn write_buffer(&self, buffer: &DispatchBuffer, offset: u64, data: &[u8]) {
        push(Command::WriteBuffer {
            buffer: any_buffer_id(buffer),
            offset,
            data: data.to_vec().into(),
        });
    }

    fn create_staging_buffer(&self, size: wgpu::BufferSize) -> Option<DispatchQueueWriteBuffer> {
        let staging = Staging(vec![0; size.get() as usize]);
        Some(DispatchQueueWriteBuffer::custom(staging))
    }

    fn validate_write_buffer(
        &self,
        _buffer: &DispatchBuffer,
        _offset: u64,
        _size: wgpu::BufferSize,
    ) -> Option<()> {
        Some(())
    }

    fn write_staging_buffer(
        &self,
        buffer: &DispatchBuffer,
        offset: u64,
        staging: DispatchQueueWriteBuffer,
    ) {
        let staging = staging.as_custom::<Staging>().expect(OTHER_DEVICE);
        self.write_buffer(buffer, offset, &staging.0);
    }

    fn write_texture(
        &self,
        texture: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) {
        push(Command::WriteTexture {
            to: texture_place(&texture),
            layout,
            size,
            data: data.to_vec().into(),
        });
    }

    fn submit(&self, buffers: &mut dyn Iterator<Item = DispatchCommandBuffer>) -> Option<u64> {
        for buffer in buffers {
            let recorded = buffer.as_custom::<passes::Recorded>().expect(OTHER_DEVICE);
            push(Command::Submit(recorded.take()));
        }
        None
    }

    fn get_timestamp_period(&self) -> f32 {
        1.
    }

    fn on_submitted_work_done(&self, callback: BoxSubmittedWorkDoneCallback) {
        callback();
    }

    fn compact_blas(&self, _blas: &DispatchBlas) -> (Option<u64>, DispatchBlas) {
        unsupported("ray tracing")
    }

    fn present(&self, _detail: &DispatchSurfaceOutputDetail) {
        unsupported("surfaces")
    }
}
