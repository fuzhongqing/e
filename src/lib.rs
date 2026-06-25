//! `e` — a tiny GPU 3D game engine built on `wgpu` + `winit`.
//!
//! Five top-level modules:
//! - [`core`]  — engine runtime (window, event loop, input, time).
//! - [`gfx`]   — graphics (GPU wrapper, renderer, meshes, camera, light, color, material).
//! - [`math`]  — vector/matrix/rect primitives.
//! - [`scene`] — Unity-style GameObject/Component system on top of `gfx`.
//! - [`hex`]   — hexagonal grid coordinates and layout.
//!
//! Re-exports the [`egui`](::egui) crate for immediate-mode UI; access via
//! [`Game::ui`] and `egui::Context`.
//!
//! Most users only need [`prelude`].

pub mod core;
pub mod gfx;
pub mod hex;
pub mod math;
pub mod scene;

// Re-export the egui crate so users don't have to list it as a separate
// dependency. Reach `e::egui::Context`, `e::egui::Window`, etc.
pub use ::egui;

pub use crate::core::{Context, Engine, EngineConfig, EngineError, EngineResult, Game, Input, Key, Time};
pub use crate::gfx::{Camera, Color, DirectionalLight, Gpu, Material, Mesh, Renderer, Vertex};
pub use crate::hex::{HexCoord, HexLayout, HexOrientation};
pub use crate::math::{Mat4, Rect, Vec2, Vec3, Vec4};
pub use crate::scene::{Bobber, Component, GameObject, MeshRenderer, Scene, Script, Spinner, Transform};

pub mod prelude {
    //! Re-exports for `use e::prelude::*;`
    pub use crate::core::{Context, Engine, EngineConfig, EngineError, EngineResult, Game, Input, Key};
    pub use crate::gfx::{Camera, Color, DirectionalLight, Gpu, Material, Mesh, Renderer, Vertex};
    pub use crate::hex::{HexCoord, HexLayout, HexOrientation};
    pub use crate::math::{Mat4, Rect, Vec2, Vec3, Vec4};
    pub use crate::scene::{
        Bobber, Component, GameObject, MeshRenderer, Scene, Script, Spinner, Transform,
    };
    pub use ::egui;
}
