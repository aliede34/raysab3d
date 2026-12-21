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
        let src_w = self.renderer.width();
        let src_h = self.renderer.height();
        let w = target.width.min(src_w) as usize;
        let h = target.height.min(src_h) as usize;
        if w == 0 || h == 0 || target.stride_pixels < target.width {
            return;
        }
        let stride = target.stride_pixels as usize;
        let src = self.renderer.color_buffer();

        match &mut target.buffer {
            TargetBuffer::U32(dst) => {
                for y in 0..h {
                    let src_row = y * src_w as usize;
                    let dst_row = y * stride;
                    if dst_row + w > dst.len() || src_row + w > src.len() {
                        break;
                    }
                    match target.format {
                        PixelFormat::Xrgb8888 => {
                            for x in 0..w {
                                let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                                dst[dst_row + x] =
                                    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                            }
                        }
                        PixelFormat::Xbgr8888 => {
                            for x in 0..w {
                                let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                                dst[dst_row + x] =
                                    ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
                            }
                        }
                        PixelFormat::Rgb888 => {
                            // Packed 24-bit is normally passed via U8 slice, but handle safely.
                            for x in 0..w {
                                let [r, g, b, _] = SoftwareRenderer::unpack_rgba8(src[src_row + x]);
                                dst[dst_row + x] =
                                    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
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
                for y in 0..h {
                    let src_row = y * src_w as usize;
                    let dst_row = y * stride * bpp;
                    if dst_row + w * bpp > dst.len() || src_row + w > src.len() {
                        break;
                    }
                    for x in 0..w {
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
}

