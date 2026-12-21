use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TextureId(pub u32);

impl TextureId {
    /// Built-in embedded 8x8 ASCII font atlas + solid white pixel at (0,0).
    pub const FONT_ATLAS: Self = Self(0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    Rgba8,
    Bgra8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex3D {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

impl Vertex3D {
    #[inline]
    pub const fn new(position: [f32; 3], uv: [f32; 2], color: [u8; 4]) -> Self {
        Self { position, uv, color }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawCmd {
    pub texture: TextureId,
    pub index_offset: u32,
    pub index_count: u32,
    pub clip_rect: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Default)]
pub struct DrawList3D {
    pub vertices: Vec<Vertex3D>,
    pub indices: Vec<u32>,
    pub commands: Vec<DrawCmd>,
}

impl DrawList3D {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.commands.clear();
    }

    pub fn push_quad(
        &mut self,
        texture: TextureId,
        clip_rect: Option<[f32; 4]>,
        v0: Vertex3D,
        v1: Vertex3D,
        v2: Vertex3D,
        v3: Vertex3D,
    ) {
        let base_vertex = self.vertices.len() as u32;
        let index_offset = self.indices.len() as u32;

        self.vertices.push(v0);
        self.vertices.push(v1);
        self.vertices.push(v2);
        self.vertices.push(v3);

        self.indices.extend_from_slice(&[
            base_vertex,
            base_vertex + 1,
            base_vertex + 2,
            base_vertex,
            base_vertex + 2,
            base_vertex + 3,
        ]);

        if let Some(last) = self.commands.last_mut() {
            if last.texture == texture
                && last.clip_rect == clip_rect
                && last.index_offset + last.index_count == index_offset
            {
                last.index_count += 6;
                return;
            }
        }

        self.commands.push(DrawCmd {
            texture,
            index_offset,
            index_count: 6,
            clip_rect,
        });
    }

    pub fn push_triangle(
        &mut self,
        texture: TextureId,
        clip_rect: Option<[f32; 4]>,
        v0: Vertex3D,
        v1: Vertex3D,
        v2: Vertex3D,
    ) {
        let base_vertex = self.vertices.len() as u32;
        let index_offset = self.indices.len() as u32;

        self.vertices.push(v0);
        self.vertices.push(v1);
        self.vertices.push(v2);

        self.indices.extend_from_slice(&[base_vertex, base_vertex + 1, base_vertex + 2]);

        if let Some(last) = self.commands.last_mut() {
            if last.texture == texture
                && last.clip_rect == clip_rect
                && last.index_offset + last.index_count == index_offset
            {
                last.index_count += 3;
                return;
            }
        }

        self.commands.push(DrawCmd {
            texture,
            index_offset,
            index_count: 3,
            clip_rect,
        });
    }
}

pub trait Renderer {
    fn create_texture(&mut self, width: u32, height: u32, format: TextureFormat, data: &[u8]) -> TextureId;
    fn update_texture(&mut self, id: TextureId, width: u32, height: u32, data: &[u8]);
    fn destroy_texture(&mut self, id: TextureId);
    fn render(&mut self, viewport: (u32, u32), clear_color: [u8; 4], draw_list: &DrawList3D);
}
