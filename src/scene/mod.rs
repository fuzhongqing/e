//! Unity-style runtime object model.
//!
//! Hierarchy:
//!
//! ```text
//!   Game ─► Scene ─► GameObject ─► Component
//!           (this)    (this)        (this)
//! ```
//!
//! - **Game** is the user's `impl Game` (lives in their binary).
//! - [`Scene`]      — flat collection of GameObjects with `update`/`draw`.
//! - [`GameObject`] — named entity with a `Transform` and a typed bag of components.
//! - [`Component`]  — trait implemented by [`Transform`], [`MeshRenderer`],
//!   [`Spinner`], [`Bobber`], [`Script`], and any user type.

pub mod component;
pub mod gameobject;
#[allow(clippy::module_inception)] // file name mirrors the type — intentional per the Game→Scene→GameObject→Component layout
pub mod scene;

pub use component::{Bobber, Component, MeshRenderer, Script, ScriptFn, Spinner, Transform};
pub use gameobject::GameObject;
pub use scene::Scene;
