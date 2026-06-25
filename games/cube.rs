//! Rotating cube — the canonical "is the GPU pipeline alive" demo.
//! Press R to reset rotation, Esc to quit.

use e::prelude::*;

struct CubeDemo {
    cube: Option<Mesh>,
    spin_x: f32,
    spin_y: f32,
}

impl CubeDemo {
    fn new() -> Self {
        Self { cube: None, spin_x: 0.3, spin_y: 0.4 }
    }
}

impl Game for CubeDemo {
    fn init(&mut self, ctx: &mut Context) {
        self.cube = Some(Mesh::cube(&ctx.gpu));
    }

    fn update(&mut self, ctx: &mut Context) {
        let dt = ctx.time.delta_seconds().min(1.0 / 30.0);
        self.spin_x += dt * 0.6;
        self.spin_y += dt * 0.9;

        if ctx.input.key_pressed(Key::R) {
            self.spin_x = 0.0;
            self.spin_y = 0.0;
        }

        ctx.title = format!("Cube — R reset, Esc quit  |  {:.0} fps", ctx.time.fps());
    }

    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        r.clear(Color::rgb(15, 18, 26));
        r.set_camera(Camera::new(
            Vec3::new(0.0, 1.2, 3.2),
            Vec3::ZERO,
            r.aspect(),
        ));
        r.set_ambient(0.25);
        r.add_light(DirectionalLight::new(
            Vec3::new(-0.4, -1.0, -0.6),
            Color::WHITE,
            1.0,
        ));

        if let Some(cube) = &self.cube {
            let model = Mat4::rotation_y(self.spin_y)
                * Mat4::rotation_x(self.spin_x)
                * Mat4::scale(Vec3::splat(1.2));
            r.draw_mesh(cube, model);
        }
    }
}

fn main() -> EngineResult<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Engine::new()
        .title("e — rotating cube (wgpu)")
        .size(720, 480)
        .vsync(true)
        .run(CubeDemo::new())
}
