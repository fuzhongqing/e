# e — a tiny Rust 3D game engine on wgpu

A small, single-crate 3D game engine using a **real GPU backend** —
[`wgpu`] for graphics (Vulkan on Linux/Windows, Metal on macOS, DX12 on
Windows, WebGPU on the web) and [`winit`] for windowing and input.

## Features

- **GPU rendering pipeline**: vertex/fragment WGSL shaders, indexed triangle
  meshes, hardware depth buffer, backface culling, directional lighting.
- **Engine API** the user implements: `Game::init(ctx)`, `update(ctx)`,
  `draw(renderer, ctx)`. Init has full GPU access for asset upload.
- **`Mesh`** is an `Arc`-backed handle to GPU vertex/index buffers. Built-in
  primitives: `Mesh::cube(&gpu)`, `Mesh::checker_plane(...)`,
  `Mesh::pyramid(...)`, all with proper per-face normals.
- **Renderer** queues `draw_mesh(mesh, model)` calls, then the engine flushes
  them in one render pass with **dynamic uniform offsets** for per-draw
  model matrices.
- **Math**: `Vec2`/`Vec3`/`Vec4`/`Mat4`, `bytemuck::Pod`-friendly, with
  `look_at` and a `[0,1]`-NDC perspective matrix matching wgpu/Vulkan/Metal/DX.
- **Input**: engine-owned `Key` enum mapped from winit physical keys —
  held / pressed / released edges per frame; mouse position and buttons.
- **No `unsafe`**, four runtime dependencies (`wgpu`, `winit`, `bytemuck`, `pollster`).

## Quick start

```rust
use e::prelude::*;

struct Demo {
    cube: Option<Mesh>,
    spin: f32,
}

impl Game for Demo {
    fn init(&mut self, ctx: &mut Context) {
        // GPU is live here — upload meshes/textures now.
        self.cube = Some(Mesh::cube(&ctx.gpu));
    }
    fn update(&mut self, ctx: &mut Context) {
        self.spin += ctx.time.delta_seconds();
    }
    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        r.clear(Color::rgb(15, 18, 24));
        r.set_camera(Camera::new(Vec3::new(0.0, 1.2, 3.2), Vec3::ZERO, r.aspect()));
        r.set_ambient(0.25);
        r.add_light(DirectionalLight::sun());

        let model = Mat4::rotation_y(self.spin) * Mat4::rotation_x(self.spin * 0.7);
        if let Some(cube) = &self.cube {
            r.draw_mesh(cube, model);
        }
    }
}

fn main() -> EngineResult<()> {
    Engine::new().title("hello cube").size(720, 480)
        .run(Demo { cube: None, spin: 0.0 })
}
```

## Run the demos

```bash
cargo run --release --example cube     # rotating coloured cube
cargo run --release --example scene    # cube + pyramid on a checkered floor, orbit camera
```

- **cube** — `R` resets rotation, `Esc` quits.
- **scene** — `A/D` yaw, `W/S` pitch, `Q/E` zoom, `Space` pause cube spin, `Esc` quit.

## Pipeline

```
                          ┌─────────────────────────────────────┐
  Game::draw(...) ──┐     │  Group 0: per-frame UBO              │
                    │     │     - view_proj (Mat4)               │
                    │     │     - eye      (Vec4)                │
       queue        │     │     - light direction/ambient        │
       draws  ──────┴───► │  Group 1: per-draw UBO (dynamic ofs) │
                          │     - model        (Mat4)            │
                          │     - normal matrix (Mat4)           │
                          │                                      │
                          │  Vertex (loc 0/1/2):                 │
                          │     position, normal, color          │
                          │                                      │
                          │  Surface format = sRGB, Depth32Float │
                          └─────────────────────────────────────┘
```

Backface culling is CCW-front-face. Lighting is Lambert diffuse plus an ambient
floor, computed in world space.

## Coordinate system

Right-handed, **Y up**, **−Z forward** (glTF / GL convention). The perspective
matrix maps to NDC z in **[0, 1]** so it works directly with wgpu / Metal /
Vulkan / DX without a clip-space tweak.

## Testing

```bash
cargo test                                       # 11 unit tests (math/color)
cargo clippy --all-targets -- -D warnings        # zero warnings
```

GPU-dependent paths (mesh upload, shader compilation, frame submission) are
covered by the example smoke run; the unit tests cover the CPU math layer
that drives them.

## Project layout

```
src/
├── lib.rs              # crate entry + prelude
├── core/               # engine runtime
│   ├── mod.rs
│   ├── engine.rs       # winit ApplicationHandler + main loop + Game trait
│   ├── input.rs        # engine-owned Key enum mapped from winit
│   └── time.rs         # delta / FPS
├── gfx/                # graphics
│   ├── mod.rs
│   ├── gpu.rs          # Arc'd Instance/Adapter/Device/Queue wrapper
│   ├── renderer.rs     # Renderer + RendererState (pipeline, UBOs, depth)
│   ├── mesh.rs         # Mesh handle, Vertex, primitive builders
│   ├── camera.rs       # perspective Camera (look-at + orbit)
│   ├── light.rs        # DirectionalLight
│   ├── color.rs        # Color
│   └── shaders/
│       └── basic.wgsl  # vertex + fragment shader
└── math/               # pure math primitives
    ├── mod.rs
    ├── vec.rs          # Vec2 / Vec3 / Vec4
    ├── mat.rs          # Mat4
    └── rect.rs         # Rect

games/
├── cube.rs
└── scene.rs
```

## License

MIT OR Apache-2.0.

[`wgpu`]: https://crates.io/crates/wgpu
[`winit`]: https://crates.io/crates/winit
