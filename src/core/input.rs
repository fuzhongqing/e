//! Keyboard and mouse input. Driven by `winit` events but exposed through a
//! stable engine-owned `Key` enum so games never depend on winit directly.

use std::collections::HashSet;

use crate::math::Vec2;

/// Engine-owned key codes. Add more variants as needed; mapping from winit
/// physical key codes lives in [`Key::from_physical`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    LShift,
    RShift,
    LCtrl,
    RCtrl,
    LAlt,
    RAlt,
}

impl Key {
    /// Map a winit physical key code to our `Key`. Returns `None` for keys we
    /// don't model — those events are silently dropped.
    pub fn from_physical(code: winit::keyboard::KeyCode) -> Option<Self> {
        use winit::keyboard::KeyCode as K;
        Some(match code {
            K::KeyA => Key::A, K::KeyB => Key::B, K::KeyC => Key::C, K::KeyD => Key::D,
            K::KeyE => Key::E, K::KeyF => Key::F, K::KeyG => Key::G, K::KeyH => Key::H,
            K::KeyI => Key::I, K::KeyJ => Key::J, K::KeyK => Key::K, K::KeyL => Key::L,
            K::KeyM => Key::M, K::KeyN => Key::N, K::KeyO => Key::O, K::KeyP => Key::P,
            K::KeyQ => Key::Q, K::KeyR => Key::R, K::KeyS => Key::S, K::KeyT => Key::T,
            K::KeyU => Key::U, K::KeyV => Key::V, K::KeyW => Key::W, K::KeyX => Key::X,
            K::KeyY => Key::Y, K::KeyZ => Key::Z,
            K::Digit0 => Key::Key0, K::Digit1 => Key::Key1, K::Digit2 => Key::Key2,
            K::Digit3 => Key::Key3, K::Digit4 => Key::Key4, K::Digit5 => Key::Key5,
            K::Digit6 => Key::Key6, K::Digit7 => Key::Key7, K::Digit8 => Key::Key8,
            K::Digit9 => Key::Key9,
            K::Space => Key::Space,
            K::Enter | K::NumpadEnter => Key::Enter,
            K::Escape => Key::Escape,
            K::Tab => Key::Tab,
            K::Backspace => Key::Backspace,
            K::ArrowLeft => Key::Left,
            K::ArrowRight => Key::Right,
            K::ArrowUp => Key::Up,
            K::ArrowDown => Key::Down,
            K::ShiftLeft => Key::LShift,
            K::ShiftRight => Key::RShift,
            K::ControlLeft => Key::LCtrl,
            K::ControlRight => Key::RCtrl,
            K::AltLeft => Key::LAlt,
            K::AltRight => Key::RAlt,
            _ => return None,
        })
    }
}

#[derive(Debug, Default)]
pub struct Input {
    held: HashSet<Key>,
    pressed: HashSet<Key>,
    released: HashSet<Key>,
    mouse_pos: Vec2,
    mouse_left: bool,
    mouse_left_prev: bool,
    mouse_right: bool,
    mouse_right_prev: bool,
    // Edges accumulated since the last `update_frame()`.
    edge_pressed: HashSet<Key>,
    edge_released: HashSet<Key>,
    // UI focus flags pushed in by the engine each frame from egui's
    // `wants_pointer_input()` / `wants_keyboard_input()`. Game-facing
    // `mouse_*_pressed` and `key_pressed` automatically respect these.
    ui_pointer: bool,
    ui_keyboard: bool,
}

impl Input {
    pub fn new() -> Self {
        Self::default()
    }

    // ─── Called by the engine in response to winit events ──────────────────

    pub(crate) fn handle_key(&mut self, key: Key, down: bool) {
        if down {
            if self.held.insert(key) {
                self.edge_pressed.insert(key);
            }
        } else if self.held.remove(&key) {
            self.edge_released.insert(key);
        }
    }

    pub(crate) fn handle_mouse_move(&mut self, x: f32, y: f32) {
        self.mouse_pos = Vec2::new(x, y);
    }

    pub(crate) fn handle_mouse_button(&mut self, button: winit::event::MouseButton, down: bool) {
        match button {
            winit::event::MouseButton::Left => self.mouse_left = down,
            winit::event::MouseButton::Right => self.mouse_right = down,
            _ => {}
        }
    }

    /// Called once per frame, before `update()`, to roll the edge sets forward.
    pub(crate) fn update_frame(&mut self) {
        self.pressed = std::mem::take(&mut self.edge_pressed);
        self.released = std::mem::take(&mut self.edge_released);
        self.mouse_left_prev = self.mouse_left;
        self.mouse_right_prev = self.mouse_right;
    }

    /// Push the current UI-focus state from the engine. Called each frame
    /// from `egui::Context::wants_pointer_input` / `wants_keyboard_input`.
    pub(crate) fn set_ui_focus(&mut self, wants_pointer: bool, wants_keyboard: bool) {
        self.ui_pointer = wants_pointer;
        self.ui_keyboard = wants_keyboard;
    }

    // ─── Game-facing query API ─────────────────────────────────────────────

    pub fn key_held(&self, key: Key) -> bool {
        self.held.contains(&key)
    }

    /// `true` only on the frame the key was pressed, AND a UI text field
    /// isn't capturing keyboard input. See [`Self::key_pressed_raw`] to
    /// bypass the UI filter (for global hotkeys like F1).
    pub fn key_pressed(&self, key: Key) -> bool {
        !self.ui_keyboard && self.pressed.contains(&key)
    }

    /// Same as [`Self::key_pressed`] but ignores UI keyboard focus.
    /// Use for hotkeys that should always work (toggle dev panel, etc.).
    pub fn key_pressed_raw(&self, key: Key) -> bool {
        self.pressed.contains(&key)
    }

    pub fn key_released(&self, key: Key) -> bool {
        self.released.contains(&key)
    }

    /// Returns `pos - neg`. Suppressed while a UI text field has focus.
    pub fn axis(&self, neg: Key, pos: Key) -> f32 {
        if self.ui_keyboard {
            return 0.0;
        }
        let n = if self.held.contains(&neg) { 1.0 } else { 0.0 };
        let p = if self.held.contains(&pos) { 1.0 } else { 0.0 };
        p - n
    }

    /// Mouse position in pixels. **Not** filtered by UI focus — it's just a
    /// coordinate, useful for HUDs even when the cursor is over a panel.
    pub fn mouse_position(&self) -> Vec2 {
        self.mouse_pos
    }

    pub fn mouse_left_held(&self) -> bool { self.mouse_left }

    /// `true` only on the press frame, AND not while the cursor is over a UI panel.
    pub fn mouse_left_pressed(&self) -> bool {
        !self.ui_pointer && self.mouse_left && !self.mouse_left_prev
    }

    pub fn mouse_right_held(&self) -> bool { self.mouse_right }

    /// `true` only on the press frame, AND not while the cursor is over a UI panel.
    pub fn mouse_right_pressed(&self) -> bool {
        !self.ui_pointer && self.mouse_right && !self.mouse_right_prev
    }

    /// Whether a UI element currently wants the pointer. Game code can use
    /// this to suppress its own mouse-driven world interaction.
    pub fn ui_wants_pointer(&self) -> bool { self.ui_pointer }

    /// Whether a UI text field currently has keyboard focus.
    pub fn ui_wants_keyboard(&self) -> bool { self.ui_keyboard }
}
