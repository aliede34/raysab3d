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

    /// Orbits the camera smoothly around `self.target` by `(delta_yaw, delta_pitch)` radians.
    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        let offset = self.position - self.target;
        let radius = offset.length();
        if radius < 1e-5 {
            return;
        }
        let yaw = libm::atan2f(offset.x, offset.z) + delta_yaw;
        let pitch = (libm::asinf((offset.y / radius).clamp(-0.999, 0.999)) + delta_pitch)
            .clamp(-1.45, 1.45);
        let cos_p = libm::cosf(pitch);
        self.position = self.target
            + Vec3::new(
                radius * cos_p * libm::sinf(yaw),
                radius * libm::sinf(pitch),
                radius * cos_p * libm::cosf(yaw),
            );
    }

    /// Pans both `self.position` and `self.target` in the camera's local XY plane.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let dist = (self.position - self.target).length().max(0.5);
        let forward = (self.target - self.position).normalize_or_zero();
        let right = forward.cross(self.up).normalize_or_zero();
        let cam_up = right.cross(forward).normalize_or_zero();
        let pan_vec = (right * (-delta_x) + cam_up * delta_y) * (dist * 0.002);
        self.position += pan_vec;
        self.target += pan_vec;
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
pub enum WindowEvent {
    Closed(WindowId),
    Minimized(WindowId),
    Restored(WindowId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const VISIBLE: Self = Self(1 << 0);
    pub const DRAGGABLE: Self = Self(1 << 1);
    pub const RESIZABLE: Self = Self(1 << 2);
    pub const DECORATED: Self = Self(1 << 3);
    pub const CLOSABLE: Self = Self(1 << 4);
    pub const MINIMIZED: Self = Self(1 << 5);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl Default for WindowFlags {
    fn default() -> Self {
        Self::VISIBLE | Self::DRAGGABLE | Self::DECORATED | Self::RESIZABLE | Self::CLOSABLE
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
    pub focus_anim: f32,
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
            focus_anim: 0.0,
        }
    }

    pub fn world_half_size(&self) -> Vec2 {
        Vec2::new(
            self.logical_size.x * LOGICAL_TO_WORLD_SCALE * 0.5 * self.transform.scale.x,
            self.logical_size.y * LOGICAL_TO_WORLD_SCALE * 0.5 * self.transform.scale.y,
        )
    }

    pub fn raycast(&self, ray: &Ray) -> Option<RayHit> {
        if !self.flags.contains(WindowFlags::VISIBLE) || self.flags.contains(WindowFlags::MINIMIZED) {
            return None;
        }
        let half = self.world_half_size();
        let center = self.transform.position + self.transform.normal() * (self.focus_anim * 0.12);
        ray.intersect_quad(
            center,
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
    resizing_window: Option<WindowId>,
    resize_start_local: Vec2,
    resize_start_size: Vec2,
    drag_distance: f32,
    drag_offset: Vec3,
    pending_events: Vec<WindowEvent>,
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
            resizing_window: None,
            resize_start_local: Vec2::ZERO,
            resize_start_size: Vec2::ZERO,
            drag_distance: 0.0,
            drag_offset: Vec3::ZERO,
            pending_events: Vec::new(),
        }
    }

    pub fn begin_frame(&mut self) {
        self.input.begin_frame();
    }

    pub fn update(&mut self, dt: f32) {
        let rate = (dt * 12.0).clamp(0.0, 1.0);
        for w in &mut self.windows {
            let target = if self.focused_window == Some(w.id) && !w.flags.contains(WindowFlags::MINIMIZED) {
                1.0
            } else {
                0.0
            };
            w.focus_anim += (target - w.focus_anim) * rate;
        }
    }

    pub fn take_window_events(&mut self) -> Vec<WindowEvent> {
        core::mem::take(&mut self.pending_events)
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

    pub fn remove_window(&mut self, id: WindowId) {
        self.windows.retain(|w| w.id != id);
        if self.focused_window == Some(id) {
            self.focused_window = self.windows.last().map(|w| w.id);
        }
        if self.hovered_window == Some(id) {
            self.hovered_window = None;
            self.hovered_local_pos = None;
        }
    }

    pub fn focus_window(&mut self, id: WindowId) {
        if let Some(w) = self.get_window_mut(id) {
            if w.flags.contains(WindowFlags::MINIMIZED) {
                w.flags.0 &= !WindowFlags::MINIMIZED.0;
                self.pending_events.push(WindowEvent::Restored(id));
            }
            self.focused_window = Some(id);
        }
    }

    pub fn toggle_minimize(&mut self, id: WindowId) {
        if let Some(w) = self.get_window_mut(id) {
            if w.flags.contains(WindowFlags::MINIMIZED) {
                w.flags.0 &= !WindowFlags::MINIMIZED.0;
                self.focused_window = Some(id);
                self.pending_events.push(WindowEvent::Restored(id));
            } else {
                w.flags.0 |= WindowFlags::MINIMIZED.0;
                if self.focused_window == Some(id) {
                    self.focused_window = None;
                }
                self.pending_events.push(WindowEvent::Minimized(id));
            }
        }
    }

    pub fn get_window(&self, id: WindowId) -> Option<&Window3D> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn get_window_mut(&mut self, id: WindowId) -> Option<&mut Window3D> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// Arranges all visible, non-minimized windows in a curved 3D arc facing the camera.
    pub fn arrange_arc_3d(&mut self, radius: f32, arc_radians: f32) {
        let indices: Vec<usize> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.flags.contains(WindowFlags::VISIBLE) && !w.flags.contains(WindowFlags::MINIMIZED)
            })
            .map(|(i, _)| i)
            .collect();
        let count = indices.len();
        if count == 0 {
            return;
        }

        let r = radius.max(0.5);
        let mut forward = self.camera.target - self.camera.position;
        forward.y = 0.0;
        let forward_xz = if forward.length_squared() > 1e-6 {
            forward.normalize_or_zero()
        } else {
            Vec3::new(0.0, 0.0, -1.0)
        };
        let right_xz = forward_xz.cross(Vec3::Y).normalize_or_zero();
        let arc_center = Vec3::new(self.camera.position.x, self.camera.target.y, self.camera.position.z);

        for (slot, &idx) in indices.iter().enumerate() {
            let t = if count == 1 {
                0.0
            } else {
                slot as f32 / (count - 1) as f32 - 0.5
            };
            let angle = t * arc_radians;
            let dir = (forward_xz * libm::cosf(angle) + right_xz * libm::sinf(angle)).normalize_or_zero();
            let pos = arc_center + dir * r;
            let yaw = libm::atan2f(-dir.x, -dir.z);
            let w = &mut self.windows[idx];
            w.transform.position = pos;
            w.transform.rotation = Quat::from_axis_angle(Vec3::Y, yaw);
            w.z_bias = 0.0;
        }
    }

    /// Arranges all visible, non-minimized windows in a clean 3D grid facing the camera.
    pub fn tile_windows(&mut self) {
        let indices: Vec<usize> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.flags.contains(WindowFlags::VISIBLE) && !w.flags.contains(WindowFlags::MINIMIZED)
            })
            .map(|(i, _)| i)
            .collect();
        let count = indices.len();
        if count == 0 {
            return;
        }

        let cols = (libm::ceilf(libm::sqrtf(count as f32)) as usize).max(1);
        let rows = count.div_ceil(cols);

        let mut max_w = 0.5f32;
        let mut max_h = 0.5f32;
        for &idx in &indices {
            let half = self.windows[idx].world_half_size();
            max_w = max_w.max(half.x * 2.0);
            max_h = max_h.max(half.y * 2.0);
        }
        let cell_w = max_w + 0.25;
        let cell_h = max_h + 0.25;

        let mut forward = self.camera.target - self.camera.position;
        forward.y = 0.0;
        let forward_xz = if forward.length_squared() > 1e-6 {
            forward.normalize_or_zero()
        } else {
            Vec3::new(0.0, 0.0, -1.0)
        };
        let right = forward_xz.cross(Vec3::Y).normalize_or_zero();
        let yaw = libm::atan2f(-forward_xz.x, -forward_xz.z);
        let rot = Quat::from_axis_angle(Vec3::Y, yaw);

        for (slot, &idx) in indices.iter().enumerate() {
            let col = slot % cols;
            let row = slot / cols;
            let ox = (col as f32 - (cols as f32 - 1.0) * 0.5) * cell_w;
            let oy = ((rows as f32 - 1.0) * 0.5 - row as f32) * cell_h;
            let w = &mut self.windows[idx];
            w.transform.position = self.camera.target + right * ox + Vec3::Y * oy;
            w.transform.rotation = rot;
            w.z_bias = 0.0;
        }
    }

    /// Arranges all visible, non-minimized windows in a stepped 3D cascade.
    pub fn cascade_windows(&mut self) {
        let indices: Vec<usize> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.flags.contains(WindowFlags::VISIBLE) && !w.flags.contains(WindowFlags::MINIMIZED)
            })
            .map(|(i, _)| i)
            .collect();
        let count = indices.len();
        if count == 0 {
            return;
        }

        let mut forward = self.camera.target - self.camera.position;
        forward.y = 0.0;
        let forward_xz = if forward.length_squared() > 1e-6 {
            forward.normalize_or_zero()
        } else {
            Vec3::new(0.0, 0.0, -1.0)
        };
        let right = forward_xz.cross(Vec3::Y).normalize_or_zero();
        let toward_cam = -forward_xz;
        let yaw = libm::atan2f(-forward_xz.x, -forward_xz.z);
        let rot = Quat::from_axis_angle(Vec3::Y, yaw);

        let step_x = 0.35;
        let step_y = -0.25;
        let step_z = 0.25;

        for (slot, &idx) in indices.iter().enumerate() {
            let offset = slot as f32 - (count as f32 - 1.0) * 0.5;
            let w = &mut self.windows[idx];
            w.transform.position = self.camera.target
                + right * (offset * step_x)
                + Vec3::Y * (offset * step_y)
                + toward_cam * (offset * step_z);
            w.transform.rotation = rot;
            w.z_bias = slot as f32 * 0.01;
        }
    }

    pub fn raycast_windows(&self, ray: &Ray) -> Option<(WindowId, RayHit)> {
        let mut best: Option<(WindowId, RayHit, f32)> = None;
        for w in &self.windows {
            if let Some(hit) = w.raycast(ray) {
                let effective_dist = hit.distance - w.z_bias;
                match best {
                    None => best = Some((w.id, hit, effective_dist)),
                    Some((_, _, best_eff)) => {
                        if effective_dist < best_eff {
                            best = Some((w.id, hit, effective_dist));
                        }
                    }
                }
            }
        }
        best.map(|(id, hit, _)| (id, hit))
    }

    pub fn handle_event(&mut self, event: &InputEvent, viewport: (u32, u32)) {
        let prev_pointer = self.input.pointer_pos;
        self.input.apply_event(event);

        match *event {
            InputEvent::PointerMove { x, y } => {
                if let Some(resize_id) = self.resizing_window {
                    if let Some(ray) = self.camera.screen_to_ray(x, y, viewport) {
                        let start_local = self.resize_start_local;
                        let start_size = self.resize_start_size;
                        if let Some(w) = self.get_window_mut(resize_id) {
                            let center = w.transform.position + w.transform.normal() * (w.focus_anim * 0.12);
                            let right = w.transform.right();
                            let up = w.transform.up();
                            let normal = w.transform.normal();
                            let denom = ray.dir.dot(normal);
                            if denom.abs() > 1e-6 {
                                let t = (center - ray.origin).dot(normal) / denom;
                                if t > 0.0 {
                                    let p = ray.point_at(t);
                                    let rel = p - center;
                                    let half = Vec2::new(
                                        start_size.x * LOGICAL_TO_WORLD_SCALE * 0.5 * w.transform.scale.x,
                                        start_size.y * LOGICAL_TO_WORLD_SCALE * 0.5 * w.transform.scale.y,
                                    );
                                    let u = (rel.dot(right) / half.x.max(1e-5) + 1.0) * 0.5;
                                    let v = (1.0 - rel.dot(up) / half.y.max(1e-5)) * 0.5;
                                    let cur_local = Vec2::new(u * start_size.x, v * start_size.y);
                                    let delta = cur_local - start_local;
                                    w.logical_size.x = (start_size.x + delta.x).max(160.0);
                                    w.logical_size.y = (start_size.y + delta.y).max(120.0);
                                }
                            }
                        }
                    }
                } else if let Some(drag_id) = self.dragging_window {
                    if let Some(ray) = self.camera.screen_to_ray(x, y, viewport) {
                        let new_hit = ray.point_at(self.drag_distance);
                        let offset = self.drag_offset;
                        if let Some(w) = self.get_window_mut(drag_id) {
                            w.transform.position = new_hit + offset;
                        }
                    }
                } else if self.input.right_down {
                    let delta = Vec2::new(x, y) - prev_pointer;
                    self.camera.orbit(-delta.x * 0.005, delta.y * 0.005);
                } else if self.input.middle_down {
                    let delta = Vec2::new(x, y) - prev_pointer;
                    self.camera.pan(delta.x, delta.y);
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
                        let mut close_clicked = false;
                        let mut min_clicked = false;
                        let mut resize_start: Option<Vec2> = None;

                        if let Some(w) = self.get_window(hit_id) {
                            let decorated = w.flags.contains(WindowFlags::DECORATED);
                            let closable = w.flags.contains(WindowFlags::CLOSABLE);
                            if decorated && closable && w.logical_size.x >= 70.0 {
                                if local.x >= w.logical_size.x - 24.0
                                    && local.x <= w.logical_size.x - 4.0
                                    && local.y >= 4.0
                                    && local.y <= 24.0
                                {
                                    close_clicked = true;
                                } else if local.x >= w.logical_size.x - 48.0
                                    && local.x <= w.logical_size.x - 28.0
                                    && local.y >= 4.0
                                    && local.y <= 24.0
                                {
                                    min_clicked = true;
                                }
                            }
                            if !close_clicked
                                && !min_clicked
                                && w.flags.contains(WindowFlags::RESIZABLE)
                                && local.x >= w.logical_size.x - 16.0
                                && local.y >= w.logical_size.y - 16.0
                            {
                                resize_start = Some(w.logical_size);
                            }
                        }

                        if close_clicked {
                            self.pending_events.push(WindowEvent::Closed(hit_id));
                            return;
                        }
                        if min_clicked {
                            self.toggle_minimize(hit_id);
                            return;
                        }
                        if let Some(start_sz) = resize_start {
                            self.resizing_window = Some(hit_id);
                            self.resize_start_local = local;
                            self.resize_start_size = start_sz;
                            return;
                        }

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
                self.resizing_window = None;
            }
            InputEvent::Scroll { dx: _, dy } if self.input.modifiers.ctrl => {
                if let Some(hovered_id) = self.hovered_window {
                    if let Some(w) = self.get_window_mut(hovered_id) {
                        let normal = w.transform.normal();
                        w.transform.position += normal * (dy * 0.15);
                    }
                }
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

        let mut order: Vec<(usize, f32)> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.flags.contains(WindowFlags::VISIBLE)
                    && !w.flags.contains(WindowFlags::MINIMIZED)
                    && w.logical_size.x > 0.0
                    && w.logical_size.y > 0.0
            })
            .map(|(i, w)| {
                let d2 = (w.transform.position - self.camera.position).length_squared() - w.z_bias;
                (i, d2)
            })
            .collect();
        order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));

        for (idx, _) in order {
            let window = &self.windows[idx];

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
            let ui_scroll = if self.input.modifiers.ctrl {
                Vec2::ZERO
            } else {
                self.input.scroll_delta
            };
            ui.set_input_extras(
                ui_scroll,
                &self.input.typed_chars,
                &self.input.pressed_keys,
                focused,
            );

            let decorated = window.flags.contains(WindowFlags::DECORATED);
            let closable = window.flags.contains(WindowFlags::CLOSABLE);
            let resizable = window.flags.contains(WindowFlags::RESIZABLE);
            ui.draw_window_chrome_ex(&window.title, focused, decorated, closable, resizable);
            ui_fn(window.id, &mut ui);

            let half = window.world_half_size();
            let right = window.transform.right();
            let up = window.transform.up();
            let normal = window.transform.normal();
            let center = window.transform.position + normal * (window.focus_anim * 0.12);

            let project_clip = |clip: Option<crate::ui::Rect>| -> Option<[f32; 4]> {
                let r = clip?;
                let cu0 = (r.x / window.logical_size.x) * 2.0 - 1.0;
                let cu1 = ((r.x + r.w) / window.logical_size.x) * 2.0 - 1.0;
                let cv0 = 1.0 - (r.y / window.logical_size.y) * 2.0;
                let cv1 = 1.0 - ((r.y + r.h) / window.logical_size.y) * 2.0;
                let corners = [
                    center + right * (cu0 * half.x) + up * (cv0 * half.y),
                    center + right * (cu1 * half.x) + up * (cv0 * half.y),
                    center + right * (cu1 * half.x) + up * (cv1 * half.y),
                    center + right * (cu0 * half.x) + up * (cv1 * half.y),
                ];
                let mut min_x = f32::MAX;
                let mut min_y = f32::MAX;
                let mut max_x = f32::MIN;
                let mut max_y = f32::MIN;
                for p in corners {
                    let c = vp.mul_vec4(p.extend(1.0));
                    if c.w <= 0.001 {
                        return None;
                    }
                    let sx = (c.x / c.w * 0.5 + 0.5) * viewport.0 as f32;
                    let sy = (0.5 - c.y / c.w * 0.5) * viewport.1 as f32;
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                }
                Some([min_x, min_y, (max_x - min_x).max(0.0), (max_y - min_y).max(0.0)])
            };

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
                let screen_clip = project_clip(quad.clip_rect);
                draw_list.push_quad(
                    quad.texture,
                    screen_clip,
                    Vertex3D::new(ndc0, [tu0, tv0], quad.color),
                    Vertex3D::new(ndc1, [tu1, tv0], quad.color),
                    Vertex3D::new(ndc2, [tu1, tv1], quad.color),
                    Vertex3D::new(ndc3, [tu0, tv1], quad.color),
                );
            }

            // Project embedded Viewport3D triangles onto the window surface
            for tri in &ui.draw_list.tris {
                let mut ndc = [[0.0f32; 3]; 3];
                let mut valid = true;
                for i in 0..3 {
                    let u = (tri.p[i][0] / window.logical_size.x) * 2.0 - 1.0;
                    let v = 1.0 - (tri.p[i][1] / window.logical_size.y) * 2.0;
                    let depth_bump = (4.0 - tri.z[i]).clamp(-0.5, 1.5) * 0.0002;
                    let z_off = normal * (tri.layer as f32 * 0.0005 + depth_bump);
                    let p = center + right * (u * half.x) + up * (v * half.y) + z_off;
                    let c = vp.mul_vec4(p.extend(1.0));
                    if c.w <= 0.001 {
                        valid = false;
                        break;
                    }
                    ndc[i] = [c.x / c.w, c.y / c.w, c.z / c.w];
                }
                if valid {
                    let screen_clip = project_clip(tri.clip_rect);
                    let wuv = crate::font::WHITE_UV;
                    draw_list.push_triangle(
                        crate::render::TextureId::FONT_ATLAS,
                        screen_clip,
                        Vertex3D::new(ndc[0], wuv, tri.color),
                        Vertex3D::new(ndc[1], wuv, tri.color),
                        Vertex3D::new(ndc[2], wuv, tri.color),
                    );
                }
            }
        }
    }
}
