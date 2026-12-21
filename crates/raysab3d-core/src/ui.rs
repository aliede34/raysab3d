use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::font::{glyph_uv, WHITE_UV};
use crate::input::KeyCode;
use crate::math::{Mat4, Quat, Vec2, Vec3};
use crate::render::TextureId;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[inline]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }

    #[inline]
    pub fn intersect(&self, other: Rect) -> Rect {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiTheme {
    pub window_bg: [u8; 4],
    pub window_border: [u8; 4],
    pub title_bar_bg: [u8; 4],
    pub title_bar_focused_bg: [u8; 4],
    pub title_text: [u8; 4],
    pub panel_bg: [u8; 4],
    pub text: [u8; 4],
    pub button_bg: [u8; 4],
    pub button_hover: [u8; 4],
    pub button_active: [u8; 4],
    pub checkbox_bg: [u8; 4],
    pub checkbox_check: [u8; 4],
    pub slider_track: [u8; 4],
    pub slider_fill: [u8; 4],
    pub slider_knob: [u8; 4],
    pub separator: [u8; 4],
    pub input_bg: [u8; 4],
    pub input_border: [u8; 4],
    pub input_focused_border: [u8; 4],
    pub shadow_color: [u8; 4],
    pub close_btn_bg: [u8; 4],
    pub close_btn_hover: [u8; 4],
    pub minimize_btn_bg: [u8; 4],
    pub accent: [u8; 4],
    pub padding: f32,
    pub spacing: f32,
    pub font_scale: f32,
    pub corner_radius: f32,
}

impl Default for UiTheme {
    fn default() -> Self {
        Self {
            window_bg: [28, 32, 42, 238],
            window_border: [70, 82, 108, 255],
            title_bar_bg: [42, 48, 64, 255],
            title_bar_focused_bg: [58, 92, 150, 255],
            title_text: [240, 244, 255, 255],
            panel_bg: [36, 41, 54, 220],
            text: [224, 230, 240, 255],
            button_bg: [60, 70, 92, 255],
            button_hover: [80, 96, 128, 255],
            button_active: [45, 115, 200, 255],
            checkbox_bg: [48, 56, 74, 255],
            checkbox_check: [96, 185, 255, 255],
            slider_track: [44, 50, 66, 255],
            slider_fill: [72, 145, 230, 255],
            slider_knob: [220, 232, 250, 255],
            separator: [70, 80, 100, 200],
            input_bg: [20, 24, 33, 255],
            input_border: [68, 78, 100, 255],
            input_focused_border: [96, 175, 255, 255],
            shadow_color: [6, 8, 14, 90],
            close_btn_bg: [160, 60, 70, 255],
            close_btn_hover: [215, 72, 84, 255],
            minimize_btn_bg: [72, 82, 106, 255],
            accent: [86, 162, 255, 255],
            padding: 10.0,
            spacing: 6.0,
            font_scale: 1.5,
            corner_radius: 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad2D {
    pub rect: Rect,
    pub uv: [f32; 4],
    pub color: [u8; 4],
    pub texture: TextureId,
    pub layer: u16,
    pub clip_rect: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tri2D {
    pub p: [[f32; 2]; 3],
    pub z: [f32; 3],
    pub color: [u8; 4],
    pub layer: u16,
    pub clip_rect: Option<Rect>,
}

#[derive(Debug, Clone, Default)]
pub struct DrawList2D {
    pub quads: Vec<Quad2D>,
    pub tris: Vec<Tri2D>,
}

impl DrawList2D {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_solid(&mut self, rect: Rect, color: [u8; 4], layer: u16) {
        self.push_solid_clipped(rect, color, layer, None);
    }

    pub fn push_solid_clipped(
        &mut self,
        rect: Rect,
        color: [u8; 4],
        layer: u16,
        clip_rect: Option<Rect>,
    ) {
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        self.quads.push(Quad2D {
            rect,
            uv: [WHITE_UV[0], WHITE_UV[1], WHITE_UV[0], WHITE_UV[1]],
            color,
            texture: TextureId::FONT_ATLAS,
            layer,
            clip_rect,
        });
    }

    pub fn push_rounded_rect_clipped(
        &mut self,
        rect: Rect,
        color: [u8; 4],
        radius: f32,
        layer: u16,
        clip_rect: Option<Rect>,
    ) {
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        if r < 1.0 {
            self.push_solid_clipped(rect, color, layer, clip_rect);
            return;
        }
        let h_step = r * 0.5;
        let inset_outer = r * 0.6;
        let inset_inner = r * 0.25;

        // Top stepped strips
        self.push_solid_clipped(
            Rect::new(rect.x + inset_outer, rect.y, rect.w - inset_outer * 2.0, h_step),
            color,
            layer,
            clip_rect,
        );
        self.push_solid_clipped(
            Rect::new(rect.x + inset_inner, rect.y + h_step, rect.w - inset_inner * 2.0, r - h_step),
            color,
            layer,
            clip_rect,
        );
        // Center body
        self.push_solid_clipped(
            Rect::new(rect.x, rect.y + r, rect.w, (rect.h - r * 2.0).max(0.0)),
            color,
            layer,
            clip_rect,
        );
        // Bottom stepped strips
        self.push_solid_clipped(
            Rect::new(rect.x + inset_inner, rect.y + rect.h - r, rect.w - inset_inner * 2.0, r - h_step),
            color,
            layer,
            clip_rect,
        );
        self.push_solid_clipped(
            Rect::new(rect.x + inset_outer, rect.y + rect.h - h_step, rect.w - inset_outer * 2.0, h_step),
            color,
            layer,
            clip_rect,
        );
    }

    pub fn push_rounded_top_rect_clipped(
        &mut self,
        rect: Rect,
        color: [u8; 4],
        radius: f32,
        layer: u16,
        clip_rect: Option<Rect>,
    ) {
        let r = radius.min(rect.w * 0.5).min(rect.h).max(0.0);
        if r < 1.0 {
            self.push_solid_clipped(rect, color, layer, clip_rect);
            return;
        }
        let h_step = r * 0.5;
        let inset_outer = r * 0.6;
        let inset_inner = r * 0.25;
        self.push_solid_clipped(
            Rect::new(rect.x + inset_outer, rect.y, rect.w - inset_outer * 2.0, h_step),
            color,
            layer,
            clip_rect,
        );
        self.push_solid_clipped(
            Rect::new(rect.x + inset_inner, rect.y + h_step, rect.w - inset_inner * 2.0, r - h_step),
            color,
            layer,
            clip_rect,
        );
        self.push_solid_clipped(
            Rect::new(rect.x, rect.y + r, rect.w, (rect.h - r).max(0.0)),
            color,
            layer,
            clip_rect,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_rounded_border_clipped(
        &mut self,
        rect: Rect,
        color: [u8; 4],
        thickness: f32,
        radius: f32,
        layer: u16,
        clip_rect: Option<Rect>,
    ) {
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let t = thickness.max(1.0);
        if r < 1.0 {
            self.push_solid_clipped(Rect::new(rect.x, rect.y, rect.w, t), color, layer, clip_rect);
            self.push_solid_clipped(Rect::new(rect.x, rect.y + rect.h - t, rect.w, t), color, layer, clip_rect);
            self.push_solid_clipped(Rect::new(rect.x, rect.y, t, rect.h), color, layer, clip_rect);
            self.push_solid_clipped(Rect::new(rect.x + rect.w - t, rect.y, t, rect.h), color, layer, clip_rect);
            return;
        }
        // Straight edge segments shortened by corner radius
        self.push_solid_clipped(Rect::new(rect.x + r, rect.y, (rect.w - r * 2.0).max(0.0), t), color, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x + r, rect.y + rect.h - t, (rect.w - r * 2.0).max(0.0), t), color, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x, rect.y + r, t, (rect.h - r * 2.0).max(0.0)), color, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x + rect.w - t, rect.y + r, t, (rect.h - r * 2.0).max(0.0)), color, layer, clip_rect);

        // Stepped corner border quads
        let step = (r * 0.5).max(1.0);
        let corner_shade = [color[0], color[1], color[2], ((color[3] as u16 * 220) / 255) as u8];
        // Top-left
        self.push_solid_clipped(Rect::new(rect.x + step, rect.y, r - step + t * 0.5, t), corner_shade, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x, rect.y + step, t, r - step + t * 0.5), corner_shade, layer, clip_rect);
        // Top-right
        self.push_solid_clipped(Rect::new(rect.x + rect.w - r - t * 0.5, rect.y, r - step + t * 0.5, t), corner_shade, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x + rect.w - t, rect.y + step, t, r - step + t * 0.5), corner_shade, layer, clip_rect);
        // Bottom-left
        self.push_solid_clipped(Rect::new(rect.x + step, rect.y + rect.h - t, r - step + t * 0.5, t), corner_shade, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x, rect.y + rect.h - r - t * 0.5, t, r - step + t * 0.5), corner_shade, layer, clip_rect);
        // Bottom-right
        self.push_solid_clipped(Rect::new(rect.x + rect.w - r - t * 0.5, rect.y + rect.h - t, r - step + t * 0.5, t), corner_shade, layer, clip_rect);
        self.push_solid_clipped(Rect::new(rect.x + rect.w - t, rect.y + rect.h - r - t * 0.5, t, r - step + t * 0.5), corner_shade, layer, clip_rect);
    }

    pub fn push_text(&mut self, x: f32, y: f32, scale: f32, text: &str, color: [u8; 4], layer: u16) {
        self.push_text_clipped(x, y, scale, text, color, layer, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_text_clipped(
        &mut self,
        x: f32,
        y: f32,
        scale: f32,
        text: &str,
        color: [u8; 4],
        layer: u16,
        clip_rect: Option<Rect>,
    ) {
        let char_w = 8.0 * scale;
        let char_h = 8.0 * scale;
        let mut cx = x;
        for ch in text.chars() {
            if ch != ' ' {
                let uv = glyph_uv(ch);
                self.quads.push(Quad2D {
                    rect: Rect::new(cx, y, char_w, char_h),
                    uv,
                    color,
                    texture: TextureId::FONT_ATLAS,
                    layer,
                    clip_rect,
                });
            }
            cx += char_w;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub message: String,
    pub level: ToastLevel,
    pub remaining_sec: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ToastManager {
    toasts: Vec<Toast>,
}

impl ToastManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, msg: impl Into<String>, level: ToastLevel, duration_sec: f32) {
        self.toasts.push(Toast {
            message: msg.into(),
            level,
            remaining_sec: duration_sec.max(0.0),
        });
    }

    pub fn update(&mut self, dt: f32) {
        if dt > 0.0 {
            for t in &mut self.toasts {
                t.remaining_sec -= dt;
            }
        }
        self.toasts.retain(|t| t.remaining_sec > 0.0);
    }

    pub fn active(&self) -> &[Toast] {
        &self.toasts
    }
}

pub struct UiContext {
    pub size: Vec2,
    pub theme: UiTheme,
    pub draw_list: DrawList2D,
    pointer_pos: Option<Vec2>,
    pointer_down: bool,
    pointer_just_pressed: bool,
    scroll_delta: Vec2,
    typed_chars: Vec<char>,
    pressed_keys: Vec<KeyCode>,
    window_focused: bool,
    cursor: Vec2,
    origin_x: f32,
    max_width: f32,
    in_row: bool,
    row_max_height: f32,
    layer: u16,
    clip_stack: Vec<Rect>,
    last_widget_rect: Option<Rect>,
}

impl UiContext {
    pub fn new(
        size: Vec2,
        pointer_pos: Option<Vec2>,
        pointer_down: bool,
        pointer_just_pressed: bool,
        theme: UiTheme,
    ) -> Self {
        let pad = theme.padding;
        let max_width = (size.x - pad * 2.0).max(0.0);
        Self {
            size,
            theme,
            draw_list: DrawList2D::new(),
            pointer_pos,
            pointer_down,
            pointer_just_pressed,
            scroll_delta: Vec2::ZERO,
            typed_chars: Vec::new(),
            pressed_keys: Vec::new(),
            window_focused: true,
            cursor: Vec2::new(pad, pad),
            origin_x: pad,
            max_width,
            in_row: false,
            row_max_height: 0.0,
            layer: 1,
            clip_stack: Vec::new(),
            last_widget_rect: None,
        }
    }

    pub fn set_input_extras(
        &mut self,
        scroll_delta: Vec2,
        typed_chars: &[char],
        pressed_keys: &[KeyCode],
        window_focused: bool,
    ) {
        self.scroll_delta = scroll_delta;
        self.typed_chars.clear();
        self.typed_chars.extend_from_slice(typed_chars);
        self.pressed_keys.clear();
        self.pressed_keys.extend_from_slice(pressed_keys);
        self.window_focused = window_focused;
    }

    pub fn set_cursor_y(&mut self, y: f32) {
        self.cursor.y = y;
    }

    pub fn cursor_pos(&self) -> Vec2 {
        self.cursor
    }

    fn current_clip(&self) -> Option<Rect> {
        self.clip_stack.last().copied()
    }

    pub fn push_clip(&mut self, rect: Rect) {
        let clipped = match self.current_clip() {
            Some(prev) => prev.intersect(rect),
            None => rect,
        };
        self.clip_stack.push(clipped);
    }

    pub fn pop_clip(&mut self) {
        self.clip_stack.pop();
    }

    pub fn draw_window_chrome(&mut self, title: &str, focused: bool, decorated: bool) {
        self.draw_window_chrome_ex(title, focused, decorated, false, false);
    }

    pub fn draw_window_chrome_ex(
        &mut self,
        title: &str,
        focused: bool,
        decorated: bool,
        closable: bool,
        resizable: bool,
    ) {
        let bg = self.theme.window_bg;
        let border = if focused {
            self.theme.accent
        } else {
            self.theme.window_border
        };

        let r = self.theme.corner_radius;
        // Subtle drop shadow behind the window
        let sh = self.theme.shadow_color;
        self.draw_list.push_rounded_rect_clipped(
            Rect::new(4.0, 5.0, self.size.x, self.size.y),
            sh,
            r,
            0,
            None,
        );

        self.draw_list.push_rounded_rect_clipped(
            Rect::new(0.0, 0.0, self.size.x, self.size.y),
            bg,
            r,
            0,
            None,
        );
        // Subtle 1.5px rounded border with stepped corner shading
        self.draw_list.push_rounded_border_clipped(
            Rect::new(0.0, 0.0, self.size.x, self.size.y),
            border,
            1.5,
            r,
            1,
            None,
        );

        if decorated {
            let title_h = 28.0;
            let bar_color = if focused {
                self.theme.title_bar_focused_bg
            } else {
                self.theme.title_bar_bg
            };
            self.draw_list.push_rounded_top_rect_clipped(
                Rect::new(0.0, 0.0, self.size.x, title_h),
                bar_color,
                r,
                1,
                None,
            );
            self.draw_list.push_text(
                self.theme.padding,
                (title_h - 8.0 * self.theme.font_scale) * 0.5,
                self.theme.font_scale,
                title,
                self.theme.title_text,
                2,
            );

            if closable && self.size.x >= 70.0 {
                // Close button [X] at top-right: [size.x - 24, 4, 20, 20]
                let close_rect = Rect::new(self.size.x - 24.0, 4.0, 20.0, 20.0);
                let close_hover = self.is_hovered(close_rect);
                let close_col = if close_hover {
                    self.theme.close_btn_hover
                } else {
                    self.theme.close_btn_bg
                };
                self.draw_list.push_solid(close_rect, close_col, 2);
                self.draw_list.push_text(
                    close_rect.x + 5.0,
                    close_rect.y + 5.0,
                    1.2,
                    "X",
                    self.theme.title_text,
                    3,
                );

                // Minimize button [_] next to close: [size.x - 48, 4, 20, 20]
                let min_rect = Rect::new(self.size.x - 48.0, 4.0, 20.0, 20.0);
                let min_hover = self.is_hovered(min_rect);
                let min_col = if min_hover {
                    self.theme.button_hover
                } else {
                    self.theme.minimize_btn_bg
                };
                self.draw_list.push_solid(min_rect, min_col, 2);
                self.draw_list.push_text(
                    min_rect.x + 5.0,
                    min_rect.y + 5.0,
                    1.2,
                    "_",
                    self.theme.title_text,
                    3,
                );
            }

            self.cursor.y = title_h + self.theme.padding;
        }

        if resizable && self.size.x >= 20.0 && self.size.y >= 20.0 {
            let grip = Rect::new(self.size.x - 14.0, self.size.y - 14.0, 12.0, 12.0);
            let grip_col = if self.is_hovered(grip) {
                self.theme.accent
            } else {
                self.theme.window_border
            };
            self.draw_list.push_solid(
                Rect::new(self.size.x - 12.0, self.size.y - 4.0, 10.0, 2.0),
                grip_col,
                3,
            );
            self.draw_list.push_solid(
                Rect::new(self.size.x - 4.0, self.size.y - 12.0, 2.0, 10.0),
                grip_col,
                3,
            );
        }
    }

    fn alloc_rect(&mut self, w: f32, h: f32) -> Rect {
        let rect = Rect::new(self.cursor.x, self.cursor.y, w, h);
        if self.in_row {
            self.cursor.x += w + self.theme.spacing;
            if h > self.row_max_height {
                self.row_max_height = h;
            }
        } else {
            self.cursor.y += h + self.theme.spacing;
        }
        self.last_widget_rect = Some(rect);
        rect
    }

    fn is_hovered(&self, rect: Rect) -> bool {
        let in_clip = self
            .current_clip()
            .is_none_or(|c| self.pointer_pos.is_some_and(|p| c.contains(p)));
        in_clip && self.pointer_pos.is_some_and(|p| rect.contains(p))
    }

    pub fn begin_row(&mut self) {
        self.in_row = true;
        self.row_max_height = 0.0;
    }

    pub fn end_row(&mut self) {
        if self.in_row {
            self.in_row = false;
            self.cursor.x = self.origin_x;
            self.cursor.y += self.row_max_height + self.theme.spacing;
            self.row_max_height = 0.0;
        }
    }

    pub fn separator(&mut self) {
        let rect = self.alloc_rect(self.max_width, 2.0);
        self.draw_list
            .push_solid_clipped(rect, self.theme.separator, self.layer, self.current_clip());
    }

    pub fn label(&mut self, text: &str) {
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let w = if self.in_row {
            text.chars().count() as f32 * char_w
        } else {
            self.max_width
        };
        let rect = self.alloc_rect(w, char_h + 4.0);
        self.draw_list.push_text_clipped(
            rect.x,
            rect.y + 2.0,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
            self.current_clip(),
        );
    }

    pub fn button(&mut self, text: &str) -> bool {
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let text_w = text.chars().count() as f32 * char_w;
        let w = (text_w + 20.0).min(self.max_width.max(40.0));
        let h = char_h + 12.0;
        let rect = self.alloc_rect(w, h);

        let hovered = self.is_hovered(rect);
        let active = hovered && self.pointer_down;
        let clicked = hovered && self.pointer_just_pressed;

        let color = if active {
            self.theme.button_active
        } else if hovered {
            self.theme.button_hover
        } else {
            self.theme.button_bg
        };

        let clip = self.current_clip();
        let r = self.theme.corner_radius.min(h * 0.35);
        self.draw_list
            .push_rounded_rect_clipped(rect, color, r, self.layer, clip);
        let border_col = if active || hovered {
            self.theme.accent
        } else {
            self.theme.window_border
        };
        self.draw_list
            .push_rounded_border_clipped(rect, border_col, 1.0, r, self.layer, clip);
        self.draw_list.push_text_clipped(
            rect.x + (rect.w - text_w) * 0.5,
            rect.y + (rect.h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
            clip,
        );
        clicked
    }

    pub fn list_item(&mut self, text: &str, selected: bool) -> bool {
        let char_h = 8.0 * self.theme.font_scale;
        let h = char_h + 8.0;
        let rect = self.alloc_rect(self.max_width.max(40.0), h);
        let hovered = self.is_hovered(rect);
        let clicked = hovered && self.pointer_just_pressed;
        let bg = if selected {
            self.theme.button_active
        } else if hovered {
            self.theme.button_hover
        } else {
            [0, 0, 0, 0]
        };
        let clip = self.current_clip();
        if bg[3] > 0 {
            self.draw_list.push_solid_clipped(rect, bg, self.layer, clip);
        }
        self.draw_list.push_text_clipped(
            rect.x + 6.0,
            rect.y + (rect.h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
            clip,
        );
        clicked
    }

    pub fn checkbox(&mut self, text: &str, checked: &mut bool) -> bool {
        let char_h = 8.0 * self.theme.font_scale;
        let box_size = char_h + 4.0;
        let char_w = 8.0 * self.theme.font_scale;
        let total_w = (box_size + 8.0 + text.chars().count() as f32 * char_w).min(self.max_width);
        let rect = self.alloc_rect(total_w, box_size + 2.0);

        let hovered = self.is_hovered(rect);
        let toggled = hovered && self.pointer_just_pressed;
        if toggled {
            *checked = !*checked;
        }

        let box_rect = Rect::new(rect.x, rect.y + 1.0, box_size, box_size);
        let bg = if hovered {
            self.theme.button_hover
        } else {
            self.theme.checkbox_bg
        };
        let clip = self.current_clip();
        self.draw_list.push_solid_clipped(box_rect, bg, self.layer, clip);

        if *checked {
            let inner = Rect::new(
                box_rect.x + 3.0,
                box_rect.y + 3.0,
                (box_rect.w - 6.0).max(2.0),
                (box_rect.h - 6.0).max(2.0),
            );
            self.draw_list
                .push_solid_clipped(inner, self.theme.checkbox_check, self.layer + 1, clip);
        }

        self.draw_list.push_text_clipped(
            rect.x + box_size + 8.0,
            rect.y + (rect.h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
            clip,
        );
        toggled
    }

    pub fn slider(&mut self, text: &str, value: &mut f32, min: f32, max: f32) -> bool {
        let label_str = format!("{}: {:.2}", text, *value);
        self.label(&label_str);

        let track_w = self.max_width.max(40.0);
        let track_h = 18.0;
        let rect = self.alloc_rect(track_w, track_h);

        let hovered = self.is_hovered(rect);
        let mut changed = false;

        let span = max - min;
        if hovered && self.pointer_down && span > 1e-6 {
            if let Some(p) = self.pointer_pos {
                let t = ((p.x - rect.x) / rect.w).clamp(0.0, 1.0);
                let new_val = min + t * span;
                if (*value - new_val).abs() > 1e-6 {
                    *value = new_val;
                    changed = true;
                }
            }
        }

        let norm = if span > 1e-6 {
            ((*value - min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let clip = self.current_clip();
        let bar_rect = Rect::new(rect.x, rect.y + 6.0, rect.w, 6.0);
        self.draw_list
            .push_solid_clipped(bar_rect, self.theme.slider_track, self.layer, clip);

        let fill_rect = Rect::new(rect.x, rect.y + 6.0, rect.w * norm, 6.0);
        self.draw_list
            .push_solid_clipped(fill_rect, self.theme.slider_fill, self.layer + 1, clip);

        let knob_x = (rect.x + rect.w * norm - 4.0).clamp(rect.x, rect.x + rect.w - 8.0);
        let knob_rect = Rect::new(knob_x, rect.y + 2.0, 8.0, 14.0);
        self.draw_list
            .push_solid_clipped(knob_rect, self.theme.slider_knob, self.layer + 2, clip);

        changed
    }

    /// Single-line text input widget. Returns `true` when Enter is pressed while active.
    pub fn text_input(&mut self, placeholder: &str, text: &mut String, active: &mut bool) -> bool {
        let char_h = 8.0 * self.theme.font_scale;
        let h = char_h + 12.0;
        let w = self.max_width.max(60.0);
        let rect = self.alloc_rect(w, h);

        let hovered = self.is_hovered(rect);
        if self.pointer_just_pressed {
            *active = hovered;
        }
        if !self.window_focused {
            *active = false;
        }

        let mut submitted = false;
        if *active {
            for &ch in &self.typed_chars {
                if !ch.is_control() {
                    text.push(ch);
                }
            }
            for &key in &self.pressed_keys {
                match key {
                    KeyCode::Backspace => {
                        text.pop();
                    }
                    KeyCode::Space => {
                        if !self.typed_chars.contains(&' ') {
                            text.push(' ');
                        }
                    }
                    KeyCode::Enter => {
                        submitted = true;
                    }
                    _ => {}
                }
            }
        }

        let clip = self.current_clip();
        let border_col = if *active {
            self.theme.input_focused_border
        } else {
            self.theme.input_border
        };
        self.draw_list
            .push_solid_clipped(rect, border_col, self.layer, clip);
        let inner = Rect::new(rect.x + 1.5, rect.y + 1.5, (rect.w - 3.0).max(0.0), (rect.h - 3.0).max(0.0));
        self.draw_list
            .push_solid_clipped(inner, self.theme.input_bg, self.layer + 1, clip);

        self.push_clip(inner);
        let inner_clip = self.current_clip();
        let display = if text.is_empty() && !*active {
            placeholder
        } else {
            text.as_str()
        };
        let text_col = if text.is_empty() && !*active {
            [130, 140, 160, 200]
        } else {
            self.theme.text
        };
        let tx = inner.x + 6.0;
        let ty = inner.y + (inner.h - char_h) * 0.5;
        self.draw_list.push_text_clipped(
            tx,
            ty,
            self.theme.font_scale,
            display,
            text_col,
            self.layer + 2,
            inner_clip,
        );
        if *active {
            let caret_x = tx + text.chars().count() as f32 * (8.0 * self.theme.font_scale);
            self.draw_list.push_solid_clipped(
                Rect::new(caret_x, ty - 1.0, 2.0, char_h + 2.0),
                self.theme.accent,
                self.layer + 3,
                inner_clip,
            );
        }
        self.pop_clip();

        submitted
    }

    /// Scrollable container with vertical wheel scrolling and `clip_rect` clipping.
    pub fn scroll_area(&mut self, height: f32, scroll_y: &mut f32, f: impl FnOnce(&mut UiContext)) {
        let w = self.max_width.max(40.0);
        let h = height.max(20.0);
        let area_rect = self.alloc_rect(w, h);

        if self.is_hovered(area_rect) && self.scroll_delta.y.abs() > 0.0 {
            *scroll_y -= self.scroll_delta.y * 24.0;
        }
        if *scroll_y < 0.0 {
            *scroll_y = 0.0;
        }

        let clip = self.current_clip();
        self.draw_list
            .push_solid_clipped(area_rect, self.theme.input_bg, self.layer, clip);

        let prev_origin_x = self.origin_x;
        let prev_cursor = self.cursor;
        let prev_max_w = self.max_width;
        let prev_layer = self.layer;

        self.push_clip(area_rect);
        self.origin_x = area_rect.x + 4.0;
        self.cursor = Vec2::new(self.origin_x, area_rect.y + 4.0 - *scroll_y);
        self.max_width = (area_rect.w - 14.0).max(0.0);
        self.layer += 1;

        f(self);

        let content_h = (self.cursor.y + *scroll_y) - area_rect.y;
        let max_scroll = (content_h - area_rect.h + 4.0).max(0.0);
        if *scroll_y > max_scroll {
            *scroll_y = max_scroll;
        }

        self.pop_clip();

        // Scrollbar thumb
        if max_scroll > 0.0 {
            let track = Rect::new(area_rect.x + area_rect.w - 6.0, area_rect.y + 2.0, 4.0, area_rect.h - 4.0);
            let thumb_ratio = (area_rect.h / content_h).clamp(0.1, 1.0);
            let thumb_h = (track.h * thumb_ratio).max(12.0);
            let scroll_ratio = (*scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track.y + (track.h - thumb_h) * scroll_ratio;
            self.draw_list.push_solid_clipped(
                Rect::new(track.x, thumb_y, track.w, thumb_h),
                self.theme.accent,
                self.layer + 1,
                clip,
            );
        }

        self.origin_x = prev_origin_x;
        self.cursor = prev_cursor;
        self.max_width = prev_max_w;
        self.layer = prev_layer;
    }

    /// Embedded 3D viewport widget inside a UI panel.
    pub fn viewport_3d(
        &mut self,
        height: f32,
        yaw: f32,
        pitch: f32,
        bg: [u8; 4],
        f: impl FnOnce(&mut Viewport3D),
    ) {
        let w = self.max_width.max(40.0);
        let h = height.max(40.0);
        let rect = self.alloc_rect(w, h);
        let clip = self.current_clip();

        self.draw_list.push_solid_clipped(rect, bg, self.layer, clip);

        self.push_clip(rect);
        let vp_clip = self.current_clip();
        let mut vp = Viewport3D {
            rect,
            yaw,
            pitch,
            layer: self.layer + 1,
            clip_rect: vp_clip,
            tris: Vec::new(),
        };
        f(&mut vp);
        self.draw_list.tris.extend(vp.tris);
        self.pop_clip();
    }

    /// Horizontal tab bar widget. Returns `true` if the active tab index changed.
    pub fn tabs(&mut self, items: &[&str], active: &mut usize) -> bool {
        if items.is_empty() {
            return false;
        }
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let h = char_h + 12.0;
        let bar_rect = self.alloc_rect(self.max_width.max(40.0), h);
        let tab_w = bar_rect.w / items.len() as f32;
        let clip = self.current_clip();
        let r = self.theme.corner_radius.min(h * 0.35);
        let mut changed = false;

        for (i, &label) in items.iter().enumerate() {
            let tab_rect = Rect::new(
                bar_rect.x + i as f32 * tab_w,
                bar_rect.y,
                (tab_w - 2.0).max(8.0),
                bar_rect.h,
            );
            let hovered = self.is_hovered(tab_rect);
            if hovered && self.pointer_just_pressed && *active != i {
                *active = i;
                changed = true;
            }
            let is_active = *active == i;
            let bg = if is_active {
                self.theme.title_bar_focused_bg
            } else if hovered {
                self.theme.button_hover
            } else {
                self.theme.button_bg
            };
            self.draw_list
                .push_rounded_top_rect_clipped(tab_rect, bg, r, self.layer, clip);
            if is_active {
                self.draw_list.push_solid_clipped(
                    Rect::new(tab_rect.x, tab_rect.y + tab_rect.h - 2.0, tab_rect.w, 2.0),
                    self.theme.accent,
                    self.layer + 1,
                    clip,
                );
            }
            let text_w = label.chars().count() as f32 * char_w;
            let tx = (tab_rect.x + (tab_rect.w - text_w) * 0.5).max(tab_rect.x + 4.0);
            let ty = tab_rect.y + (tab_rect.h - char_h) * 0.5;
            self.push_clip(tab_rect);
            self.draw_list.push_text_clipped(
                tx,
                ty,
                self.theme.font_scale,
                label,
                self.theme.text,
                self.layer + 2,
                self.current_clip(),
            );
            self.pop_clip();
        }

        self.draw_list.push_solid_clipped(
            Rect::new(bar_rect.x, bar_rect.y + bar_rect.h - 1.0, bar_rect.w, 1.0),
            self.theme.separator,
            self.layer + 1,
            clip,
        );
        changed
    }

    /// Dropdown selector widget. Returns `true` if the selected index changed.
    pub fn dropdown(
        &mut self,
        label: &str,
        items: &[&str],
        selected: &mut usize,
        open: &mut bool,
    ) -> bool {
        if !label.is_empty() {
            self.label(label);
        }
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let h = char_h + 12.0;
        let w = self.max_width.max(60.0);
        let box_rect = self.alloc_rect(w, h);
        let box_hovered = self.is_hovered(box_rect);
        let clip = self.current_clip();
        let r = self.theme.corner_radius.min(h * 0.35);

        let bg = if box_hovered || *open {
            self.theme.button_hover
        } else {
            self.theme.input_bg
        };
        let border = if *open {
            self.theme.accent
        } else {
            self.theme.input_border
        };
        self.draw_list
            .push_rounded_rect_clipped(box_rect, bg, r, self.layer, clip);
        self.draw_list
            .push_rounded_border_clipped(box_rect, border, 1.0, r, self.layer + 1, clip);

        let current_text = items.get(*selected).copied().unwrap_or("");
        let ty = box_rect.y + (box_rect.h - char_h) * 0.5;
        self.draw_list.push_text_clipped(
            box_rect.x + 8.0,
            ty,
            self.theme.font_scale,
            current_text,
            self.theme.text,
            self.layer + 2,
            clip,
        );
        let arrow = if *open { "▼" } else { "▶" };
        self.draw_list.push_text_clipped(
            box_rect.x + box_rect.w - char_w - 8.0,
            ty,
            self.theme.font_scale,
            arrow,
            self.theme.accent,
            self.layer + 2,
            clip,
        );

        let mut changed = false;
        let mut list_hovered = false;

        if *open && !items.is_empty() {
            let item_h = char_h + 10.0;
            let list_rect = Rect::new(
                box_rect.x,
                box_rect.y + box_rect.h + 2.0,
                box_rect.w,
                item_h * items.len() as f32 + 4.0,
            );
            list_hovered = self.is_hovered(list_rect);

            let popup_layer = self.layer + 10;
            self.draw_list.push_rounded_rect_clipped(
                list_rect,
                self.theme.panel_bg,
                r,
                popup_layer,
                clip,
            );
            self.draw_list.push_rounded_border_clipped(
                list_rect,
                self.theme.accent,
                1.0,
                r,
                popup_layer + 1,
                clip,
            );

            for (i, &item) in items.iter().enumerate() {
                let item_rect = Rect::new(
                    list_rect.x + 2.0,
                    list_rect.y + 2.0 + i as f32 * item_h,
                    (list_rect.w - 4.0).max(1.0),
                    item_h,
                );
                let ihov = self.is_hovered(item_rect);
                if ihov && self.pointer_just_pressed {
                    if *selected != i {
                        *selected = i;
                        changed = true;
                    }
                    *open = false;
                }
                let item_bg = if *selected == i {
                    self.theme.button_active
                } else if ihov {
                    self.theme.button_hover
                } else {
                    [0, 0, 0, 0]
                };
                if item_bg[3] > 0 {
                    self.draw_list.push_solid_clipped(
                        item_rect,
                        item_bg,
                        popup_layer + 1,
                        clip,
                    );
                }
                self.draw_list.push_text_clipped(
                    item_rect.x + 6.0,
                    item_rect.y + (item_rect.h - char_h) * 0.5,
                    self.theme.font_scale,
                    item,
                    self.theme.text,
                    popup_layer + 2,
                    clip,
                );
            }
        }

        if box_hovered && self.pointer_just_pressed {
            *open = !*open;
        } else if self.pointer_just_pressed && *open && !box_hovered && !list_hovered {
            *open = false;
        }

        changed
    }

    /// Floating popup context menu at `pos` inside the window.
    pub fn context_menu(
        &mut self,
        pos: Vec2,
        open: &mut bool,
        f: impl FnOnce(&mut UiContext),
    ) {
        if !*open {
            return;
        }
        let menu_w = 180.0f32.min((self.size.x - 16.0).max(60.0));
        let menu_x = pos.x.clamp(4.0, (self.size.x - menu_w - 4.0).max(4.0));
        let menu_y = pos.y.clamp(4.0, (self.size.y - 40.0).max(4.0));

        let prev_origin_x = self.origin_x;
        let prev_cursor = self.cursor;
        let prev_max_w = self.max_width;
        let prev_in_row = self.in_row;
        let prev_row_max_h = self.row_max_height;
        let prev_layer = self.layer;

        let menu_layer = self.layer + 20;
        let shadow_idx = self.draw_list.quads.len();
        self.draw_list.push_solid_clipped(
            Rect::new(menu_x + 3.0, menu_y + 4.0, menu_w, 1.0),
            self.theme.shadow_color,
            menu_layer,
            None,
        );
        let bg_idx = self.draw_list.quads.len();
        self.draw_list.push_solid_clipped(
            Rect::new(menu_x, menu_y, menu_w, 1.0),
            self.theme.panel_bg,
            menu_layer,
            None,
        );
        let border_idx = self.draw_list.quads.len();
        self.draw_list.push_solid_clipped(
            Rect::new(menu_x, menu_y + 1.0, menu_w, 1.0),
            self.theme.accent,
            menu_layer + 1,
            None,
        );

        self.origin_x = menu_x + 6.0;
        self.cursor = Vec2::new(self.origin_x, menu_y + 6.0);
        self.max_width = (menu_w - 12.0).max(20.0);
        self.in_row = false;
        self.row_max_height = 0.0;
        self.layer = menu_layer + 1;

        f(self);

        let menu_h = (self.cursor.y + 4.0 - menu_y).max(24.0);
        if shadow_idx < self.draw_list.quads.len() {
            self.draw_list.quads[shadow_idx].rect.h = menu_h;
        }
        if bg_idx < self.draw_list.quads.len() {
            self.draw_list.quads[bg_idx].rect.h = menu_h;
        }
        if border_idx < self.draw_list.quads.len() {
            // Top accent line
            self.draw_list.quads[border_idx].rect = Rect::new(menu_x, menu_y, menu_w, 1.5);
        }

        let menu_rect = Rect::new(menu_x, menu_y, menu_w, menu_h);
        if self.pointer_just_pressed && !self.is_hovered(menu_rect) {
            *open = false;
        }

        self.origin_x = prev_origin_x;
        self.cursor = prev_cursor;
        self.max_width = prev_max_w;
        self.in_row = prev_in_row;
        self.row_max_height = prev_row_max_h;
        self.layer = prev_layer;
    }

    /// Live bar/line telemetry chart widget (e.g. CPU/RAM usage).
    pub fn sparkline(&mut self, label: &str, values: &[f32], min: f32, max: f32) {
        if !label.is_empty() {
            self.label(label);
        }
        let w = self.max_width.max(40.0);
        let h = 44.0;
        let rect = self.alloc_rect(w, h);
        let clip = self.current_clip();
        let r = self.theme.corner_radius.min(6.0);

        self.draw_list
            .push_rounded_rect_clipped(rect, self.theme.input_bg, r, self.layer, clip);
        self.draw_list.push_rounded_border_clipped(
            rect,
            self.theme.window_border,
            1.0,
            r,
            self.layer,
            clip,
        );

        if values.is_empty() {
            return;
        }

        let inner = Rect::new(
            rect.x + 3.0,
            rect.y + 3.0,
            (rect.w - 6.0).max(1.0),
            (rect.h - 6.0).max(1.0),
        );
        let step = inner.w / values.len() as f32;
        let bar_w = (step - 1.0).max(1.0);
        let span = max - min;

        for (i, &val) in values.iter().enumerate() {
            let norm = if span.abs() > 1e-6 {
                ((val - min) / span).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let bar_h = (norm * inner.h).max(1.0);
            let bx = inner.x + i as f32 * step;
            let by = inner.y + inner.h - bar_h;
            self.draw_list.push_solid_clipped(
                Rect::new(bx, by, bar_w, bar_h),
                self.theme.slider_fill,
                self.layer + 1,
                clip,
            );
            // Bright top cap for high-contrast line readability
            self.draw_list.push_solid_clipped(
                Rect::new(bx, by, bar_w, 2.0f32.min(bar_h)),
                self.theme.checkbox_check,
                self.layer + 2,
                clip,
            );
        }
    }

    pub fn panel(&mut self, title: &str, f: impl FnOnce(&mut UiContext)) {
        let start_y = self.cursor.y;
        let panel_x = self.origin_x;
        let panel_w = self.max_width;
        let pushed_bg = panel_w > 0.0;
        let bg_idx = self.draw_list.quads.len();
        self.draw_list.push_solid_clipped(
            Rect::new(panel_x, start_y, panel_w, 1.0),
            self.theme.panel_bg,
            self.layer,
            self.current_clip(),
        );

        let prev_origin_x = self.origin_x;
        let prev_max_w = self.max_width;
        let prev_layer = self.layer;

        self.origin_x += 6.0;
        self.cursor.x = self.origin_x;
        self.cursor.y += 6.0;
        self.max_width = (self.max_width - 12.0).max(0.0);
        self.layer += 1;

        if !title.is_empty() {
            self.label(title);
        }
        f(self);

        let end_y = self.cursor.y + 4.0;
        if pushed_bg && bg_idx < self.draw_list.quads.len() {
            self.draw_list.quads[bg_idx].rect.h = (end_y - start_y).max(0.0);
        }

        self.origin_x = prev_origin_x;
        self.cursor.x = prev_origin_x;
        self.cursor.y = end_y + self.theme.spacing;
        self.max_width = prev_max_w;
        self.layer = prev_layer;
    }

    /// Progress bar widget with clamped `0.0..=1.0` fill and optional centered label.
    pub fn progress_bar(&mut self, fraction: f32, label: &str) {
        let frac = fraction.clamp(0.0, 1.0);
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let h = char_h + 10.0;
        let w = self.max_width.max(40.0);
        let rect = self.alloc_rect(w, h);
        let clip = self.current_clip();
        let r = self.theme.corner_radius.min(h * 0.35);

        self.draw_list
            .push_rounded_rect_clipped(rect, self.theme.slider_track, r, self.layer, clip);

        if frac > 0.0 {
            let fill_rect = Rect::new(rect.x, rect.y, rect.w * frac, rect.h);
            self.push_clip(rect);
            self.draw_list.push_rounded_rect_clipped(
                fill_rect,
                self.theme.slider_fill,
                r,
                self.layer + 1,
                self.current_clip(),
            );
            self.pop_clip();
        }

        self.draw_list.push_rounded_border_clipped(
            rect,
            self.theme.window_border,
            1.0,
            r,
            self.layer + 1,
            clip,
        );

        if !label.is_empty() {
            let text_w = label.chars().count() as f32 * char_w;
            let tx = (rect.x + (rect.w - text_w) * 0.5).max(rect.x + 4.0);
            let ty = rect.y + (rect.h - char_h) * 0.5;
            self.push_clip(rect);
            self.draw_list.push_text_clipped(
                tx,
                ty,
                self.theme.font_scale,
                label,
                self.theme.text,
                self.layer + 2,
                self.current_clip(),
            );
            self.pop_clip();
        }
    }

    /// Shows a floating tooltip if the previously allocated widget region is hovered.
    pub fn tooltip(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let Some(prev_rect) = self.last_widget_rect else {
            return;
        };
        if !self.is_hovered(prev_rect) {
            return;
        }

        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let box_w = (text.chars().count() as f32 * char_w + 16.0).min((self.size.x - 8.0).max(40.0));
        let box_h = char_h + 10.0;
        let anchor = self
            .pointer_pos
            .unwrap_or(Vec2::new(prev_rect.x, prev_rect.y + prev_rect.h));
        let max_x = (self.size.x - box_w - 4.0).max(4.0);
        let max_y = (self.size.y - box_h - 4.0).max(4.0);
        let bx = (anchor.x + 12.0).clamp(4.0, max_x);
        let by = (anchor.y + 16.0).clamp(4.0, max_y);
        let tip_rect = Rect::new(bx, by, box_w, box_h);
        let r = self.theme.corner_radius.min(box_h * 0.35);
        let tip_layer = self.layer + 25;

        self.draw_list.push_rounded_rect_clipped(
            Rect::new(bx + 2.0, by + 3.0, box_w, box_h),
            self.theme.shadow_color,
            r,
            tip_layer,
            None,
        );
        self.draw_list.push_rounded_rect_clipped(
            tip_rect,
            self.theme.panel_bg,
            r,
            tip_layer,
            None,
        );
        self.draw_list.push_rounded_border_clipped(
            tip_rect,
            self.theme.accent,
            1.0,
            r,
            tip_layer + 1,
            None,
        );
        self.draw_list.push_text_clipped(
            bx + 8.0,
            by + (box_h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            tip_layer + 2,
            Some(tip_rect),
        );
    }

    /// Multi-line text editor with line numbers, clipped inside its rect.
    /// Returns `true` if `text` was modified during this frame.
    pub fn text_area(&mut self, height: f32, text: &mut String, active: &mut bool) -> bool {
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let line_h = char_h + 4.0;
        let w = self.max_width.max(80.0);
        let h = height.max(line_h + 12.0);
        let rect = self.alloc_rect(w, h);

        let hovered = self.is_hovered(rect);
        if self.pointer_just_pressed {
            *active = hovered;
        }
        if !self.window_focused {
            *active = false;
        }

        let mut changed = false;
        if *active {
            for &ch in &self.typed_chars {
                if !ch.is_control() {
                    text.push(ch);
                    changed = true;
                }
            }
            for &key in &self.pressed_keys {
                match key {
                    KeyCode::Backspace => {
                        if text.pop().is_some() {
                            changed = true;
                        }
                    }
                    KeyCode::Enter => {
                        text.push('\n');
                        changed = true;
                    }
                    KeyCode::Space if !self.typed_chars.contains(&' ') => {
                        text.push(' ');
                        changed = true;
                    }
                    _ => {}
                }
            }
        }

        let clip = self.current_clip();
        let border_col = if *active {
            self.theme.input_focused_border
        } else {
            self.theme.input_border
        };
        self.draw_list
            .push_solid_clipped(rect, border_col, self.layer, clip);
        let inner = Rect::new(
            rect.x + 1.5,
            rect.y + 1.5,
            (rect.w - 3.0).max(0.0),
            (rect.h - 3.0).max(0.0),
        );
        self.draw_list
            .push_solid_clipped(inner, self.theme.input_bg, self.layer + 1, clip);

        self.push_clip(inner);
        let inner_clip = self.current_clip();

        let line_count = text.split('\n').count().max(1);
        let digits = if line_count >= 100 {
            3
        } else if line_count >= 10 {
            2
        } else {
            1
        };
        let gutter_w = digits as f32 * char_w + 10.0;
        self.draw_list.push_solid_clipped(
            Rect::new(inner.x, inner.y, gutter_w, inner.h),
            [26, 30, 42, 255],
            self.layer + 1,
            inner_clip,
        );
        self.draw_list.push_solid_clipped(
            Rect::new(inner.x + gutter_w, inner.y, 1.0, inner.h),
            self.theme.separator,
            self.layer + 1,
            inner_clip,
        );

        let text_x = inner.x + gutter_w + 6.0;
        for (line_idx, line) in text.split('\n').enumerate() {
            let ly = inner.y + 4.0 + line_idx as f32 * line_h;
            let num_str = format!("{}", line_idx + 1);
            self.draw_list.push_text_clipped(
                inner.x + 4.0,
                ly,
                self.theme.font_scale,
                &num_str,
                [120, 132, 156, 255],
                self.layer + 2,
                inner_clip,
            );
            self.draw_list.push_text_clipped(
                text_x,
                ly,
                self.theme.font_scale,
                line,
                self.theme.text,
                self.layer + 2,
                inner_clip,
            );
            if *active && line_idx + 1 == line_count {
                let caret_x = text_x + line.chars().count() as f32 * char_w;
                self.draw_list.push_solid_clipped(
                    Rect::new(caret_x, ly - 1.0, 2.0, char_h + 2.0),
                    self.theme.accent,
                    self.layer + 3,
                    inner_clip,
                );
            }
        }

        self.pop_clip();
        changed
    }

    /// Renders active notification toasts as floating cards in the bottom-right corner.
    pub fn render_toasts(&mut self, toasts: &ToastManager) {
        let active = toasts.active();
        if active.is_empty() {
            return;
        }
        let char_w = 8.0 * self.theme.font_scale;
        let char_h = 8.0 * self.theme.font_scale;
        let toast_layer = self.layer + 30;
        let mut y = self.size.y - 12.0;

        for toast in active.iter().rev() {
            let text_w = toast.message.chars().count() as f32 * char_w;
            let box_w = (text_w + 26.0).clamp(120.0, (self.size.x - 16.0).max(120.0));
            let box_h = char_h + 14.0;
            let box_x = (self.size.x - box_w - 12.0).max(4.0);
            let box_y = (y - box_h).max(4.0);
            let toast_rect = Rect::new(box_x, box_y, box_w, box_h);
            let r = self.theme.corner_radius.min(box_h * 0.35);

            let accent = match toast.level {
                ToastLevel::Info => self.theme.accent,
                ToastLevel::Success => [72, 199, 116, 255],
                ToastLevel::Warn => [245, 166, 35, 255],
            };

            self.draw_list.push_rounded_rect_clipped(
                Rect::new(box_x + 2.0, box_y + 3.0, box_w, box_h),
                self.theme.shadow_color,
                r,
                toast_layer,
                None,
            );
            self.draw_list.push_rounded_rect_clipped(
                toast_rect,
                self.theme.panel_bg,
                r,
                toast_layer,
                None,
            );
            self.draw_list.push_rounded_border_clipped(
                toast_rect,
                accent,
                1.0,
                r,
                toast_layer + 1,
                None,
            );
            self.draw_list.push_solid_clipped(
                Rect::new(box_x + 2.0, box_y + 3.0, 4.0, (box_h - 6.0).max(2.0)),
                accent,
                toast_layer + 2,
                None,
            );
            self.draw_list.push_text_clipped(
                box_x + 12.0,
                box_y + (box_h - char_h) * 0.5,
                self.theme.font_scale,
                &toast.message,
                self.theme.text,
                toast_layer + 2,
                Some(toast_rect),
            );

            y = box_y - 6.0;
            if y < 8.0 {
                break;
            }
        }
    }
}

/// Helper for projecting 3D triangles inside `UiContext::viewport_3d`.
pub struct Viewport3D {
    rect: Rect,
    yaw: f32,
    pitch: f32,
    layer: u16,
    clip_rect: Option<Rect>,
    tris: Vec<Tri2D>,
}

impl Viewport3D {
    pub fn push_triangle(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, color: [u8; 4]) {
        let rot_y = Quat::from_axis_angle(Vec3::Y, self.yaw);
        let rot_x = Quat::from_axis_angle(Vec3::X, self.pitch);
        let rot = rot_y.mul_quat(rot_x);

        let proj = |p: Vec3| -> Option<([f32; 2], f32)> {
            let rp = rot.mul_vec3(p);
            let z = rp.z + 3.0;
            if z <= 0.1 {
                return None;
            }
            let scale = (self.rect.w.min(self.rect.h) * 0.65) / z;
            let sx = self.rect.x + self.rect.w * 0.5 + rp.x * scale;
            let sy = self.rect.y + self.rect.h * 0.5 - rp.y * scale;
            Some(([sx, sy], z))
        };

        if let (Some((a, za)), Some((b, zb)), Some((c, zc))) = (proj(p0), proj(p1), proj(p2)) {
            // Simple screen-space backface cull
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if cross <= 0.0 {
                return;
            }
            self.tris.push(Tri2D {
                p: [a, b, c],
                z: [za, zb, zc],
                color,
                layer: self.layer,
                clip_rect: self.clip_rect,
            });
        }
    }

    pub fn push_shaded_cube(&mut self, half: f32) {
        let v = [
            Vec3::new(-half, -half, half),
            Vec3::new(half, -half, half),
            Vec3::new(half, half, half),
            Vec3::new(-half, half, half),
            Vec3::new(-half, -half, -half),
            Vec3::new(half, -half, -half),
            Vec3::new(half, half, -half),
            Vec3::new(-half, half, -half),
        ];
        let faces: [([usize; 4], [u8; 4]); 6] = [
            ([0, 1, 2, 3], [86, 162, 255, 255]),  // Front
            ([5, 4, 7, 6], [64, 120, 210, 255]),  // Back
            ([4, 0, 3, 7], [110, 210, 175, 255]), // Left
            ([1, 5, 6, 2], [240, 165, 85, 255]),  // Right
            ([3, 2, 6, 7], [220, 232, 250, 255]), // Top
            ([4, 5, 1, 0], [50, 65, 95, 255]),    // Bottom
        ];
        for (idx, col) in faces {
            self.push_triangle(v[idx[0]], v[idx[1]], v[idx[2]], col);
            self.push_triangle(v[idx[0]], v[idx[2]], v[idx[3]], col);
        }
    }
}

#[allow(dead_code)]
fn _keep_mat4_import(_: Mat4) {}
