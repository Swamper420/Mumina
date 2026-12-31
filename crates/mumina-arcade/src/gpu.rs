//! Drawing with the graphics card.
//!
//! This is [WebGPU](https://gpuweb.github.io/gpuweb/) as a list of commands: a game sends
//! `Vec<Command>` in CBOR. Formats, blend modes and the like go by their names in the standard. Shaders are
//! WGSL. The host checks every command, so a mistake ends the game and nothing else.
//!
//! The game names its things with numbers of its own choice, one series for all kinds, so nothing
//! has to be answered. Rust games don't see any of this: the SDK hides it behind the usual `wgpu`
//! crate.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use wgpu_types as wgt;

/// Names a buffer, texture, pipeline or anything else a game made.
pub type Id = u32;

pub type Texture = wgt::TextureDescriptor<(), Vec<wgt::TextureFormat>>;
pub type View = wgt::TextureViewDescriptor<()>;
pub type Sampler = wgt::SamplerDescriptor<()>;
pub type TexturePlace = wgt::TexelCopyTextureInfo<Id>;
pub type BufferPlace = wgt::TexelCopyBufferInfo<Id>;

/// Bytes of a buffer. To its end without a size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub buffer: Id,
    pub offset: u64,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    CreateBuffer {
        id: Id,
        size: u64,
        usage: wgt::BufferUsages,
    },
    CreateTexture {
        id: Id,
        texture: Texture,
    },
    CreateView {
        id: Id,
        texture: Id,
        view: View,
    },
    CreateSampler {
        id: Id,
        sampler: Sampler,
    },
    CreateShader {
        id: Id,
        wgsl: String,
    },
    CreateBindGroupLayout {
        id: Id,
        entries: Vec<wgt::BindGroupLayoutEntry>,
    },
    /// Name the layout a pipeline without a [`PipelineLayout`](Self::CreatePipelineLayout) got.
    BindGroupLayoutOf {
        id: Id,
        pipeline: Id,
        index: u32,
    },
    CreatePipelineLayout {
        id: Id,
        groups: Vec<Option<Id>>,
    },
    CreateBindGroup {
        id: Id,
        layout: Id,
        entries: Vec<(u32, Binding)>,
    },
    CreateRenderPipeline {
        id: Id,
        pipeline: Box<RenderPipeline>,
    },
    CreateComputePipeline {
        id: Id,
        layout: Option<Id>,
        stage: Stage,
    },
    /// Let go of anything made above.
    Drop(Id),
    WriteBuffer {
        buffer: Id,
        offset: u64,
        data: ByteBuf,
    },
    WriteTexture {
        to: TexturePlace,
        layout: wgt::TexelCopyBufferLayout,
        size: wgt::Extent3d,
        data: ByteBuf,
    },
    Submit(Vec<Work>),
    /// Fetch bytes of a buffer into `ClientEvent::GpuRead`.
    Read {
        ticket: u32,
        from: Part,
    },
    /// Show a texture: RGBA or BGRA with 8 bits, one sample.
    Present(Id),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Binding {
    Buffer(Part),
    Sampler(Id),
    View(Id),
}

/// A shader's entry point. Without a name, the only one that fits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stage {
    pub shader: Id,
    pub entry: Option<String>,
    pub constants: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VertexBuffer {
    pub stride: u64,
    pub step: wgt::VertexStepMode,
    pub attributes: Vec<wgt::VertexAttribute>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderPipeline {
    pub layout: Option<Id>,
    pub vertex: Stage,
    pub buffers: Vec<Option<VertexBuffer>>,
    pub primitive: wgt::PrimitiveState,
    pub depth_stencil: Option<wgt::DepthStencilState>,
    pub multisample: wgt::MultisampleState,
    pub fragment: Option<(Stage, Vec<Option<wgt::ColorTargetState>>)>,
}

/// One step of a submission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Work {
    Render(RenderPass),
    Compute(Vec<Compute>),
    CopyBuffer {
        from: Part,
        to: Id,
        to_offset: u64,
    },
    CopyBufferToTexture {
        from: BufferPlace,
        to: TexturePlace,
        size: wgt::Extent3d,
    },
    CopyTextureToBuffer {
        from: TexturePlace,
        to: BufferPlace,
        size: wgt::Extent3d,
    },
    CopyTexture {
        from: TexturePlace,
        to: TexturePlace,
        size: wgt::Extent3d,
    },
    ClearBuffer(Part),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderPass {
    pub colors: Vec<Option<ColorAttachment>>,
    pub depth_stencil: Option<DepthStencilAttachment>,
    pub draws: Vec<Draw>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorAttachment {
    pub view: Id,
    pub depth_slice: Option<u32>,
    pub resolve: Option<Id>,
    pub ops: wgt::Operations<wgt::Color>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepthStencilAttachment {
    pub view: Id,
    pub depth: Option<wgt::Operations<f32>>,
    pub stencil: Option<wgt::Operations<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Draw {
    Pipeline(Id),
    BindGroup {
        index: u32,
        group: Option<Id>,
        offsets: Vec<u32>,
    },
    IndexBuffer(Part, wgt::IndexFormat),
    VertexBuffer(u32, Option<Part>),
    BlendConstant(wgt::Color),
    Scissor {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Viewport {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        near: f32,
        far: f32,
    },
    StencilReference(u32),
    /// Vertices and instances, each from and to.
    Draw((u32, u32), (u32, u32)),
    /// Indices, base vertex and instances.
    DrawIndexed((u32, u32), i32, (u32, u32)),
    DrawIndirect(Part),
    DrawIndexedIndirect(Part),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Compute {
    Pipeline(Id),
    BindGroup {
        index: u32,
        group: Option<Id>,
        offsets: Vec<u32>,
    },
    Dispatch(u32, u32, u32),
    DispatchIndirect(Part),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Games in the wild send these bytes. If this fails after an update of `wgpu-types`, games
    /// built before it would break: keep reading the old form.
    #[test]
    fn the_names_stay_what_games_send() {
        let pipeline = RenderPipeline {
            layout: None,
            vertex: Stage {
                shader: 1,
                entry: Some("vs".into()),
                constants: Vec::new(),
            },
            buffers: vec![Some(VertexBuffer {
                stride: 12,
                step: wgt::VertexStepMode::Vertex,
                attributes: vec![wgt::VertexAttribute {
                    format: wgt::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
            })],
            primitive: wgt::PrimitiveState::default(),
            depth_stencil: Some(wgt::DepthStencilState {
                format: wgt::TextureFormat::Depth24Plus,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgt::CompareFunction::LessEqual),
                stencil: wgt::StencilState::default(),
                bias: wgt::DepthBiasState::default(),
            }),
            multisample: wgt::MultisampleState::default(),
            fragment: None,
        };
        let value = ciborium::Value::serialized(&pipeline).unwrap();
        let text = format!("{value:?}");
        for name in [
            "float32x3",
            "shaderLocation",
            "triangle-list",
            "depth24plus",
            "depth_write_enabled",
            "less-equal",
        ] {
            assert!(text.contains(&format!("\"{name}\"")), "{name} in {text}");
        }
    }
}
