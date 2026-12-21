use raysab3d_core::input::{KeyCode, Modifiers};

pub const VK_BACK: u32 = 0x08;
pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_END: u32 = 0x23;
pub const VK_HOME: u32 = 0x24;
pub const VK_LEFT: u32 = 0x25;
pub const VK_UP: u32 = 0x26;
pub const VK_RIGHT: u32 = 0x27;
pub const VK_DOWN: u32 = 0x28;
pub const VK_DELETE: u32 = 0x2E;

pub fn translate_vk(vk: u32) -> KeyCode {
    match vk {
        VK_ESCAPE => KeyCode::Escape,
        VK_RETURN => KeyCode::Enter,
        VK_SPACE => KeyCode::Space,
        VK_BACK => KeyCode::Backspace,
        VK_DELETE => KeyCode::Delete,
        VK_HOME => KeyCode::Home,
        VK_END => KeyCode::End,
        VK_TAB => KeyCode::Tab,
        VK_LEFT => KeyCode::Left,
        VK_RIGHT => KeyCode::Right,
        VK_UP => KeyCode::Up,
        VK_DOWN => KeyCode::Down,
        0x30..=0x39 | 0x41..=0x5A => KeyCode::Char(vk as u8 as char),
        _ => KeyCode::Unknown,
    }
}

pub fn build_modifiers(shift: bool, ctrl: bool, alt: bool) -> Modifiers {
    Modifiers { shift, ctrl, alt }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_vk() {
        assert_eq!(translate_vk(VK_ESCAPE), KeyCode::Escape);
        assert_eq!(translate_vk(VK_RETURN), KeyCode::Enter);
        assert_eq!(translate_vk(VK_BACK), KeyCode::Backspace);
        assert_eq!(translate_vk(VK_DELETE), KeyCode::Delete);
        assert_eq!(translate_vk(VK_HOME), KeyCode::Home);
        assert_eq!(translate_vk(VK_END), KeyCode::End);
        assert_eq!(translate_vk(VK_LEFT), KeyCode::Left);
        assert_eq!(translate_vk(0x41), KeyCode::Char('A'));
        assert_eq!(translate_vk(0xFF), KeyCode::Unknown);
    }

    #[test]
    fn test_build_modifiers() {
        let m = build_modifiers(true, false, true);
        assert!(m.shift);
        assert!(!m.ctrl);
        assert!(m.alt);
    }
}
