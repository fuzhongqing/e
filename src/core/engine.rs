//! Engine core: window, wgpu surface, frame loop, and the `Game` trait users implement.

use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowAttributes, WindowId};

use super::input::{Input, Key};
use super::time::Time;
use crate::gfx::gpu::Gpu;
use crate::gfx::renderer::{Renderer, RendererState};

pub type EngineResult<T> = Result<T, EngineError>;

#[derive(Debug)]
pub enum EngineError {
    Os(winit::error::OsError),
    EventLoop(winit::error::EventLoopError),
    Surface(wgpu::CreateSurfaceError),
    Device(wgpu::RequestDeviceError),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Os(e) => write!(f, "os error: {e}"),
            EngineError::EventLoop(e) => write!(f, "event loop error: {e}"),
            EngineError::Surface(e) => write!(f, "surface error: {e}"),
            EngineError::Device(e) => write!(f, "device error: {e}"),
        }
    }
}
impl std::error::Error for EngineError {}

impl From<winit::error::OsError> for EngineError { fn from(e: winit::error::OsError) -> Self { Self::Os(e) } }
impl From<winit::error::EventLoopError> for EngineError { fn from(e: winit::error::EventLoopError) -> Self { Self::EventLoop(e) } }
impl From<wgpu::CreateSurfaceError> for EngineError { fn from(e: wgpu::CreateSurfaceError) -> Self { Self::Surface(e) } }
impl From<wgpu::RequestDeviceError> for EngineError { fn from(e: wgpu::RequestDeviceError) -> Self { Self::Device(e) } }

/// Implemented by game code. The engine drives `init` once with GPU access,
/// then `update`/`ui`/`draw` once per frame.
pub trait Game: 'static {
    /// One-time setup. The GPU is live here, so this is where you allocate meshes.
    fn init(&mut self, _ctx: &mut Context) {}

    /// Per-frame logic.
    fn update(&mut self, ctx: &mut Context);

    /// Per-frame UI declarations (egui immediate mode). Default no-op.
    /// Widgets defined here are rendered as an overlay on top of the scene.
    fn ui(&mut self, _ctx: &mut Context, _egui: &egui::Context) {}

    /// Per-frame scene drawing — queue mesh draws against the `Renderer`.
    fn draw(&mut self, renderer: &mut Renderer, ctx: &Context);
}

/// Shared per-frame state passed into `update`/`ui`/`draw`.
pub struct Context {
    pub time: Time,
    pub input: Input,
    pub width: u32,
    pub height: u32,
    pub should_exit: bool,
    pub title: String,
    pub gpu: Gpu,
}

#[derive(Clone)]
pub struct EngineConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub vsync: bool,
    pub resizable: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            title: "e — Rust GPU Game Engine".to_string(),
            width: 960,
            height: 600,
            vsync: true,
            resizable: true,
        }
    }
}

pub struct Engine {
    config: EngineConfig,
}

impl Engine {
    pub fn new() -> Self {
        Self { config: EngineConfig::default() }
    }

    pub fn with_config(config: EngineConfig) -> Self {
        Self { config }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.config.title = title.into();
        self
    }
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.config.width = width;
        self.config.height = height;
        self
    }
    pub fn vsync(mut self, vsync: bool) -> Self {
        self.config.vsync = vsync;
        self
    }
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.config.resizable = resizable;
        self
    }

    /// Run the engine. Blocks until the window is closed or `ctx.should_exit` is set.
    pub fn run<G: Game>(self, game: G) -> EngineResult<()> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        let mut app = App::Pending {
            config: self.config,
            game: Some(Box::new(game)),
        };
        event_loop.run_app(&mut app)?;
        Ok(())
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

// ─── ApplicationHandler ─────────────────────────────────────────────────────

enum App {
    /// Before `resumed()` fires we don't have a window or GPU yet.
    Pending {
        config: EngineConfig,
        game: Option<Box<dyn AnyGame>>,
    },
    Running(Box<Running>),
}

struct Running {
    config: EngineConfig,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    state: RendererState,
    ctx: Context,
    game: Box<dyn AnyGame>,
    initialized: bool,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let pending = match self {
            App::Pending { config, game } => (config.clone(), game.take()),
            App::Running(_) => return,
        };
        let (config, Some(game)) = pending else { return };

        let attrs = WindowAttributes::default()
            .with_title(&config.title)
            .with_inner_size(winit::dpi::LogicalSize::new(config.width, config.height))
            .with_resizable(config.resizable);
        let window = Arc::new(event_loop.create_window(attrs).expect("failed to create window"));

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .expect("failed to create surface");

        let gpu = pollster::block_on(Gpu::new(instance, &surface))
            .expect("failed to create GPU device");

        let size = window.inner_size();
        let surface_caps = surface.get_capabilities(&gpu.adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);
        let present_mode = if config.vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(gpu.device(), &surface_config);

        let state = RendererState::new(&gpu, surface_format, (size.width.max(1), size.height.max(1)));

        // ─── egui setup ────────────────────────────────────────────────
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            gpu.device(),
            surface_format,
            None, // UI pass has no depth attachment
            1,    // MSAA samples
            false, // dithering
        );

        let ctx = Context {
            time: Time::new(),
            input: Input::new(),
            width: size.width,
            height: size.height,
            should_exit: false,
            title: config.title.clone(),
            gpu: gpu.clone(),
        };

        let mut running = Running {
            config,
            window,
            surface,
            surface_config,
            state,
            ctx,
            game,
            initialized: false,
            egui_ctx,
            egui_state,
            egui_renderer,
        };

        // First-time game init now that the GPU is alive.
        running.game.init(&mut running.ctx);
        running.initialized = true;
        running.window.request_redraw();

        *self = App::Running(Box::new(running));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let App::Running(r) = self else { return };

        // Forward to egui first so its internal state stays in sync.
        let resp = r.egui_state.on_window_event(&r.window, &event);
        if resp.repaint {
            r.window.request_redraw();
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    r.surface_config.width = new_size.width;
                    r.surface_config.height = new_size.height;
                    r.surface.configure(r.ctx.gpu.device(), &r.surface_config);
                    r.state.resize_depth((new_size.width, new_size.height));
                    r.ctx.width = new_size.width;
                    r.ctx.height = new_size.height;
                }
            }

            // Keyboard: skip game-side handling if egui consumed (text field focused).
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state, .. },
                ..
            } if !resp.consumed => {
                if let Some(key) = Key::from_physical(code) {
                    let down = state == ElementState::Pressed;
                    r.ctx.input.handle_key(key, down);
                    if key == Key::Escape && down {
                        event_loop.exit();
                    }
                }
            }

            // Cursor position: always track it — useful for HUDs even while over UI.
            WindowEvent::CursorMoved { position, .. } => {
                r.ctx.input.handle_mouse_move(position.x as f32, position.y as f32);
            }

            // Mouse buttons: skip game-side handling if egui consumed (cursor over UI).
            WindowEvent::MouseInput { state, button, .. } if !resp.consumed => {
                r.ctx.input.handle_mouse_button(button, state == ElementState::Pressed);
            }

            WindowEvent::RedrawRequested => {
                r.frame(event_loop);
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let App::Running(r) = self {
            r.window.request_redraw();
        }
    }
}

impl Running {
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        self.ctx.time.tick();
        self.ctx.input.update_frame();

        // Sync UI-focus state into Input so game queries can soft-filter.
        self.ctx.input.set_ui_focus(
            self.egui_ctx.wants_pointer_input(),
            self.egui_ctx.wants_keyboard_input(),
        );

        self.game.update(&mut self.ctx);

        if self.ctx.should_exit {
            event_loop.exit();
            return;
        }

        if self.ctx.title != self.config.title {
            self.window.set_title(&self.ctx.title);
            self.config.title.clone_from(&self.ctx.title);
        }

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(self.ctx.gpu.device(), &self.surface_config);
                return;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                log::error!("wgpu surface out of memory; exiting");
                event_loop.exit();
                return;
            }
            Err(e) => {
                log::warn!("wgpu surface acquire failed: {e:?}");
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // ─── 1. Run the egui frame (builds widget list) ────────────────
        let raw_input = self.egui_state.take_egui_input(&self.window);
        // Clone the egui::Context (Arc internally) so its `run` closure can
        // borrow self.game and self.ctx without aliasing self.egui_ctx.
        let egui_ctx = self.egui_ctx.clone();
        let full_output = egui_ctx.run(raw_input, |ec| {
            self.game.ui(&mut self.ctx, ec);
        });
        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);
        let pixels_per_point = full_output.pixels_per_point;
        let paint_jobs = self
            .egui_ctx
            .tessellate(full_output.shapes, pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.ctx.width.max(1), self.ctx.height.max(1)],
            pixels_per_point,
        };

        // ─── 2. Scene render pass ─────────────────────────────────────
        let mut renderer = Renderer::new(&mut self.state, self.ctx.width, self.ctx.height);
        self.game.draw(&mut renderer, &self.ctx);
        let scene_cb = renderer.flush(&view);

        // ─── 3. UI render pass (load existing color; no depth) ────────
        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer.update_texture(
                self.ctx.gpu.device(),
                self.ctx.gpu.queue(),
                *id,
                image_delta,
            );
        }
        let mut ui_encoder = self
            .ctx
            .gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("e:egui-encoder"),
            });
        self.egui_renderer.update_buffers(
            self.ctx.gpu.device(),
            self.ctx.gpu.queue(),
            &mut ui_encoder,
            &paint_jobs,
            &screen_descriptor,
        );
        {
            let mut ui_pass = ui_encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("e:egui-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                })
                .forget_lifetime();
            self.egui_renderer
                .render(&mut ui_pass, &paint_jobs, &screen_descriptor);
        }
        let ui_cb = ui_encoder.finish();

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        self.ctx.gpu.queue().submit([scene_cb, ui_cb]);
        frame.present();
    }
}

// Object-safe trait so we can `Box<dyn AnyGame>` and bypass `Game`'s
// `Sized`-requiring `Self`. Just a thin wrapper.
trait AnyGame {
    fn init(&mut self, ctx: &mut Context);
    fn update(&mut self, ctx: &mut Context);
    fn ui(&mut self, ctx: &mut Context, egui_ctx: &egui::Context);
    fn draw(&mut self, renderer: &mut Renderer, ctx: &Context);
}

impl<G: Game> AnyGame for G {
    fn init(&mut self, ctx: &mut Context) { Game::init(self, ctx) }
    fn update(&mut self, ctx: &mut Context) { Game::update(self, ctx) }
    fn ui(&mut self, ctx: &mut Context, egui_ctx: &egui::Context) { Game::ui(self, ctx, egui_ctx) }
    fn draw(&mut self, renderer: &mut Renderer, ctx: &Context) { Game::draw(self, renderer, ctx) }
}
