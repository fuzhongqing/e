//! Directional light: parallel rays from a fixed direction, with an RGB color
//! and a scalar intensity. Ambient is **not** a property of an individual light
//! — it is scene-wide; the host `Game` typically holds it as its own field.

use crate::gfx::Color;
use crate::math::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct DirectionalLight {
    /// Direction the light *travels* (i.e. from the sun toward surfaces).
    /// Stored normalized.
    pub direction: Vec3,
    /// Light color (multiplied with surface color in the fragment shader).
    pub color: Color,
    /// Diffuse intensity. `1.0` = full strength, `0.0` = off.
    pub intensity: f32,
}

impl DirectionalLight {
    pub fn new(direction: Vec3, color: Color, intensity: f32) -> Self {
        Self {
            direction: direction.normalized(),
            color,
            intensity,
        }
    }

    /// A reasonable default "sun" light from the upper-left-front.
    pub fn sun() -> Self {
        Self::new(Vec3::new(-0.5, -1.0, -0.3), Color::WHITE, 1.0)
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self::sun()
    }
}
