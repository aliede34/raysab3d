#![no_std]

extern crate alloc;

pub mod font;
pub mod input;
pub mod math;
pub mod render;
pub mod scene;
pub mod sw_raster;
pub mod ui;

pub use font::{build_font_atlas_rgba8, glyph_uv, FONT_ATLAS_HEIGHT, FONT_ATLAS_WIDTH, WHITE_UV};
pub use input::{InputEvent, InputState, KeyCode, Modifiers, MouseButton};
pub use math::{Aabb, Mat4, Quat, Ray, RayHit, Vec2, Vec3, Vec4};
pub use render::{DrawCmd, DrawList3D, Renderer, TextureFormat, TextureId, Vertex3D};
pub use scene::{Camera3D, Scene, Transform3D, Window3D, WindowEvent, WindowFlags, WindowId};
pub use sw_raster::SoftwareRenderer;
pub use ui::{Rect, UiContext, UiTheme, Viewport3D};
