//! Finds what a game means by its numbers.

use mumina_arcade::gpu::{BufferPlace, Id, Part, TexturePlace};

use crate::{Gpu, GpuError, Thing};

macro_rules! getters {
    ($($name:ident, $kind:ident, $ty:ty, $what:literal;)*) => {
        impl Gpu {
            $(pub(crate) fn $name(&self, id: Id) -> Result<&$ty, GpuError> {
                match self.things.get(&id) {
                    Some(Thing::$kind(thing, ..)) => Ok(thing),
                    _ => Err(GpuError::new(format!("{id} is not a {}", $what))),
                }
            })*
        }
    };
}

getters! {
    buffer, Buffer, wgpu::Buffer, "buffer";
    texture, Texture, wgpu::Texture, "texture";
    view, View, wgpu::TextureView, "texture view";
    sampler, Sampler, wgpu::Sampler, "sampler";
    shader, Shader, wgpu::ShaderModule, "shader";
    bind_group_layout, BindGroupLayout, wgpu::BindGroupLayout, "bind group layout";
    pipeline_layout, PipelineLayout, wgpu::PipelineLayout, "pipeline layout";
    bind_group, BindGroup, wgpu::BindGroup, "bind group";
    render_pipeline, RenderPipeline, wgpu::RenderPipeline, "render pipeline";
    compute_pipeline, ComputePipeline, wgpu::ComputePipeline, "compute pipeline";
}

impl Gpu {
    /// The buffer behind `part`, and where it ends.
    pub(crate) fn part(&self, part: Part) -> Result<(&wgpu::Buffer, u64), GpuError> {
        let buffer = self.buffer(part.buffer)?;
        let end = part
            .size
            .map_or(Some(buffer.size()), |size| part.offset.checked_add(size))
            .filter(|&end| end <= buffer.size() && part.offset < end)
            .ok_or_else(|| GpuError::new("part of a buffer lies outside of it"))?;
        Ok((buffer, end))
    }

    pub(crate) fn part_slice(&self, part: Part) -> Result<wgpu::BufferSlice<'_>, GpuError> {
        let (buffer, end) = self.part(part)?;
        Ok(buffer.slice(part.offset..end))
    }

    pub(crate) fn texture_place(
        &self,
        place: TexturePlace,
    ) -> Result<wgpu::TexelCopyTextureInfo<'_>, GpuError> {
        Ok(wgpu::TexelCopyTextureInfo {
            texture: self.texture(place.texture)?,
            mip_level: place.mip_level,
            origin: place.origin,
            aspect: place.aspect,
        })
    }

    pub(crate) fn buffer_place(
        &self,
        place: BufferPlace,
    ) -> Result<wgpu::TexelCopyBufferInfo<'_>, GpuError> {
        Ok(wgpu::TexelCopyBufferInfo {
            buffer: self.buffer(place.buffer)?,
            layout: place.layout,
        })
    }
}
