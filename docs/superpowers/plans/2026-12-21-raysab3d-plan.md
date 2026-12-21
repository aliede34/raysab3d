# raysab3d Implementation Plan

> **For agentic workers:** Executed by a 2-agent swarm (`core-fb` and `x11-demo`) working in parallel in shared workspaces, then integrated and verified on `main`/`setup/environment`.

**Goal:** Build the `raysab3d` modular Rust workspace (`raysab3d-core`, `raysab3d-fb`, `raysab3d-x11`, and `examples/spatial_desktop.rs`) supporting `no_std + alloc` bare-metal 3D software rasterization and X11 + OpenGL 3.3 hardware-accelerated 3D desktop rendering.

**Architecture:** `raysab3d-core` provides `no_std + alloc` 3D math/raycasting, retained 3D scene/window compositor, immediate-mode `UiContext`, unified `DrawList3D`/`Renderer` trait with embedded 8x8 bitmap font atlas, and `SoftwareRenderer`. `raysab3d-fb` wraps linear pixel framebuffers for bare-metal OSes. `raysab3d-x11` implements X11 windowing, input translation, and an OpenGL 3.3 `GlRenderer`.

**Tech Stack:** Rust (`rustc 1.100.0`), `libm` (`no_std` math), `x11rb` + `glow` + `glutin` (or `x11rb` + `glx`/`glow` on X11/OpenGL 3.3), `xvfb-run` for headless X11 testing.

**Spec:** `docs/superpowers/specs/2026-12-21-raysab3d-design.md`

## Global Constraints
- `raysab3d-core` and `raysab3d-fb` MUST compile with `#![no_std]` and `extern crate alloc;` with zero `std` or `libc` dependencies.
- `raysab3d-x11` MUST use X11 + OpenGL 3.3 Core on Linux (`std`).
- Both `SoftwareRenderer` and `GlRenderer` MUST implement `raysab3d_core::render::Renderer` and consume the same `DrawList3D`.

## Review Focus
- Zero-sized viewport `(0, 0)` or degenerate window size `(0.0, 0.0)` must not panic or divide by zero in `Camera3D`, `Ray::intersect_quad`, or `SoftwareRenderer`.
- Out-of-bounds texture IDs or empty `DrawList3D` must be safely ignored by both renderers.
- Raycasting against rotated/behind-camera `Window3D` quads must ignore `t <= 0.0` hits.
- `raysab3d-fb` pixel format conversion (`Xrgb8888`, `Xbgr8888`, `Rgb888`) must respect `stride_pixels >= width` without out-of-bounds writes.
- `no_std` build check (`cargo check -p raysab3d-core -p raysab3d-fb`) must succeed without `std` feature enabled.

---

## File Structure & Ownership

### Agent 1 (`core-fb`)
- `Cargo.toml` (workspace root: `members = ["crates/raysab3d-core", "crates/raysab3d-fb", "crates/raysab3d-x11"]`)
- `crates/raysab3d-core/Cargo.toml` (`libm = "0.2"`)
- `crates/raysab3d-core/src/lib.rs` (`#![no_std]`, `extern crate alloc;`)
- `crates/raysab3d-core/src/math.rs` (`Vec2`, `Vec3`, `Vec4`, `Mat4`, `Quat`, `Ray`, `RayHit`)
- `crates/raysab3d-core/src/input.rs` (`InputEvent`, `InputState`, `KeyCode`, `MouseButton`, `Modifiers`)
- `crates/raysab3d-core/src/render.rs` (`Vertex3D`, `DrawCmd`, `DrawList3D`, `TextureId`, `TextureFormat`, `Renderer` trait)
- `crates/raysab3d-core/src/font.rs` (embedded 8x8 ASCII bitmap font atlas generator -> RGBA8 texture)
- `crates/raysab3d-core/src/ui.rs` (`UiContext`, `UiTheme`, `Rect`, `label`, `button`, `checkbox`, `slider`, `panel`, `begin_row`/`end_row`)
- `crates/raysab3d-core/src/scene.rs` (`Camera3D`, `Transform3D`, `WindowId`, `WindowFlags`, `Window3D`, `Scene`)
- `crates/raysab3d-core/src/sw_raster.rs` (`SoftwareRenderer` implementing `Renderer` with Z-buffer + perspective-correct textured triangles)
- `crates/raysab3d-fb/Cargo.toml` (depends on `raysab3d-core`)
- `crates/raysab3d-fb/src/lib.rs` (`#![no_std]`, `FramebufferTarget`, `PixelFormat`, `FramebufferBackend`)

### Agent 2 (`x11-demo`)
- `crates/raysab3d-x11/Cargo.toml` (depends on `raysab3d-core`, `x11rb`, `glow`, `glutin` or `x11-dl`/GLX)
- `crates/raysab3d-x11/src/lib.rs` (`X11App`, `GlRenderer`, event translation, OpenGL 3.3 shader & VAO/VBO/EBO pipeline)
- `examples/spatial_desktop.rs` (interactive 3D spatial desktop demo with multiple 3D-tilted windows, immediate-mode widgets, dragging, and focus)

---

## Shared Interfaces (`raysab3d-core`)

1. **`math`**: `Vec2 { x, y }`, `Vec3 { x, y, z }`, `Vec4 { x, y, z, w }`, `Mat4 { cols: [[f32; 4]; 4] }`, `Quat { x, y, z, w }`, `Ray { origin: Vec3, dir: Vec3 }`, `RayHit { distance: f32, uv: Vec2 }`.
   - `Ray::intersect_quad(&self, center: Vec3, right: Vec3, up: Vec3, half_size: Vec2) -> Option<RayHit>`
2. **`input`**:
   - `MouseButton::{Left, Right, Middle}`
   - `KeyCode::{Escape, Enter, Space, Backspace, Tab, Left, Right, Up, Down, Char(char), Unknown}`
   - `Modifiers { shift: bool, ctrl: bool, alt: bool }`
   - `InputEvent::{PointerMove { x: f32, y: f32 }, PointerButton { button: MouseButton, pressed: bool }, Scroll { dx: f32, dy: f32 }, Key { key: KeyCode, pressed: bool, modifiers: Modifiers }, Char(char), Resize { width: u32, height: u32 }}`
3. **`render`**:
   - `TextureId(pub u32)` (`TextureId(0)` = built-in white pixel + 8x8 ASCII font atlas)
   - `TextureFormat::{Rgba8, Bgra8}`
   - `Vertex3D { pub position: [f32; 3], pub uv: [f32; 2], pub color: [u8; 4] }` (with `#[repr(C)]`)
   - `DrawCmd { pub texture: TextureId, pub index_offset: u32, pub index_count: u32, pub clip_rect: Option<[f32; 4]> }`
   - `DrawList3D { pub vertices: Vec<Vertex3D>, pub indices: Vec<u32>, pub commands: Vec<DrawCmd> }`
   - `pub trait Renderer { fn create_texture(&mut self, width: u32, height: u32, format: TextureFormat, data: &[u8]) -> TextureId; fn update_texture(&mut self, id: TextureId, width: u32, height: u32, data: &[u8]); fn destroy_texture(&mut self, id: TextureId); fn render(&mut self, viewport: (u32, u32), clear_color: [u8; 4], draw_list: &DrawList3D); }`
4. **`scene` & `ui`**:
   - `Scene::new(camera: Camera3D)`
   - `Scene::add_window(&mut self, window: Window3D) -> WindowId`
   - `Scene::handle_event(&mut self, event: &InputEvent, viewport: (u32, u32))`
   - `Scene::render_windows<F>(&mut self, viewport: (u32, u32), draw_list: &mut DrawList3D, ui_fn: F)` where `F: FnMut(WindowId, &mut UiContext)`
   - `UiContext`: `label(&mut self, text: &str)`, `button(&mut self, text: &str) -> bool`, `checkbox(&mut self, text: &str, checked: &mut bool) -> bool`, `slider(&mut self, text: &str, value: &mut f32, min: f32, max: f32) -> bool`, `panel(&mut self, title: &str, f: impl FnOnce(&mut UiContext))`
