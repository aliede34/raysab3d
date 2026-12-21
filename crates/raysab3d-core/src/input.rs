use alloc::vec::Vec;
use crate::math::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Escape,
    Enter,
    Space,
    Backspace,
    Delete,
    Home,
    End,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Char(char),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    PointerMove { x: f32, y: f32 },
    PointerButton { button: MouseButton, pressed: bool },
    Scroll { dx: f32, dy: f32 },
    Key { key: KeyCode, pressed: bool, modifiers: Modifiers },
    Char(char),
    Resize { width: u32, height: u32 },
}

#[derive(Debug, Clone, Default)]
pub struct InputState {
    pub pointer_pos: Vec2,
    pub pointer_delta: Vec2,
    pub left_down: bool,
    pub right_down: bool,
    pub middle_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub middle_pressed: bool,
    pub middle_released: bool,
    pub scroll_delta: Vec2,
    pub modifiers: Modifiers,
    pub typed_chars: Vec<char>,
    pub pressed_keys: Vec<KeyCode>,
    pub viewport: (u32, u32),
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets per-frame transient flags (deltas, just-pressed/released, typed_chars, pressed_keys).
    pub fn begin_frame(&mut self) {
        self.pointer_delta = Vec2::ZERO;
        self.left_pressed = false;
        self.left_released = false;
        self.right_pressed = false;
        self.right_released = false;
        self.middle_pressed = false;
        self.middle_released = false;
        self.scroll_delta = Vec2::ZERO;
        self.typed_chars.clear();
        self.pressed_keys.clear();
    }

    pub fn apply_event(&mut self, event: &InputEvent) {
        match *event {
            InputEvent::PointerMove { x, y } => {
                let new_pos = Vec2::new(x, y);
                self.pointer_delta = self.pointer_delta + (new_pos - self.pointer_pos);
                self.pointer_pos = new_pos;
            }
            InputEvent::PointerButton { button, pressed } => match button {
                MouseButton::Left => {
                    if pressed && !self.left_down {
                        self.left_pressed = true;
                    } else if !pressed && self.left_down {
                        self.left_released = true;
                    }
                    self.left_down = pressed;
                }
                MouseButton::Right => {
                    if pressed && !self.right_down {
                        self.right_pressed = true;
                    } else if !pressed && self.right_down {
                        self.right_released = true;
                    }
                    self.right_down = pressed;
                }
                MouseButton::Middle => {
                    if pressed && !self.middle_down {
                        self.middle_pressed = true;
                    } else if !pressed && self.middle_down {
                        self.middle_released = true;
                    }
                    self.middle_down = pressed;
                }
            },
            InputEvent::Scroll { dx, dy } => {
                self.scroll_delta = self.scroll_delta + Vec2::new(dx, dy);
            }
            InputEvent::Key { key, pressed, modifiers } => {
                self.modifiers = modifiers;
                if pressed {
                    self.pressed_keys.push(key);
                }
            }
            InputEvent::Char(ch) => {
                self.typed_chars.push(ch);
            }
            InputEvent::Resize { width, height } => {
                self.viewport = (width, height);
            }
        }
    }

    pub fn is_down(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_down,
            MouseButton::Right => self.right_down,
            MouseButton::Middle => self.middle_down,
        }
    }

    pub fn is_pressed(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_pressed,
            MouseButton::Right => self.right_pressed,
            MouseButton::Middle => self.middle_pressed,
        }
    }

    pub fn is_released(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left_released,
            MouseButton::Right => self.right_released,
            MouseButton::Middle => self.middle_released,
        }
    }
}
