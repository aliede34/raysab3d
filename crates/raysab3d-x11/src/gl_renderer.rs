use std::collections::HashMap;

use glow::HasContext;
use raysab3d_core::font::{build_font_atlas_rgba8, FONT_ATLAS_HEIGHT, FONT_ATLAS_WIDTH};
use raysab3d_core::render::{DrawList3D, Renderer, TextureFormat, TextureId, Vertex3D};

const VERTEX_SHADER_SRC: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;

out vec2 v_uv;
out vec4 v_color;
out vec2 v_ndc;

void main() {
    v_uv = a_uv;
    v_color = a_color;
    v_ndc = a_pos.xy;
    gl_Position = vec4(a_pos, 1.0);
}
"#;

const FRAGMENT_SHADER_SRC: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_color;
in vec2 v_ndc;

uniform sampler2D u_texture;

out vec4 frag_color;

void main() {
    vec4 texel = texture(u_texture, v_uv);
    vec4 base = texel * v_color;
    if (base.a <= 0.004) {
        discard;
    }
    float alpha = clamp(base.a, 0.0, 1.0);
    // Gamma-safe linear-space shading with subtle screen-space vignette
    vec3 linear_rgb = pow(max(base.rgb, vec3(0.0)), vec3(2.2));
    float radial = length(v_ndc * vec2(0.85, 1.0));
    float vignette = 1.0 - smoothstep(0.8, 1.7, radial) * 0.12;
    vec3 shaded = pow(linear_rgb * vignette, vec3(1.0 / 2.2));
    frag_color = vec4(shaded, alpha);
}
"#;

struct GlTexture {
    handle: glow::Texture,
    format: TextureFormat,
}

pub struct GlRenderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    u_texture_loc: Option<glow::UniformLocation>,
    textures: HashMap<u32, GlTexture>,
    next_texture_id: u32,
}

impl GlRenderer {
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        unsafe {
            let program = compile_program(&gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC)?;
            let u_texture_loc = gl.get_uniform_location(program, "u_texture");

            let vao = gl
                .create_vertex_array()
                .map_err(|e| format!("create_vertex_array failed: {e}"))?;
            let vbo = gl
                .create_buffer()
                .map_err(|e| format!("create_buffer (vbo) failed: {e}"))?;
            let ebo = gl
                .create_buffer()
                .map_err(|e| format!("create_buffer (ebo) failed: {e}"))?;

            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));

            let stride = std::mem::size_of::<Vertex3D>() as i32;
            // position: [f32; 3] at offset 0
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            // uv: [f32; 2] at offset 12
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 12);
            // color: [u8; 4] normalized at offset 20
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 20);

            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);

            let mut renderer = Self {
                gl,
                program,
                vao,
                vbo,
                ebo,
                u_texture_loc,
                textures: HashMap::new(),
                next_texture_id: 1,
            };

            // Upload built-in font atlas as TextureId(0)
            let atlas = build_font_atlas_rgba8();
            let tex_handle = renderer.upload_gl_texture(
                FONT_ATLAS_WIDTH,
                FONT_ATLAS_HEIGHT,
                TextureFormat::Rgba8,
                &atlas,
            )?;
            renderer.textures.insert(
                0,
                GlTexture {
                    handle: tex_handle,
                    format: TextureFormat::Rgba8,
                },
            );

            Ok(renderer)
        }
    }

    pub fn gl(&self) -> &glow::Context {
        &self.gl
    }

    unsafe fn upload_gl_texture(
        &self,
        width: u32,
        height: u32,
        format: TextureFormat,
        data: &[u8],
    ) -> Result<glow::Texture, String> {
        let handle = self
            .gl
            .create_texture()
            .map_err(|e| format!("create_texture failed: {e}"))?;
        self.gl.bind_texture(glow::TEXTURE_2D, Some(handle));
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );

        let src_format = match format {
            TextureFormat::Rgba8 => glow::RGBA,
            TextureFormat::Bgra8 => glow::BGRA,
        };

        self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        self.gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            width.max(1) as i32,
            height.max(1) as i32,
            0,
            src_format,
            glow::UNSIGNED_BYTE,
            Some(data),
        );
        self.gl.bind_texture(glow::TEXTURE_2D, None);

        Ok(handle)
    }
}

impl Renderer for GlRenderer {
    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: TextureFormat,
        data: &[u8],
    ) -> TextureId {
        if width == 0 || height == 0 {
            return TextureId(0);
        }
        let expected_len = (width as usize).saturating_mul(height as usize).saturating_mul(4);
        if data.len() < expected_len {
            return TextureId(0);
        }

        let id = self.next_texture_id;
        self.next_texture_id = self.next_texture_id.saturating_add(1);

        if let Ok(handle) = unsafe { self.upload_gl_texture(width, height, format, data) } {
            self.textures.insert(id, GlTexture { handle, format });
            TextureId(id)
        } else {
            TextureId(0)
        }
    }

    fn update_texture(&mut self, id: TextureId, width: u32, height: u32, data: &[u8]) {
        if width == 0 || height == 0 {
            return;
        }
        let expected_len = (width as usize).saturating_mul(height as usize).saturating_mul(4);
        if data.len() < expected_len {
            return;
        }
        let Some(tex) = self.textures.get(&id.0) else {
            return;
        };
        let src_format = match tex.format {
            TextureFormat::Rgba8 => glow::RGBA,
            TextureFormat::Bgra8 => glow::BGRA,
        };
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex.handle));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width as i32,
                height as i32,
                0,
                src_format,
                glow::UNSIGNED_BYTE,
                Some(data),
            );
            self.gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if id.0 == 0 {
            return;
        }
        if let Some(tex) = self.textures.remove(&id.0) {
            unsafe {
                self.gl.delete_texture(tex.handle);
            }
        }
    }

    fn render(&mut self, viewport: (u32, u32), clear_color: [u8; 4], draw_list: &DrawList3D) {
        if viewport.0 == 0 || viewport.1 == 0 {
            return;
        }

        unsafe {
            self.gl
                .viewport(0, 0, viewport.0 as i32, viewport.1 as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(
                clear_color[0] as f32 / 255.0,
                clear_color[1] as f32 / 255.0,
                clear_color[2] as f32 / 255.0,
                clear_color[3] as f32 / 255.0,
            );
            self.gl
                .clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

            if draw_list.vertices.is_empty()
                || draw_list.indices.is_empty()
                || draw_list.commands.is_empty()
            {
                return;
            }

            self.gl.enable(glow::BLEND);
            self.gl
                .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            self.gl.enable(glow::DEPTH_TEST);
            self.gl.depth_func(glow::LEQUAL);
            self.gl.disable(glow::CULL_FACE);

            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));

            let vertex_bytes = std::slice::from_raw_parts(
                draw_list.vertices.as_ptr() as *const u8,
                draw_list.vertices.len() * std::mem::size_of::<Vertex3D>(),
            );
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, vertex_bytes, glow::STREAM_DRAW);

            let index_bytes = std::slice::from_raw_parts(
                draw_list.indices.as_ptr() as *const u8,
                draw_list.indices.len() * std::mem::size_of::<u32>(),
            );
            self.gl
                .bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
            self.gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                index_bytes,
                glow::STREAM_DRAW,
            );

            self.gl.active_texture(glow::TEXTURE0);
            if let Some(loc) = &self.u_texture_loc {
                self.gl.uniform_1_i32(Some(loc), 0);
            }

            for cmd in &draw_list.commands {
                if cmd.index_count == 0 {
                    continue;
                }
                let start = cmd.index_offset as usize;
                let end = start.saturating_add(cmd.index_count as usize);
                if end > draw_list.indices.len() {
                    continue;
                }
                let Some(tex) = self.textures.get(&cmd.texture.0) else {
                    continue;
                };

                if let Some([x, y, w, h]) = cmd.clip_rect {
                    let sx = (x.max(0.0) as i32).min(viewport.0 as i32);
                    let sw = w.max(0.0) as i32;
                    let sh = h.max(0.0) as i32;
                    let sy = (viewport.1 as f32 - (y + h)).max(0.0) as i32;
                    self.gl.enable(glow::SCISSOR_TEST);
                    self.gl.scissor(sx, sy, sw, sh);
                } else {
                    self.gl.disable(glow::SCISSOR_TEST);
                }

                self.gl.bind_texture(glow::TEXTURE_2D, Some(tex.handle));
                let byte_offset = (start * std::mem::size_of::<u32>()) as i32;
                self.gl.draw_elements(
                    glow::TRIANGLES,
                    cmd.index_count as i32,
                    glow::UNSIGNED_INT,
                    byte_offset,
                );
            }

            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.bind_texture(glow::TEXTURE_2D, None);
            self.gl.bind_vertex_array(None);
            self.gl.use_program(None);
        }
    }
}

impl Drop for GlRenderer {
    fn drop(&mut self) {
        unsafe {
            for tex in self.textures.values() {
                self.gl.delete_texture(tex.handle);
            }
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_buffer(self.ebo);
            self.gl.delete_program(self.program);
        }
    }
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let vert = compile_shader(gl, glow::VERTEX_SHADER, vert_src)?;
    let frag = match compile_shader(gl, glow::FRAGMENT_SHADER, frag_src) {
        Ok(s) => s,
        Err(e) => {
            gl.delete_shader(vert);
            return Err(e);
        }
    };

    let program = gl
        .create_program()
        .map_err(|e| format!("create_program failed: {e}"))?;
    gl.attach_shader(program, vert);
    gl.attach_shader(program, frag);
    gl.link_program(program);

    gl.detach_shader(program, vert);
    gl.detach_shader(program, frag);
    gl.delete_shader(vert);
    gl.delete_shader(frag);

    if !gl.get_program_link_status(program) {
        let log = gl.get_program_info_log(program);
        gl.delete_program(program);
        return Err(format!("program link error: {log}"));
    }

    Ok(program)
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    src: &str,
) -> Result<glow::Shader, String> {
    let shader = gl
        .create_shader(shader_type)
        .map_err(|e| format!("create_shader failed: {e}"))?;
    gl.shader_source(shader, src);
    gl.compile_shader(shader);

    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(format!("shader compile error: {log}"));
    }

    Ok(shader)
}
