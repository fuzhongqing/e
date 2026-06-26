//! Unity-style runtime object model.
//!
//! Hierarchy:
//!
//! ```text
//!   Game ─► Vec<GameObject> ─► Component
//! ```
//!
//! - **Game** is the user's `impl Game` (lives in their binary). It owns the
//!   `Vec<GameObject>` and calls `go.update(ctx)` each frame.
//! - [`GameObject`] — named entity with a `Transform` and a typed bag of components.
//! - [`Component`]  — trait implemented by [`Transform`], [`MeshRenderer`],
//!   [`Spinner`], [`Bobber`], [`Script`], and any user type.

pub mod component;
pub mod gameobject;

pub use component::{Bobber, Component, MeshRenderer, Script, ScriptFn, Spinner, Transform};
pub use gameobject::GameObject;
