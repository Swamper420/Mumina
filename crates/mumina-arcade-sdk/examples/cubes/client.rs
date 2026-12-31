//! The half of Cubes that runs in the players' apps: it draws the cubes with the graphics card and
//! sends where the player pushes.
#[path = "shared.rs"]
mod shared;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4, vec3, vec4};
use mumina_arcade_sdk::gpu::{self, Canvas};
use mumina_arcade_sdk::{
    ClientEvent, ClientGame, ClientStart, PointerKind, Wake, client, client_game, unpack, wgpu,
};
use shared::{Cube, Push};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const MOST: usize = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    model: Mat4,
    color: Vec4,
}

struct Cubes {
    device: wgpu::Device,
    queue: wgpu::Queue,
    canvas: Canvas,
    depth: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    camera: wgpu::Buffer,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    cubes: Vec<Cube>,
    /// Left, right, up, down.
    held: [bool; 4],
}

fn depth(device: &wgpu::Device, canvas: &Canvas) -> wgpu::TextureView {
    let (width, height) = canvas.size();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cubes"),
        source: wgpu::ShaderSource::Wgsl(include_str!("cubes.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cubes"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("corner"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Block>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4
                ],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("light"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(Canvas::FORMAT.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl ClientGame for Cubes {
    fn start(start: ClientStart) -> Self {
        let (device, queue) = gpu::open(&start).expect("`gpu = true` in game.toml asks for one");
        let canvas = Canvas::new(&device, start.screen);
        let pipeline = pipeline(&device);
        let buffer = |size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let camera = buffer(size_of::<Mat4>(), wgpu::BufferUsages::UNIFORM);
        let blocks = buffer(size_of::<Block>() * MOST, wgpu::BufferUsages::VERTEX);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        Self {
            depth: depth(&device, &canvas),
            device,
            queue,
            canvas,
            pipeline,
            camera,
            group,
            blocks,
            cubes: Vec::new(),
            held: [false; 4],
        }
    }

    fn event(&mut self, event: ClientEvent) -> Wake {
        match event {
            ClientEvent::Frame { .. } => self.draw(),
            ClientEvent::Screen(screen) => {
                self.canvas = Canvas::new(&self.device, screen);
                self.depth = depth(&self.device, &self.canvas);
                return Wake::NextFrame;
            }
            ClientEvent::Message(data) => {
                if let Some(cubes) = unpack(&data) {
                    self.cubes = cubes;
                }
                return Wake::NextFrame;
            }
            ClientEvent::Key { down, key, .. } => {
                let keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];
                if let Some(i) = keys.iter().position(|name| *name == key) {
                    self.held[i] = down;
                    let [left, right, up, down] = self.held.map(|held| f32::from(u8::from(held)));
                    client::send(&Push {
                        x: right - left,
                        z: down - up,
                    });
                }
            }
            // A finger pushes away from the middle of the screen.
            ClientEvent::Pointer { id, kind, x, y, .. } if id > 0 => {
                let (width, height) = self.canvas.size();
                let far = width.min(height) as f32 / 3.;
                let on = matches!(kind, PointerKind::Down | PointerKind::Move);
                client::send(&if on {
                    Push {
                        x: ((x - width as f32 / 2.) / far).clamp(-1., 1.),
                        z: ((y - height as f32 / 2.) / far).clamp(-1., 1.),
                    }
                } else {
                    Push::default()
                });
            }
            _ => {}
        }
        // Nothing moves until the server says so.
        Wake::Idle
    }
}

impl Cubes {
    fn draw(&self) {
        let (width, height) = self.canvas.size();
        let lens = Mat4::perspective_rh(0.9, width as f32 / height as f32, 0.1, 100.);
        let view = lens * Mat4::look_at_rh(vec3(0., 11., 14.), Vec3::ZERO, Vec3::Y);
        let floor = Block {
            model: Mat4::from_translation(vec3(0., -0.25, 0.))
                * Mat4::from_scale(vec3(20., 0.5, 20.)),
            color: vec4(0.12, 0.2, 0.28, 1.),
        };
        let cubes = self.cubes.iter().map(|cube| Block {
            model: Mat4::from_rotation_translation(
                Quat::from_rotation_y(cube.x * 0.4),
                vec3(cube.x, 0.5, cube.z),
            ),
            color: Vec3::from(cube.color).extend(1.),
        });
        let blocks: Vec<Block> = [floor].into_iter().chain(cubes).take(MOST).collect();
        self.queue
            .write_buffer(&self.camera, 0, bytemuck::bytes_of(&view));
        self.queue
            .write_buffer(&self.blocks, 0, bytemuck::cast_slice(&blocks));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cubes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.canvas.view(),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.02,
                        g: 0.03,
                        b: 0.05,
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.blocks.slice(..));
        pass.draw(0..36, 0..blocks.len() as u32);
        drop(pass);
        self.queue.submit([encoder.finish()]);
        self.canvas.present();
    }
}

client_game!(Cubes);
