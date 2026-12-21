use alloc::string::String;
use alloc::vec::Vec;
use core::ops::{BitAnd, BitOr};

use crate::input::{InputEvent, InputState, MouseButton};
use crate::math::{Mat4, Quat, Ray, RayHit, Vec2, Vec3};
use crate::render::{DrawList3D, Vertex3D};
use crate::ui::{UiContext, UiTheme};

const LOGICAL_TO_WORLD_SCALE: f32 = 0.005;
const TITLE_BAR_HEIGHT: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y_rad: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 3.5),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y_rad: 60.0 * core::f32::consts::PI / 180.0,
            near: 0.1,
            far: 100.0,
        }
    }
}

impl Camera3D {
    pub fn new(
        position: Vec3,
        target: Vec3,
        up: Vec3,
        fov_y_rad: f32,
        near: f32,
        far: f32,
    ) -> Self {
        Self {
            position,
            target,
            up,
            fov_y_rad,
            near,
            far,
        }
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.target, self.up)
    }

    pub fn proj_matrix(&self, viewport: (u32, u32)) -> Mat4 {
        if viewport.0 == 0 || viewport.1 == 0 {
            return Mat4::IDENTITY;
        }
        let aspect = viewport.0 as f32 / viewport.1 as f32;
        Mat4::perspective_rh_gl(self.fov_y_rad, aspect, self.near, self.far)
    }

    pub fn view_proj_matrix(&self, viewport: (u32, u32)) -> Mat4 {
        self.proj_matrix(viewport).mul_mat4(&self.view_matrix())
    }

    pub fn screen_to_ray(&self, screen_x: f32, screen_y: f32, viewport: (u32, u32)) -> Option<Ray> {
        if viewport.0 == 0 || viewport.1 == 0 {
            return None;
        }
        let ndc_x = (2.0 * screen_x / viewport.0 as f32) - 1.0;
        let ndc_y = 1.0 - (2.0 * screen_y / viewport.1 as f32);

        let inv_vp = self.view_proj_matrix(viewport).inverse()?;
        let far_world = inv_vp.transform_point3(Vec3::new(ndc_x, ndc_y, 1.0));
        let dir = (far_world - self.position).normalize_or_zero();
        if dir.length_squared() < 1e-8 {
            return None;
        }
        Some(Ray::new(self.position, dir))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform3D {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform3D {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform3D {
    pub fn new(position: Vec3, rotation: Quat, scale: Vec3) -> Self {
        Self {
            position,
            rotation,
            scale,
        }
    }

    pub fn from_position(position: Vec3) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }

    #[inline]
    pub fn right(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::X).normalize_or_zero()
    }

    #[inline]
    pub fn up(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::Y).normalize_or_zero()
    }

    #[inline]
    pub fn normal(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::Z).normalize_or_zero()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const VISIBLE: Self = Self(1 << 0);
    pub const DRAGGABLE: Self = Self(1 << 1);
    pub const RESIZABLE: Self = Self(1 << 2);
    pub const DECORATED: Self = Self(1 << 3);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl Default for WindowFlags {
    fn default() -> Self {
        Self::VISIBLE | Self::DRAGGABLE | Self::DECORATED
    }
}

impl BitOr for WindowFlags {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for WindowFlags {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

#[derive(Debug, Clone)]
pub struct Window3D {
    pub id: WindowId,
    pub title: String,
    pub transform: Transform3D,
    pub logical_size: Vec2,
    pub flags: WindowFlags,
    pub z_bias: f32,
}

impl Window3D {
    pub fn new(title: impl Into<String>, transform: Transform3D, logical_size: Vec2) -> Self {
        Self {
            id: WindowId(0),
            title: title.into(),
            transform,
            logical_size,
            flags: WindowFlags::default(),
            z_bias: 0.0,
        }
    }

    pub fn world_half_size(&self) -> Vec2 {
        Vec2::new(
            self.logical_size.x * LOGICAL_TO_WORLD_SCALE * 0.5 * self.transform.scale.x,
            self.logical_size.y * LOGICAL_TO_WORLD_SCALE * 0.5 * self.transform.scale.y,
        )
    }

    pub fn raycast(&self, ray: &Ray) -> Option<RayHit> {
        if !self.flags.contains(WindowFlags::VISIBLE) {
            return None;
        }
        let half = self.world_half_size();
        ray.intersect_quad(
            self.transform.position,
            self.transform.right(),
            self.transform.up(),
            half,
        )
    }
}

pub struct Scene {
    pub camera: Camera3D,
    pub windows: Vec<Window3D>,
    pub focused_window: Option<WindowId>,
    pub hovered_window: Option<WindowId>,
    pub hovered_local_pos: Option<Vec2>,
    pub input: InputState,
    pub theme: UiTheme,
    next_window_id: u32,
    dragging_window: Option<WindowId>,
    drag_distance: f32,
    drag_offset: Vec3,
}

impl Scene {
    pub fn new(camera: Camera3D) -> Self {
        Self {
            camera,
            windows: Vec::new(),
            focused_window: None,
            hovered_window: None,
            hovered_local_pos: None,
            input: InputState::new(),
            theme: UiTheme::default(),
            next_window_id: 1,
            dragging_window: None,
            drag_distance: 0.0,
            drag_offset: Vec3::ZERO,
        }
    }

    pub fn add_window(&mut self, mut window: Window3D) -> WindowId {
        let id = WindowId(self.next_window_id);
        self.next_window_id += 1;
        window.id = id;
        self.windows.push(window);
        if self.focused_window.is_none() {
            self.focused_window = Some(id);
        }
        id
    }

    pub fn get_window(&self, id: WindowId) -> Option<&Window3D> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn get_window_mut(&mut self, id: WindowId) -> Option<&mut Window3D> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    pub fn raycast_windows(&self, ray: &Ray) -> Option<(WindowId, RayHit)> {
        let mut best: Option<(WindowId, RayHit)> = None;
        for w in &self.windows {
            if let Some(hit) = w.raycast(ray) {
                let effective_dist = hit.distance - w.z_bias;
                match best {
                    None => best = Some((w.id, hit)),
                    Some((_, best_hit)) => {
                        if effective_dist < best_hit.distance {
                            best = Some((w.id, hit));
                        }
                    }
                }
            }
        }
        best
    }

    pub fn handle_event(&mut self, event: &InputEvent, viewport: (u32, u32)) {
        self.input.apply_event(event);

        match *event {
            InputEvent::PointerMove { x, y } => {
                if let Some(drag_id) = self.dragging_window {
                    if let Some(ray) = self.camera.screen_to_ray(x, y, viewport) {
                        let new_hit = ray.point_at(self.drag_distance);
                        let offset = self.drag_offset;
                        if let Some(w) = self.get_window_mut(drag_id) {
                            w.transform.position = new_hit + offset;
                        }
                    }
                }
                self.update_hover(x, y, viewport);
            }
            InputEvent::PointerButton {
                button: MouseButton::Left,
                pressed: true,
            } => {
                let pos = self.input.pointer_pos;
                self.update_hover(pos.x, pos.y, viewport);
                if let Some(hit_id) = self.hovered_window {
                    self.focused_window = Some(hit_id);
                    if let Some(local) = self.hovered_local_pos {
                        let drag_info = self.get_window(hit_id).and_then(|w| {
                            if w.flags.contains(WindowFlags::DRAGGABLE)
                                && w.flags.contains(WindowFlags::DECORATED)
                                && local.y <= TITLE_BAR_HEIGHT
                            {
                                self.camera.screen_to_ray(pos.x, pos.y, viewport).and_then(|ray| {
                                    w.raycast(&ray).map(|hit| {
                                        let hit_point = ray.point_at(hit.distance);
                                        (hit.distance, w.transform.position - hit_point)
                                    })
                                })
                            } else {
                                None
                            }
                        });
                        if let Some((dist, offset)) = drag_info {
                            self.dragging_window = Some(hit_id);
                            self.drag_distance = dist;
                            self.drag_offset = offset;
                        }
                    }
                }
            }
            InputEvent::PointerButton {
                button: MouseButton::Left,
                pressed: false,
            } => {
                self.dragging_window = None;
            }
            _ => {}
        }
    }

    fn update_hover(&mut self, screen_x: f32, screen_y: f32, viewport: (u32, u32)) {
        if let Some(ray) = self.camera.screen_to_ray(screen_x, screen_y, viewport) {
            if let Some((id, hit)) = self.raycast_windows(&ray) {
                self.hovered_window = Some(id);
                if let Some(w) = self.get_window(id) {
                    self.hovered_local_pos = Some(Vec2::new(
                        hit.uv.x * w.logical_size.x,
                        hit.uv.y * w.logical_size.y,
                    ));
                    return;
                }
            }
        }
        self.hovered_window = None;
        self.hovered_local_pos = None;
    }

    pub fn render_windows<F>(
        &mut self,
        viewport: (u32, u32),
        draw_list: &mut DrawList3D,
        mut ui_fn: F,
    ) where
        F: FnMut(WindowId, &mut UiContext),
    {
        if viewport.0 == 0 || viewport.1 == 0 {
            return;
        }

        let vp = self.camera.view_proj_matrix(viewport);

        for window in &self.windows {
            if !window.flags.contains(WindowFlags::VISIBLE) {
                continue;
            }
            if window.logical_size.x <= 0.0 || window.logical_size.y <= 0.0 {
                continue;
            }

            let pointer_local = if self.hovered_window == Some(window.id) {
                self.hovered_local_pos
            } else {
                None
            };

            let mut ui = UiContext::new(
                window.logical_size,
                pointer_local,
                self.input.left_down,
                self.input.left_pressed,
                self.theme,
            );

            let focused = self.focused_window == Some(window.id);
            let decorated = window.flags.contains(WindowFlags::DECORATED);
            ui.draw_window_chrome(&window.title, focused, decorated);
            ui_fn(window.id, &mut ui);

            let half = window.world_half_size();
            let right = window.transform.right();
            let up = window.transform.up();
            let normal = window.transform.normal();
            let center = window.transform.position;

            for quad in &ui.draw_list.quads {
                let u0 = (quad.rect.x / window.logical_size.x) * 2.0 - 1.0;
                let u1 = ((quad.rect.x + quad.rect.w) / window.logical_size.x) * 2.0 - 1.0;
                let v0 = 1.0 - (quad.rect.y / window.logical_size.y) * 2.0;
                let v1 = 1.0 - ((quad.rect.y + quad.rect.h) / window.logical_size.y) * 2.0;

                // Slight normal offset per UI layer to prevent Z-fighting.
                let z_off = normal * (quad.layer as f32 * 0.0005);

                let p0 = center + right * (u0 * half.x) + up * (v0 * half.y) + z_off;
                let p1 = center + right * (u1 * half.x) + up * (v0 * half.y) + z_off;
                let p2 = center + right * (u1 * half.x) + up * (v1 * half.y) + z_off;
                let p3 = center + right * (u0 * half.x) + up * (v1 * half.y) + z_off;

                let c0 = vp.mul_vec4(p0.extend(1.0));
                let c1 = vp.mul_vec4(p1.extend(1.0));
                let c2 = vp.mul_vec4(p2.extend(1.0));
                let c3 = vp.mul_vec4(p3.extend(1.0));

                if c0.w <= 0.001 || c1.w <= 0.001 || c2.w <= 0.001 || c3.w <= 0.001 {
                    continue;
                }

                let ndc0 = [c0.x / c0.w, c0.y / c0.w, c0.z / c0.w];
                let ndc1 = [c1.x / c1.w, c1.y / c1.w, c1.z / c1.w];
                let ndc2 = [c2.x / c2.w, c2.y / c2.w, c2.z / c2.w];
                let ndc3 = [c3.x / c3.w, c3.y / c3.w, c3.z / c3.w];

                let [tu0, tv0, tu1, tv1] = quad.uv;
                draw_list.push_quad(
                    quad.texture,
                    None,
                    Vertex3D::new(ndc0, [tu0, tv0], quad.color),
                    Vertex3D::new(ndc1, [tu1, tv0], quad.color),
                    Vertex3D::new(ndc2, [tu1, tv1], quad.color),
                    Vertex3D::new(ndc3, [tu0, tv1], quad.color),
                );
            }
        }
    }
}
