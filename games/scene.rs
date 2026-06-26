//! GameObject + Component demo. No `Scene` type — the Game struct owns
//! everything explicitly: the object list, the camera, the lights, etc.
//!
//!   A/D — orbit yaw       W/S — orbit pitch
//!   Q/E — zoom            Space — toggle pause (freezes behaviors)
//!   Esc — quit

use e::prelude::*;

struct Game3D {
    // Render configuration — used to live on a `Scene` field. Now first-class
    // state on the Game itself.
    objects: Vec<GameObject>,
    camera: Camera,
    ambient: f32,
    lights: Vec<DirectionalLight>,
    clear_color: Color,

    yaw: f32,
    pitch: f32,
    radius: f32,
    paused: bool,
}

impl Game3D {
    fn new() -> Self {
        Self {
            objects: Vec::new(),
            camera: Camera::default(),
            ambient: 0.20,
            lights: vec![DirectionalLight::sun()],
            clear_color: Color::rgb(20, 26, 40),
            yaw: 0.7,
            pitch: 0.55,
            radius: 9.0,
            paused: false,
        }
    }
}

impl Game for Game3D {
    fn init(&mut self, ctx: &mut Context) {
        // Add a cooler fill light on top of the default sun.
        self.lights.push(DirectionalLight::new(
            Vec3::new(0.4, -0.3, 0.6),
            Color::rgb(150, 180, 220),
            0.45,
        ));
        self.camera.fov_y = 55.0_f32.to_radians();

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

        self.objects.push(
            GameObject::new("floor")
                .add(MeshRenderer::new(floor_mesh, Material::WHITE)),
        );
        self.objects.push(
            GameObject::new("cube")
                .at(ring_pos(0.0, 2.6, 0.5))
                .add(MeshRenderer::new(cube_mesh, Material::WHITE))
                .add(Spinner::new(Vec3::new(0.4, 0.8, 0.0))),
        );
        self.objects.push(
            GameObject::new("sphere")
                .at(ring_pos(72.0, 2.6, 0.6))
                .add(MeshRenderer::new(
                    sphere_mesh,
                    Material::new(Color::rgb(220, 80, 100)),
                ))
                .add(Bobber::new(0.25, 0.6)),
        );
        self.objects.push(
            GameObject::new("capsule")
                .at(ring_pos(144.0, 2.6, 0.8))
                .add(MeshRenderer::new(
                    capsule_mesh,
                    Material::new(Color::rgb(120, 200, 240)),
                ))
                .add(Spinner::new(Vec3::new(0.0, 0.0, 0.7))),
        );
        self.objects.push(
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
        self.objects.push(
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

        // Orbit-camera input.
        self.yaw += ctx.input.axis(Key::A, Key::D) * 1.4 * dt;
        self.pitch = (self.pitch + ctx.input.axis(Key::S, Key::W) * 1.1 * dt).clamp(-1.2, 1.4);
        self.radius = (self.radius + ctx.input.axis(Key::E, Key::Q) * 4.0 * dt).clamp(3.5, 22.0);

        self.camera = Camera::orbit(
            Vec3::new(0.0, 0.6, 0.0),
            self.yaw,
            self.pitch,
            self.radius,
            1.0,
        );
        self.camera.fov_y = 55.0_f32.to_radians();

        if ctx.input.key_pressed(Key::Space) {
            self.paused = !self.paused;
        }
        if !self.paused {
            // Drive every Component's update on every enabled object.
            for go in &mut self.objects {
                go.update(ctx);
            }
        }

        ctx.title = format!(
            "Scene — A/D yaw, W/S pitch, Q/E zoom, Space pause  |  {} GOs  |  {:.0} fps",
            self.objects.len(),
            ctx.time.fps()
        );
    }

    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        // Renderer configuration — the work `Scene::draw` used to do.
        r.clear(self.clear_color);
        let mut cam = self.camera;
        cam.aspect = r.aspect();
        r.set_camera(cam);
        r.set_ambient(self.ambient);
        r.set_lights(&self.lights);

        // Walk all enabled MeshRenderers.
        for go in &self.objects {
            if !go.enabled {
                continue;
            }
            if let Some(mr) = go.get::<MeshRenderer>() {
                r.draw_mesh_with(&mr.mesh, go.transform().matrix(), &mr.material);
            }
        }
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
