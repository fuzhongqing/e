//! Scene demo built with the Unity-style GameObject + Component API.
//!
//! Engine vs game split:
//! - **Engine** (`Scene::draw`) handles clear/camera/lights/object rendering.
//! - **Game** (this file) handles input → camera state, scene authoring,
//!   game-specific behaviors. Its `draw()` is one line.
//!
//!   A/D — orbit yaw       W/S — orbit pitch
//!   Q/E — zoom            Space — toggle pause (freezes behaviors)
//!   Esc — quit

use e::prelude::*;

struct Game3D {
    scene: Scene,
    yaw: f32,
    pitch: f32,
    radius: f32,
    paused: bool,
}

impl Game3D {
    fn new() -> Self {
        Self {
            scene: Scene::new(),     // default camera + sun light + dark-blue clear
            yaw: 0.7,
            pitch: 0.55,
            radius: 9.0,
            paused: false,
        }
    }
}

impl Game for Game3D {
    fn init(&mut self, ctx: &mut Context) {
        // ── Scene-level configuration: clear color, ambient, lights, camera. ──
        // The default sun light is fine; add a cooler fill light for depth.
        self.scene.ambient = 0.20;
        self.scene.add_light(DirectionalLight::new(
            Vec3::new(0.4, -0.3, 0.6),
            Color::rgb(150, 180, 220),
            0.45,
        ));

        // Tighten the default camera to our orbit target.
        self.scene.camera.fov_y = 55.0_f32.to_radians();

        // ── Author the scene: meshes + GameObjects. ───────────────────────
        let cube_mesh = Mesh::cube(&ctx.gpu);
        let sphere_mesh = Mesh::sphere(&ctx.gpu, 0.6, 24, 16, Color::WHITE);
        let capsule_mesh = Mesh::capsule(&ctx.gpu, 0.4, 0.8, 20, 8, Color::WHITE);
        let cylinder_mesh = Mesh::cylinder(&ctx.gpu, 0.5, 1.2, 24, Color::WHITE);
        let pyramid_mesh = Mesh::pyramid(&ctx.gpu, 1.4, 1.6, Color::WHITE);
        let floor_mesh = Mesh::checker_plane(
            &ctx.gpu,
            10.0,
            10,
            Color::rgb(180, 180, 200),
            Color::rgb(60, 70, 90),
        );

        self.scene.spawn(
            GameObject::new("floor")
                .add(MeshRenderer::new(floor_mesh, Material::WHITE)),
        );
        self.scene.spawn(
            GameObject::new("cube")
                .at(ring_pos(0.0, 2.6, 0.5))
                .add(MeshRenderer::new(cube_mesh, Material::WHITE))
                .add(Spinner::new(Vec3::new(0.4, 0.8, 0.0))),
        );
        self.scene.spawn(
            GameObject::new("sphere")
                .at(ring_pos(72.0, 2.6, 0.6))
                .add(MeshRenderer::new(
                    sphere_mesh,
                    Material::new(Color::rgb(220, 80, 100)),
                ))
                // No `base_y` argument — Bobber captures it from the spawn
                // position in its `start` callback.
                .add(Bobber::new(0.25, 0.6)),
        );
        self.scene.spawn(
            GameObject::new("capsule")
                .at(ring_pos(144.0, 2.6, 0.8))
                .add(MeshRenderer::new(
                    capsule_mesh,
                    Material::new(Color::rgb(120, 200, 240)),
                ))
                .add(Spinner::new(Vec3::new(0.0, 0.0, 0.7))),
        );
        self.scene.spawn(
            GameObject::new("cylinder")
                .at(ring_pos(216.0, 2.6, 0.6))
                .add(MeshRenderer::new(
                    cylinder_mesh,
                    Material::new(Color::rgb(220, 200, 100)),
                ))
                .add(Script::new(|ctx, t| {
                    t.rotation.y += 0.5 * ctx.time.delta_seconds();
                })),
        );
        self.scene.spawn(
            GameObject::new("pyramid")
                .at(ring_pos(288.0, 2.6, 0.0))
                .rotation(Vec3::new(0.0, 0.35, 0.0))
                .add(MeshRenderer::new(
                    pyramid_mesh,
                    Material::new(Color::rgb(220, 150, 80)),
                )),
        );
    }

    fn update(&mut self, ctx: &mut Context) {
        let dt = ctx.time.delta_seconds().min(1.0 / 30.0);

        // ── Game-specific input: orbit camera control. ────────────────────
        self.yaw += ctx.input.axis(Key::A, Key::D) * 1.4 * dt;
        self.pitch = (self.pitch + ctx.input.axis(Key::S, Key::W) * 1.1 * dt).clamp(-1.2, 1.4);
        self.radius = (self.radius + ctx.input.axis(Key::E, Key::Q) * 4.0 * dt).clamp(3.5, 22.0);

        // Push camera state into the scene. Aspect will be corrected in draw().
        self.scene.camera = Camera::orbit(
            Vec3::new(0.0, 0.6, 0.0),
            self.yaw,
            self.pitch,
            self.radius,
            1.0,
        );
        self.scene.camera.fov_y = 55.0_f32.to_radians();

        if ctx.input.key_pressed(Key::Space) {
            self.paused = !self.paused;
        }
        if !self.paused {
            // Engine-side bookkeeping — drives every Component::update.
            self.scene.update(ctx);
        }

        ctx.title = format!(
            "Scene — A/D yaw, W/S pitch, Q/E zoom, Space pause  |  {} GOs  |  {:.0} fps",
            self.scene.len(),
            ctx.time.fps()
        );
    }

    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        // One line: the Scene knows the camera, the lights, the clear color, and
        // every renderable GameObject. It walks all of them and emits draw calls.
        self.scene.draw(r);
    }
}

fn ring_pos(angle_deg: f32, radius: f32, y: f32) -> Vec3 {
    let r = angle_deg.to_radians();
    Vec3::new(r.cos() * radius, y, r.sin() * radius)
}

fn main() -> EngineResult<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Engine::new()
        .title("e — GameObject/Component scene")
        .size(960, 600)
        .vsync(true)
        .run(Game3D::new())
}
