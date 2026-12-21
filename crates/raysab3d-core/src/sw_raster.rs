use alloc::vec::Vec;

use crate::font::{build_font_atlas_rgba8, FONT_ATLAS_HEIGHT, FONT_ATLAS_WIDTH};
use crate::render::{DrawList3D, Renderer, TextureFormat, TextureId, Vertex3D};

#[derive(Debug, Clone)]
struct SwTexture {
    width: u32,
    height: u32,
    format: TextureFormat,
    data: Vec<u8>,
}

impl SwTexture {
    fn sample_nearest(&self, u: f32, v: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 || self.data.is_empty() {
            return [255, 255, 255, 255];
        }
        let u = u.clamp(0.0, 0.999999);
        let v = v.clamp(0.0, 0.999999);
        let tx = ((u * self.width as f32) as u32).min(self.width - 1);
        let ty = ((v * self.height as f32) as u32).min(self.height - 1);
        let idx = ((ty * self.width + tx) * 4) as usize;
        if idx + 3 >= self.data.len() {
            return [255, 255, 255, 255];
        }
        match self.format {
            TextureFormat::Rgba8 => [
                self.data[idx],
                self.data[idx + 1],
                self.data[idx + 2],
                self.data[idx + 3],
            ],
            TextureFormat::Bgra8 => [
                self.data[idx + 2],
                self.data[idx + 1],
                self.data[idx],
                self.data[idx + 3],
            ],
        }
    }
}

/// `no_std` 3D software rasterizer with Z-buffer, alpha blending, and texture sampling.
///
/// Pixels in `color_buffer()` are packed as little-endian RGBA8 (`r | (g << 8) | (b << 16) | (a << 24)`).
pub struct SoftwareRenderer {
    width: u32,
    height: u32,
    color_buffer: Vec<u32>,
    depth_buffer: Vec<f32>,
    textures: Vec<Option<SwTexture>>,
}

impl Default for SoftwareRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftwareRenderer {
    pub fn new() -> Self {
        let atlas = build_font_atlas_rgba8();
        let textures = alloc::vec![Some(SwTexture {
            width: FONT_ATLAS_WIDTH,
            height: FONT_ATLAS_HEIGHT,
            format: TextureFormat::Rgba8,
            data: atlas,
        })];
        Self {
            width: 0,
            height: 0,
            color_buffer: Vec::new(),
            depth_buffer: Vec::new(),
            textures,
        }
    }

    #[inline]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[inline]
    pub fn height(&self) -> u32 {
        self.height
    }

    #[inline]
    pub fn color_buffer(&self) -> &[u32] {
        &self.color_buffer
    }

    #[inline]
    pub fn depth_buffer(&self) -> &[f32] {
        &self.depth_buffer
    }

    #[inline]
    pub fn pack_rgba8(c: [u8; 4]) -> u32 {
        (c[0] as u32) | ((c[1] as u32) << 8) | ((c[2] as u32) << 16) | ((c[3] as u32) << 24)
    }

    #[inline]
    pub fn unpack_rgba8(p: u32) -> [u8; 4] {
        [
            (p & 0xFF) as u8,
            ((p >> 8) & 0xFF) as u8,
            ((p >> 16) & 0xFF) as u8,
            ((p >> 24) & 0xFF) as u8,
        ]
    }

    fn rasterize_triangle(
        &mut self,
        v0: &Vertex3D,
        v1: &Vertex3D,
        v2: &Vertex3D,
        tex_idx: usize,
        clip_rect: Option<[f32; 4]>,
    ) {
        let w_f = self.width as f32;
        let h_f = self.height as f32;

        let sx0 = (v0.position[0] * 0.5 + 0.5) * w_f;
        let sy0 = (0.5 - v0.position[1] * 0.5) * h_f;
        let sz0 = v0.position[2] * 0.5 + 0.5;

        let sx1 = (v1.position[0] * 0.5 + 0.5) * w_f;
        let sy1 = (0.5 - v1.position[1] * 0.5) * h_f;
        let sz1 = v1.position[2] * 0.5 + 0.5;

        let sx2 = (v2.position[0] * 0.5 + 0.5) * w_f;
        let sy2 = (0.5 - v2.position[1] * 0.5) * h_f;
        let sz2 = v2.position[2] * 0.5 + 0.5;

        let area = edge_fn(sx0, sy0, sx1, sy1, sx2, sy2);
        if libm::fabsf(area) < 1e-6 || !area.is_finite() {
            return;
        }
        let inv_area = 1.0 / area;

        let mut min_x = libm::floorf(sx0.min(sx1).min(sx2)) as i32;
        let mut max_x = libm::ceilf(sx0.max(sx1).max(sx2)) as i32;
        let mut min_y = libm::floorf(sy0.min(sy1).min(sy2)) as i32;
        let mut max_y = libm::ceilf(sy0.max(sy1).max(sy2)) as i32;

        min_x = min_x.max(0);
        min_y = min_y.max(0);
        max_x = max_x.min(self.width as i32 - 1);
        max_y = max_y.min(self.height as i32 - 1);

        if let Some([cx, cy, cw, ch]) = clip_rect {
            min_x = min_x.max(libm::floorf(cx) as i32);
            min_y = min_y.max(libm::floorf(cy) as i32);
            max_x = max_x.min(libm::ceilf(cx + cw) as i32 - 1);
            max_y = max_y.min(libm::ceilf(cy + ch) as i32 - 1);
        }

        if min_x > max_x || min_y > max_y {
            return;
        }

        let tex = match self.textures.get(tex_idx).and_then(|t| t.as_ref()) {
            Some(t) => t,
            None => return,
        };

        // Incremental barycentric steps per pixel
        let dw0_dx = (sy2 - sy1) * inv_area;
        let dw0_dy = (sx1 - sx2) * inv_area;
        let dw1_dx = (sy0 - sy2) * inv_area;
        let dw1_dy = (sx2 - sx0) * inv_area;
        let dw2_dx = (sy1 - sy0) * inv_area;
        let dw2_dy = (sx0 - sx1) * inv_area;

        let start_x = min_x as f32 + 0.5;
        let start_y = min_y as f32 + 0.5;
        let mut row_w0 = edge_fn(sx1, sy1, sx2, sy2, start_x, start_y) * inv_area;
        let mut row_w1 = edge_fn(sx2, sy2, sx0, sy0, start_x, start_y) * inv_area;
        let mut row_w2 = edge_fn(sx0, sy0, sx1, sy1, start_x, start_y) * inv_area;

        let dz_dx = dw0_dx * sz0 + dw1_dx * sz1 + dw2_dx * sz2;

        let flat_color = v0.color == v1.color && v1.color == v2.color;
        let flat_uv = (v0.uv[0] - v1.uv[0]).abs() < 1e-6
            && (v1.uv[0] - v2.uv[0]).abs() < 1e-6
            && (v0.uv[1] - v1.uv[1]).abs() < 1e-6
            && (v1.uv[1] - v2.uv[1]).abs() < 1e-6;

        let width_usize = self.width as usize;

        if flat_color && flat_uv {
            let texel = tex.sample_nearest(v0.uv[0], v0.uv[1]);
            let sr = ((texel[0] as u32 * v0.color[0] as u32) / 255) as u8;
            let sg = ((texel[1] as u32 * v0.color[1] as u32) / 255) as u8;
            let sb = ((texel[2] as u32 * v0.color[2] as u32) / 255) as u8;
            let sa = (texel[3] as u32 * v0.color[3] as u32) / 255;
            if sa == 0 {
                return;
            }

            if sa >= 255 {
                let packed = Self::pack_rgba8([sr, sg, sb, 255]);
                for py in min_y..=max_y {
                    if let Some((xs, xe)) = scanline_span(
                        min_x, max_x, row_w0, row_w1, row_w2, dw0_dx, dw1_dx, dw2_dx,
                    ) {
                        let dx0 = (xs - min_x) as f32;
                        let mut z = (row_w0 + dx0 * dw0_dx) * sz0
                            + (row_w1 + dx0 * dw1_dx) * sz1
                            + (row_w2 + dx0 * dw2_dx) * sz2;
                        let row_offset = py as usize * width_usize;
                        let depth_slice =
                            &mut self.depth_buffer[row_offset + xs as usize..=row_offset + xe as usize];
                        let color_slice =
                            &mut self.color_buffer[row_offset + xs as usize..=row_offset + xe as usize];
                        for (d, c) in depth_slice.iter_mut().zip(color_slice.iter_mut()) {
                            if (0.0..=1.0).contains(&z) && z <= *d {
                                *d = z;
                                *c = packed;
                            }
                            z += dz_dx;
                        }
                    }
                    row_w0 += dw0_dy;
                    row_w1 += dw1_dy;
                    row_w2 += dw2_dy;
                }
            } else {
                let inv_a = 255 - sa;
                let sr_a = sr as u32 * sa;
                let sg_a = sg as u32 * sa;
                let sb_a = sb as u32 * sa;
                for py in min_y..=max_y {
                    if let Some((xs, xe)) = scanline_span(
                        min_x, max_x, row_w0, row_w1, row_w2, dw0_dx, dw1_dx, dw2_dx,
                    ) {
                        let dx0 = (xs - min_x) as f32;
                        let mut z = (row_w0 + dx0 * dw0_dx) * sz0
                            + (row_w1 + dx0 * dw1_dx) * sz1
                            + (row_w2 + dx0 * dw2_dx) * sz2;
                        let row_offset = py as usize * width_usize;
                        let depth_slice =
                            &mut self.depth_buffer[row_offset + xs as usize..=row_offset + xe as usize];
                        let color_slice =
                            &mut self.color_buffer[row_offset + xs as usize..=row_offset + xe as usize];
                        for (d, c) in depth_slice.iter_mut().zip(color_slice.iter_mut()) {
                            if (0.0..=1.0).contains(&z) && z <= *d {
                                *d = z;
                                let dst = Self::unpack_rgba8(*c);
                                let r = ((sr_a + dst[0] as u32 * inv_a) / 255).min(255) as u8;
                                let g = ((sg_a + dst[1] as u32 * inv_a) / 255).min(255) as u8;
                                let b = ((sb_a + dst[2] as u32 * inv_a) / 255).min(255) as u8;
                                let a = (sa + (dst[3] as u32 * inv_a) / 255).min(255) as u8;
                                *c = Self::pack_rgba8([r, g, b, a]);
                            }
                            z += dz_dx;
                        }
                    }
                    row_w0 += dw0_dy;
                    row_w1 += dw1_dy;
                    row_w2 += dw2_dy;
                }
            }
            return;
        }

        let du_dx = dw0_dx * v0.uv[0] + dw1_dx * v1.uv[0] + dw2_dx * v2.uv[0];
        let dv_dx = dw0_dx * v0.uv[1] + dw1_dx * v1.uv[1] + dw2_dx * v2.uv[1];

        for py in min_y..=max_y {
            let row_offset = py as usize * width_usize;
            let mut w0 = row_w0;
            let mut w1 = row_w1;
            let mut w2 = row_w2;
            let mut z = w0 * sz0 + w1 * sz1 + w2 * sz2;
            let mut u = w0 * v0.uv[0] + w1 * v1.uv[0] + w2 * v2.uv[0];
            let mut v = w0 * v0.uv[1] + w1 * v1.uv[1] + w2 * v2.uv[1];

            for px in min_x..=max_x {
                if w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5 && (0.0..=1.0).contains(&z) {
                    let idx = row_offset + px as usize;
                    if z <= self.depth_buffer[idx] {
                        let texel = tex.sample_nearest(u, v);
                        if texel[3] > 0 {
                            let (sr, sg, sb, sa) = if flat_color {
                                (
                                    (texel[0] as u32 * v0.color[0] as u32) / 255,
                                    (texel[1] as u32 * v0.color[1] as u32) / 255,
                                    (texel[2] as u32 * v0.color[2] as u32) / 255,
                                    (texel[3] as u32 * v0.color[3] as u32) / 255,
                                )
                            } else {
                                let vc_r = w0 * v0.color[0] as f32
                                    + w1 * v1.color[0] as f32
                                    + w2 * v2.color[0] as f32;
                                let vc_g = w0 * v0.color[1] as f32
                                    + w1 * v1.color[1] as f32
                                    + w2 * v2.color[1] as f32;
                                let vc_b = w0 * v0.color[2] as f32
                                    + w1 * v1.color[2] as f32
                                    + w2 * v2.color[2] as f32;
                                let vc_a = w0 * v0.color[3] as f32
                                    + w1 * v1.color[3] as f32
                                    + w2 * v2.color[3] as f32;
                                (
                                    ((texel[0] as f32 * vc_r) / 255.0) as u32,
                                    ((texel[1] as f32 * vc_g) / 255.0) as u32,
                                    ((texel[2] as f32 * vc_b) / 255.0) as u32,
                                    ((texel[3] as f32 * vc_a) / 255.0) as u32,
                                )
                            };

                            if sa > 0 {
                                self.depth_buffer[idx] = z;
                                if sa >= 255 {
                                    self.color_buffer[idx] =
                                        Self::pack_rgba8([sr as u8, sg as u8, sb as u8, 255]);
                                } else {
                                    let dst = Self::unpack_rgba8(self.color_buffer[idx]);
                                    let inv_a = 255 - sa;
                                    let r = ((sr * sa + dst[0] as u32 * inv_a) / 255).min(255) as u8;
                                    let g = ((sg * sa + dst[1] as u32 * inv_a) / 255).min(255) as u8;
                                    let b = ((sb * sa + dst[2] as u32 * inv_a) / 255).min(255) as u8;
                                    let a = (sa + (dst[3] as u32 * inv_a) / 255).min(255) as u8;
                                    self.color_buffer[idx] = Self::pack_rgba8([r, g, b, a]);
                                }
                            }
                        }
                    }
                }
                w0 += dw0_dx;
                w1 += dw1_dx;
                w2 += dw2_dx;
                z += dz_dx;
                u += du_dx;
                v += dv_dx;
            }
            row_w0 += dw0_dy;
            row_w1 += dw1_dy;
            row_w2 += dw2_dy;
        }
    }
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    (cx - ax) * (by - ay) - (cy - ay) * (bx - ax)
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn scanline_span(
    min_x: i32,
    max_x: i32,
    w0: f32,
    w1: f32,
    w2: f32,
    dw0: f32,
    dw1: f32,
    dw2: f32,
) -> Option<(i32, i32)> {
    let mut t_min = 0.0f32;
    let mut t_max = (max_x - min_x) as f32;
    const EPS: f32 = 1e-5;
    for (w, dw) in [(w0, dw0), (w1, dw1), (w2, dw2)] {
        if dw > 1e-9 {
            t_min = t_min.max(-(w + EPS) / dw);
        } else if dw < -1e-9 {
            t_max = t_max.min(-(w + EPS) / dw);
        } else if w < -EPS {
            return None;
        }
    }
    let xs = (min_x + libm::ceilf(t_min) as i32).max(min_x);
    let xe = (min_x + libm::floorf(t_max) as i32).min(max_x);
    if xs <= xe {
        Some((xs, xe))
    } else {
        None
    }
}

impl Renderer for SoftwareRenderer {
    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: TextureFormat,
        data: &[u8],
    ) -> TextureId {
        let tex = SwTexture {
            width,
            height,
            format,
            data: data.to_vec(),
        };
        let id = self.textures.len() as u32;
        self.textures.push(Some(tex));
        TextureId(id)
    }

    fn update_texture(&mut self, id: TextureId, width: u32, height: u32, data: &[u8]) {
        if let Some(Some(tex)) = self.textures.get_mut(id.0 as usize) {
            tex.width = width;
            tex.height = height;
            tex.data.clear();
            tex.data.extend_from_slice(data);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if id.0 == 0 {
            return; // Keep built-in font atlas intact
        }
        if let Some(slot) = self.textures.get_mut(id.0 as usize) {
            *slot = None;
        }
    }

    fn render(&mut self, viewport: (u32, u32), clear_color: [u8; 4], draw_list: &DrawList3D) {
        let (w, h) = viewport;
        if w == 0 || h == 0 {
            self.width = 0;
            self.height = 0;
            self.color_buffer.clear();
            self.depth_buffer.clear();
            return;
        }

        let total_pixels = (w as usize).saturating_mul(h as usize);
        self.width = w;
        self.height = h;
        let packed_clear = Self::pack_rgba8(clear_color);
        self.color_buffer.clear();
        self.color_buffer.resize(total_pixels, packed_clear);
        self.depth_buffer.clear();
        self.depth_buffer.resize(total_pixels, 1.0);

        if draw_list.commands.is_empty()
            || draw_list.vertices.is_empty()
            || draw_list.indices.is_empty()
        {
            return;
        }

        for cmd in &draw_list.commands {
            let tex_idx = cmd.texture.0 as usize;
            if self.textures.get(tex_idx).and_then(|t| t.as_ref()).is_none() {
                continue;
            }

            let start = cmd.index_offset as usize;
            if start >= draw_list.indices.len() {
                continue;
            }
            let end = start.saturating_add(cmd.index_count as usize).min(draw_list.indices.len());
            let mut i = start;
            while i + 2 < end {
                let i0 = draw_list.indices[i] as usize;
                let i1 = draw_list.indices[i + 1] as usize;
                let i2 = draw_list.indices[i + 2] as usize;
                i += 3;

                if i0 >= draw_list.vertices.len()
                    || i1 >= draw_list.vertices.len()
                    || i2 >= draw_list.vertices.len()
                {
                    continue;
                }

                let v0 = draw_list.vertices[i0];
                let v1 = draw_list.vertices[i1];
                let v2 = draw_list.vertices[i2];
                self.rasterize_triangle(&v0, &v1, &v2, tex_idx, cmd.clip_rect);
            }
        }
    }
}
