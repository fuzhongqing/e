//! Perspective camera with `look_at`-style targeting.

use crate::math::{Mat4, Vec3};

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    /// Vertical field of view, in radians.
    pub fov_y: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn new(position: Vec3, target: Vec3, aspect: f32) -> Self {
        Self {
            position,
            target,
            up: Vec3::Y,
            fov_y: 60.0_f32.to_radians(),
            aspect,
            near: 0.1,
            far: 100.0,
        }
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at(self.position, self.target, self.up)
    }

    pub fn projection(&self) -> Mat4 {
        Mat4::perspective(self.fov_y, self.aspect, self.near, self.far)
    }

    pub fn view_projection(&self) -> Mat4 {
        self.projection() * self.view()
    }

    /// Place the camera on a sphere of `radius` around `target`, parameterized by
    /// yaw (around Y) and pitch (around X). Convenient for orbit cameras.
    pub fn orbit(target: Vec3, yaw: f32, pitch: f32, radius: f32, aspect: f32) -> Self {
        let cy = yaw.cos();
        let sy = yaw.sin();
        let cp = pitch.cos();
        let sp = pitch.sin();
        let offset = Vec3::new(radius * cp * sy, radius * sp, radius * cp * cy);
        Self::new(target + offset, target, aspect)
    }
}

impl Default for Camera {
    /// A sensible starting camera at `(0, 1.5, 5)` looking at the origin.
    /// `aspect = 1.0` is a placeholder; the real aspect is set by
    /// [`crate::scene::Scene::draw`] each frame from the framebuffer.
    fn default() -> Self {
        Self::new(Vec3::new(0.0, 1.5, 5.0), Vec3::ZERO, 1.0)
    }
}
