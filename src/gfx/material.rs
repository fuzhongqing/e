//! Material — currently just a tint color multiplied with vertex color in the
//! fragment shader. Will grow to include textures, PBR factors, etc.

use super::color::Color;

#[derive(Debug, Clone, Copy)]
pub struct Material {
    /// Multiplicative tint. `Color::WHITE` leaves vertex colors unchanged.
    pub color: Color,
}

impl Material {
    pub const WHITE: Self = Self { color: Color::WHITE };

    pub const fn new(color: Color) -> Self {
        Self { color }
    }
}

impl Default for Material {
    fn default() -> Self {
        Self::WHITE
    }
}
