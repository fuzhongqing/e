//! GameObject — a named entity with a typed bag of [`Component`]s.
//!
//! Hierarchy: **Game → Scene → GameObject → Component** — this file is the
//! middle of that chain. A `GameObject` owns its components and is owned by a
//! [`super::Scene`].

use std::any::TypeId;
use std::collections::{HashMap, HashSet};

use crate::core::Context;

use super::component::{Component, Transform};

/// A named entity. Every GameObject is constructed with a [`Transform`]
/// component that cannot be removed; all other components are optional.
pub struct GameObject {
    pub name: String,
    pub enabled: bool,
    components: HashMap<TypeId, Box<dyn Component>>,
    /// Set of TypeIds whose `start` has already fired. Used by `run_update`
    /// to guarantee start is called exactly once per component instance.
    started: HashSet<TypeId>,
}

impl GameObject {
    pub fn new(name: impl Into<String>) -> Self {
        let mut components: HashMap<TypeId, Box<dyn Component>> = HashMap::new();
        components.insert(TypeId::of::<Transform>(), Box::new(Transform::IDENTITY));
        Self {
            name: name.into(),
            enabled: true,
            components,
            started: HashSet::new(),
        }
    }

    // ── Builder API (consuming self) ─────────────────────────────────────

    pub fn at(mut self, position: crate::math::Vec3) -> Self {
        self.transform_mut().position = position;
        self
    }

    pub fn rotation(mut self, rotation: crate::math::Vec3) -> Self {
        self.transform_mut().rotation = rotation;
        self
    }

    pub fn scale(mut self, scale: crate::math::Vec3) -> Self {
        self.transform_mut().scale = scale;
        self
    }

    /// Attach a component. Mirrors Unity's `AddComponent<T>()`. Returns `self`
    /// so calls can chain in builder style. A freshly-added component gets its
    /// `start` called before its first `update`.
    #[allow(clippy::should_implement_trait)] // intentionally shadows std::ops::Add
    pub fn add<C: Component>(mut self, component: C) -> Self {
        let id = TypeId::of::<C>();
        self.components.insert(id, Box::new(component));
        // Clear the started marker so the new instance's `start` fires next update.
        self.started.remove(&id);
        self
    }

    // ── Typed component access ──────────────────────────────────────────

    pub fn get<C: Component>(&self) -> Option<&C> {
        self.components
            .get(&TypeId::of::<C>())?
            .as_any()
            .downcast_ref::<C>()
    }

    pub fn get_mut<C: Component>(&mut self) -> Option<&mut C> {
        self.components
            .get_mut(&TypeId::of::<C>())?
            .as_any_mut()
            .downcast_mut::<C>()
    }

    pub fn has<C: Component>(&self) -> bool {
        self.components.contains_key(&TypeId::of::<C>())
    }

    /// Remove a component. Returns `false` for [`Transform`] — that one is
    /// part of the GameObject's invariant and cannot be detached.
    pub fn remove<C: Component>(&mut self) -> bool {
        let id = TypeId::of::<C>();
        if id == TypeId::of::<Transform>() {
            return false;
        }
        // If the component is later re-added, its `start` should fire again.
        self.started.remove(&id);
        self.components.remove(&id).is_some()
    }

    pub fn component_count(&self) -> usize {
        self.components.len()
    }

    // ── Transform shortcuts ─────────────────────────────────────────────

    /// Always succeeds: every GameObject is constructed with a Transform.
    pub fn transform(&self) -> &Transform {
        self.get::<Transform>().expect("GameObject is missing its Transform")
    }

    /// Always succeeds: every GameObject is constructed with a Transform.
    pub fn transform_mut(&mut self) -> &mut Transform {
        self.get_mut::<Transform>().expect("GameObject is missing its Transform")
    }

    // ── Engine internals ────────────────────────────────────────────────

    /// Run one tick of this GameObject's components. Called by user code
    /// (typically in `Game::update`) to advance behavior. Takes the Transform
    /// out of the component map so the rest can borrow it mutably, then for
    /// each component:
    ///
    /// 1. If we've never seen it before, fire `start(transform)`.
    /// 2. Always fire `update(ctx, transform)`.
    ///
    /// Finally put the Transform back.
    pub fn update(&mut self, ctx: &Context) {
        if !self.enabled {
            return;
        }
        let t_id = TypeId::of::<Transform>();
        let Some(mut transform_box) = self.components.remove(&t_id) else {
            return;
        };
        {
            let transform = transform_box
                .as_any_mut()
                .downcast_mut::<Transform>()
                .expect("Transform slot held wrong type");

            // Split borrow into disjoint fields: `components` and `started`
            // live on `self` but as separate fields, so we can hold mut
            // borrows to both at once.
            let components = &mut self.components;
            let started = &mut self.started;

            for (id, component) in components.iter_mut() {
                // HashSet::insert returns true iff the id was newly inserted —
                // i.e. iff this is the first time we've seen this component.
                if started.insert(*id) {
                    component.start(transform);
                }
                component.update(ctx, transform);
            }
        }
        self.components.insert(t_id, transform_box);
    }
}

#[cfg(test)]
mod tests {
    use super::super::component::{Bobber, Spinner};
    use super::*;
    use crate::math::Vec3;

    #[test]
    fn add_get_roundtrip() {
        let go = GameObject::new("pivot").add(Spinner::around_y(1.5));
        let s = go.get::<Spinner>().expect("Spinner should be present");
        assert_eq!(s.angular_velocity, Vec3::new(0.0, 1.5, 0.0));
        assert!(go.has::<Spinner>());
        assert!(!go.has::<Bobber>());
        // Transform is auto-attached + the Spinner we just added = 2.
        assert_eq!(go.component_count(), 2);
    }

    #[test]
    fn get_mut_mutates() {
        let mut go = GameObject::new("o").add(Bobber::new(0.5, 2.0));
        go.get_mut::<Bobber>().unwrap().amplitude = 0.9;
        assert_eq!(go.get::<Bobber>().unwrap().amplitude, 0.9);
    }

    #[test]
    fn remove_deletes_component() {
        let mut go = GameObject::new("o")
            .add(Spinner::around_y(1.0))
            .add(Bobber::new(0.3, 1.0));
        assert_eq!(go.component_count(), 3);
        assert!(go.remove::<Spinner>());
        assert!(!go.has::<Spinner>());
        assert_eq!(go.component_count(), 2);
    }

    #[test]
    fn transform_is_always_present_and_unremovable() {
        let mut go = GameObject::new("x");
        assert!(go.has::<Transform>());
        assert!(!go.remove::<Transform>());
        assert!(go.has::<Transform>());
    }

    #[test]
    fn transform_mut_reaches_position_via_component_map() {
        let mut go = GameObject::new("p");
        go.transform_mut().position = Vec3::new(2.0, 3.0, -1.0);
        assert_eq!(
            go.get::<Transform>().unwrap().position,
            Vec3::new(2.0, 3.0, -1.0)
        );
    }
}
