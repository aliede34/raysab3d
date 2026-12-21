# raysab3d

[![CI](https://github.com/aliede34/raysab3d/actions/workflows/ci.yml/badge.svg)](https://github.com/aliede34/raysab3d/actions/workflows/ci.yml)

---

## English Overview

**raysab3d** is a `no_std` + `alloc` 3D spatial window compositor, immediate-mode UI toolkit, and software/GPU rendering framework written in Rust.

Windows live as interactive, tilted quads in 3D space. Pointer events are projected from screen space through a 3D perspective camera using ray-quad intersection (`Ray` picking) and mapped into each window's local 2D UI coordinate system. The core compositor and software rasterizer require no operating system or standard library (`#![no_std]`), making `raysab3d` portable across Linux (X11/OpenGL), Windows (Win32/WGL), and bare-metal framebuffer targets (UEFI GOP, Limine, custom OS kernels).

## Türkçe Genel Bakış

**raysab3d**, Rust ile yazılmış `no_std` + `alloc` tabanlı bir 3B uzamsal pencere birleştiricisi (spatial window compositor), anlık mod (immediate-mode) kullanıcı arayüzü araç seti ve yazılım/GPU çizim çatısıdır.

Pencereler 3B uzayda konumlandırılmış ve eğimli etkileşimli yüzeyler olarak yaşar. Fare ve klavye olayları, 3B perspektif kamera üzerinden ışın-dörtgen kesişimi (raycast picking) ile her pencerenin yerel 2B koordinat sistemine aktarılır. Çekirdek katman (`raysab3d-core`) ve doğrusal çerçeve tamponu bağdaştırıcısı (`raysab3d-fb`) işletim sisteminden bağımsız (`#![no_std]`) çalıştığı için Linux (X11/OpenGL), Windows (Win32/WGL) ve bare-metal (UEFI GOP, Limine, özel işletim sistemi çekirdekleri) hedeflerinde kullanılabilir.

---

## Workspace Crates / Çalışma Alanı Paketleri

| Crate | `no_std` | Description / Açıklama |
| --- | --- | --- |
| [`raysab3d-core`](crates/raysab3d-core) | Yes (`alloc` + `libm`) | 3D math (`Vec2`, `Vec3`, `Vec4`, `Mat4`, `Quat`, `Ray`), input state, 3D scene & raycast compositor (`Scene`, `Camera3D`, `Window3D`), immediate-mode UI (`UiContext`, `UiTheme`), UTF-8 Turkish font atlas, and Z-buffered `SoftwareRenderer`. |
| [`raysab3d-fb`](crates/raysab3d-fb) | Yes (`alloc`) | Linear framebuffer adapter (`FramebufferTarget`, `FramebufferBackend`, `FrameContext`) supporting `Xrgb8888`, `Xbgr8888`, and `Rgb888` pixel formats, `DirtyRect` partial blitting (`present_dirty`), and `draw_software_cursor` for bare-metal / UEFI / kernel framebuffers. |
| [`raysab3d-x11`](crates/raysab3d-x11) | No (`std`) | Linux X11 windowing, keyboard/mouse input translation (`X11App`), `F11` fullscreen toggle, and OpenGL 3.3 Core backend (`GlRenderer`) via `x11-dl` and `glow`. |
| [`raysab3d-win32`](crates/raysab3d-win32) | No (`std`) | Windows Win32 + WGL OpenGL 3.3 Core backend (`Win32App`, `GlRenderer`), DPI awareness, `F11` fullscreen toggle, and platform-independent input mapping (`input_map`). |

### Examples / Örnek Uygulamalar

- [`examples/spatial_desktop.rs`](examples/spatial_desktop.rs) — Interactive 3D spatial desktop environment for Linux/X11 (supports `--frames N` for headless verification).
- [`examples/windows_desktop.rs`](examples/windows_desktop.rs) — Interactive 3D spatial desktop environment for Windows (Win32/WGL).

---

## Key Features / Temel Özellikler

- **3D Spatial Window Compositor & Layouts (`Scene`, `Window3D`)**:
  - Arbitrary 3D position, orientation (`Quat`), and scale (`Transform3D`) per window.
  - Interactive window dragging, resizing, minimizing/restoring, closing, Z-depth push/pull, and 3D dock integration.
  - Built-in 3D spatial window layouts: `arrange_arc_3d` (curved 3D arc facing the camera), `tile_windows` (3D grid), and `cascade_windows` (stepped 3D cascade).
- **Raycast Picking (`Ray`, `RayHit`)**:
  - Screen-to-world ray casting against oriented 3D window quads with back-face / behind-camera (`t <= 0.0`) rejection and depth-sorted hit testing.
- **Camera Orbit, Pan & Zoom (`Camera3D`)**:
  - Smooth right-mouse drag to orbit around `camera.target`.
  - Middle-mouse drag to pan `camera.position` and `camera.target`.
  - Mouse wheel to zoom; `Ctrl + Scroll` over a hovered window to push/pull its Z-depth.
- **`no_std` Software Rasterizer & Bare-Metal Framebuffer**:
  - `SoftwareRenderer` with perspective-correct interpolation, 32-bit Z-buffer, alpha blending, and scissor clipping (`DrawCmd.clip_rect`).
  - `FramebufferTarget::from_raw_u32_ptr` / `from_u32_slice` / `from_u8_slice` for direct rendering into UEFI GOP, Limine, or OS kernel framebuffers (`Xrgb8888`, `Xbgr8888`, `Rgb888`).
  - `FramebufferBackend::present_dirty` with `DirtyRect` clamping for partial-region blitting, plus `draw_software_cursor` for rendering an outlined 10x14 arrow cursor directly onto the linear framebuffer.
- **Turkish UTF-8 Font Support (`font`)**:
  - Built-in bitmap font atlas (`FONT_ATLAS_WIDTH`, `FONT_ATLAS_HEIGHT`, `build_font_atlas_rgba8`) covering printable ASCII plus Turkish characters (`ç, ğ, ı, İ, ö, ş, ü, Ç, Ğ, Ö, Ş, Ü`) and scalable font metrics.
- **Immediate-Mode UI Widgets & Notifications (`UiContext`, `UiTheme`, `ToastManager`)**:
  - Layout & containers: `panel`, `scroll_area`, `tabs`, `context_menu`, `Viewport3D` (embedded 3D sub-scene).
  - Controls, editors & telemetry: `label`, `button`, `checkbox`, `slider`, `text_input`, `text_area` (multi-line editor with line numbers), `progress_bar`, `tooltip`, `list_item`, `dropdown`, `sparkline`.
  - Toast notifications: `ToastManager` (`ToastLevel::{Info, Success, Warn}`) with `push`, `update`, `active`, and `UiContext::render_toasts`.
  - Visual polish: configurable `UiTheme` with `corner_radius` shading and smooth OpenGL alpha/gamma handling.
- **Cross-Platform Windowing (`X11App`, `Win32App`)**:
  - `F11` fullscreen toggle on both Linux X11 (`_NET_WM_STATE_FULLSCREEN`) and Windows Win32, plus Win32 DPI awareness and minimum window size enforcement.

---

## Controls / Kontroller

| Input | Action / İşlev |
| --- | --- |
| **Left Click / Drag** | Interact with UI widgets, focus/drag window titlebars, resize edges |
| **Right Drag** | Orbit `Camera3D` around scene target |
| **Middle Drag** | Pan camera position and target |
| **Scroll Wheel** | Zoom camera (or scroll inside `scroll_area`) |
| **`Ctrl + Scroll`** | Push / pull hovered window along its Z-normal |
| **`F11`** | Toggle fullscreen mode / Tam ekran modunu aç/kapat |

---

## Build, Test & Run / Derleme, Test ve Çalıştırma

### 1. Linux (X11 + OpenGL 3.3 Core)

Install system development dependencies (Debian/Ubuntu):

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libx11-dev libxext-dev libgl-dev libgl1-mesa-dri libegl-dev xvfb
```

Lint, test, and build:

```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p raysab3d-x11 --example spatial_desktop
```

Run interactively or headlessly via `xvfb-run`:

```bash
# Interactive X11 session
cargo run --release -p raysab3d-x11 --example spatial_desktop

# Headless smoke test (renders 5 frames and exits)
xvfb-run -a ./target/release/examples/spatial_desktop --frames 5
```

### 2. Windows (Native & Linux Cross-Compilation)

#### Cross-compiling from Linux (`x86_64-pc-windows-gnu`)

Install the MinGW-w64 cross-compiler and Rust target:

```bash
sudo apt-get install -y gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
```

Build the Windows desktop example and compile test binaries:

```bash
cargo build --target x86_64-pc-windows-gnu -p raysab3d-win32 --example windows_desktop
cargo test --target x86_64-pc-windows-gnu -p raysab3d-core -p raysab3d-fb -p raysab3d-win32 --no-run
```

#### Building natively on Windows

```powershell
cargo test --workspace --exclude raysab3d-x11
cargo run --release -p raysab3d-win32 --example windows_desktop
```

### 3. Bare-Metal / `no_std` Targets

`raysab3d-core` and `raysab3d-fb` are `#![no_std]` crates (requiring only `alloc`). They can be compiled for freestanding targets such as `x86_64-unknown-none`:

```bash
rustup target add x86_64-unknown-none
cargo check --target x86_64-unknown-none -p raysab3d-core -p raysab3d-fb
```

Minimal bare-metal integration using `raysab3d_fb::FrameContext`:

```rust
use raysab3d_core::scene::{Camera3D, Transform3D, Window3D};
use raysab3d_core::math::{Vec2, Vec3};
use raysab3d_fb::{FrameContext, FramebufferTarget, PixelFormat};

// Wrap a raw linear framebuffer pointer (e.g. from UEFI GOP or Limine)
let mut target = unsafe {
    FramebufferTarget::from_raw_u32_ptr(fb_ptr, width, height, stride_pixels, PixelFormat::Xrgb8888)
};

let mut ctx = FrameContext::new(Camera3D::default());
ctx.scene.add_window(Window3D::new(
    "Kernel Monitor",
    Transform3D::from_position(Vec3::ZERO),
    Vec2::new(320.0, 200.0),
));

ctx.present(&mut target, [16, 20, 28, 255], |_id, ui| {
    ui.label("Merhaba, bare-metal 3D!");
    let _ = ui.button("Tamam");
});
```
