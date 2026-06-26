//! Hex map demo: an **8 × 7 rectangular hex map** with a movable cursor.
//!
//! The egui panel exposes most of the engine's runtime knobs so you can
//! play with them live: camera FOV, per-light color & direction, scene
//! ambient, background color, pause, manual cursor coords.
//!
//!   Arrow keys      — orbit the camera
//!   W/A/S/D + Q/E   — move the cursor to one of the 6 neighbor hexes
//!   Esc             — quit

use e::prelude::*;

const COLS: i32 = 8;
const ROWS: i32 = 7;
const MAX_LIGHTS: usize = 4; // matches the renderer

struct HexDemo {
    objects: Vec<GameObject>,
    camera: Camera,
    ambient: f32,
    lights: Vec<DirectionalLight>,
    clear_color: Color,

    layout: HexLayout,
    cursor: HexCoord,
    yaw: f32,
    pitch: f32,
    radius: f32,
    paused: bool,
}

impl HexDemo {
    fn new() -> Self {
        Self {
            objects: Vec::new(),
            camera: Camera::default(),
            ambient: 0.30,
            lights: vec![DirectionalLight::sun()],
            clear_color: Color::rgb(20, 26, 40),
            layout: HexLayout::pointy_top(0.55),
            cursor: HexCoord::ZERO,
            yaw: 0.0,
            pitch: 1.0,
            radius: 8.5,
            paused: false,
        }
    }

    /// Find the cursor pillar GameObject by name.
    fn find_cursor(&mut self) -> Option<&mut GameObject> {
        self.objects.iter_mut().find(|go| go.name == "cursor")
    }

    /// Apply `self.cursor` to the cursor pillar's world position.
    fn sync_cursor_world(&mut self) {
        let world = self.layout.hex_to_world(self.cursor);
        if let Some(cursor) = self.find_cursor() {
            let cur_y = cursor.transform().position.y;
            cursor.transform_mut().position = Vec3::new(world.x, cur_y, world.z);
        }
    }
}

impl Game for HexDemo {
    fn init(&mut self, ctx: &mut Context) {
        // Center the rectangle at world origin so the camera can orbit it nicely.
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

        self.cursor = self.layout.world_to_hex(Vec3::ZERO);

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
            // Proper 3-coloring: (q - r) mod 3 guarantees no two adjacent hexes
            // share a color (a 2-color checkerboard can't because hex neighbors
            // form triangles).
            let idx = (coord.q - coord.r).rem_euclid(3);
            let color = match idx {
                0 => Color::rgb(40, 40, 45),     // near-black
                1 => Color::rgb(110, 110, 115),  // mid gray
                _ => Color::rgb(190, 190, 195),  // near-white
            };
            self.objects.push(
                GameObject::new(format!("tile_{}_{}", coord.q, coord.r))
                    .at(world)
                    .add(MeshRenderer::new(hex_mesh.clone(), Material::new(color))),
            );
        }

        let pillar_mesh = Mesh::cylinder(&ctx.gpu, tile_size * 0.30, 0.70, 24, Color::WHITE);
        let cursor_world = self.layout.hex_to_world(self.cursor);
        self.objects.push(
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
    }

    fn update(&mut self, ctx: &mut Context) {
        let dt = ctx.time.delta_seconds().min(1.0 / 30.0);

        // Camera orbit — arrow keys so WASD stays free for hex movement.
        self.yaw += ctx.input.axis(Key::Left, Key::Right) * 1.4 * dt;
        self.pitch = (self.pitch + ctx.input.axis(Key::Down, Key::Up) * 1.0 * dt)
            .clamp(0.1, 1.4);

        // Cursor stepping — 6 keys, one per hex neighbor direction.
        let step = if ctx.input.key_pressed(Key::D)      { Some(0) }
        else if  ctx.input.key_pressed(Key::E)           { Some(1) }
        else if  ctx.input.key_pressed(Key::Q)           { Some(2) }
        else if  ctx.input.key_pressed(Key::A)           { Some(3) }
        else if  ctx.input.key_pressed(Key::S)           { Some(4) }
        else if  ctx.input.key_pressed(Key::W)           { Some(5) }
        else                                             { None };

        if let Some(dir) = step {
            let next = self.cursor.neighbor(dir);
            if self.layout.rectangle_contains(next, COLS, ROWS) {
                self.cursor = next;
                self.sync_cursor_world();
            }
        }

        // Component updates can be frozen via the UI's "paused" checkbox.
        if !self.paused {
            for go in &mut self.objects {
                go.update(ctx);
            }
        }

        ctx.title = format!(
            "Hex map {}×{} — arrows orbit, WASD/QE move  |  hex({}, {})  |  {:.0} fps",
            COLS,
            ROWS,
            self.cursor.q,
            self.cursor.r,
            ctx.time.fps()
        );
    }

    fn ui(&mut self, ctx: &mut Context, egui_ctx: &egui::Context) {
        egui::Window::new("Controls")
            .default_pos([12.0, 12.0])
            .default_width(290.0)
            .show(egui_ctx, |ui| {
                // ── Cursor ─────────────────────────────────────────────
                egui::CollapsingHeader::new("Cursor")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(format!(
                            "axial: ({}, {})   cube s = {}",
                            self.cursor.q,
                            self.cursor.r,
                            self.cursor.s()
                        ));
                        ui.label(format!(
                            "distance from origin: {}",
                            self.cursor.distance(HexCoord::ZERO)
                        ));

                        ui.horizontal(|ui| {
                            ui.label("manual:");
                            let mut q = self.cursor.q;
                            let mut r = self.cursor.r;
                            let q_changed =
                                ui.add(egui::DragValue::new(&mut q).prefix("q ").speed(0.1))
                                    .changed();
                            let r_changed =
                                ui.add(egui::DragValue::new(&mut r).prefix("r ").speed(0.1))
                                    .changed();
                            if q_changed || r_changed {
                                let next = HexCoord::new(q, r);
                                if self.layout.rectangle_contains(next, COLS, ROWS) {
                                    self.cursor = next;
                                    self.sync_cursor_world();
                                }
                            }
                        });

                        if ui.button("Reset to (0, 0)").clicked() {
                            self.cursor = HexCoord::ZERO;
                            self.sync_cursor_world();
                        }
                    });

                // ── Camera ─────────────────────────────────────────────
                egui::CollapsingHeader::new("Camera").show(ui, |ui| {
                    ui.add(
                        egui::Slider::new(
                            &mut self.yaw,
                            -std::f32::consts::PI..=std::f32::consts::PI,
                        )
                        .text("yaw (rad)"),
                    );
                    ui.add(egui::Slider::new(&mut self.pitch, 0.1..=1.4).text("pitch (rad)"));
                    ui.add(egui::Slider::new(&mut self.radius, 4.0..=22.0).text("zoom"));

                    let mut fov_deg = self.camera.fov_y.to_degrees();
                    if ui
                        .add(egui::Slider::new(&mut fov_deg, 20.0..=120.0).text("FOV°"))
                        .changed()
                    {
                        self.camera.fov_y = fov_deg.to_radians();
                    }
                });

                // ── Lighting ───────────────────────────────────────────
                egui::CollapsingHeader::new("Lighting")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.add(egui::Slider::new(&mut self.ambient, 0.0..=1.0).text("ambient"));

                        for (i, light) in self.lights.iter_mut().enumerate() {
                            ui.separator();
                            ui.strong(format!("Light #{}", i));

                            ui.add(
                                egui::Slider::new(&mut light.intensity, 0.0..=2.0)
                                    .text("intensity"),
                            );

                            // Color picker — convert Color ↔ [f32;3]
                            let mut rgb = [
                                light.color.r() as f32 / 255.0,
                                light.color.g() as f32 / 255.0,
                                light.color.b() as f32 / 255.0,
                            ];
                            ui.horizontal(|ui| {
                                ui.label("color");
                                if ui.color_edit_button_rgb(&mut rgb).changed() {
                                    light.color = Color::rgb(
                                        (rgb[0] * 255.0) as u8,
                                        (rgb[1] * 255.0) as u8,
                                        (rgb[2] * 255.0) as u8,
                                    );
                                }
                            });

                            ui.add(
                                egui::Slider::new(&mut light.direction.x, -1.0..=1.0).text("dir.x"),
                            );
                            ui.add(
                                egui::Slider::new(&mut light.direction.y, -1.0..=1.0).text("dir.y"),
                            );
                            ui.add(
                                egui::Slider::new(&mut light.direction.z, -1.0..=1.0).text("dir.z"),
                            );
                        }

                        ui.separator();
                        ui.horizontal(|ui| {
                            let can_add = self.lights.len() < MAX_LIGHTS;
                            if ui
                                .add_enabled(can_add, egui::Button::new("+ light"))
                                .clicked()
                            {
                                self.lights.push(DirectionalLight::new(
                                    Vec3::new(0.5, -0.5, 0.5),
                                    Color::WHITE,
                                    0.5,
                                ));
                            }
                            let can_remove = self.lights.len() > 1;
                            if ui
                                .add_enabled(can_remove, egui::Button::new("− light"))
                                .clicked()
                            {
                                self.lights.pop();
                            }
                            ui.label(format!("{}/{}", self.lights.len(), MAX_LIGHTS));
                        });
                    });

                // ── Background ─────────────────────────────────────────
                egui::CollapsingHeader::new("Background").show(ui, |ui| {
                    let mut bg = [
                        self.clear_color.r() as f32 / 255.0,
                        self.clear_color.g() as f32 / 255.0,
                        self.clear_color.b() as f32 / 255.0,
                    ];
                    ui.horizontal(|ui| {
                        ui.label("clear color");
                        if ui.color_edit_button_rgb(&mut bg).changed() {
                            self.clear_color = Color::rgb(
                                (bg[0] * 255.0) as u8,
                                (bg[1] * 255.0) as u8,
                                (bg[2] * 255.0) as u8,
                            );
                        }
                    });
                });

                // ── Simulation ─────────────────────────────────────────
                egui::CollapsingHeader::new("Simulation").show(ui, |ui| {
                    ui.checkbox(&mut self.paused, "paused (freeze component updates)");
                });

                // ── Debug ──────────────────────────────────────────────
                egui::CollapsingHeader::new("Debug").show(ui, |ui| {
                    ui.label(format!("FPS:      {:>6.1}", ctx.time.fps()));
                    ui.label(format!(
                        "frame:    {:>6.2} ms",
                        ctx.time.delta_seconds() * 1000.0
                    ));
                    ui.label(format!("objects:  {:>6}", self.objects.len()));
                    ui.label(format!("lights:   {:>6}", self.lights.len()));
                });
            });
    }

    fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
        // Build the camera from yaw/pitch/radius, but keep whatever FOV the
        // UI set (Camera::orbit would reset it back to the default 60°).
        let fov = self.camera.fov_y;
        self.camera = Camera::orbit(Vec3::ZERO, self.yaw, self.pitch, self.radius, 1.0);
        self.camera.fov_y = fov;

        r.clear(self.clear_color);
        let mut cam = self.camera;
        cam.aspect = r.aspect();
        r.set_camera(cam);
        r.set_ambient(self.ambient);
        r.set_lights(&self.lights);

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

fn main() -> EngineResult<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Engine::new()
        .title("e — 8×7 hex map")
        .size(960, 600)
        .vsync(true)
        .run(HexDemo::new())
}
