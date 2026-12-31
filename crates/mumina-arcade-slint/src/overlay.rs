use mumina_arcade_sdk::wgpu;

use crate::Stage;

/// Puts a [`Stage`] on top of what the game draws with the graphics card. The window's background
/// has to be `transparent`.
///
/// ```ignore
/// // In `ClientGame::event`:
/// if stage.input(&event) {
///     overlay.update(&device, &queue, &mut stage);
///     // ... begin a render pass and draw the game ...
///     overlay.draw(&mut pass);
///     // ... submit and present ...
/// }
/// ```
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    picture: Option<Picture>,
}

struct Picture {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

const SHADER: &str = r"
@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4. - 1., f32(i >> 1u) * 4. - 1., 0., 1.);
}

@fragment fn plain(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureLoad(picture, vec2u(at.xy), 0);
}

// For a target that takes linear light.
@fragment fn linear(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = textureLoad(picture, vec2u(at.xy), 0);
    let color = c.rgb / max(c.a, 0.001);
    let light = select(pow((color + 0.055) / 1.055, vec3f(2.4)), color / 12.92, color <= vec3f(0.04045));
    return vec4f(light * c.a, c.a);
}
";

impl Overlay {
    /// `target` is the format of what the game draws into, with one sample per pixel and no
    /// depth in the pass that [`Self::draw`] gets.
    #[must_use]
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if target != target.remove_srgb_suffix() {
                    "linear"
                } else {
                    "plain"
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            picture: None,
        }
    }

    /// Let Slint draw what changed, and send that to the graphics card. Only when
    /// [`Stage::input`] says so, and before the render pass.
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, stage: &mut Stage) {
        let (width, height) = stage.size();
        let fits = |p: &Picture| (p.texture.width(), p.texture.height()) == (width, height);
        if !self.picture.as_ref().is_some_and(fits) {
            self.picture = Some(self.picture(device, width, height));
        }
        let (Some(region), Some(picture)) = (stage.draw(), &self.picture) else {
            return;
        };
        for (at, size) in region.iter() {
            let (x, y) = (at.x.max(0) as u32, at.y.max(0) as u32);
            let (w, h) = (size.width.min(width - x), size.height.min(height - y));
            if w == 0 || h == 0 {
                continue;
            }
            let pixels = stage.pixels();
            let mut data = Vec::with_capacity(w as usize * h as usize * 4);
            for row in y..y + h {
                let start = (row as usize * width as usize + x as usize) * 4;
                data.extend_from_slice(&pixels[start..start + w as usize * 4]);
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..picture.texture.as_image_copy()
                },
                &data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Draw the screens over everything so far. The pass has to cover the whole picture.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(picture) = &self.picture {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &picture.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn picture(&self, device: &wgpu::Device, width: u32, height: u32) -> Picture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("overlay"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        Picture { texture, group }
    }
}
