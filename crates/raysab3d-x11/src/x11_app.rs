use std::ffi::CString;
use std::mem::MaybeUninit;
use std::os::raw::{c_char, c_int, c_long, c_uchar, c_uint, c_void};
use std::ptr;

use raysab3d_core::input::{InputEvent, KeyCode, Modifiers, MouseButton};
use x11_dl::{glx, keysym, xlib};

const GLX_RGBA: c_int = 4;
const GLX_DOUBLEBUFFER: c_int = 5;
const GLX_RED_SIZE: c_int = 8;
const GLX_GREEN_SIZE: c_int = 9;
const GLX_BLUE_SIZE: c_int = 10;
const GLX_ALPHA_SIZE: c_int = 11;
const GLX_DEPTH_SIZE: c_int = 12;
const GLX_STENCIL_SIZE: c_int = 13;
const GLX_X_RENDERABLE: c_int = 0x8012;
const GLX_DRAWABLE_TYPE: c_int = 0x8010;
const GLX_WINDOW_BIT: c_int = 0x0000_0001;
const GLX_RENDER_TYPE: c_int = 0x8011;
const GLX_RGBA_BIT: c_int = 0x0000_0001;
const GLX_X_VISUAL_TYPE: c_int = 0x22;
const GLX_TRUE_COLOR: c_int = 0x8002;

const GLX_CONTEXT_MAJOR_VERSION_ARB: c_int = 0x2091;
const GLX_CONTEXT_MINOR_VERSION_ARB: c_int = 0x2092;
const GLX_CONTEXT_PROFILE_MASK_ARB: c_int = 0x9126;
const GLX_CONTEXT_CORE_PROFILE_BIT_ARB: c_int = 0x0000_0001;

type GlXCreateContextAttribsArbProc = unsafe extern "C" fn(
    dpy: *mut xlib::Display,
    config: glx::GLXFBConfig,
    share_context: glx::GLXContext,
    direct: xlib::Bool,
    attrib_list: *const c_int,
) -> glx::GLXContext;

#[derive(Debug)]
pub enum X11Error {
    LibraryLoad(String),
    OpenDisplayFailed,
    NoMatchingFbConfig,
    NoVisualInfo,
    CreateContextFailed,
    MakeCurrentFailed,
    GlContextInit(String),
}

impl std::fmt::Display for X11Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            X11Error::LibraryLoad(e) => write!(f, "failed to load X11/GLX library: {e}"),
            X11Error::OpenDisplayFailed => write!(f, "failed to open X11 display"),
            X11Error::NoMatchingFbConfig => write!(f, "no matching GLX FBConfig found"),
            X11Error::NoVisualInfo => write!(f, "glXGetVisualFromFBConfig returned null"),
            X11Error::CreateContextFailed => write!(f, "failed to create OpenGL 3.3 Core context"),
            X11Error::MakeCurrentFailed => write!(f, "glXMakeCurrent failed"),
            X11Error::GlContextInit(e) => write!(f, "failed to initialize glow context: {e}"),
        }
    }
}

impl std::error::Error for X11Error {}

pub struct X11App {
    xlib: xlib::Xlib,
    glx: glx::Glx,
    display: *mut xlib::Display,
    root: xlib::Window,
    window: xlib::Window,
    colormap: xlib::Colormap,
    glx_context: glx::GLXContext,
    wm_delete_window: xlib::Atom,
    net_wm_state: xlib::Atom,
    net_wm_state_fullscreen: xlib::Atom,
    width: u32,
    height: u32,
    is_fullscreen: bool,
    should_close: bool,
}

impl X11App {
    pub fn new(title: &str, width: u32, height: u32) -> Result<(Self, glow::Context), X11Error> {
        let xlib = xlib::Xlib::open().map_err(|e| X11Error::LibraryLoad(format!("{e:?}")))?;
        let glx = glx::Glx::open().map_err(|e| X11Error::LibraryLoad(format!("{e:?}")))?;

        unsafe {
            let display = (xlib.XOpenDisplay)(ptr::null());
            if display.is_null() {
                return Err(X11Error::OpenDisplayFailed);
            }

            let screen = (xlib.XDefaultScreen)(display);
            let root = (xlib.XRootWindow)(display, screen);

            #[rustfmt::skip]
            let fb_attribs: [c_int; 23] = [
                GLX_X_RENDERABLE, 1,
                GLX_DRAWABLE_TYPE, GLX_WINDOW_BIT,
                GLX_RENDER_TYPE, GLX_RGBA_BIT,
                GLX_X_VISUAL_TYPE, GLX_TRUE_COLOR,
                GLX_RED_SIZE, 8,
                GLX_GREEN_SIZE, 8,
                GLX_BLUE_SIZE, 8,
                GLX_ALPHA_SIZE, 8,
                GLX_DEPTH_SIZE, 24,
                GLX_STENCIL_SIZE, 8,
                GLX_DOUBLEBUFFER, 1,
                0,
            ];

            let mut fb_count: c_int = 0;
            let fb_configs = (glx.glXChooseFBConfig)(
                display,
                screen,
                fb_attribs.as_ptr(),
                &mut fb_count,
            );
            if fb_configs.is_null() || fb_count <= 0 {
                (xlib.XCloseDisplay)(display);
                return Err(X11Error::NoMatchingFbConfig);
            }

            let fb_config = *fb_configs;
            (xlib.XFree)(fb_configs as *mut c_void);

            let visual_info = (glx.glXGetVisualFromFBConfig)(display, fb_config);
            if visual_info.is_null() {
                (xlib.XCloseDisplay)(display);
                return Err(X11Error::NoVisualInfo);
            }

            let colormap = (xlib.XCreateColormap)(
                display,
                root,
                (*visual_info).visual,
                xlib::AllocNone,
            );

            let mut swa: xlib::XSetWindowAttributes = std::mem::zeroed();
            swa.colormap = colormap;
            swa.event_mask = xlib::ExposureMask
                | xlib::KeyPressMask
                | xlib::KeyReleaseMask
                | xlib::ButtonPressMask
                | xlib::ButtonReleaseMask
                | xlib::PointerMotionMask
                | xlib::StructureNotifyMask;

            let win_w = width.max(1) as c_uint;
            let win_h = height.max(1) as c_uint;

            let window = (xlib.XCreateWindow)(
                display,
                root,
                0,
                0,
                win_w,
                win_h,
                0,
                (*visual_info).depth,
                xlib::InputOutput as c_uint,
                (*visual_info).visual,
                xlib::CWColormap | xlib::CWEventMask,
                &mut swa,
            );
            (xlib.XFree)(visual_info as *mut c_void);

            let c_title = CString::new(title).unwrap_or_else(|_| CString::new("raysab3d").unwrap());
            (xlib.XStoreName)(display, window, c_title.as_ptr());

            let delete_atom_name = CString::new("WM_DELETE_WINDOW").unwrap();
            let mut wm_delete_window = (xlib.XInternAtom)(display, delete_atom_name.as_ptr(), 0);
            (xlib.XSetWMProtocols)(display, window, &mut wm_delete_window, 1);

            let net_wm_state_name = CString::new("_NET_WM_STATE").unwrap();
            let net_wm_state = (xlib.XInternAtom)(display, net_wm_state_name.as_ptr(), 0);
            let net_wm_state_fs_name = CString::new("_NET_WM_STATE_FULLSCREEN").unwrap();
            let net_wm_state_fullscreen =
                (xlib.XInternAtom)(display, net_wm_state_fs_name.as_ptr(), 0);

            (xlib.XMapWindow)(display, window);
            (xlib.XFlush)(display);

            // Create OpenGL 3.3 Core context via glXCreateContextAttribsARB
            let proc_name = CString::new("glXCreateContextAttribsARB").unwrap();
            let create_ctx_ptr =
                (glx.glXGetProcAddressARB)(proc_name.as_ptr() as *const c_uchar);

            let glx_context = if let Some(func_ptr) = create_ctx_ptr {
                let create_ctx_attribs: GlXCreateContextAttribsArbProc =
                    std::mem::transmute(func_ptr);
                let ctx_attribs: [c_int; 7] = [
                    GLX_CONTEXT_MAJOR_VERSION_ARB,
                    3,
                    GLX_CONTEXT_MINOR_VERSION_ARB,
                    3,
                    GLX_CONTEXT_PROFILE_MASK_ARB,
                    GLX_CONTEXT_CORE_PROFILE_BIT_ARB,
                    0,
                ];
                let ctx = create_ctx_attribs(
                    display,
                    fb_config,
                    ptr::null_mut(),
                    1,
                    ctx_attribs.as_ptr(),
                );
                if ctx.is_null() {
                    (glx.glXCreateNewContext)(
                        display,
                        fb_config,
                        GLX_RGBA,
                        ptr::null_mut(),
                        1,
                    )
                } else {
                    ctx
                }
            } else {
                (glx.glXCreateNewContext)(display, fb_config, GLX_RGBA, ptr::null_mut(), 1)
            };

            if glx_context.is_null() {
                (xlib.XDestroyWindow)(display, window);
                (xlib.XFreeColormap)(display, colormap);
                (xlib.XCloseDisplay)(display);
                return Err(X11Error::CreateContextFailed);
            }

            if (glx.glXMakeCurrent)(display, window, glx_context) == 0 {
                (glx.glXDestroyContext)(display, glx_context);
                (xlib.XDestroyWindow)(display, window);
                (xlib.XFreeColormap)(display, colormap);
                (xlib.XCloseDisplay)(display);
                return Err(X11Error::MakeCurrentFailed);
            }

            let gl = glow::Context::from_loader_function(|s| {
                let Ok(cname) = CString::new(s) else {
                    return ptr::null();
                };
                match (glx.glXGetProcAddressARB)(cname.as_ptr() as *const c_uchar) {
                    Some(f) => f as *const c_void,
                    None => ptr::null(),
                }
            });

            let app = Self {
                xlib,
                glx,
                display,
                root,
                window,
                colormap,
                glx_context,
                wm_delete_window,
                net_wm_state,
                net_wm_state_fullscreen,
                width: width.max(1),
                height: height.max(1),
                is_fullscreen: false,
                should_close: false,
            };

            Ok((app, gl))
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn should_close(&self) -> bool {
        self.should_close
    }

    pub fn request_close(&mut self) {
        self.should_close = true;
    }

    pub fn is_fullscreen(&self) -> bool {
        self.is_fullscreen
    }

    pub fn toggle_fullscreen(&mut self) {
        self.is_fullscreen = !self.is_fullscreen;
        if self.net_wm_state == 0 || self.net_wm_state_fullscreen == 0 {
            return;
        }
        // _NET_WM_STATE_REMOVE = 0, _NET_WM_STATE_ADD = 1
        let action: c_long = if self.is_fullscreen { 1 } else { 0 };
        unsafe {
            let mut xev: xlib::XEvent = std::mem::zeroed();
            xev.client_message.type_ = xlib::ClientMessage;
            xev.client_message.serial = 0;
            xev.client_message.send_event = 1;
            xev.client_message.display = self.display;
            xev.client_message.window = self.window;
            xev.client_message.message_type = self.net_wm_state;
            xev.client_message.format = 32;
            xev.client_message.data.set_long(0, action);
            xev.client_message
                .data
                .set_long(1, self.net_wm_state_fullscreen as c_long);
            xev.client_message.data.set_long(2, 0);
            xev.client_message.data.set_long(3, 1);
            xev.client_message.data.set_long(4, 0);
            (self.xlib.XSendEvent)(
                self.display,
                self.root,
                0,
                xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask,
                &mut xev,
            );
            (self.xlib.XFlush)(self.display);
        }
    }

    pub fn swap_buffers(&self) {
        unsafe {
            (self.glx.glXSwapBuffers)(self.display, self.window);
        }
    }

    pub fn poll_events(&mut self) -> Vec<InputEvent> {
        let mut events = Vec::new();
        unsafe {
            while (self.xlib.XPending)(self.display) > 0 {
                let mut xev = MaybeUninit::<xlib::XEvent>::uninit();
                (self.xlib.XNextEvent)(self.display, xev.as_mut_ptr());
                let xev = xev.assume_init();

                match xev.get_type() {
                    xlib::ClientMessage => {
                        let cm: xlib::XClientMessageEvent = From::from(xev);
                        if cm.data.get_long(0) as xlib::Atom == self.wm_delete_window {
                            self.should_close = true;
                        }
                    }
                    xlib::ConfigureNotify => {
                        let cfg: xlib::XConfigureEvent = From::from(xev);
                        let new_w = (cfg.width.max(0)) as u32;
                        let new_h = (cfg.height.max(0)) as u32;
                        if new_w != self.width || new_h != self.height {
                            self.width = new_w;
                            self.height = new_h;
                            events.push(InputEvent::Resize {
                                width: new_w,
                                height: new_h,
                            });
                        }
                    }
                    xlib::MotionNotify => {
                        let mot: xlib::XMotionEvent = From::from(xev);
                        events.push(InputEvent::PointerMove {
                            x: mot.x as f32,
                            y: mot.y as f32,
                        });
                    }
                    xlib::ButtonPress => {
                        let btn: xlib::XButtonEvent = From::from(xev);
                        events.push(InputEvent::PointerMove {
                            x: btn.x as f32,
                            y: btn.y as f32,
                        });
                        match btn.button {
                            1 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Left,
                                pressed: true,
                            }),
                            2 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Middle,
                                pressed: true,
                            }),
                            3 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Right,
                                pressed: true,
                            }),
                            4 => events.push(InputEvent::Scroll { dx: 0.0, dy: 1.0 }),
                            5 => events.push(InputEvent::Scroll { dx: 0.0, dy: -1.0 }),
                            6 => events.push(InputEvent::Scroll { dx: -1.0, dy: 0.0 }),
                            7 => events.push(InputEvent::Scroll { dx: 1.0, dy: 0.0 }),
                            _ => {}
                        }
                    }
                    xlib::ButtonRelease => {
                        let btn: xlib::XButtonEvent = From::from(xev);
                        match btn.button {
                            1 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Left,
                                pressed: false,
                            }),
                            2 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Middle,
                                pressed: false,
                            }),
                            3 => events.push(InputEvent::PointerButton {
                                button: MouseButton::Right,
                                pressed: false,
                            }),
                            _ => {}
                        }
                    }
                    xlib::KeyPress | xlib::KeyRelease => {
                        let pressed = xev.get_type() == xlib::KeyPress;
                        let mut key_ev: xlib::XKeyEvent = From::from(xev);
                        let modifiers = translate_modifiers(key_ev.state);

                        let mut buf = [0u8; 32];
                        let mut ks: xlib::KeySym = 0;
                        let len = (self.xlib.XLookupString)(
                            &mut key_ev,
                            buf.as_mut_ptr() as *mut c_char,
                            buf.len() as c_int,
                            &mut ks,
                            ptr::null_mut(),
                        );

                        if pressed && ks as u32 == keysym::XK_F11 {
                            self.toggle_fullscreen();
                        }

                        let key = translate_keysym(ks as u32);
                        events.push(InputEvent::Key {
                            key,
                            pressed,
                            modifiers,
                        });

                        if pressed {
                            if let Some(ch) = keysym_to_char(ks as u32) {
                                if !ch.is_control() {
                                    events.push(InputEvent::Char(ch));
                                }
                            } else if len > 0 {
                                if let Ok(s) = std::str::from_utf8(&buf[..len as usize]) {
                                    for ch in s.chars() {
                                        if !ch.is_control() {
                                            events.push(InputEvent::Char(ch));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        events
    }
}

impl Drop for X11App {
    fn drop(&mut self) {
        unsafe {
            (self.glx.glXMakeCurrent)(self.display, 0, ptr::null_mut());
            (self.glx.glXDestroyContext)(self.display, self.glx_context);
            (self.xlib.XDestroyWindow)(self.display, self.window);
            (self.xlib.XFreeColormap)(self.display, self.colormap);
            (self.xlib.XCloseDisplay)(self.display);
        }
    }
}

fn translate_modifiers(state: c_uint) -> Modifiers {
    Modifiers {
        shift: (state & xlib::ShiftMask) != 0,
        ctrl: (state & xlib::ControlMask) != 0,
        alt: (state & xlib::Mod1Mask) != 0,
    }
}

fn translate_keysym(ks: u32) -> KeyCode {
    match ks {
        keysym::XK_Escape => KeyCode::Escape,
        keysym::XK_Return | keysym::XK_KP_Enter => KeyCode::Enter,
        keysym::XK_space => KeyCode::Space,
        keysym::XK_BackSpace => KeyCode::Backspace,
        keysym::XK_Tab | keysym::XK_ISO_Left_Tab => KeyCode::Tab,
        keysym::XK_Left => KeyCode::Left,
        keysym::XK_Right => KeyCode::Right,
        keysym::XK_Up => KeyCode::Up,
        keysym::XK_Down => KeyCode::Down,
        0x21..=0x7e => {
            if let Some(ch) = char::from_u32(ks) {
                KeyCode::Char(ch)
            } else {
                KeyCode::Unknown
            }
        }
        _ => KeyCode::Unknown,
    }
}

pub fn keysym_to_char(ks: u32) -> Option<char> {
    match ks {
        0x0020..=0x007e | 0x00a0..=0x00ff => char::from_u32(ks),
        // Turkish X11 keysyms (Latin-5 / ISO-8859-9)
        0x02bb => Some('ğ'),
        0x02ab => Some('Ğ'),
        0x02b9 => Some('ı'),
        0x02a9 => Some('İ'),
        0x01ba => Some('ş'),
        0x01aa => Some('Ş'),
        // Direct Unicode keysym (0x0100_0000 | codepoint)
        0x0100_0000..=0x0110_ffff => char::from_u32(ks - 0x0100_0000),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_modifiers() {
        let m = translate_modifiers(xlib::ShiftMask | xlib::Mod1Mask);
        assert!(m.shift);
        assert!(!m.ctrl);
        assert!(m.alt);

        let none = translate_modifiers(0);
        assert!(!none.shift && !none.ctrl && !none.alt);
    }

    #[test]
    fn test_translate_keysym() {
        assert_eq!(translate_keysym(keysym::XK_Escape), KeyCode::Escape);
        assert_eq!(translate_keysym(keysym::XK_Return), KeyCode::Enter);
        assert_eq!(translate_keysym(keysym::XK_space), KeyCode::Space);
        assert_eq!(translate_keysym(keysym::XK_BackSpace), KeyCode::Backspace);
        assert_eq!(translate_keysym(keysym::XK_Tab), KeyCode::Tab);
        assert_eq!(translate_keysym(keysym::XK_Left), KeyCode::Left);
        assert_eq!(translate_keysym(keysym::XK_Right), KeyCode::Right);
        assert_eq!(translate_keysym(keysym::XK_Up), KeyCode::Up);
        assert_eq!(translate_keysym(keysym::XK_Down), KeyCode::Down);
        assert_eq!(translate_keysym(b'a' as u32), KeyCode::Char('a'));
        assert_eq!(translate_keysym(0xFFFF_FFFF), KeyCode::Unknown);
    }

    #[test]
    fn test_keysym_to_char_turkish() {
        assert_eq!(keysym_to_char(0x02bb), Some('ğ'));
        assert_eq!(keysym_to_char(0x02ab), Some('Ğ'));
        assert_eq!(keysym_to_char(0x02b9), Some('ı'));
        assert_eq!(keysym_to_char(0x02a9), Some('İ'));
        assert_eq!(keysym_to_char(0x01ba), Some('ş'));
        assert_eq!(keysym_to_char(0x01aa), Some('Ş'));
        assert_eq!(keysym_to_char(0x00e7), Some('ç'));
        assert_eq!(keysym_to_char(0x0100_011f), Some('ğ'));
    }
}
