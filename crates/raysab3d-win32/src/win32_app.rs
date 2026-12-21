use std::cell::RefCell;
use std::ffi::{c_void, CString};
use std::ptr;
use std::rc::Rc;

use raysab3d_core::input::{InputEvent, MouseButton};

use crate::input_map::{build_modifiers, translate_vk, VK_CONTROL, VK_MENU, VK_SHIFT};

type HWND = *mut c_void;
type HDC = *mut c_void;
type HGLRC = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type ATOM = u16;
type BOOL = i32;

const CS_OWNDC: u32 = 0x0020;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
const WS_VISIBLE: u32 = 0x10000000;
const CW_USEDEFAULT: i32 = 0x80000000u32 as i32;
const PM_REMOVE: u32 = 0x0001;
const IDC_ARROW: usize = 32512;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_CLOSE: u32 = 0x0010;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;

const GWLP_USERDATA: i32 = -21;

const PFD_DRAW_TO_WINDOW: u32 = 0x00000004;
const PFD_SUPPORT_OPENGL: u32 = 0x00000020;
const PFD_DOUBLEBUFFER: u32 = 0x00000001;
const PFD_TYPE_RGBA: u8 = 0;
const PFD_MAIN_PLANE: u8 = 0;

const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x00000001;

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    hbr_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PIXELFORMATDESCRIPTOR {
    n_size: u16,
    n_version: u16,
    dw_flags: u32,
    i_pixel_type: u8,
    c_color_bits: u8,
    c_red_bits: u8,
    c_red_shift: u8,
    c_green_bits: u8,
    c_green_shift: u8,
    c_blue_bits: u8,
    c_blue_shift: u8,
    c_alpha_bits: u8,
    c_alpha_shift: u8,
    c_accum_bits: u8,
    c_accum_red_bits: u8,
    c_accum_green_bits: u8,
    c_accum_blue_bits: u8,
    c_accum_alpha_bits: u8,
    c_depth_bits: u8,
    c_stencil_bits: u8,
    c_aux_buffers: u8,
    i_layer_type: u8,
    b_reserved: u8,
    dw_layer_mask: u32,
    dw_visible_mask: u32,
    dw_damage_mask: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn LoadLibraryA(lp_lib_file_name: *const i8) -> HINSTANCE;
    fn GetProcAddress(h_module: HINSTANCE, lp_proc_name: *const i8) -> *const c_void;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: HWND,
        h_menu: *mut c_void,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn PeekMessageW(
        lp_msg: *mut MSG,
        hwnd: HWND,
        w_msg_filter_min: u32,
        w_msg_filter_max: u32,
        w_remove_msg: u32,
    ) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn AdjustWindowRect(lp_rect: *mut RECT, dw_style: u32, b_menu: BOOL) -> BOOL;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn SetWindowLongPtrW(hwnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, n_index: i32) -> isize;
    fn GetKeyState(n_virt_key: i32) -> i16;
}

#[link(name = "gdi32")]
extern "system" {
    fn ChoosePixelFormat(hdc: HDC, ppfd: *const PIXELFORMATDESCRIPTOR) -> i32;
    fn SetPixelFormat(hdc: HDC, format: i32, ppfd: *const PIXELFORMATDESCRIPTOR) -> BOOL;
    fn SwapBuffers(hdc: HDC) -> BOOL;
}

#[link(name = "opengl32")]
extern "system" {
    fn wglCreateContext(hdc: HDC) -> HGLRC;
    fn wglDeleteContext(hglrc: HGLRC) -> BOOL;
    fn wglMakeCurrent(hdc: HDC, hglrc: HGLRC) -> BOOL;
    fn wglGetProcAddress(lpsz_proc: *const i8) -> *const c_void;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct SharedState {
    events: Vec<InputEvent>,
    width: u32,
    height: u32,
    should_close: bool,
}

pub struct Win32App {
    hwnd: HWND,
    hdc: HDC,
    hglrc: HGLRC,
    state: Rc<RefCell<SharedState>>,
}

impl Win32App {
    pub fn new(title: &str, width: u32, height: u32) -> Result<(Self, glow::Context), String> {
        unsafe {
            let h_instance = GetModuleHandleW(ptr::null());
            let class_name = to_wide("Raysab3dWin32Class");
            let window_title = to_wide(title);

            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_OWNDC | CS_HREDRAW | CS_VREDRAW,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance,
                h_icon: ptr::null_mut(),
                h_cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: class_name.as_ptr(),
                h_icon_sm: ptr::null_mut(),
            };
            RegisterClassExW(&wc);

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: width.max(1) as i32,
                bottom: height.max(1) as i32,
            };
            let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            AdjustWindowRect(&mut rect, style, 0);

            let state = Rc::new(RefCell::new(SharedState {
                events: Vec::new(),
                width: width.max(1),
                height: height.max(1),
                should_close: false,
            }));

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_title.as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                ptr::null_mut(),
                ptr::null_mut(),
                h_instance,
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW failed".into());
            }

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::as_ptr(&state) as isize);

            let hdc = GetDC(hwnd);
            if hdc.is_null() {
                DestroyWindow(hwnd);
                return Err("GetDC failed".into());
            }

            let pfd = PIXELFORMATDESCRIPTOR {
                n_size: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
                n_version: 1,
                dw_flags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
                i_pixel_type: PFD_TYPE_RGBA,
                c_color_bits: 32,
                c_red_bits: 0,
                c_red_shift: 0,
                c_green_bits: 0,
                c_green_shift: 0,
                c_blue_bits: 0,
                c_blue_shift: 0,
                c_alpha_bits: 8,
                c_alpha_shift: 0,
                c_accum_bits: 0,
                c_accum_red_bits: 0,
                c_accum_green_bits: 0,
                c_accum_blue_bits: 0,
                c_accum_alpha_bits: 0,
                c_depth_bits: 24,
                c_stencil_bits: 8,
                c_aux_buffers: 0,
                i_layer_type: PFD_MAIN_PLANE,
                b_reserved: 0,
                dw_layer_mask: 0,
                dw_visible_mask: 0,
                dw_damage_mask: 0,
            };

            let pf = ChoosePixelFormat(hdc, &pfd);
            if pf == 0 || SetPixelFormat(hdc, pf, &pfd) == 0 {
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
                return Err("ChoosePixelFormat/SetPixelFormat failed".into());
            }

            let temp_ctx = wglCreateContext(hdc);
            if temp_ctx.is_null() {
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
                return Err("wglCreateContext failed".into());
            }
            wglMakeCurrent(hdc, temp_ctx);

            let create_attribs_name = CString::new("wglCreateContextAttribsARB").unwrap();
            let proc_ptr = wglGetProcAddress(create_attribs_name.as_ptr());
            let hglrc = if !proc_ptr.is_null() {
                type CreateContextAttribsFn =
                    unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
                let create_attribs: CreateContextAttribsFn = std::mem::transmute(proc_ptr);
                let attribs = [
                    WGL_CONTEXT_MAJOR_VERSION_ARB,
                    3,
                    WGL_CONTEXT_MINOR_VERSION_ARB,
                    3,
                    WGL_CONTEXT_PROFILE_MASK_ARB,
                    WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
                    0,
                ];
                let core_ctx = create_attribs(hdc, ptr::null_mut(), attribs.as_ptr());
                if !core_ctx.is_null() {
                    wglMakeCurrent(hdc, core_ctx);
                    wglDeleteContext(temp_ctx);
                    core_ctx
                } else {
                    temp_ctx
                }
            } else {
                temp_ctx
            };

            let opengl32_name = CString::new("opengl32.dll").unwrap();
            let opengl32_mod = LoadLibraryA(opengl32_name.as_ptr());

            let gl = glow::Context::from_loader_function(|name| {
                let Ok(cname) = CString::new(name) else {
                    return ptr::null();
                };
                let p = wglGetProcAddress(cname.as_ptr());
                if !p.is_null() && p as usize > 3 && p as isize != -1 {
                    return p;
                }
                if !opengl32_mod.is_null() {
                    return GetProcAddress(opengl32_mod, cname.as_ptr());
                }
                ptr::null()
            });

            Ok((
                Self {
                    hwnd,
                    hdc,
                    hglrc,
                    state,
                },
                gl,
            ))
        }
    }

    pub fn size(&self) -> (u32, u32) {
        let s = self.state.borrow();
        (s.width, s.height)
    }

    pub fn should_close(&self) -> bool {
        self.state.borrow().should_close
    }

    pub fn request_close(&mut self) {
        self.state.borrow_mut().should_close = true;
    }

    pub fn poll_events(&mut self) -> Vec<InputEvent> {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let mut s = self.state.borrow_mut();
        std::mem::take(&mut s.events)
    }

    pub fn swap_buffers(&self) {
        unsafe {
            SwapBuffers(self.hdc);
        }
    }
}

impl Drop for Win32App {
    fn drop(&mut self) {
        unsafe {
            wglMakeCurrent(ptr::null_mut(), ptr::null_mut());
            if !self.hglrc.is_null() {
                wglDeleteContext(self.hglrc);
            }
            if !self.hdc.is_null() && !self.hwnd.is_null() {
                ReleaseDC(self.hwnd, self.hdc);
            }
            if !self.hwnd.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe fn current_modifiers() -> raysab3d_core::input::Modifiers {
    let shift = (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
    let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
    let alt = (GetKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
    build_modifiers(shift, ctrl, alt)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SharedState>;
    if !ptr.is_null() {
        let state = &*ptr;
        match msg {
            WM_CLOSE | WM_DESTROY => {
                state.borrow_mut().should_close = true;
                return 0;
            }
            WM_SIZE => {
                let w = ((l_param & 0xFFFF) as u32).max(1);
                let h = (((l_param >> 16) & 0xFFFF) as u32).max(1);
                let mut s = state.borrow_mut();
                s.width = w;
                s.height = h;
                s.events.push(InputEvent::Resize { width: w, height: h });
                return 0;
            }
            WM_MOUSEMOVE => {
                let x = (l_param & 0xFFFF) as i16 as f32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as f32;
                state.borrow_mut().events.push(InputEvent::PointerMove { x, y });
                return 0;
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                state.borrow_mut().events.push(InputEvent::PointerButton {
                    button: MouseButton::Left,
                    pressed: msg == WM_LBUTTONDOWN,
                });
                return 0;
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {
                state.borrow_mut().events.push(InputEvent::PointerButton {
                    button: MouseButton::Right,
                    pressed: msg == WM_RBUTTONDOWN,
                });
                return 0;
            }
            WM_MBUTTONDOWN | WM_MBUTTONUP => {
                state.borrow_mut().events.push(InputEvent::PointerButton {
                    button: MouseButton::Middle,
                    pressed: msg == WM_MBUTTONDOWN,
                });
                return 0;
            }
            WM_MOUSEWHEEL => {
                let delta = ((w_param >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                state
                    .borrow_mut()
                    .events
                    .push(InputEvent::Scroll { dx: 0.0, dy: delta });
                return 0;
            }
            WM_KEYDOWN | WM_KEYUP => {
                let key = translate_vk(w_param as u32);
                let modifiers = current_modifiers();
                state.borrow_mut().events.push(InputEvent::Key {
                    key,
                    pressed: msg == WM_KEYDOWN,
                    modifiers,
                });
                return 0;
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(w_param as u32) {
                    if !ch.is_control() {
                        state.borrow_mut().events.push(InputEvent::Char(ch));
                    }
                }
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, w_param, l_param)
}
