//! Recording of render and compute passes.

use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use mumina_arcade::gpu::{
    ColorAttachment, Compute, DepthStencilAttachment, Draw, Part, RenderPass, Work,
};
use wgpu::custom::*;

use super::backend::{
    any_buffer_id, bind_group_id, buffer_place, compute_pipeline_id, render_pipeline_id,
    texture_place, view_id,
};

type Steps = Arc<Mutex<Vec<Work>>>;

fn add(steps: &Steps, work: Work) {
    steps
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(work);
}

fn unsupported(what: &str) -> ! {
    panic!("arcade games can't use {what}");
}

fn part(buffer: &DispatchBuffer, offset: u64, size: Option<u64>) -> Part {
    Part {
        buffer: any_buffer_id(buffer),
        offset,
        size,
    }
}

#[derive(Debug, Default)]
pub(crate) struct Encoder {
    steps: Steps,
}

/// A finished encoder.
#[derive(Debug)]
pub(crate) struct Recorded(Mutex<Vec<Work>>);

impl Recorded {
    pub(crate) fn take(&self) -> Vec<Work> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl CommandBufferInterface for Recorded {}

impl CommandEncoderInterface for Encoder {
    fn copy_buffer_to_buffer(
        &self,
        source: &DispatchBuffer,
        source_offset: u64,
        destination: &DispatchBuffer,
        destination_offset: u64,
        size: Option<u64>,
    ) {
        add(
            &self.steps,
            Work::CopyBuffer {
                from: part(source, source_offset, size),
                to: any_buffer_id(destination),
                to_offset: destination_offset,
            },
        );
    }

    fn copy_buffer_to_texture(
        &self,
        source: wgpu::TexelCopyBufferInfo<'_>,
        destination: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        add(
            &self.steps,
            Work::CopyBufferToTexture {
                from: buffer_place(&source),
                to: texture_place(&destination),
                size,
            },
        );
    }

    fn copy_texture_to_buffer(
        &self,
        source: wgpu::TexelCopyTextureInfo<'_>,
        destination: wgpu::TexelCopyBufferInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        add(
            &self.steps,
            Work::CopyTextureToBuffer {
                from: texture_place(&source),
                to: buffer_place(&destination),
                size,
            },
        );
    }

    fn copy_texture_to_texture(
        &self,
        source: wgpu::TexelCopyTextureInfo<'_>,
        destination: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        add(
            &self.steps,
            Work::CopyTexture {
                from: texture_place(&source),
                to: texture_place(&destination),
                size,
            },
        );
    }

    fn begin_compute_pass(&self, _desc: &wgpu::ComputePassDescriptor<'_>) -> DispatchComputePass {
        DispatchComputePass::custom(ComputeRecorder {
            into: Arc::clone(&self.steps),
            steps: Vec::new(),
        })
    }

    fn begin_render_pass(&self, desc: &wgpu::RenderPassDescriptor<'_>) -> DispatchRenderPass {
        let colors = desc.color_attachments.iter().map(|color| {
            color.as_ref().map(|c| ColorAttachment {
                view: view_id(c.view),
                depth_slice: c.depth_slice,
                resolve: c.resolve_target.map(view_id),
                ops: c.ops,
            })
        });
        let depth_stencil = desc.depth_stencil_attachment.as_ref();
        DispatchRenderPass::custom(RenderRecorder {
            into: Arc::clone(&self.steps),
            pass: Some(RenderPass {
                colors: colors.collect(),
                depth_stencil: depth_stencil.map(|d| DepthStencilAttachment {
                    view: view_id(d.view),
                    depth: d.depth_ops,
                    stencil: d.stencil_ops,
                }),
                draws: Vec::new(),
            }),
        })
    }

    fn begin_ray_tracing_pass(
        &self,
        _desc: &wgpu::RayTracingPassDescriptor<'_>,
    ) -> DispatchRayTracingPass {
        unsupported("ray tracing")
    }

    fn finish(&mut self) -> DispatchCommandBuffer {
        let steps = std::mem::take(&mut self.steps);
        let steps = std::mem::take(&mut *steps.lock().unwrap_or_else(PoisonError::into_inner));
        DispatchCommandBuffer::custom(Recorded(Mutex::new(steps)))
    }

    fn clear_texture(&self, _texture: &DispatchTexture, _range: &wgpu::ImageSubresourceRange) {
        unsupported("clear_texture (begin a render pass instead)")
    }

    fn clear_buffer(&self, buffer: &DispatchBuffer, offset: u64, size: Option<u64>) {
        add(&self.steps, Work::ClearBuffer(part(buffer, offset, size)));
    }

    fn insert_debug_marker(&self, _label: &str) {}

    fn push_debug_group(&self, _label: &str) {}

    fn pop_debug_group(&self) {}

    fn write_timestamp(&self, _set: &DispatchQuerySet, _index: u32) {
        unsupported("queries")
    }

    fn resolve_query_set(
        &self,
        _set: &DispatchQuerySet,
        _first: u32,
        _count: u32,
        _destination: &DispatchBuffer,
        _offset: u64,
    ) {
        unsupported("queries")
    }

    fn mark_acceleration_structures_built<'a>(
        &self,
        _blas: &mut dyn Iterator<Item = &'a wgpu::Blas>,
        _tlas: &mut dyn Iterator<Item = &'a wgpu::Tlas>,
    ) {
        unsupported("ray tracing")
    }

    fn build_acceleration_structures<'a>(
        &self,
        _blas: &mut dyn Iterator<Item = &'a wgpu::BlasBuildEntry<'a>>,
        _tlas: &mut dyn Iterator<Item = &'a wgpu::Tlas>,
    ) {
        unsupported("ray tracing")
    }

    fn transition_resources<'a>(
        &mut self,
        _buffers: &mut dyn Iterator<Item = wgpu::wgt::BufferTransition<&'a DispatchBuffer>>,
        _textures: &mut dyn Iterator<Item = wgpu::wgt::TextureTransition<&'a DispatchTexture>>,
    ) {
    }
}

#[derive(Debug)]
struct ComputeRecorder {
    into: Steps,
    steps: Vec<Compute>,
}

impl Drop for ComputeRecorder {
    fn drop(&mut self) {
        add(&self.into, Work::Compute(std::mem::take(&mut self.steps)));
    }
}

impl ComputePassInterface for ComputeRecorder {
    fn set_pipeline(&mut self, pipeline: &DispatchComputePipeline) {
        self.steps
            .push(Compute::Pipeline(compute_pipeline_id(pipeline)));
    }

    fn set_bind_group(&mut self, index: u32, group: Option<&DispatchBindGroup>, offsets: &[u32]) {
        self.steps.push(Compute::BindGroup {
            index,
            group: group.map(bind_group_id),
            offsets: offsets.to_vec(),
        });
    }

    fn set_immediates(&mut self, _offset: u32, _data: &[u8]) {
        unsupported("immediates")
    }

    fn insert_debug_marker(&mut self, _label: &str) {}

    fn push_debug_group(&mut self, _label: &str) {}

    fn pop_debug_group(&mut self) {}

    fn write_timestamp(&mut self, _set: &DispatchQuerySet, _index: u32) {
        unsupported("queries")
    }

    fn begin_pipeline_statistics_query(&mut self, _set: &DispatchQuerySet, _index: u32) {
        unsupported("queries")
    }

    fn end_pipeline_statistics_query(&mut self) {}

    fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32) {
        self.steps.push(Compute::Dispatch(x, y, z));
    }

    fn dispatch_workgroups_indirect(&mut self, buffer: &DispatchBuffer, offset: u64) {
        self.steps
            .push(Compute::DispatchIndirect(part(buffer, offset, None)));
    }

    fn transition_resources<'a>(
        &mut self,
        _buffers: &mut dyn Iterator<Item = wgpu::wgt::BufferTransition<&'a DispatchBuffer>>,
        _textures: &mut dyn Iterator<Item = wgpu::wgt::TextureTransition<&'a DispatchTextureView>>,
    ) {
    }
}

/// What render passes and bundles have in common.
macro_rules! draw_calls {
    () => {
        fn set_pipeline(&mut self, pipeline: &DispatchRenderPipeline) {
            self.draw_call(Draw::Pipeline(render_pipeline_id(pipeline)));
        }

        fn set_bind_group(
            &mut self,
            index: u32,
            group: Option<&DispatchBindGroup>,
            offsets: &[u32],
        ) {
            self.draw_call(Draw::BindGroup {
                index,
                group: group.map(bind_group_id),
                offsets: offsets.to_vec(),
            });
        }

        fn set_index_buffer(
            &mut self,
            buffer: &DispatchBuffer,
            format: wgpu::IndexFormat,
            offset: u64,
            size: Option<u64>,
        ) {
            self.draw_call(Draw::IndexBuffer(part(buffer, offset, size), format));
        }

        fn set_vertex_buffer(
            &mut self,
            slot: u32,
            buffer: Option<&DispatchBuffer>,
            offset: u64,
            size: Option<u64>,
        ) {
            let part = buffer.map(|b| part(b, offset, size));
            self.draw_call(Draw::VertexBuffer(slot, part));
        }

        fn set_immediates(&mut self, _offset: u32, _data: &[u8]) {
            unsupported("immediates")
        }

        fn insert_debug_marker(&mut self, _label: &str) {}

        fn push_debug_group(&mut self, _label: &str) {}

        fn pop_debug_group(&mut self) {}

        fn draw(&mut self, vertices: Range<u32>, instances: Range<u32>) {
            self.draw_call(Draw::Draw(
                (vertices.start, vertices.end),
                (instances.start, instances.end),
            ));
        }

        fn draw_indexed(&mut self, indices: Range<u32>, base: i32, instances: Range<u32>) {
            self.draw_call(Draw::DrawIndexed(
                (indices.start, indices.end),
                base,
                (instances.start, instances.end),
            ));
        }

        fn draw_indirect(&mut self, buffer: &DispatchBuffer, offset: u64) {
            self.draw_call(Draw::DrawIndirect(part(buffer, offset, None)));
        }

        fn draw_indexed_indirect(&mut self, buffer: &DispatchBuffer, offset: u64) {
            self.draw_call(Draw::DrawIndexedIndirect(part(buffer, offset, None)));
        }
    };
}

#[derive(Debug)]
struct RenderRecorder {
    into: Steps,
    /// Some until dropped.
    pass: Option<RenderPass>,
}

impl RenderRecorder {
    fn draw_call(&mut self, draw: Draw) {
        if let Some(pass) = &mut self.pass {
            pass.draws.push(draw);
        }
    }
}

impl Drop for RenderRecorder {
    fn drop(&mut self) {
        if let Some(pass) = self.pass.take() {
            add(&self.into, Work::Render(pass));
        }
    }
}

impl RenderPassInterface for RenderRecorder {
    draw_calls!();

    fn set_blend_constant(&mut self, color: wgpu::Color) {
        self.draw_call(Draw::BlendConstant(color));
    }

    fn set_scissor_rect(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.draw_call(Draw::Scissor {
            x,
            y,
            width,
            height,
        });
    }

    fn set_viewport(&mut self, x: f32, y: f32, width: f32, height: f32, near: f32, far: f32) {
        self.draw_call(Draw::Viewport {
            x,
            y,
            width,
            height,
            near,
            far,
        });
    }

    fn set_stencil_reference(&mut self, reference: u32) {
        self.draw_call(Draw::StencilReference(reference));
    }

    fn draw_mesh_tasks(&mut self, _x: u32, _y: u32, _z: u32) {
        unsupported("mesh shaders")
    }

    fn draw_mesh_tasks_indirect(&mut self, _buffer: &DispatchBuffer, _offset: u64) {
        unsupported("mesh shaders")
    }

    fn multi_draw_indirect(&mut self, buffer: &DispatchBuffer, offset: u64, count: u32) {
        for i in 0..u64::from(count) {
            RenderPassInterface::draw_indirect(self, buffer, offset + i * 16);
        }
    }

    fn multi_draw_indexed_indirect(&mut self, buffer: &DispatchBuffer, offset: u64, count: u32) {
        for i in 0..u64::from(count) {
            RenderPassInterface::draw_indexed_indirect(self, buffer, offset + i * 20);
        }
    }

    fn multi_draw_indirect_count(
        &mut self,
        _buffer: &DispatchBuffer,
        _offset: u64,
        _count_buffer: &DispatchBuffer,
        _count_offset: u64,
        _max_count: u32,
    ) {
        unsupported("indirect draw counts")
    }

    fn multi_draw_mesh_tasks_indirect(&mut self, _buffer: &DispatchBuffer, _offset: u64, _: u32) {
        unsupported("mesh shaders")
    }

    fn multi_draw_indexed_indirect_count(
        &mut self,
        _buffer: &DispatchBuffer,
        _offset: u64,
        _count_buffer: &DispatchBuffer,
        _count_offset: u64,
        _max_count: u32,
    ) {
        unsupported("indirect draw counts")
    }

    fn multi_draw_mesh_tasks_indirect_count(
        &mut self,
        _buffer: &DispatchBuffer,
        _offset: u64,
        _count_buffer: &DispatchBuffer,
        _count_offset: u64,
        _max_count: u32,
    ) {
        unsupported("mesh shaders")
    }

    fn write_timestamp(&mut self, _set: &DispatchQuerySet, _index: u32) {
        unsupported("queries")
    }

    fn begin_occlusion_query(&mut self, _index: u32) {
        unsupported("queries")
    }

    fn end_occlusion_query(&mut self) {}

    fn begin_pipeline_statistics_query(&mut self, _set: &DispatchQuerySet, _index: u32) {
        unsupported("queries")
    }

    fn end_pipeline_statistics_query(&mut self) {}

    /// Bundles are only a list of calls here, so the host sees them as if they were made anew.
    fn execute_bundles(&mut self, bundles: &mut dyn Iterator<Item = &DispatchRenderBundle>) {
        for bundle in bundles {
            if let Some(Bundle(draws)) = bundle.as_custom::<Bundle>() {
                draws.iter().for_each(|draw| self.draw_call(draw.clone()));
            }
        }
    }
}

#[derive(Debug)]
struct Bundle(Vec<Draw>);

impl RenderBundleInterface for Bundle {}

#[derive(Debug, Default)]
pub(crate) struct BundleEncoder(Vec<Draw>);

impl BundleEncoder {
    fn draw_call(&mut self, draw: Draw) {
        self.0.push(draw);
    }
}

impl RenderBundleEncoderInterface for BundleEncoder {
    draw_calls!();

    fn finish(self, _desc: &wgpu::RenderBundleDescriptor<'_>) -> DispatchRenderBundle {
        DispatchRenderBundle::custom(Bundle(self.0))
    }

    fn finish_boxed(
        self: Box<Self>,
        desc: &wgpu::RenderBundleDescriptor<'_>,
    ) -> DispatchRenderBundle {
        (*self).finish(desc)
    }
}
