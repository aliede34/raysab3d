#![no_std]

extern crate alloc;

use raysab3d_core::input::InputEvent;
use raysab3d_core::render::{DrawList3D, Renderer};
use raysab3d_core::scene::{Camera3D, Scene, WindowId};
use raysab3d_core::sw_raster::SoftwareRenderer;
use raysab3d_core::ui::UiContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 32-bit little-endian `0x00_RR_GG_BB` (bytes: `[B, G, R, X]`).
    Xrgb8888,
    /// 32-bit little-endian `0x00_BB_GG_RR` (bytes: `[R, G, B, X]`).
    Xbgr8888,
    /// 24-bit packed `[R, G, B]` (3 bytes per pixel).
    Rgb888,
}

enum TargetBuffer<'a> {
    U32(&'a mut [u32]),
    U8(&'a mut [u8]),
}

pub struct FramebufferTarget<'a> {
    pub width: u32,
    pub height: u32,
    pub stride_pixels: u32,
    pub format: PixelFormat,
    buffer: TargetBuffer<'a>,
}

impl<'a> FramebufferTarget<'a> {
    pub fn from_u32_slice(
        buf: &'a mut [u32],
        width: u32,
        height: u32,
        stride_pixels: u32,
        format: PixelFormat,
    ) -> Self {
        Self {
            width,
            height,
            stride_pixels,
            format,
            buffer: TargetBuffer::U32(buf),
        }
    }

    pub fn from_u8_slice(
        buf: &'a mut [u8],
        width: u32,
        height: u32,
        stride_pixels: u32,
        format: PixelFormat,
    ) -> Self {
        Self {
            width,
            height,
            stride_pixels,
            format,
            buffer: TargetBuffer::U8(buf),
        }
    }

    /// Creates a target from a raw linear framebuffer pointer (e.g. UEFI GOP or Limine).
    ///
    /// # Safety
    /// `ptr` must point to at least `stride_pixels * height` valid `u32` pixels for the lifetime `'a`.
    pub unsafe fn from_raw_u32_ptr(
        ptr: *mut u32,
        width: u32,
        height: u32,
        stride_pixels: u32,
        format: PixelFormat,
    ) -> Self {
        let len = (stride_pixels as usize).saturating_mul(height as usize);
        let slice = core::slice::from_raw_parts_mut(ptr, len);
        Self::from_u32_slice(slice, width, height, stride_pixels, format)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

pub struct FramebufferBackend {
    renderer: SoftwareRenderer,
}

impl Default for FramebufferBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl FramebufferBackend {
    pub fn new() -> Self {
        Self {
            renderer: SoftwareRenderer::new(),
        }
    }

    pub fn renderer(&self) -> &SoftwareRenderer {
        &self.renderer
    }

    pub fn renderer_mut(&mut self) -> &mut SoftwareRenderer {
        &mut self.renderer
    }

    pub fn render_to_target(
        &mut self,
        target: &mut FramebufferTarget<'_>,
        clear_color: [u8; 4],
        draw_list: &DrawList3D,
    ) {
        self.renderer
            .render((target.width, target.height), clear_color, draw_list);
        self.blit(target);
    }

    pub fn blit(&self, target: &mut FramebufferTarget<'_>) {
        self.blit_rect(
            target,
            DirtyRect {
                x: 0,
                y: 0,
                w: target.width,
                h: target.height,
            },
        );
    }

    pub fn present_dirty(&mut self, target: &mut FramebufferTarget<'_>, dirty: DirtyRect) {
        self.blit_rect(target, dirty);
    }

    fn blit_rect(&self, target: &mut FramebufferTarget<'_>, dirty: DirtyRect) {
        let src_w = self.renderer.width();
        let src_h = self.renderer.height();
        let max_w = target.width.min(src_w);
        let max_h = target.height.min(src_h);
        if max_w == 0
            || max_h == 0
            || target.stride_pixels < target.width
            || dirty.x >= max_w
            || dirty.y >= max_h
            || dirty.w == 0
            || dirty.h == 0
        {
            return;
        }
        let x0 = dirty.x as usize;
        let y0 = dirty.y as usize;
        let x1 = dirty.x.saturating_add(dirty.w).min(max_w) as usize;
        let y1 = dirty.y.saturating_add(dirty.h).min(max_h) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        let stride = target.stride_pixels as usize;
        let src = self.renderer.color_buffer();

        match &mut target.buffer {
            TargetBuffer::U32(dst) => {
                for y in y0..y1 {
                    let src_row = y * src_w as usize;
                    let dst_row = y * stride;
                    if dst_row + x1 > dst.len() || src_row + x1 > src.len() {
                        break;
                    }
                    match target.format {
                        PixelFormat::Xrgb8888 | PixelFormat::Rgb888 => {
                            for x in x0..x1 {
                                let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                                dst[dst_row + x] =
                                    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                            }
                        }
                        PixelFormat::Xbgr8888 => {
                            for x in x0..x1 {
                                let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                                dst[dst_row + x] =
                                    ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
                            }
                        }
                    }
                }
            }
            TargetBuffer::U8(dst) => {
                let bpp = match target.format {
                    PixelFormat::Rgb888 => 3usize,
                    PixelFormat::Xrgb8888 | PixelFormat::Xbgr8888 => 4usize,
                };
                for y in y0..y1 {
                    let src_row = y * src_w as usize;
                    let dst_row = y * stride * bpp;
                    if dst_row + x1 * bpp > dst.len() || src_row + x1 > src.len() {
                        break;
                    }
                    for x in x0..x1 {
                        let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                        let off = dst_row + x * bpp;
                        match target.format {
                            PixelFormat::Xrgb8888 => {
                                dst[off] = b;
                                dst[off + 1] = g;
                                dst[off + 2] = r;
                                dst[off + 3] = 0;
                            }
                            PixelFormat::Xbgr8888 => {
                                dst[off] = r;
                                dst[off + 1] = g;
                                dst[off + 2] = b;
                                dst[off + 3] = 0;
                            }
                            PixelFormat::Rgb888 => {
                                dst[off] = r;
                                dst[off + 1] = g;
                                dst[off + 2] = b;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// 10x14 arrow cursor bitmap: 0 = transparent, 1 = 1px dark outline, 2 = fill color.
const CURSOR_W: usize = 10;
const CURSOR_H: usize = 14;
#[rustfmt::skip]
const CURSOR_BITMAP: [[u8; CURSOR_W]; CURSOR_H] = [
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 1, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 1, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 1, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 1, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 1, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 2, 1, 0, 0],
    [1, 2, 2, 2, 2, 2, 2, 2, 1, 0],
    [1, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [1, 2, 2, 2, 2, 2, 1, 1, 1, 1],
    [1, 2, 2, 1, 2, 2, 1, 0, 0, 0],
    [1, 2, 1, 0, 1, 2, 2, 1, 0, 0],
    [1, 1, 0, 0, 0, 1, 1, 0, 0, 0],
];

/// Draws a crisp 10x14 arrow cursor with a 1px dark outline directly onto the linear framebuffer,
/// respecting `stride_pixels`, `PixelFormat`, and screen bounds.
pub fn draw_software_cursor(target: &mut FramebufferTarget<'_>, x: i32, y: i32, color: [u8; 4]) {
    if target.width == 0 || target.height == 0 || target.stride_pixels < target.width {
        return;
    }
    let w = target.width as i32;
    let h = target.height as i32;
    let stride = target.stride_pixels as usize;
    let format = target.format;

    for (row_idx, row) in CURSOR_BITMAP.iter().enumerate() {
        let py = y + row_idx as i32;
        if py < 0 || py >= h {
            continue;
        }
        let uy = py as usize;
        for (col_idx, &cell) in row.iter().enumerate() {
            if cell == 0 {
                continue;
            }
            let px = x + col_idx as i32;
            if px < 0 || px >= w {
                continue;
            }
            let ux = px as usize;
            let [r, g, b, a] = if cell == 1 { [0, 0, 0, 255] } else { color };
            if a == 0 {
                continue;
            }
            write_target_pixel(&mut target.buffer, format, stride, ux, uy, [r, g, b, a]);
        }
    }
}

#[inline]
fn blend_channel(dst: u8, src: u8, alpha: u8) -> u8 {
    let a = alpha as u16;
    let inv = 255 - a;
    ((src as u16 * a + dst as u16 * inv + 127) / 255) as u8
}

#[inline]
fn write_target_pixel(
    buffer: &mut TargetBuffer<'_>,
    format: PixelFormat,
    stride: usize,
    x: usize,
    y: usize,
    rgba: [u8; 4],
) {
    let [sr, sg, sb, sa] = rgba;
    match buffer {
        TargetBuffer::U32(dst) => {
            let idx = y * stride + x;
            if idx >= dst.len() {
                return;
            }
            let (r, g, b) = if sa == 255 {
                (sr, sg, sb)
            } else {
                let prev = dst[idx];
                let (dr, dg, db) = match format {
                    PixelFormat::Xrgb8888 | PixelFormat::Rgb888 => (
                        ((prev >> 16) & 0xFF) as u8,
                        ((prev >> 8) & 0xFF) as u8,
                        (prev & 0xFF) as u8,
                    ),
                    PixelFormat::Xbgr8888 => (
                        (prev & 0xFF) as u8,
                        ((prev >> 8) & 0xFF) as u8,
                        ((prev >> 16) & 0xFF) as u8,
                    ),
                };
                (
                    blend_channel(dr, sr, sa),
                    blend_channel(dg, sg, sa),
                    blend_channel(db, sb, sa),
                )
            };
            dst[idx] = match format {
                PixelFormat::Xrgb8888 | PixelFormat::Rgb888 => {
                    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
                }
                PixelFormat::Xbgr8888 => ((b as u32) << 16) | ((g as u32) << 8) | (r as u32),
            };
        }
        TargetBuffer::U8(dst) => {
            let bpp = match format {
                PixelFormat::Rgb888 => 3usize,
                PixelFormat::Xrgb8888 | PixelFormat::Xbgr8888 => 4usize,
            };
            let off = (y * stride + x) * bpp;
            if off + bpp > dst.len() {
                return;
            }
            match format {
                PixelFormat::Xrgb8888 => {
                    let (r, g, b) = if sa == 255 {
                        (sr, sg, sb)
                    } else {
                        (
                            blend_channel(dst[off + 2], sr, sa),
                            blend_channel(dst[off + 1], sg, sa),
                            blend_channel(dst[off], sb, sa),
                        )
                    };
                    dst[off] = b;
                    dst[off + 1] = g;
                    dst[off + 2] = r;
                    dst[off + 3] = 0;
                }
                PixelFormat::Xbgr8888 => {
                    let (r, g, b) = if sa == 255 {
                        (sr, sg, sb)
                    } else {
                        (
                            blend_channel(dst[off], sr, sa),
                            blend_channel(dst[off + 1], sg, sa),
                            blend_channel(dst[off + 2], sb, sa),
                        )
                    };
                    dst[off] = r;
                    dst[off + 1] = g;
                    dst[off + 2] = b;
                    dst[off + 3] = 0;
                }
                PixelFormat::Rgb888 => {
                    let (r, g, b) = if sa == 255 {
                        (sr, sg, sb)
                    } else {
                        (
                            blend_channel(dst[off], sr, sa),
                            blend_channel(dst[off + 1], sg, sa),
                            blend_channel(dst[off + 2], sb, sa),
                        )
                    };
                    dst[off] = r;
                    dst[off + 1] = g;
                    dst[off + 2] = b;
                }
            }
        }
    }
}

pub struct FrameContext {
    pub scene: Scene,
    pub backend: FramebufferBackend,
    pub draw_list: DrawList3D,
}

impl FrameContext {
    pub fn new(camera: Camera3D) -> Self {
        Self {
            scene: Scene::new(camera),
            backend: FramebufferBackend::new(),
            draw_list: DrawList3D::new(),
        }
    }

    pub fn push_event(&mut self, event: &InputEvent, viewport: (u32, u32)) {
        self.scene.handle_event(event, viewport);
    }

    pub fn present<F>(
        &mut self,
        target: &mut FramebufferTarget<'_>,
        clear_color: [u8; 4],
        ui_fn: F,
    ) where
        F: FnMut(WindowId, &mut UiContext),
    {
        let viewport = (target.width, target.height);
        self.draw_list.clear();
        self.scene.render_windows(viewport, &mut self.draw_list, ui_fn);
        self.backend
            .render_to_target(target, clear_color, &self.draw_list);
        self.scene.input.begin_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raysab3d_core::math::{Vec2, Vec3};
    use raysab3d_core::scene::{Transform3D, Window3D};

    #[test]
    fn stride_greater_than_width_and_formats() {
        let width = 4u32;
        let height = 3u32;
        let stride = 6u32; // 2 padding pixels per row
        let sentinel = 0xDEAD_BEEFu32;

        // Xrgb8888
        let mut buf_xrgb = [sentinel; (6 * 3) as usize];
        let mut target = FramebufferTarget::from_u32_slice(
            &mut buf_xrgb,
            width,
            height,
            stride,
            PixelFormat::Xrgb8888,
        );
        let mut backend = FramebufferBackend::new();
        let empty = DrawList3D::new();
        backend.render_to_target(&mut target, [0x11, 0x22, 0x33, 0xFF], &empty);

        for y in 0..height as usize {
            for x in 0..width as usize {
                assert_eq!(buf_xrgb[y * stride as usize + x], 0x0011_2233);
            }
            // Padding pixels must remain untouched
            for x in width as usize..stride as usize {
                assert_eq!(buf_xrgb[y * stride as usize + x], sentinel);
            }
        }

        // Xbgr8888
        let mut buf_xbgr = [sentinel; (6 * 3) as usize];
        let mut target_bgr = FramebufferTarget::from_u32_slice(
            &mut buf_xbgr,
            width,
            height,
            stride,
            PixelFormat::Xbgr8888,
        );
        backend.render_to_target(&mut target_bgr, [0x11, 0x22, 0x33, 0xFF], &empty);
        assert_eq!(buf_xbgr[0], 0x0033_2211);
        assert_eq!(buf_xbgr[4], sentinel);

        // Rgb888 (24bpp) with stride > width
        let mut buf_rgb = [0xAAu8; (6 * 3 * 3) as usize];
        let mut target_rgb = FramebufferTarget::from_u8_slice(
            &mut buf_rgb,
            width,
            height,
            stride,
            PixelFormat::Rgb888,
        );
        backend.render_to_target(&mut target_rgb, [0x11, 0x22, 0x33, 0xFF], &empty);
        assert_eq!(&buf_rgb[0..3], &[0x11, 0x22, 0x33]);
        // Padding pixel at x=4 must remain 0xAA
        assert_eq!(&buf_rgb[4 * 3..4 * 3 + 3], &[0xAA, 0xAA, 0xAA]);
    }

    #[test]
    fn invalid_stride_and_zero_viewport_are_safe() {
        let mut buf = [0u32; 16];
        let mut target_bad_stride =
            FramebufferTarget::from_u32_slice(&mut buf, 4, 4, 2, PixelFormat::Xrgb8888);
        let mut backend = FramebufferBackend::new();
        backend.render_to_target(&mut target_bad_stride, [255, 0, 0, 255], &DrawList3D::new());
        assert_eq!(buf, [0u32; 16]);

        let mut empty_buf = [];
        let mut target_zero =
            FramebufferTarget::from_u32_slice(&mut empty_buf, 0, 0, 0, PixelFormat::Xrgb8888);
        backend.render_to_target(&mut target_zero, [255, 0, 0, 255], &DrawList3D::new());
    }

    #[test]
    fn frame_context_renders_window() {
        let mut ctx = FrameContext::new(Camera3D::default());
        ctx.scene.add_window(Window3D::new(
            "BareMetal",
            Transform3D::from_position(Vec3::ZERO),
            Vec2::new(200.0, 120.0),
        ));
        let mut buf = [0u32; 64 * 64];
        let mut target =
            FramebufferTarget::from_u32_slice(&mut buf, 64, 64, 64, PixelFormat::Xrgb8888);
        ctx.present(&mut target, [0, 0, 0, 255], |_id, ui| {
            ui.label("Hi");
            let _ = ui.button("OK");
        });
        // Center pixel should be non-black because the window was rendered there
        assert_ne!(buf[32 * 64 + 32], 0);
    }

    #[test]
    fn present_dirty_blits_only_dirty_region_and_respects_stride() {
        let width = 6u32;
        let height = 5u32;
        let stride = 8u32;
        let sentinel = 0xDEAD_BEEFu32;

        let mut backend = FramebufferBackend::new();
        backend
            .renderer_mut()
            .render((width, height), [0x12, 0x34, 0x56, 0xFF], &DrawList3D::new());

        let mut buf = [sentinel; (8 * 5) as usize];
        let mut target = FramebufferTarget::from_u32_slice(
            &mut buf,
            width,
            height,
            stride,
            PixelFormat::Xrgb8888,
        );

        let dirty = DirtyRect {
            x: 2,
            y: 1,
            w: 3,
            h: 2,
        };
        backend.present_dirty(&mut target, dirty);

        for y in 0..height as usize {
            for x in 0..stride as usize {
                let in_dirty = (1..3).contains(&y) && (2..5).contains(&x);
                if in_dirty {
                    assert_eq!(buf[y * stride as usize + x], 0x0012_3456);
                } else {
                    assert_eq!(buf[y * stride as usize + x], sentinel);
                }
            }
        }

        // Also verify Rgb888 (U8) dirty blit
        let mut buf_rgb = [0x99u8; (8 * 5 * 3) as usize];
        let mut target_rgb = FramebufferTarget::from_u8_slice(
            &mut buf_rgb,
            width,
            height,
            stride,
            PixelFormat::Rgb888,
        );
        backend.present_dirty(&mut target_rgb, dirty);
        for y in 0..height as usize {
            for x in 0..stride as usize {
                let off = (y * stride as usize + x) * 3;
                let in_dirty = (1..3).contains(&y) && (2..5).contains(&x);
                if in_dirty {
                    assert_eq!(&buf_rgb[off..off + 3], &[0x12, 0x34, 0x56]);
                } else {
                    assert_eq!(&buf_rgb[off..off + 3], &[0x99, 0x99, 0x99]);
                }
            }
        }
    }

    #[test]
    fn present_dirty_clamps_out_of_bounds_rects() {
        let width = 4u32;
        let height = 4u32;
        let stride = 5u32;
        let sentinel = 0xCAFE_BABEu32;

        let mut backend = FramebufferBackend::new();
        backend
            .renderer_mut()
            .render((width, height), [0xAA, 0xBB, 0xCC, 0xFF], &DrawList3D::new());

        let mut buf = [sentinel; (5 * 4) as usize];
        // Completely outside or zero-sized dirty rects must do nothing
        for noop in [
            DirtyRect {
                x: 4,
                y: 0,
                w: 2,
                h: 2,
            },
            DirtyRect {
                x: 0,
                y: 4,
                w: 2,
                h: 2,
            },
            DirtyRect {
                x: 1,
                y: 1,
                w: 0,
                h: 2,
            },
            DirtyRect {
                x: 1,
                y: 1,
                w: 2,
                h: 0,
            },
            DirtyRect {
                x: u32::MAX,
                y: u32::MAX,
                w: 10,
                h: 10,
            },
        ] {
            let mut target = FramebufferTarget::from_u32_slice(
                &mut buf,
                width,
                height,
                stride,
                PixelFormat::Xbgr8888,
            );
            backend.present_dirty(&mut target, noop);
            assert!(buf.iter().all(|&p| p == sentinel));
        }

        // Partially out-of-bounds (with saturating overflow check) clamps to [2..4, 2..4)
        let mut target = FramebufferTarget::from_u32_slice(
            &mut buf,
            width,
            height,
            stride,
            PixelFormat::Xbgr8888,
        );
        backend.present_dirty(
            &mut target,
            DirtyRect {
                x: 2,
                y: 2,
                w: u32::MAX,
                h: 100,
            },
        );
        for y in 0..height as usize {
            for x in 0..stride as usize {
                if y >= 2 && x >= 2 && x < width as usize {
                    assert_eq!(buf[y * stride as usize + x], 0x00CC_BBAA);
                } else {
                    assert_eq!(buf[y * stride as usize + x], sentinel);
                }
            }
        }
    }

    #[test]
    fn draw_software_cursor_renders_outline_fill_and_formats() {
        let width = 16u32;
        let height = 18u32;
        let stride = 20u32;
        let bg = 0x0040_5060u32;

        // Xrgb8888
        let mut buf = [bg; (20 * 18) as usize];
        let mut target = FramebufferTarget::from_u32_slice(
            &mut buf,
            width,
            height,
            stride,
            PixelFormat::Xrgb8888,
        );
        draw_software_cursor(&mut target, 2, 3, [0xFF, 0xEE, 0xDD, 0xFF]);

        // Tip at (2, 3) is dark outline (0x0000_0000)
        assert_eq!(buf[3 * stride as usize + 2], 0x0000_0000);
        // Interior pixel at cursor local (1, 2) -> screen (3, 5) is fill color
        assert_eq!(buf[5 * stride as usize + 3], 0x00FF_EEDD);
        // Transparent pixel at cursor local (2, 0) -> screen (4, 3) remains background
        assert_eq!(buf[3 * stride as usize + 4], bg);
        // Stride padding remains untouched
        assert_eq!(buf[3 * stride as usize + 18], bg);

        // Rgb888 (24bpp) with Xbgr-like color check
        let mut buf_rgb = [0x55u8; (20 * 18 * 3) as usize];
        let mut target_rgb = FramebufferTarget::from_u8_slice(
            &mut buf_rgb,
            width,
            height,
            stride,
            PixelFormat::Rgb888,
        );
        draw_software_cursor(&mut target_rgb, 1, 1, [0x10, 0x20, 0x30, 0xFF]);
        let tip_off = (stride as usize + 1) * 3;
        assert_eq!(&buf_rgb[tip_off..tip_off + 3], &[0, 0, 0]);
        let fill_off = (3 * stride as usize + 2) * 3;
        assert_eq!(&buf_rgb[fill_off..fill_off + 3], &[0x10, 0x20, 0x30]);
        // Untouched transparent neighbor
        let bg_off = (stride as usize + 3) * 3;
        assert_eq!(&buf_rgb[bg_off..bg_off + 3], &[0x55, 0x55, 0x55]);
    }

    #[test]
    fn draw_software_cursor_clips_at_screen_edges() {
        let width = 12u32;
        let height = 12u32;
        let stride = 14u32;
        let bg = 0x0077_8899u32;

        // Top-left negative offset: cursor at (-1, -2)
        // Local (1, 2) -> screen (0, 0), which is fill color!
        // Local (2, 2) -> screen (1, 0), which is outline!
        let mut buf = [bg; (14 * 12) as usize];
        let mut target = FramebufferTarget::from_u32_slice(
            &mut buf,
            width,
            height,
            stride,
            PixelFormat::Xbgr8888,
        );
        draw_software_cursor(&mut target, -1, -2, [0x11, 0x22, 0x33, 0xFF]);
        assert_eq!(buf[0], 0x0033_2211); // fill at (0, 0) in Xbgr8888
        assert_eq!(buf[1], 0x0000_0000); // outline at (1, 0)
        // Stride padding untouched
        assert_eq!(buf[12], bg);
        assert_eq!(buf[13], bg);

        // Bottom-right clipping: cursor at (width - 2, height - 2)
        let mut buf_br = [bg; (14 * 12) as usize];
        let mut target_br = FramebufferTarget::from_u32_slice(
            &mut buf_br,
            width,
            height,
            stride,
            PixelFormat::Xrgb8888,
        );
        draw_software_cursor(&mut target_br, 10, 10, [0xAA, 0xBB, 0xCC, 0xFF]);
        // (10, 10) is local (0, 0) -> outline
        assert_eq!(buf_br[10 * stride as usize + 10], 0x0000_0000);
        // (11, 11) is local (1, 1) -> outline
        assert_eq!(buf_br[11 * stride as usize + 11], 0x0000_0000);
        // Padding at x=12,13 must remain bg
        assert_eq!(buf_br[10 * stride as usize + 12], bg);
        assert_eq!(buf_br[11 * stride as usize + 12], bg);

        // Completely off-screen must not panic or modify buffer
        let mut buf_off = [bg; (14 * 12) as usize];
        let mut target_off = FramebufferTarget::from_u32_slice(
            &mut buf_off,
            width,
            height,
            stride,
            PixelFormat::Xrgb8888,
        );
        draw_software_cursor(&mut target_off, -20, -20, [0xFF, 0xFF, 0xFF, 0xFF]);
        draw_software_cursor(&mut target_off, 20, 20, [0xFF, 0xFF, 0xFF, 0xFF]);
        assert!(buf_off.iter().all(|&p| p == bg));
    }
}

