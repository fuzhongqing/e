//! Hex map demo: an **8 × 7 rectangular hex map** with a movable cursor.
//!
//!   Arrow keys      — orbit the camera
//!   W/A/S/D + Q/E   — move the cursor to one of the 6 neighbor hexes
//!   Esc             — quit

use e::prelude::*;

const COLS: i32 = 8;
const ROWS: i32 = 7;

struct HexDemo {
    scene: Scene,
    layout: HexLayout,
    cursor: HexCoord,
    yaw: f32,
    pitch: f32,
    radius: f32,
}

impl HexDemo {
    fn new() -> Self {
        Self {
            scene: Scene::new(),
            layout: HexLayout::pointy_top(0.55),
            cursor: HexCoord::ZERO,
            yaw: 0.6,
            pitch: 1.0,
            radius: 8.5,
        }
    }
}

impl Game for HexDemo {
    fn init(&mut self, ctx: &mut Context) {
        // Center the rectangle at world origin so the camera can orbit it nicely.
        // First pass: compute the centroid of all hex world positions, then
        // shift the layout origin by -centroid.
        let mut sum_x = 0.0f32;
        let mut sum_z = 0.0f32;
        let mut count = 0u32;
        for coord in self.layout.rectangle(COLS, ROWS) {
            let w = self.layout.hex_to_world(coord);
            sum_x += w.x;
            sum_z += w.z;
            count += 1;
        }
        let cx = sum_x / count as f32;
        let cz = sum_z / count as f32;
        self.layout = self.layout.with_origin(Vec3::new(-cx, 0.0, -cz));

        // Start the cursor at the hex closest to the (now centered) world origin.
        self.cursor = self.layout.world_to_hex(Vec3::ZERO);

        // Build the tiles.
        let tile_size = self.layout.size;
        let tile_height = 0.12;
        let hex_mesh = Mesh::hex(
            &ctx.gpu,
            tile_size,
            tile_height,
            self.layout.orientation,
            Color::WHITE,
        );

        for coord in self.layout.rectangle(COLS, ROWS) {
            let world = self.layout.hex_to_world(coord);
            // Checkerboard pattern using axial-parity for visual structure.
            let parity = (coord.q + coord.r * 2).rem_euclid(2);
            let color = if parity == 0 {
                Color::rgb(190, 190, 195)  // medium-light gray
            } else {
                Color::rgb(40, 40, 45)     // near black
            };
            self.scene.spawn(
                GameObject::new(format!("tile_{}_{}", coord.q, coord.r))
                    .at(world)
                    .add(MeshRenderer::new(hex_mesh.clone(), Material::new(color))),
            );
        }

        // Cursor pillar — spins slowly above whichever hex it's on.
        let pillar_mesh = Mesh::cylinder(
            &ctx.gpu,
            tile_size * 0.30,
            0.70,
            24,
            Color::WHITE,
        );
        let cursor_world = self.layout.hex_to_world(self.cursor);
        self.scene.spawn(
            GameObject::new("cursor")
                .at(Vec3::new(
                    cursor_world.x,
                    tile_height + 0.35,
                    cursor_world.z,
                ))
                .add(MeshRenderer::new(
                    pillar_mesh,
                    Material::new(Color::rgb(250, 240, 220)),
                ))
                .add(Spinner::around_y(2.0)),
        );

        self.scene.ambient = 0.30;
    }

    fn update(&mut self, ctx: &mut Context) {
        let dt = ctx.time.delta_seconds().min(1.0 / 30.0);

        // Camera orbit — arrow keys so WASD stays free for hex movement.
        self.yaw += ctx.input.axis(Key::Left, Key::Right) * 1.4 * dt;
        self.pitch = (self.pitch + ctx.input.axis(Key::Down, Key::Up) * 1.0 * dt)
            .clamp(0.1, 1.4);

        // Hex movement — six directions, matching HexCoord::NEIGHBORS order.
        let step = if ctx.input.key_pressed(Key::D)      { Some(0) }
        else if  ctx.input.key_pressed(Key::E)           { Some(1) }
        else if  ctx.input.key_pressed(Key::Q)           { Some(2) }
        else if  ctx.input.key_pressed(Key::A)           { Some(3) }
        else if  ctx.input.key_pressed(Key::S)           { Some(4) }
        else if  ctx.input.key_pressed(Key::W)           { Some(5) }
        else                                             { None };

        if let Some(dir) = step {
            let next = self.cursor.neighbor(dir);
            // Clamp to the 8×7 rectangle — refuse moves that would leave the map.
            if self.layout.rectangle_contains(next, COLS, ROWS) {
                self.cursor = next;
                let world = self.layout.hex_to_world(self.cursor);
                if let Some(cursor) = self.scene.find_mut("cursor") {
                    let cur_y = cursor.transform().position.y;
                    cursor.transform_mut().position = Vec3::new(world.x, cur_y, world.z);
                }
            }
        }

        self.scene.update(ctx);

        ctx.title = format!(
            "Hex map {}×{} — arrows orbit, WASD/QE move  |  hex({}, {})  |  {:.0} fps",
            COLS,
            ROWS,
            self.cursor.q,
            self.cursor.r,
            ctx.time.fps()
        );
    }

    fn ui(&mut self, _ctx: &mut Context, egui_ctx: &egui::Context) {
        egui::Window::new("Hex Map")
            .default_pos([12.0, 12.0])
            .resizable(false)
            .show(egui_ctx, |ui| {
                ui.heading("Cursor");
                ui.label(format!("axial: ({}, {})", self.cursor.q, self.cursor.r));
                ui.label(format!(
                    "distance from origin: {}",
                    self.cursor.distance(HexCoord::ZERO)
                ));
                if ui.button("Reset to (0, 0)").clicked() {
                    self.cursor = HexCoord::ZERO;
                    let world = self.layout.hex_to_world(self.cursor);
                    if let Some(cursor) = self.scene.find_mut("cursor") {
                        let y = cursor.transform().position.y;
                        cursor.transform_mut().position = Vec3::new(world.x, y, world.z);
                    }
                }

                ui.separator();
                ui.heading("Camera");
                ui.add(egui::Slider::new(&mut self.radius, 4.0..=20.0).text("zoom"));
                ui.add(
                    egui::Slider::new(&mut self.pitch, 0.1..=1.4)
                        .text("pitch (rad)"),
                );

                ui.separator();
                ui.heading("Scene");
                ui.add(
                    egui::Slider::new(&mut self.scene.ambient, 0.0..=1.0)
                        .text("ambient"),
                );
            });
    }

    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        self.scene.camera = Camera::orbit(
            Vec3::ZERO,
            self.yaw,
            self.pitch,
            self.radius,
            1.0,
        );
        self.scene.draw(r);
    }
}

fn main() -> EngineResult<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Engine::new()
        .title("e — 8×7 hex map")
        .size(960, 600)
        .vsync(true)
        .run(HexDemo::new())
}
