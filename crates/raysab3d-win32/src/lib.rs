pub mod input_map;

#[cfg(windows)]
pub mod gl_renderer;
#[cfg(windows)]
pub mod win32_app;

#[cfg(windows)]
pub use gl_renderer::GlRenderer;
#[cfg(windows)]
pub use win32_app::Win32App;
