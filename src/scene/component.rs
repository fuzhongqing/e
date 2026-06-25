//! Component framework: the `Component` trait and all built-in components.
//!
//! Hierarchy: **Game → Scene → GameObject → Component** — this file is the
//! bottom of that chain. Every piece of GameObject state (geometry, behavior,
//! transform) is a Component stored in the object's typed-id map.

use std::any::Any;

use crate::core::Context;
use crate::gfx::{Material, Mesh};
use crate::math::{Mat4, Vec3};

// ─── Component trait ────────────────────────────────────────────────────────

/// A piece of state or behavior attached to a [`super::GameObject`].
///
/// Lifecycle:
/// - [`Component::start`] is called **once**, before this component's first
///   `update`. Use it for initialization that depends on the GameObject's
///   initial state (e.g., capturing the spawn position).
/// - [`Component::update`] is called **every frame** on every enabled
///   GameObject. Use it for per-frame behavior.
///
/// `start` deliberately does **not** take `&Context` — at the moment start
/// fires there is no meaningful `delta_seconds`, and input the user hasn't
/// produced yet isn't useful either. If you need them, do the work in `update`
/// with a "first frame" flag of your own.
///
/// The `as_any*` methods exist so the engine can downcast a
/// `Box<dyn Component>` back to its concrete type via `GameObject::get::<T>()`.
pub trait Component: 'static {
    fn start(&mut self, _transform: &mut Transform) {}
    fn update(&mut self, _ctx: &Context, _transform: &mut Transform) {}
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

// ─── Transform — the always-present component ──────────────────────────────

/// Position, rotation (Euler radians, applied Y→X→Z), and scale.
/// Every [`super::GameObject`] is constructed with a Transform; it cannot be removed.
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        position: Vec3::ZERO,
        rotation: Vec3::ZERO,
        scale: Vec3::ONE,
    };

    pub fn from_position(position: Vec3) -> Self {
        Self { position, ..Self::IDENTITY }
    }

    /// Local-to-world matrix: T · R(y) · R(x) · R(z) · S.
    pub fn matrix(&self) -> Mat4 {
        Mat4::translation(self.position)
            * Mat4::rotation_y(self.rotation.y)
            * Mat4::rotation_x(self.rotation.x)
            * Mat4::rotation_z(self.rotation.z)
            * Mat4::scale(self.scale)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Component for Transform {
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}

// ─── MeshRenderer — renderable data component ──────────────────────────────

/// Pairs a [`Mesh`] with a [`Material`]. Only game objects with a
/// `MeshRenderer` get drawn by [`super::Scene::draw`].
pub struct MeshRenderer {
    pub mesh: Mesh,
    pub material: Material,
}

impl MeshRenderer {
    pub fn new(mesh: Mesh, material: Material) -> Self {
        Self { mesh, material }
    }

    pub fn unlit(mesh: Mesh) -> Self {
        Self { mesh, material: Material::WHITE }
    }
}

impl Component for MeshRenderer {
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}

// ─── Spinner — behavior component ──────────────────────────────────────────

/// Rotates the transform by a per-axis Euler velocity (radians per second).
#[derive(Debug, Clone, Copy)]
pub struct Spinner {
    pub angular_velocity: Vec3,
}

impl Spinner {
    pub fn new(angular_velocity: Vec3) -> Self {
        Self { angular_velocity }
    }

    pub fn around_y(speed: f32) -> Self {
        Self::new(Vec3::new(0.0, speed, 0.0))
    }
}

impl Component for Spinner {
    fn update(&mut self, ctx: &Context, t: &mut Transform) {
        t.rotation += self.angular_velocity * ctx.time.delta_seconds();
    }
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}

// ─── Bobber — behavior component ───────────────────────────────────────────

/// Sinusoidal Y-axis motion around the GameObject's spawn position.
///
/// The oscillation baseline is **captured in [`Component::start`]** from
/// `transform.position.y`, so a Bobber always bobs around wherever its
/// GameObject was first placed. You don't pass the baseline in.
#[derive(Debug, Clone, Copy)]
pub struct Bobber {
    pub amplitude: f32,
    /// Cycles per second.
    pub frequency: f32,
    /// Y baseline captured by `start`. Read-only in normal use; visible as a
    /// public field for inspection and tests.
    pub base_y: f32,
    phase: f32,
}

impl Bobber {
    pub fn new(amplitude: f32, frequency: f32) -> Self {
        Self { amplitude, frequency, base_y: 0.0, phase: 0.0 }
    }
}

impl Component for Bobber {
    fn start(&mut self, t: &mut Transform) {
        // Anchor the oscillation wherever the GameObject was placed.
        self.base_y = t.position.y;
    }

    fn update(&mut self, ctx: &Context, t: &mut Transform) {
        self.phase += ctx.time.delta_seconds() * self.frequency * std::f32::consts::TAU;
        t.position.y = self.base_y + self.amplitude * self.phase.sin();
    }

    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}

// ─── Script — closure-based ad-hoc behavior ────────────────────────────────

/// Closure-based ad-hoc behavior: write any one-off logic inline without
/// defining a new component type.
pub struct Script {
    func: Box<ScriptFn>,
}

/// Boxed callback signature for [`Script`].
pub type ScriptFn = dyn FnMut(&Context, &mut Transform);

impl Script {
    pub fn new<F>(f: F) -> Self
    where
        F: FnMut(&Context, &mut Transform) + 'static,
    {
        Self { func: Box::new(f) }
    }
}

impl Component for Script {
    fn update(&mut self, ctx: &Context, t: &mut Transform) {
        (self.func)(ctx, t);
    }
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_identity_matrix_is_identity() {
        assert_eq!(Transform::IDENTITY.matrix(), Mat4::IDENTITY);
    }

    #[test]
    fn from_position_only_sets_position() {
        let t = Transform::from_position(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(t.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(t.rotation, Vec3::ZERO);
        assert_eq!(t.scale, Vec3::ONE);
    }

    #[test]
    fn bobber_start_captures_initial_y() {
        let mut bobber = Bobber::new(0.25, 0.6);
        assert_eq!(bobber.base_y, 0.0); // default before start
        let mut t = Transform::from_position(Vec3::new(0.0, 1.5, 0.0));
        // Calling start directly — no Context needed thanks to the signature choice.
        bobber.start(&mut t);
        assert_eq!(bobber.base_y, 1.5);
    }

    #[test]
    fn default_component_start_is_noop() {
        // MeshRenderer doesn't override start; it should leave the transform untouched.
        // We can't construct a MeshRenderer (needs a GPU mesh), but we can verify
        // the trait's default method body via Spinner, which also doesn't override start.
        let mut spinner = Spinner::around_y(1.0);
        let mut t = Transform::from_position(Vec3::new(2.0, 3.0, 4.0));
        spinner.start(&mut t);
        // No-op default → transform unchanged.
        assert_eq!(t.position, Vec3::new(2.0, 3.0, 4.0));
    }
}
