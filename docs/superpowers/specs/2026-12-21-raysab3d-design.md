# `raysab3d` Design Specification

**Date:** 2026-12-21  
**Status:** Draft (Pending Builder Check & User Approval)

## 1. Intent & Why

`raysab3d` is a low-level, 3D-accelerated GUI and spatial desktop compositor library written in Rust. Its primary purpose is to serve as the foundational graphics and UI layer for building custom desktop environments—both on Linux/X11 (hardware-accelerated 3D) and on bare-metal operating systems (via `no_std + alloc` and a linear pixel framebuffer).

Unlike traditional 2D-only toolkits, `raysab3d` treats windows and desktop surfaces as first-class 3D objects in a spatial scene (supporting perspective, 3D rotation, depth/Z-axis positioning, and raycast-based pointer picking), while still offering an ergonomic immediate-mode UI API for drawing widgets inside those surfaces.

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **`no_std + alloc` Core:** All 3D math, raycasting, retained 3D scene/window management, immediate-mode UI layout/widgets, and draw-list generation run without `std` or OS-specific dependencies.
- **Dual UI Paradigm:**
  - **Retained 3D Scene & Window Compositor:** Manage 3D windows/panels, transforms, Z-order/focus, and 3D raycast hit-testing.
  - **Immediate-Mode UI (`UiContext`):** Draw widgets (panels, labels, buttons, sliders, checkboxes, etc.) inside any 2D/3D surface using an `egui`-style per-frame API.
- **Pluggable Rendering & Platform Backends:**
  - **`raysab3d-x11` (`std`):** X11 windowing, input handling, and OpenGL 3.3+ hardware-accelerated 3D rendering.
  - **`raysab3d-fb` (`no_std + alloc`):** Bare-metal linear framebuffer adapter backed by a built-in `no_std` 3D software rasterizer (perspective-correct textured triangles + Z-buffer).
- **Verifiable on Headless Linux:** X11/OpenGL backend can be tested via `xvfb-run` + Mesa, and `raysab3d-core` / `raysab3d-fb` can be unit-tested and verified with `cargo test` and `no_std` target checks.

### Non-Goals
- **Full Wayland/X11 Compositor Protocol Implementation (in v1):** `raysab3d` is a GUI/compositor *library* for building a desktop shell, not a drop-in Wayland/X11 display server for external legacy apps (like XWayland or ICCCM/EWMH reparenting).
- **Rich Text Shaping (HarfBuzz/Complex Scripts):** v1 uses an embedded/bitmap or simple glyph-atlas font renderer suitable for both `no_std` and GPU backends.
- **PBR / Full Game Engine Features:** No skeletal animation, physics engine, or complex PBR material graph; 3D rendering focuses on textured/colored meshes, quads, perspective camera, and UI-friendly effects.

### Anti-Goals
- **Leaking `std` into `raysab3d-core` or `raysab3d-fb`:** Bare-metal OS kernels must be able to depend on `raysab3d-core` and `raysab3d-fb` without pulling in `std`, `libc`, X11, or OpenGL.
- **GPU-Only Assumption:** Requiring OpenGL/Vulkan on bare-metal would make the library unusable on hobby/custom OSes that only provide a UEFI GOP or Limine framebuffer.

## 3. Constraints

- **Language & Toolchain:** Rust (`rustc 1.100.0`, `cargo 1.100.0`).
- **System Libraries (installed in environment):** X11 (`libx11-dev`, `libxcursor-dev`, `libxi-dev`, `libxrandr-dev`), OpenGL/EGL (`libgl-dev`, `libegl-dev`), Mesa DRI/Vulkan, `xvfb-run` for headless X11 verification.
- **Bare-Metal Compatibility:** `raysab3d-core` and `raysab3d-fb` must compile with `#![no_std]` and `extern crate alloc;`, using zero floating-point OS syscalls (using `libm` or pure-Rust math intrinsics where `f32::sin`/`cos`/`sqrt` are needed in `no_std`).

## 4. Approaches Considered

1. **Approach A: Modular Cargo Workspace (`raysab3d-core`, `raysab3d-fb`, `raysab3d-x11`) — Chosen**
   - Separate crates enforce the `no_std` boundary at the compiler/Cargo level. Bare-metal OSes only depend on `raysab3d-core` and `raysab3d-fb`, while Linux/X11 desktop builds use `raysab3d-x11`.
   - *Trade-off:* Slightly more workspace boilerplate (`Cargo.toml` per crate), but prevents accidental `std` leakage and keeps dependency trees clean.
2. **Approach B: Single Crate with Feature Flags (`raysab3d`)**
   - One crate with `default = ["std", "x11-gl"]` and `no_std` via `default-features = false`.
   - *Trade-off:* Simpler initial layout, but `#[cfg]` spaghetti grows quickly and `no_std` builds are easily broken by `std` imports.
3. **Approach C: GPU/Shader-Only Architecture (No Software Rasterizer) — Rejected**
   - Would require a GPU driver even on bare-metal OSes, failing the core requirement of running on bare-metal OSes with only a framebuffer.

## 5. Architecture & Design

### 5.1 Workspace Structure
```text
raysab3d/
├── Cargo.toml                  # Workspace root
├── crates/
│   ├── raysab3d-core/          # #![no_std] + alloc: math, scene, UI, drawlist, sw-rasterizer
│   ├── raysab3d-fb/            # #![no_std] + alloc: bare-metal framebuffer adapter
│   └── raysab3d-x11/           # std: X11 window/input + OpenGL 3.3 3D renderer
└── examples/
    └── spatial_desktop.rs      # Interactive 3D desktop shell demo (runs on X11+GL)
```

### 5.2 Core Modules (`raysab3d-core`)
1. **3D Math & Raycasting (`math`):**
   - `Vec2`, `Vec3`, `Vec4`, `Mat4`, `Quat`, `Ray`, `Aabb`.
   - `no_std`-compatible trig/sqrt via `libm` (or `std` when `std` feature is enabled).
   - `Ray::intersect_quad(...)` returning hit distance `t` and local `(u, v)` coordinates in `[0.0, 1.0]` for 3D window picking.
2. **Input & Events (`input`):**
   - Platform-agnostic `InputEvent` (`PointerMove`, `PointerButton`, `Scroll`, `Key`, `Char`, `Resize`), `KeyCode`, `Modifiers`.
   - `InputState` tracking pointer position, button states, and modifiers per frame.
3. **Retained 3D Scene & Window Compositor (`scene`):**
   - `Scene`: holds a `Camera3D` (perspective projection + view matrix), a list of `Window3D` nodes, and focus/hover/drag state.
   - `Window3D`:
     - `id: WindowId`
     - `title: String`
     - `transform: Transform3D` (position `Vec3`, rotation `Quat`, scale `Vec3`)
     - `logical_size: Vec2` (e.g., `400x300` logical UI units)
     - `flags: WindowFlags` (`VISIBLE`, `DRAGGABLE`, `RESIZABLE`, `DECORATED`)
     - `z_bias` / focus ordering.
   - **3D Picking & Interaction:** On pointer move/click, `Scene` casts a ray from `Camera3D` through the normalized screen coordinates, finds the closest intersected `Window3D`, converts the hit `(u, v)` into that window's local 2D UI coordinates, and routes pointer/keyboard events to the focused window.
4. **Immediate-Mode UI (`ui`):**
   - `UiContext`: per-frame immediate-mode builder scoped to a `Window3D`'s 2D surface (or a 2D HUD overlay).
   - Widgets: `label`, `button`, `checkbox`, `slider`, `panel` / `separator`, `title_bar` (built-in window chrome if `DECORATED`), `begin_row` / `begin_column` simple stack layout.
   - Outputs 2D textured/colored quads and glyph quads into a surface `DrawList2D`, which is either:
     - Projected onto the window's 3D quad in world space (with slight Z-offset for crisp layering), or
     - Rendered into a per-window texture/mesh in the 3D scene.
5. **Rendering Abstraction (`render`):**
   - `Vertex3D` (`position: [f32; 3]`, `uv: [f32; 2]`, `color: [u8; 4]`).
   - `DrawList3D`: vertex buffer (`Vec<Vertex3D>`), index buffer (`Vec<u32>`), and `DrawCmd` batches (`texture: TextureId`, `index_offset`, `index_count`, `clip_rect`).
   - `Renderer` trait: `create_texture`, `update_texture`, `destroy_texture`, `render(&mut self, viewport: (u32, u32), clear_color: [u8; 4], draw_list: &DrawList3D)`.
   - Built-in embedded 8x8 / 8x16 bitmap font atlas uploaded as a default `TextureId(0)` (white pixel at `(0,0)` + ASCII glyphs) so both GPU and software backends render text and solid/textured UI with a single unified pipeline.
6. **Software 3D Rasterizer (`sw_raster`):**
   - `SoftwareRenderer` implementing `Renderer` in `no_std + alloc`.
   - Maintains a color buffer (`Vec<u32>` RGBA/BGRA) and depth buffer (`Vec<f32>`).
   - Performs clip-space projection, backface culling, perspective-correct UV & color interpolation, alpha blending, and nearest/bilinear texture sampling.

### 5.3 Bare-Metal Framebuffer Backend (`raysab3d-fb`)
- `#![no_std]` + `alloc`.
- `FramebufferTarget`: wraps a raw `*mut u32` or `&mut [u32]`, `width`, `height`, `stride_pixels`, and `PixelFormat` (`Xrgb8888`, `Xbgr8888`, `Rgb888`).
- `FramebufferBackend`: owns a `SoftwareRenderer`, runs `render(...)`, and blits/converts the resulting color buffer into the OS-provided linear framebuffer.
- Provides a simple `FrameContext` helper so bare-metal OSes only need to feed `InputEvent`s (from PS/2, USB HID, etc.) and call `present()`.

### 5.4 X11 + OpenGL 3.3 Backend (`raysab3d-x11`)
- Uses `std` on Linux.
- Creates an X11 window with an OpenGL 3.3 Core context (e.g. via `x11rb` + `glx`/`egl` or `glutin`/`winit` + `glow` — exact X11/GL bindings left to the builder, provided it uses X11 and hardware-accelerated OpenGL 3.3).
- Translates X11 keyboard/mouse/resize events into `raysab3d_core::InputEvent`.
- `GlRenderer` implements `raysab3d_core::Renderer`: uploads `Vertex3D` / `u32` index buffers to VBO/EBO/VAO, binds `TextureId`s, and executes `DrawCmd` batches with a 3D shader (`position`, `uv`, `color`, `u_texture`) and alpha blending.

## 6. What Is Left to the Builder

- Exact crate versions and X11/GL binding choices in `raysab3d-x11` (e.g., `x11rb` + `glow` + `glutin` or `dlopen` GLX/EGL) as long as it runs natively on X11 with OpenGL 3.3+.
- Exact `no_std` math helper implementation (`libm` crate vs internal approximations).
- Exact bitmap font atlas layout (e.g. embedded 8x8 or 8x16 ASCII font) and `DrawList2D` -> `DrawList3D` projection details.
- Internal optimization details (dirty-rect or tile optimization in software rasterizer, VBO orphan/reuse in GL).
