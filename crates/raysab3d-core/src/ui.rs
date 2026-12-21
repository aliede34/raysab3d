use alloc::format;
use alloc::vec::Vec;
use crate::font::{glyph_uv, WHITE_UV};
use crate::math::Vec2;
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
    pub padding: f32,
    pub spacing: f32,
    pub font_scale: f32,
}

impl Default for UiTheme {
    fn default() -> Self {
        Self {
            window_bg: [28, 32, 42, 235],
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
            padding: 10.0,
            spacing: 6.0,
            font_scale: 1.5,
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
}

#[derive(Debug, Clone, Default)]
pub struct DrawList2D {
    pub quads: Vec<Quad2D>,
}

impl DrawList2D {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_solid(&mut self, rect: Rect, color: [u8; 4], layer: u16) {
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        self.quads.push(Quad2D {
            rect,
            uv: [WHITE_UV[0], WHITE_UV[1], WHITE_UV[0], WHITE_UV[1]],
            color,
            texture: TextureId::FONT_ATLAS,
            layer,
        });
    }

    pub fn push_text(&mut self, x: f32, y: f32, scale: f32, text: &str, color: [u8; 4], layer: u16) {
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
                });
            }
            cx += char_w;
        }
    }
}

pub struct UiContext {
    pub size: Vec2,
    pub theme: UiTheme,
    pub draw_list: DrawList2D,
    pointer_pos: Option<Vec2>,
    pointer_down: bool,
    pointer_just_pressed: bool,
    cursor: Vec2,
    origin_x: f32,
    max_width: f32,
    in_row: bool,
    row_max_height: f32,
    layer: u16,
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
            cursor: Vec2::new(pad, pad),
            origin_x: pad,
            max_width,
            in_row: false,
            row_max_height: 0.0,
            layer: 1,
        }
    }

    pub fn set_cursor_y(&mut self, y: f32) {
        self.cursor.y = y;
    }

    pub fn draw_window_chrome(&mut self, title: &str, focused: bool, decorated: bool) {
        let bg = self.theme.window_bg;
        let border = self.theme.window_border;
        self.draw_list
            .push_solid(Rect::new(0.0, 0.0, self.size.x, self.size.y), bg, 0);
        // Subtle 1px border
        self.draw_list.push_solid(Rect::new(0.0, 0.0, self.size.x, 1.5), border, 1);
        self.draw_list
            .push_solid(Rect::new(0.0, self.size.y - 1.5, self.size.x, 1.5), border, 1);
        self.draw_list.push_solid(Rect::new(0.0, 0.0, 1.5, self.size.y), border, 1);
        self.draw_list
            .push_solid(Rect::new(self.size.x - 1.5, 0.0, 1.5, self.size.y), border, 1);

        if decorated {
            let title_h = 28.0;
            let bar_color = if focused {
                self.theme.title_bar_focused_bg
            } else {
                self.theme.title_bar_bg
            };
            self.draw_list
                .push_solid(Rect::new(0.0, 0.0, self.size.x, title_h), bar_color, 1);
            self.draw_list.push_text(
                self.theme.padding,
                (title_h - 8.0 * self.theme.font_scale) * 0.5,
                self.theme.font_scale,
                title,
                self.theme.title_text,
                2,
            );
            self.cursor.y = title_h + self.theme.padding;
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
        rect
    }

    fn is_hovered(&self, rect: Rect) -> bool {
        self.pointer_pos.map_or(false, |p| rect.contains(p))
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
        self.draw_list.push_solid(rect, self.theme.separator, self.layer);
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
        self.draw_list.push_text(
            rect.x,
            rect.y + 2.0,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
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

        self.draw_list.push_solid(rect, color, self.layer);
        self.draw_list.push_text(
            rect.x + (rect.w - text_w) * 0.5,
            rect.y + (rect.h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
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
        self.draw_list.push_solid(box_rect, bg, self.layer);

        if *checked {
            let inner = Rect::new(
                box_rect.x + 3.0,
                box_rect.y + 3.0,
                (box_rect.w - 6.0).max(2.0),
                (box_rect.h - 6.0).max(2.0),
            );
            self.draw_list
                .push_solid(inner, self.theme.checkbox_check, self.layer + 1);
        }

        self.draw_list.push_text(
            rect.x + box_size + 8.0,
            rect.y + (rect.h - char_h) * 0.5,
            self.theme.font_scale,
            text,
            self.theme.text,
            self.layer + 1,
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

        let bar_rect = Rect::new(rect.x, rect.y + 6.0, rect.w, 6.0);
        self.draw_list
            .push_solid(bar_rect, self.theme.slider_track, self.layer);

        let fill_rect = Rect::new(rect.x, rect.y + 6.0, rect.w * norm, 6.0);
        self.draw_list
            .push_solid(fill_rect, self.theme.slider_fill, self.layer + 1);

        let knob_x = (rect.x + rect.w * norm - 4.0).clamp(rect.x, rect.x + rect.w - 8.0);
        let knob_rect = Rect::new(knob_x, rect.y + 2.0, 8.0, 14.0);
        self.draw_list
            .push_solid(knob_rect, self.theme.slider_knob, self.layer + 2);

        changed
    }

    pub fn panel(&mut self, title: &str, f: impl FnOnce(&mut UiContext)) {
        let start_y = self.cursor.y;
        let panel_x = self.origin_x;
        let panel_w = self.max_width;
        let bg_idx = self.draw_list.quads.len();
        self.draw_list
            .push_solid(Rect::new(panel_x, start_y, panel_w, 1.0), self.theme.panel_bg, self.layer);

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
        self.draw_list.quads[bg_idx].rect.h = (end_y - start_y).max(0.0);

        self.origin_x = prev_origin_x;
        self.cursor.x = prev_origin_x;
        self.cursor.y = end_y + self.theme.spacing;
        self.max_width = prev_max_w;
        self.layer = prev_layer;
    }
}
