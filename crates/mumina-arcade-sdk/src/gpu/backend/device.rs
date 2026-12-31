//! The device, which makes everything else, and its queue.

use super::*;
use crate::GpuInfo;
use crate::gpu::passes;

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
        crate::gpu::flush();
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
