//! Scene — the **engine-level container** for everything you render.
//!
//! Hierarchy: **Game → Scene → GameObject → Component** — this file is the
//! Scene layer. A `Scene` owns its render configuration (camera, lights,
//! ambient, clear color) **and** its game objects. Its `draw(r)` method does
//! the full renderer hand-off, so the game's `draw()` callback can be one line.
//!
//! ```ignore
//! fn draw(&mut self, r: &mut Renderer, _ctx: &Context) {
//!     self.scene.draw(r);   // engine handles the rest
//! }
//! ```

use crate::core::Context;
use crate::gfx::{Camera, Color, DirectionalLight, Renderer};

use super::component::MeshRenderer;
use super::gameobject::GameObject;

pub struct Scene {
    /// Camera used for rendering. Aspect is overridden each frame to match the framebuffer.
    pub camera: Camera,
    /// Color the framebuffer is cleared to at the start of each frame.
    pub clear_color: Color,
    /// Scene-wide ambient term in `[0, 1]`. Added on top of per-light diffuse.
    pub ambient: f32,
    /// Directional lights illuminating the scene. The renderer supports up to 4.
    lights: Vec<DirectionalLight>,
    objects: Vec<GameObject>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            clear_color: Color::rgb(20, 26, 40),
            ambient: 0.25,
            lights: vec![DirectionalLight::sun()],
            objects: Vec::new(),
        }
    }
}

impl Scene {
    /// Creates a new scene with a sensible default camera, a single sun light,
    /// and a dark-blue clear color.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty scene with no default light and a black clear color.
    pub fn empty() -> Self {
        Self {
            camera: Camera::default(),
            clear_color: Color::BLACK,
            ambient: 0.0,
            lights: Vec::new(),
            objects: Vec::new(),
        }
    }

    // ── Lights ──────────────────────────────────────────────────────────

    pub fn add_light(&mut self, light: DirectionalLight) -> &mut Self {
        self.lights.push(light);
        self
    }

    pub fn lights(&self) -> &[DirectionalLight] {
        &self.lights
    }

    pub fn clear_lights(&mut self) {
        self.lights.clear();
    }

    pub fn set_lights(&mut self, lights: Vec<DirectionalLight>) {
        self.lights = lights;
    }

    // ── GameObjects ─────────────────────────────────────────────────────

    pub fn spawn(&mut self, go: GameObject) -> &mut GameObject {
        self.objects.push(go);
        self.objects.last_mut().expect("just pushed")
    }

    pub fn objects(&self) -> &[GameObject] {
        &self.objects
    }

    pub fn objects_mut(&mut self) -> &mut [GameObject] {
        &mut self.objects
    }

    pub fn find(&self, name: &str) -> Option<&GameObject> {
        self.objects.iter().find(|go| go.name == name)
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut GameObject> {
        self.objects.iter_mut().find(|go| go.name == name)
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    // ── Lifecycle ───────────────────────────────────────────────────────

    /// Drive every enabled GameObject's component updates.
    pub fn update(&mut self, ctx: &Context) {
        for go in &mut self.objects {
            go.run_update(ctx);
        }
    }

    /// Configure the renderer (clear color, camera, ambient, lights) and queue
    /// a draw for every enabled GameObject that has a [`MeshRenderer`].
    pub fn draw(&self, r: &mut Renderer) {
        r.clear(self.clear_color);

        // The camera's aspect is the only field that depends on the framebuffer;
        // re-sync it here so the user never has to.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Material;
    use crate::math::Vec3;

    #[test]
    fn new_scene_has_default_camera_and_one_light() {
        let s = Scene::new();
        assert_eq!(s.lights().len(), 1);
        assert!(s.ambient > 0.0);
    }

    #[test]
    fn empty_scene_has_no_lights() {
        let s = Scene::empty();
        assert!(s.lights().is_empty());
        assert_eq!(s.ambient, 0.0);
    }

    #[test]
    fn add_light_appends() {
        let mut s = Scene::empty();
        s.add_light(DirectionalLight::sun());
        s.add_light(DirectionalLight::new(Vec3::Y, Color::RED, 0.5));
        assert_eq!(s.lights().len(), 2);
    }

    #[test]
    fn spawn_and_find() {
        let mut scene = Scene::new();
        scene.spawn(GameObject::new("a"));
        scene.spawn(GameObject::new("b").at(Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(scene.len(), 2);
        let b = scene.find("b").unwrap();
        assert_eq!(b.transform().position, Vec3::new(1.0, 0.0, 0.0));
        assert!(scene.find("missing").is_none());
    }

    #[test]
    fn material_color_roundtrips() {
        let m = Material::new(Color::rgb(10, 20, 30));
        assert_eq!(m.color, Color::rgb(10, 20, 30));
    }
}
