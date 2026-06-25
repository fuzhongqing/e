//! Math primitives: vectors, matrices, rectangles.
//!
//! Conventions: right-handed coordinate system with Y up and -Z forward (the
//! glTF / classic OpenGL convention).

pub mod mat;
pub mod rect;
pub mod vec;

pub use mat::Mat4;
pub use rect::Rect;
pub use vec::{Vec2, Vec3, Vec4};
