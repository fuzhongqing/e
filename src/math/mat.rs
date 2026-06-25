//! Row-major 4×4 matrix used for transforms and camera projection.
//!
//! Matrices transform column vectors on the right: `result = matrix * vector`.
//! For GPU upload (WGSL/SPIR-V are column-major), call [`Mat4::to_cols_array_2d`]
//! which returns the transposed `[[f32; 4]; 4]`.

use std::ops::Mul;

use super::vec::{Vec3, Vec4};

/// Row-major 4×4 matrix. Indexed `m[row][col]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4(pub [[f32; 4]; 4]);

impl Mat4 {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    pub fn translation(t: Vec3) -> Self {
        let mut m = Self::IDENTITY;
        m.0[0][3] = t.x;
        m.0[1][3] = t.y;
        m.0[2][3] = t.z;
        m
    }

    pub fn scale(s: Vec3) -> Self {
        let mut m = Self::IDENTITY;
        m.0[0][0] = s.x;
        m.0[1][1] = s.y;
        m.0[2][2] = s.z;
        m
    }

    pub fn rotation_x(angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self([
            [1.0, 0.0, 0.0, 0.0],
            [0.0,   c,  -s, 0.0],
            [0.0,   s,   c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub fn rotation_y(angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self([
            [  c, 0.0,   s, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [ -s, 0.0,   c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub fn rotation_z(angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self([
            [  c,  -s, 0.0, 0.0],
            [  s,   c, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    /// Right-handed view matrix looking from `eye` toward `target`, with `up` as the world up vector.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        // Camera basis: forward looks from eye to target, then we negate so -Z is forward.
        let f = (target - eye).normalized();
        let s = f.cross(up).normalized();
        let u = s.cross(f);
        Self([
            [ s.x,  s.y,  s.z, -s.dot(eye)],
            [ u.x,  u.y,  u.z, -u.dot(eye)],
            [-f.x, -f.y, -f.z,  f.dot(eye)],
            [ 0.0,  0.0,  0.0,         1.0],
        ])
    }

    /// Right-handed perspective projection for the wgpu/Metal/Vulkan/DX convention:
    /// NDC z mapped to `[0, 1]` (0 at near, 1 at far).
    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y * 0.5).tan();
        let nf = 1.0 / (near - far);
        Self([
            [f / aspect, 0.0, 0.0,             0.0],
            [       0.0,   f, 0.0,             0.0],
            [       0.0, 0.0, far * nf,        far * near * nf],
            [       0.0, 0.0, -1.0,            0.0],
        ])
    }

    /// Column-major `[[f32; 4]; 4]` suitable for direct upload to a WGSL
    /// `mat4x4<f32>` uniform. Internally this is just our row-major storage
    /// transposed.
    pub fn to_cols_array_2d(self) -> [[f32; 4]; 4] {
        let m = self.0;
        [
            [m[0][0], m[1][0], m[2][0], m[3][0]],
            [m[0][1], m[1][1], m[2][1], m[3][1]],
            [m[0][2], m[1][2], m[2][2], m[3][2]],
            [m[0][3], m[1][3], m[2][3], m[3][3]],
        ]
    }

    pub fn transpose(self) -> Self {
        let mut out = Self::IDENTITY;
        for (r, row) in self.0.iter().enumerate() {
            for (c, &val) in row.iter().enumerate() {
                out.0[c][r] = val;
            }
        }
        out
    }
}

impl Mul<Mat4> for Mat4 {
    type Output = Mat4;
    fn mul(self, rhs: Mat4) -> Mat4 {
        let mut out = [[0.0_f32; 4]; 4];
        for (r, out_row) in out.iter_mut().enumerate() {
            for (c, out_cell) in out_row.iter_mut().enumerate() {
                let mut acc = 0.0;
                for k in 0..4 {
                    acc += self.0[r][k] * rhs.0[k][c];
                }
                *out_cell = acc;
            }
        }
        Mat4(out)
    }
}

impl Mul<Vec4> for Mat4 {
    type Output = Vec4;
    fn mul(self, v: Vec4) -> Vec4 {
        Vec4::new(
            self.0[0][0] * v.x + self.0[0][1] * v.y + self.0[0][2] * v.z + self.0[0][3] * v.w,
            self.0[1][0] * v.x + self.0[1][1] * v.y + self.0[1][2] * v.z + self.0[1][3] * v.w,
            self.0[2][0] * v.x + self.0[2][1] * v.y + self.0[2][2] * v.z + self.0[2][3] * v.w,
            self.0[3][0] * v.x + self.0[3][1] * v.y + self.0[3][2] * v.z + self.0[3][3] * v.w,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mat4_identity_times_vector_is_identity() {
        let v = Vec4::new(1.0, 2.0, 3.0, 1.0);
        assert_eq!(Mat4::IDENTITY * v, v);
    }

    #[test]
    fn mat4_translation_moves_point() {
        let t = Mat4::translation(Vec3::new(5.0, -3.0, 2.0));
        let p = t * Vec4::from_point(Vec3::ZERO);
        assert_eq!(p.xyz(), Vec3::new(5.0, -3.0, 2.0));
    }

    #[test]
    fn mat4_rotation_y_quarter_turn() {
        let r = Mat4::rotation_y(std::f32::consts::FRAC_PI_2);
        let p = r * Vec4::from_point(Vec3::X);
        // Rotating +X by +90° around Y in a RH/Y-up world sends X to -Z.
        assert!((p.x - 0.0).abs() < 1e-5);
        assert!((p.z - -1.0).abs() < 1e-5);
    }

    #[test]
    fn mat4_compose_translation_after_scale() {
        let m = Mat4::translation(Vec3::new(1.0, 0.0, 0.0)) * Mat4::scale(Vec3::splat(2.0));
        let p = m * Vec4::from_point(Vec3::ONE);
        // Scale first → (2,2,2); then translate → (3,2,2)
        assert_eq!(p.xyz(), Vec3::new(3.0, 2.0, 2.0));
    }

    #[test]
    fn look_at_places_target_on_negative_z() {
        // Eye at (0,0,5), looking at origin. The view matrix should send origin
        // to (0,0,-5) — i.e. in front of the camera along -Z.
        let v = Mat4::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y);
        let p = v * Vec4::from_point(Vec3::ZERO);
        assert!((p.x).abs() < 1e-5);
        assert!((p.y).abs() < 1e-5);
        assert!((p.z + 5.0).abs() < 1e-5);
    }
}
