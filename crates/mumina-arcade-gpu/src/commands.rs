//! One command at a time.

use std::sync::mpsc;

use mumina_arcade::gpu::{
    Binding, ColorAttachment, Command, Compute, DepthStencilAttachment, Draw, Part, RenderPass,
    RenderPipeline, Stage, Texture, Work,
};

use crate::{Gpu, GpuError, Thing};

/// Longest WGSL shader source a game may supply.
const MAX_SHADER_BYTES: usize = 512 * 1024;
/// Most readback staging bytes in flight at once.
const MAX_READ_BYTES: u64 = 32 * 1024 * 1024;

/// Bytes on their way back to the game.
pub(crate) struct Read {
    ticket: u32,
    pub(crate) buffer: wgpu::Buffer,
    mapped: mpsc::Receiver<bool>,
}

fn constants(stage: &Stage) -> Vec<(&str, f64)> {
    stage
        .constants
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect()
}

/// Roughly what a texture takes, all sizes of it included.
fn texture_bytes(texture: &Texture) -> u64 {
    let block = texture.format.block_dimensions();
    let bytes = u64::from(texture.format.block_copy_size(None).unwrap_or(8));
    let size = texture.size;
    let blocks = u64::from(size.width.div_ceil(block.0))
        .saturating_mul(u64::from(size.height.div_ceil(block.1)));
    let one = blocks
        .saturating_mul(bytes)
        .saturating_mul(u64::from(size.depth_or_array_layers))
        .saturating_mul(u64::from(texture.sample_count));
    if texture.mip_level_count > 1 {
        one.saturating_mul(4) / 3
    } else {
        one
    }
}

impl Gpu {
    pub(crate) fn command(&mut self, command: Command) -> Result<(), GpuError> {
        match command {
            Command::CreateBuffer { id, size, usage } => {
                self.check_new_thing(id)?;
                self.room_for(size)?;
                // Games never see the memory itself, so mapping is ours alone.
                let usage = usage
                    .difference(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE)
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST;
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size,
                    usage,
                    mapped_at_creation: false,
                });
                self.keep(id, Thing::Buffer(buffer))
            }
            Command::CreateTexture { id, mut texture } => {
                self.check_new_thing(id)?;
                let bytes = texture_bytes(&texture);
                self.room_for(bytes)?;
                if texture.sample_count == 1
                    && texture
                        .usage
                        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                {
                    // It might get presented.
                    texture.usage |= wgpu::TextureUsages::COPY_SRC;
                }
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: texture.size,
                    mip_level_count: texture.mip_level_count,
                    sample_count: texture.sample_count,
                    dimension: texture.dimension,
                    format: texture.format,
                    usage: texture.usage,
                    view_formats: &texture.view_formats,
                    texture_binding_view_dimension: texture.texture_binding_view_dimension,
                });
                self.keep(id, Thing::Texture(texture, bytes))
            }
            Command::CreateView { id, texture, view } => {
                self.check_new_thing(id)?;
                let view = self
                    .texture(texture)?
                    .create_view(&wgpu::TextureViewDescriptor {
                        label: None,
                        format: view.format,
                        dimension: view.dimension,
                        usage: view.usage,
                        aspect: view.aspect,
                        base_mip_level: view.base_mip_level,
                        mip_level_count: view.mip_level_count,
                        base_array_layer: view.base_array_layer,
                        array_layer_count: view.array_layer_count,
                        swizzle: view.swizzle,
                    });
                self.keep(id, Thing::View(view))
            }
            Command::CreateSampler { id, sampler } => {
                self.check_new_thing(id)?;
                let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                    label: None,
                    address_mode_u: sampler.address_mode_u,
                    address_mode_v: sampler.address_mode_v,
                    address_mode_w: sampler.address_mode_w,
                    mag_filter: sampler.mag_filter,
                    min_filter: sampler.min_filter,
                    mipmap_filter: sampler.mipmap_filter,
                    lod_min_clamp: sampler.lod_min_clamp,
                    lod_max_clamp: sampler.lod_max_clamp,
                    compare: sampler.compare,
                    anisotropy_clamp: sampler.anisotropy_clamp,
                    border_color: sampler.border_color,
                });
                self.keep(id, Thing::Sampler(sampler))
            }
            Command::CreateShader { id, wgsl } => {
                self.check_new_thing(id)?;
                if wgsl.len() > MAX_SHADER_BYTES {
                    return Err(GpuError::new("the shader is too large"));
                }
                // With all checks: no reading outside of buffers, and no endless loops.
                let shader = self
                    .device
                    .create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: None,
                        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
                    });
                self.keep(id, Thing::Shader(shader))
            }
            Command::CreateBindGroupLayout { id, entries } => {
                self.check_new_thing(id)?;
                let layout =
                    self.device
                        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                            label: None,
                            entries: &entries,
                        });
                self.keep(id, Thing::BindGroupLayout(layout))
            }
            Command::BindGroupLayoutOf {
                id,
                pipeline,
                index,
            } => {
                self.check_new_thing(id)?;
                let layout = match self.things.get(&pipeline) {
                    Some(Thing::RenderPipeline(p)) => p.get_bind_group_layout(index),
                    Some(Thing::ComputePipeline(p)) => p.get_bind_group_layout(index),
                    _ => return Err(GpuError::new(format!("{pipeline} is not a pipeline"))),
                };
                self.keep(id, Thing::BindGroupLayout(layout))
            }
            Command::CreatePipelineLayout { id, groups } => {
                self.check_new_thing(id)?;
                let groups = groups
                    .into_iter()
                    .map(|group| group.map(|id| self.bind_group_layout(id)).transpose())
                    .collect::<Result<Vec<_>, _>>()?;
                let layout = self
                    .device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: None,
                        bind_group_layouts: &groups,
                        immediate_size: 0,
                    });
                self.keep(id, Thing::PipelineLayout(layout))
            }
            Command::CreateBindGroup {
                id,
                layout,
                entries,
            } => {
                self.check_new_thing(id)?;
                let entries = entries
                    .iter()
                    .map(|(binding, resource)| {
                        Ok(wgpu::BindGroupEntry {
                            binding: *binding,
                            resource: match resource {
                                Binding::Buffer(part) => {
                                    let (buffer, end) = self.part(*part)?;
                                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                        buffer,
                                        offset: part.offset,
                                        size: wgpu::BufferSize::new(end - part.offset),
                                    })
                                }
                                Binding::Sampler(id) => {
                                    wgpu::BindingResource::Sampler(self.sampler(*id)?)
                                }
                                Binding::View(id) => {
                                    wgpu::BindingResource::TextureView(self.view(*id)?)
                                }
                            },
                        })
                    })
                    .collect::<Result<Vec<_>, GpuError>>()?;
                let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: self.bind_group_layout(layout)?,
                    entries: &entries,
                });
                self.keep(id, Thing::BindGroup(group))
            }
            Command::CreateRenderPipeline { id, pipeline } => {
                self.check_new_thing(id)?;
                let pipeline = self.create_render_pipeline(&pipeline)?;
                self.keep(id, Thing::RenderPipeline(pipeline))
            }
            Command::CreateComputePipeline { id, layout, stage } => {
                self.check_new_thing(id)?;
                let pipeline =
                    self.device
                        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                            label: None,
                            layout: layout.map(|id| self.pipeline_layout(id)).transpose()?,
                            module: self.shader(stage.shader)?,
                            entry_point: stage.entry.as_deref(),
                            compilation_options: wgpu::PipelineCompilationOptions {
                                constants: &constants(&stage),
                                ..Default::default()
                            },
                            cache: None,
                        });
                self.keep(id, Thing::ComputePipeline(pipeline))
            }
            Command::Drop(id) => {
                self.let_go(id);
                Ok(())
            }
            Command::WriteBuffer {
                buffer,
                offset,
                data,
            } => {
                self.queue.write_buffer(self.buffer(buffer)?, offset, &data);
                Ok(())
            }
            Command::WriteTexture {
                to,
                layout,
                size,
                data,
            } => {
                self.queue
                    .write_texture(self.texture_place(to)?, &data, layout, size);
                Ok(())
            }
            Command::Submit(work) => {
                let mut encoder = self.device.create_command_encoder(&Default::default());
                for step in &work {
                    self.encode(&mut encoder, step)?;
                }
                self.queue.submit([encoder.finish()]);
                Ok(())
            }
            Command::Read { ticket, from } => self.read(ticket, from),
            Command::Present(id) => {
                let texture = self.texture(id)?.clone();
                let used = self.bytes.saturating_add(self.read_bytes());
                self.pictures
                    .present(&self.device, &self.queue, &texture, used)
            }
        }
    }

    fn read_bytes(&self) -> u64 {
        self.reads
            .iter()
            .fold(0_u64, |acc, r| acc.saturating_add(r.buffer.size()))
    }

    fn check_new_thing(&self, id: mumina_arcade::gpu::Id) -> Result<(), GpuError> {
        if !self.things.contains_key(&id) && self.things.len() >= crate::MAX_THINGS {
            return Err(GpuError::new(
                "the game created too many graphics resources",
            ));
        }
        Ok(())
    }

    fn room_for(&self, bytes: u64) -> Result<(), GpuError> {
        let used = self
            .bytes
            .saturating_add(self.pictures.waiting_bytes())
            .saturating_add(self.read_bytes());
        if used.saturating_add(bytes) > crate::MAX_BYTES {
            return Err(GpuError::new("the game needs too much graphics memory"));
        }
        Ok(())
    }

    fn create_render_pipeline(
        &self,
        pipeline: &RenderPipeline,
    ) -> Result<wgpu::RenderPipeline, GpuError> {
        let buffers: Vec<_> = pipeline
            .buffers
            .iter()
            .map(|buffer| {
                buffer.as_ref().map(|b| wgpu::VertexBufferLayout {
                    array_stride: b.stride,
                    step_mode: b.step,
                    attributes: &b.attributes,
                })
            })
            .collect();
        let vertex = constants(&pipeline.vertex);
        let fragment = pipeline
            .fragment
            .as_ref()
            .map(|(stage, _)| constants(stage));
        Ok(self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: pipeline
                    .layout
                    .map(|id| self.pipeline_layout(id))
                    .transpose()?,
                vertex: wgpu::VertexState {
                    module: self.shader(pipeline.vertex.shader)?,
                    entry_point: pipeline.vertex.entry.as_deref(),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &vertex,
                        ..Default::default()
                    },
                    buffers: &buffers,
                },
                primitive: pipeline.primitive,
                depth_stencil: pipeline.depth_stencil.clone(),
                multisample: pipeline.multisample,
                fragment: match &pipeline.fragment {
                    Some((stage, targets)) => Some(wgpu::FragmentState {
                        module: self.shader(stage.shader)?,
                        entry_point: stage.entry.as_deref(),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: fragment.as_deref().unwrap_or_default(),
                            ..Default::default()
                        },
                        targets,
                    }),
                    None => None,
                },
                multiview_mask: None,
                cache: None,
            }))
    }

    fn encode(&self, encoder: &mut wgpu::CommandEncoder, work: &Work) -> Result<(), GpuError> {
        match work {
            Work::Render(pass) => self.render(encoder, pass)?,
            Work::Compute(steps) => self.compute(encoder, steps)?,
            Work::CopyBuffer {
                from,
                to,
                to_offset,
            } => {
                let (source, end) = self.part(*from)?;
                encoder.copy_buffer_to_buffer(
                    source,
                    from.offset,
                    self.buffer(*to)?,
                    *to_offset,
                    end - from.offset,
                );
            }
            Work::CopyBufferToTexture { from, to, size } => {
                encoder.copy_buffer_to_texture(
                    self.buffer_place(*from)?,
                    self.texture_place(*to)?,
                    *size,
                );
            }
            Work::CopyTextureToBuffer { from, to, size } => {
                encoder.copy_texture_to_buffer(
                    self.texture_place(*from)?,
                    self.buffer_place(*to)?,
                    *size,
                );
            }
            Work::CopyTexture { from, to, size } => {
                encoder.copy_texture_to_texture(
                    self.texture_place(*from)?,
                    self.texture_place(*to)?,
                    *size,
                );
            }
            Work::ClearBuffer(part) => {
                let (buffer, end) = self.part(*part)?;
                encoder.clear_buffer(buffer, part.offset, Some(end - part.offset));
            }
        }
        Ok(())
    }

    fn color(
        &self,
        color: &ColorAttachment,
    ) -> Result<wgpu::RenderPassColorAttachment<'_>, GpuError> {
        Ok(wgpu::RenderPassColorAttachment {
            view: self.view(color.view)?,
            depth_slice: color.depth_slice,
            resolve_target: color.resolve.map(|id| self.view(id)).transpose()?,
            ops: color.ops,
        })
    }

    fn depth_stencil(
        &self,
        depth: &DepthStencilAttachment,
    ) -> Result<wgpu::RenderPassDepthStencilAttachment<'_>, GpuError> {
        Ok(wgpu::RenderPassDepthStencilAttachment {
            view: self.view(depth.view)?,
            depth_ops: depth.depth,
            stencil_ops: depth.stencil,
        })
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pass: &RenderPass,
    ) -> Result<(), GpuError> {
        let colors = pass
            .colors
            .iter()
            .map(|color| color.as_ref().map(|c| self.color(c)).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        let depth = pass.depth_stencil.as_ref();
        let mut gpu = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &colors,
            depth_stencil_attachment: depth.map(|d| self.depth_stencil(d)).transpose()?,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for draw in &pass.draws {
            match draw {
                Draw::Pipeline(id) => gpu.set_pipeline(self.render_pipeline(*id)?),
                Draw::BindGroup {
                    index,
                    group,
                    offsets,
                } => {
                    let group = group.map(|id| self.bind_group(id)).transpose()?;
                    gpu.set_bind_group(*index, group, offsets);
                }
                Draw::IndexBuffer(part, format) => {
                    gpu.set_index_buffer(self.part_slice(*part)?, *format);
                }
                Draw::VertexBuffer(slot, part) => {
                    let part = part.map(|p| self.part_slice(p)).transpose()?;
                    gpu.set_vertex_buffer(*slot, part);
                }
                Draw::BlendConstant(color) => gpu.set_blend_constant(*color),
                Draw::Scissor {
                    x,
                    y,
                    width,
                    height,
                } => gpu.set_scissor_rect(*x, *y, *width, *height),
                Draw::Viewport {
                    x,
                    y,
                    width,
                    height,
                    near,
                    far,
                } => gpu.set_viewport(*x, *y, *width, *height, *near, *far),
                Draw::StencilReference(value) => gpu.set_stencil_reference(*value),
                Draw::Draw(vertices, instances) => {
                    gpu.draw(vertices.0..vertices.1, instances.0..instances.1);
                }
                Draw::DrawIndexed(indices, base, instances) => {
                    gpu.draw_indexed(indices.0..indices.1, *base, instances.0..instances.1);
                }
                Draw::DrawIndirect(part) => {
                    gpu.draw_indirect(self.part(*part)?.0, part.offset);
                }
                Draw::DrawIndexedIndirect(part) => {
                    gpu.draw_indexed_indirect(self.part(*part)?.0, part.offset);
                }
            }
        }
        Ok(())
    }

    fn compute(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Compute],
    ) -> Result<(), GpuError> {
        let mut gpu = encoder.begin_compute_pass(&Default::default());
        for step in steps {
            match step {
                Compute::Pipeline(id) => gpu.set_pipeline(self.compute_pipeline(*id)?),
                Compute::BindGroup {
                    index,
                    group,
                    offsets,
                } => {
                    let group = group.map(|id| self.bind_group(id)).transpose()?;
                    gpu.set_bind_group(*index, group, offsets);
                }
                Compute::Dispatch(x, y, z) => gpu.dispatch_workgroups(*x, *y, *z),
                Compute::DispatchIndirect(part) => {
                    gpu.dispatch_workgroups_indirect(self.part(*part)?.0, part.offset);
                }
            }
        }
        Ok(())
    }

    fn read(&mut self, ticket: u32, from: Part) -> Result<(), GpuError> {
        let (source, end) = self.part(from)?;
        let size = end - from.offset;
        let in_flight = self.read_bytes();
        if size > mumina_arcade::abi::MAX_VALUE_BYTES as u64
            || self.reads.len() >= 64
            || in_flight.saturating_add(size) > MAX_READ_BYTES
        {
            return Err(GpuError::new("the game reads back too much at once"));
        }
        self.room_for(size)?;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(source, from.offset, &buffer, 0, size);
        self.queue.submit([encoder.finish()]);
        let (done, mapped) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = done.send(result.is_ok());
            });
        self.reads.push(Read {
            ticket,
            buffer,
            mapped,
        });
        Ok(())
    }

    /// Something is still being read back.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        !self.reads.is_empty()
    }

    /// What the game wanted to read and is there by now, by ticket.
    ///
    /// # Errors
    /// The graphics card gave up.
    pub fn take_reads(&mut self) -> Result<Vec<(u32, Vec<u8>)>, GpuError> {
        if self.reads.is_empty() {
            return Ok(Vec::new());
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.failed()?;
        let mut done = Vec::new();
        self.reads.retain(|read| match read.mapped.try_recv() {
            Err(mpsc::TryRecvError::Empty) => true,
            Ok(true) => {
                if let Ok(bytes) = read.buffer.slice(..).get_mapped_range() {
                    done.push((read.ticket, bytes.to_vec()));
                }
                false
            }
            _ => false,
        });
        Ok(done)
    }
}
