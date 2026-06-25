//! GPU renderer: queues draw commands during `Game::draw`, then flushes them
//! to a single render pass with per-draw dynamic uniform offsets.

use bytemuck::{Pod, Zeroable};

use super::camera::Camera;
use super::color::Color;
use super::gpu::Gpu;
use super::light::DirectionalLight;
use super::material::Material;
use crate::math::{Mat4, Vec3};
use super::mesh::{Mesh, Vertex};

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
}

/// Max directional lights supported by the shader (matches `MAX_LIGHTS` in basic.wgsl).
pub const MAX_LIGHTS: usize = 4;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct DirLightData {
    direction: [f32; 4], // .xyz = unit dir, .w = intensity
    color: [f32; 4],     // .rgb = color (0..1), .a unused
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LightUniform {
    ambient: [f32; 4],
    count: [u32; 4],
    lights: [DirLightData; MAX_LIGHTS],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct DrawUniform {
    model: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
    tint: [f32; 4],
}

const DRAW_UNIFORM_SIZE: u64 = std::mem::size_of::<DrawUniform>() as u64;

/// One queued draw call. We stash everything needed to record the command
/// inside `flush()` so the public API can stay synchronous.
struct DrawCommand {
    mesh: Mesh,
    model: Mat4,
    tint: [f32; 4],
}

/// Holds GPU resources that outlive any single frame.
pub struct RendererState {
    gpu: Gpu,
    pipeline: wgpu::RenderPipeline,
    frame_bind_group: wgpu::BindGroup,
    camera_buffer: wgpu::Buffer,
    light_buffer: wgpu::Buffer,
    draw_bind_group_layout: wgpu::BindGroupLayout,
    draw_buffer: wgpu::Buffer,
    draw_bind_group: wgpu::BindGroup,
    draw_buffer_capacity: u64, // bytes
    draw_uniform_stride: u64,  // aligned per device
    depth_view: wgpu::TextureView,
    depth_size: (u32, u32),
    surface_format: wgpu::TextureFormat,
}

impl RendererState {
    pub fn new(gpu: &Gpu, surface_format: wgpu::TextureFormat, size: (u32, u32)) -> Self {
        let device = gpu.device();
        let limits = device.limits();

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("e:camera-uniform"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let light_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("e:light-uniform"),
            size: std::mem::size_of::<LightUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("e:frame-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("e:frame-bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: camera_buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: light_buffer.as_entire_binding() },
            ],
        });

        // Align the per-draw uniform stride to the device's minimum alignment.
        let alignment = limits.min_uniform_buffer_offset_alignment as u64;
        let draw_uniform_stride = DRAW_UNIFORM_SIZE.div_ceil(alignment) * alignment;
        // Start with room for 64 draws; grow as needed.
        let initial_capacity = draw_uniform_stride * 64;
        let draw_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("e:draw-uniform"),
            size: initial_capacity,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let draw_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("e:draw-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(DRAW_UNIFORM_SIZE),
                },
                count: None,
            }],
        });
        let draw_bind_group = make_draw_bind_group(device, &draw_bgl, &draw_buffer);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("e:basic-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/basic.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("e:pipeline-layout"),
            bind_group_layouts: &[&frame_bgl, &draw_bgl],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("e:pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[Vertex::LAYOUT],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let depth_view = create_depth_view(device, size);

        Self {
            gpu: gpu.clone(),
            pipeline,
            frame_bind_group,
            camera_buffer,
            light_buffer,
            draw_bind_group_layout: draw_bgl,
            draw_buffer,
            draw_bind_group,
            draw_buffer_capacity: initial_capacity,
            draw_uniform_stride,
            depth_view,
            depth_size: size,
            surface_format,
        }
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat { self.surface_format }

    pub fn resize_depth(&mut self, size: (u32, u32)) {
        if size != self.depth_size && size.0 > 0 && size.1 > 0 {
            self.depth_view = create_depth_view(self.gpu.device(), size);
            self.depth_size = size;
        }
    }

    fn ensure_draw_capacity(&mut self, draw_count: usize) {
        let needed = self.draw_uniform_stride * draw_count.max(1) as u64;
        if needed <= self.draw_buffer_capacity {
            return;
        }
        // Grow to next power-of-two of needed.
        let mut new_cap = self.draw_buffer_capacity.max(self.draw_uniform_stride);
        while new_cap < needed {
            new_cap *= 2;
        }
        self.draw_buffer = self.gpu.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("e:draw-uniform"),
            size: new_cap,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.draw_bind_group = make_draw_bind_group(
            self.gpu.device(),
            &self.draw_bind_group_layout,
            &self.draw_buffer,
        );
        self.draw_buffer_capacity = new_cap;
    }
}

fn make_draw_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("e:draw-bg"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: std::num::NonZeroU64::new(DRAW_UNIFORM_SIZE),
            }),
        }],
    })
}

fn create_depth_view(device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("e:depth"),
        size: wgpu::Extent3d {
            width: size.0.max(1),
            height: size.1.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Per-frame builder handed to `Game::draw`. Records commands; the engine
/// flushes them via [`Renderer::flush`].
pub struct Renderer<'a> {
    state: &'a mut RendererState,
    width: u32,
    height: u32,
    clear: Color,
    camera: Camera,
    ambient: f32,
    lights: Vec<DirectionalLight>,
    commands: Vec<DrawCommand>,
}

impl<'a> Renderer<'a> {
    pub(crate) fn new(state: &'a mut RendererState, width: u32, height: u32) -> Self {
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        Self {
            state,
            width,
            height,
            clear: Color::rgb(20, 22, 30),
            camera: Camera::new(Vec3::new(0.0, 1.0, 3.0), Vec3::ZERO, aspect),
            ambient: 0.0,
            lights: Vec::new(),
            commands: Vec::new(),
        }
    }

    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn aspect(&self) -> f32 { self.width.max(1) as f32 / self.height.max(1) as f32 }

    /// Sets the background color used to clear before drawing.
    pub fn clear(&mut self, color: Color) { self.clear = color; }

    /// Sets the camera used for this frame.
    pub fn set_camera(&mut self, camera: Camera) { self.camera = camera; }

    /// Sets the scene-wide ambient strength (0..=1).
    pub fn set_ambient(&mut self, ambient: f32) { self.ambient = ambient.clamp(0.0, 1.0); }

    /// Replace the active directional lights for this frame.
    /// Anything beyond [`MAX_LIGHTS`] is silently truncated by `flush`.
    pub fn set_lights(&mut self, lights: &[DirectionalLight]) {
        self.lights.clear();
        self.lights.extend_from_slice(lights);
    }

    /// Append a directional light.
    pub fn add_light(&mut self, light: DirectionalLight) { self.lights.push(light); }

    /// Clear all directional lights for this frame.
    pub fn clear_lights(&mut self) { self.lights.clear(); }

    /// Queue a mesh draw with a model transform (white material).
    pub fn draw_mesh(&mut self, mesh: &Mesh, model: Mat4) {
        self.draw_mesh_with(mesh, model, &Material::WHITE);
    }

    /// Queue a mesh draw with a model transform and a `Material` (tint color).
    pub fn draw_mesh_with(&mut self, mesh: &Mesh, model: Mat4, material: &Material) {
        let c = material.color;
        self.commands.push(DrawCommand {
            mesh: mesh.clone(),
            model,
            tint: [
                c.r() as f32 / 255.0,
                c.g() as f32 / 255.0,
                c.b() as f32 / 255.0,
                1.0,
            ],
        });
    }

    /// Internal: encode commands into the GPU.
    pub(crate) fn flush(self, view: &wgpu::TextureView) -> wgpu::CommandBuffer {
        let Self { state, clear, camera, ambient, lights, commands, .. } = self;

        // Per-frame uniforms.
        let cam_uniform = CameraUniform {
            view_proj: camera.view_projection().to_cols_array_2d(),
            eye: [camera.position.x, camera.position.y, camera.position.z, 1.0],
        };
        state.gpu.queue().write_buffer(
            &state.camera_buffer,
            0,
            bytemuck::bytes_of(&cam_uniform),
        );

        // Pack up to MAX_LIGHTS directional lights into the uniform array.
        let mut light_uniform = LightUniform::zeroed();
        light_uniform.ambient[0] = ambient;
        let active = lights.len().min(MAX_LIGHTS);
        light_uniform.count[0] = active as u32;
        for (i, l) in lights.iter().take(MAX_LIGHTS).enumerate() {
            let dir = l.direction.normalized();
            let c = l.color;
            light_uniform.lights[i] = DirLightData {
                direction: [dir.x, dir.y, dir.z, l.intensity],
                color: [
                    c.r() as f32 / 255.0,
                    c.g() as f32 / 255.0,
                    c.b() as f32 / 255.0,
                    0.0,
                ],
            };
        }
        state.gpu.queue().write_buffer(
            &state.light_buffer,
            0,
            bytemuck::bytes_of(&light_uniform),
        );

        // Per-draw uniforms — pack all model matrices into one staging buffer,
        // then upload via copy. Aligning to the device's required offset.
        state.ensure_draw_capacity(commands.len());
        let stride = state.draw_uniform_stride as usize;
        let mut staging = vec![0u8; stride * commands.len().max(1)];
        for (i, cmd) in commands.iter().enumerate() {
            // For rigid + uniform-scale transforms the inverse-transpose is just
            // the matrix itself; non-uniform scale is rare in this engine, so
            // we pass the model as a serviceable normal_matrix and let the
            // shader normalize.
            let uniform = DrawUniform {
                model: cmd.model.to_cols_array_2d(),
                normal_matrix: cmd.model.to_cols_array_2d(),
                tint: cmd.tint,
            };
            let bytes = bytemuck::bytes_of(&uniform);
            staging[i * stride..i * stride + bytes.len()].copy_from_slice(bytes);
        }
        if !commands.is_empty() {
            state.gpu.queue().write_buffer(&state.draw_buffer, 0, &staging);
        }

        // Record render pass.
        let clear_color = wgpu::Color {
            r: state_to_linear(clear.r()),
            g: state_to_linear(clear.g()),
            b: state_to_linear(clear.b()),
            a: 1.0,
        };
        let mut encoder = state.gpu.device().create_command_encoder(
            &wgpu::CommandEncoderDescriptor { label: Some("e:frame-encoder") },
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("e:frame-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &state.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            pass.set_pipeline(&state.pipeline);
            pass.set_bind_group(0, &state.frame_bind_group, &[]);
            for (i, cmd) in commands.iter().enumerate() {
                let offset = (i as u32) * state.draw_uniform_stride as u32;
                pass.set_bind_group(1, &state.draw_bind_group, &[offset]);
                pass.set_vertex_buffer(0, cmd.mesh.vertex_buffer().slice(..));
                pass.set_index_buffer(
                    cmd.mesh.index_buffer().slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                pass.draw_indexed(0..cmd.mesh.index_count(), 0, 0..1);
            }
        }
        encoder.finish()
    }
}

// Convert an 8-bit sRGB component to a linear `f64` for `wgpu::Color`. We are
// rendering to either an sRGB or non-sRGB surface; the wgpu clear value is
// always specified in the *texture* color space, so we feed linear values when
// the surface format is sRGB (the common case on most desktops).
fn state_to_linear(byte: u8) -> f64 {
    let c = byte as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
