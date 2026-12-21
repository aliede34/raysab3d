use raysab3d_core::{
    build_font_atlas_rgba8, build_hd_font_atlas_rgba8, glyph_uv, hd_glyph_uv,
    rasterize_glyph_16x16, Camera3D, DrawCmd, DrawList3D, FontMetrics, InputEvent, KeyCode, Mat4,
    Modifiers, MouseButton, Quat, Ray, Renderer, Scene, SoftwareRenderer, TextureFormat, TextureId,
    Transform3D, Toast, ToastLevel, ToastManager, UiContext, UiTheme, Vec2, Vec3, Vertex3D, Window3D,
    FONT_ATLAS_HEIGHT, FONT_ATLAS_WIDTH, HD_FONT_ATLAS_HEIGHT, HD_FONT_ATLAS_WIDTH, WHITE_UV,
};

#[test]
fn mat4_inverse_roundtrip() {
    let m = Mat4::perspective_rh_gl(1.0, 16.0 / 9.0, 0.1, 100.0)
        .mul_mat4(&Mat4::look_at_rh(Vec3::new(1.0, 2.0, 5.0), Vec3::ZERO, Vec3::Y));
    let inv = m.inverse().expect("perspective * look_at must be invertible");
    let prod = m.mul_mat4(&inv);
    for (c, col) in prod.cols.iter().enumerate() {
        for (r, &val) in col.iter().enumerate() {
            let expected = if c == r { 1.0 } else { 0.0 };
            assert!(
                (val - expected).abs() < 1e-4,
                "mismatch at ({}, {}): {}",
                c,
                r,
                val
            );
        }
    }
}

#[test]
fn ray_intersect_quad_center_rotated_behind_and_degenerate() {
    // Center hit
    let ray = Ray::new(Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.0, 0.0, -1.0));
    let hit = ray
        .intersect_quad(Vec3::ZERO, Vec3::X, Vec3::Y, Vec2::new(1.0, 1.0))
        .expect("center ray should hit");
    assert!((hit.distance - 3.0).abs() < 1e-5);
    assert!((hit.uv.x - 0.5).abs() < 1e-5);
    assert!((hit.uv.y - 0.5).abs() < 1e-5);

    // Behind-camera hit (t <= 0.0) must be ignored
    let behind_ray = Ray::new(Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.0, 0.0, 1.0));
    assert!(behind_ray
        .intersect_quad(Vec3::ZERO, Vec3::X, Vec3::Y, Vec2::new(1.0, 1.0))
        .is_none());

    // Rotated quad (45 deg around Y)
    let rot = Quat::from_axis_angle(Vec3::Y, core::f32::consts::FRAC_PI_4);
    let right = rot.mul_vec3(Vec3::X);
    let up = rot.mul_vec3(Vec3::Y);
    let rot_hit = ray
        .intersect_quad(Vec3::ZERO, right, up, Vec2::new(1.0, 1.0))
        .expect("ray should hit 45-deg rotated quad");
    assert!((rot_hit.distance - 3.0).abs() < 1e-5);

    // Degenerate quad (0.0, 0.0) must not panic or divide by zero
    assert!(ray
        .intersect_quad(Vec3::ZERO, Vec3::X, Vec3::Y, Vec2::ZERO)
        .is_none());
    assert!(ray
        .intersect_quad(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec2::ONE)
        .is_none());
}

#[test]
fn zero_viewport_and_degenerate_window_do_not_panic() {
    let cam = Camera3D::default();
    assert_eq!(cam.proj_matrix((0, 0)), Mat4::IDENTITY);
    assert!(cam.screen_to_ray(10.0, 10.0, (0, 0)).is_none());
    assert!(cam.screen_to_ray(10.0, 10.0, (800, 0)).is_none());
    assert!(cam.screen_to_ray(10.0, 10.0, (0, 600)).is_none());

    let mut scene = Scene::new(cam);
    scene.add_window(Window3D::new("Zero", Transform3D::default(), Vec2::ZERO));
    scene.add_window(Window3D::new(
        "Behind",
        Transform3D::from_position(Vec3::new(0.0, 0.0, 10.0)),
        Vec2::new(200.0, 150.0),
    ));

    scene.handle_event(&InputEvent::PointerMove { x: 100.0, y: 100.0 }, (0, 0));
    let mut draw_list = DrawList3D::new();
    scene.render_windows((0, 0), &mut draw_list, |_id, ui| {
        ui.label("Should not panic");
    });
    assert!(draw_list.vertices.is_empty());

    // Normal viewport: behind-camera window should be skipped
    scene.render_windows((320, 240), &mut draw_list, |_id, ui| {
        ui.label("Test");
    });
    assert!(draw_list.vertices.is_empty());
}

#[test]
fn scene_picking_focus_and_ui_interaction() {
    let cam = Camera3D::default();
    let mut scene = Scene::new(cam);

    let w_back = scene.add_window(Window3D::new(
        "Back",
        Transform3D::from_position(Vec3::new(0.0, 0.0, -1.0)),
        Vec2::new(400.0, 300.0),
    ));
    let w_front = scene.add_window(Window3D::new(
        "Front",
        Transform3D::from_position(Vec3::new(0.0, 0.0, 0.5)),
        Vec2::new(400.0, 300.0),
    ));

    // Click center of screen -> should hit w_front (closer to camera)
    scene.handle_event(&InputEvent::PointerMove { x: 400.0, y: 300.0 }, (800, 600));
    assert_eq!(scene.hovered_window, Some(w_front));
    scene.handle_event(
        &InputEvent::PointerButton {
            button: MouseButton::Left,
            pressed: true,
        },
        (800, 600),
    );
    assert_eq!(scene.focused_window, Some(w_front));
    assert_ne!(scene.focused_window, Some(w_back));

    let mut draw_list = DrawList3D::new();
    let mut checked = false;
    let mut slider_val = 0.5f32;
    scene.render_windows((800, 600), &mut draw_list, |id, ui| {
        if id == w_front {
            ui.panel("Controls", |ui| {
                ui.label("Hello");
                let _ = ui.button("Click");
                ui.checkbox("Enabled", &mut checked);
                ui.slider("Scale", &mut slider_val, 0.0, 1.0);
                // Degenerate slider min == max must not panic
                ui.slider("Const", &mut slider_val, 1.0, 1.0);
            });
        }
    });
    assert!(!draw_list.vertices.is_empty());
    assert!(!draw_list.commands.is_empty());
}

#[test]
fn font_atlas_valid() {
    let atlas = build_font_atlas_rgba8();
    assert_eq!(atlas.len(), (FONT_ATLAS_WIDTH * FONT_ATLAS_HEIGHT * 4) as usize);
    // Top-left pixel (cell 0) must be solid white
    assert_eq!(&atlas[0..4], &[255, 255, 255, 255]);
    let uv = glyph_uv('A');
    assert!(uv[0] < uv[2] && uv[1] < uv[3]);
}

#[test]
fn software_renderer_edge_cases_and_zbuffer() {
    let mut renderer = SoftwareRenderer::new();

    // Zero viewport must not panic
    let empty = DrawList3D::new();
    renderer.render((0, 0), [10, 20, 30, 255], &empty);
    assert_eq!(renderer.width(), 0);
    assert_eq!(renderer.height(), 0);
    assert!(renderer.color_buffer().is_empty());

    // Empty draw list clears to clear_color
    renderer.render((16, 16), [10, 20, 30, 255], &empty);
    assert_eq!(renderer.color_buffer().len(), 256);
    assert_eq!(
        SoftwareRenderer::unpack_rgba8(renderer.color_buffer()[0]),
        [10, 20, 30, 255]
    );

    // Out-of-bounds TextureId must be safely ignored
    let mut bad_tex_list = DrawList3D::new();
    bad_tex_list.push_quad(
        TextureId(999),
        None,
        Vertex3D::new([-0.5, 0.5, 0.0], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([0.5, 0.5, 0.0], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([0.5, -0.5, 0.0], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([-0.5, -0.5, 0.0], WHITE_UV, [255, 0, 0, 255]),
    );
    renderer.render((16, 16), [10, 20, 30, 255], &bad_tex_list);
    assert_eq!(
        SoftwareRenderer::unpack_rgba8(renderer.color_buffer()[8 * 16 + 8]),
        [10, 20, 30, 255]
    );

    // Out-of-bounds vertex index must be safely ignored
    let mut bad_idx_list = DrawList3D::new();
    bad_idx_list.vertices.push(Vertex3D::new([0.0, 0.0, 0.0], WHITE_UV, [255, 255, 255, 255]));
    bad_idx_list.indices.extend_from_slice(&[0, 1, 2]);
    bad_idx_list.commands.push(DrawCmd {
        texture: TextureId::FONT_ATLAS,
        index_offset: 0,
        index_count: 3,
        clip_rect: None,
    });
    renderer.render((16, 16), [10, 20, 30, 255], &bad_idx_list);

    // Z-buffer occlusion: draw red closer (z = -0.5) BEFORE blue farther (z = 0.5).
    // Center pixel must remain red!
    let mut z_list = DrawList3D::new();
    z_list.push_quad(
        TextureId::FONT_ATLAS,
        None,
        Vertex3D::new([-0.5, 0.5, -0.5], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([0.5, 0.5, -0.5], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([0.5, -0.5, -0.5], WHITE_UV, [255, 0, 0, 255]),
        Vertex3D::new([-0.5, -0.5, -0.5], WHITE_UV, [255, 0, 0, 255]),
    );
    z_list.push_quad(
        TextureId::FONT_ATLAS,
        None,
        Vertex3D::new([-0.5, 0.5, 0.5], WHITE_UV, [0, 0, 255, 255]),
        Vertex3D::new([0.5, 0.5, 0.5], WHITE_UV, [0, 0, 255, 255]),
        Vertex3D::new([0.5, -0.5, 0.5], WHITE_UV, [0, 0, 255, 255]),
        Vertex3D::new([-0.5, -0.5, 0.5], WHITE_UV, [0, 0, 255, 255]),
    );
    renderer.render((16, 16), [0, 0, 0, 255], &z_list);
    assert_eq!(
        SoftwareRenderer::unpack_rgba8(renderer.color_buffer()[8 * 16 + 8]),
        [255, 0, 0, 255]
    );

    // Custom texture creation, update, destroy
    let tex_id = renderer.create_texture(1, 1, TextureFormat::Bgra8, &[10, 20, 30, 255]);
    renderer.update_texture(tex_id, 1, 1, &[40, 50, 60, 255]);
    renderer.destroy_texture(tex_id);
}

#[test]
fn turkish_glyphs_have_distinct_uvs() {
    let chars = ['ç', 'Ç', 'ğ', 'Ğ', 'ı', 'İ', 'ö', 'Ö', 'ş', 'Ş', 'ü', 'Ü'];
    let q_uv = glyph_uv('?');
    for ch in chars {
        let uv = glyph_uv(ch);
        assert_ne!(uv, q_uv, "character '{}' fell back to '?'", ch);
        assert!(uv[0] < uv[2] && uv[1] < uv[3]);
    }
}

#[test]
fn text_input_scroll_area_and_viewport_3d_render() {
    let cam = Camera3D::default();
    let mut scene = Scene::new(cam);
    let win = scene.add_window(Window3D::new(
        "Türkçe Pencere",
        Transform3D::from_position(Vec3::ZERO),
        Vec2::new(400.0, 320.0),
    ));

    scene.handle_event(&InputEvent::Char('a'), (800, 600));
    scene.handle_event(&InputEvent::Char('ş'), (800, 600));
    scene.handle_event(&InputEvent::Scroll { dx: 0.0, dy: -1.0 }, (800, 600));

    let mut text = String::new();
    let mut active = true;
    let mut scroll_y = 0.0f32;
    let mut draw_list = DrawList3D::new();

    scene.render_windows((800, 600), &mut draw_list, |id, ui| {
        if id == win {
            let _ = ui.text_input("Komut...", &mut text, &mut active);
            ui.scroll_area(80.0, &mut scroll_y, |ui| {
                for i in 0..10 {
                    let _ = ui.list_item(&format!("Öğe {i}"), i == 0);
                }
            });
            ui.viewport_3d(90.0, 0.4, 0.3, [15, 20, 30, 255], |vp| {
                vp.push_shaded_cube(0.8);
            });
        }
    });

    assert_eq!(text, "aş");
    assert!(draw_list.commands.iter().any(|c| c.clip_rect.is_some()));
    assert!(!draw_list.vertices.is_empty());
}

#[test]
fn window_minimize_restore_and_focus_anim() {
    let mut scene = Scene::new(Camera3D::default());
    let w1 = scene.add_window(Window3D::new(
        "W1",
        Transform3D::from_position(Vec3::ZERO),
        Vec2::new(300.0, 200.0),
    ));
    scene.update(0.5);
    assert!(scene.get_window(w1).unwrap().focus_anim > 0.5);

    scene.toggle_minimize(w1);
    let mut draw_list = DrawList3D::new();
    scene.render_windows((800, 600), &mut draw_list, |_id, ui| {
        ui.label("Hidden");
    });
    assert!(draw_list.vertices.is_empty());

    scene.focus_window(w1);
    scene.render_windows((800, 600), &mut draw_list, |_id, ui| {
        ui.label("Visible");
    });
    assert!(!draw_list.vertices.is_empty());
}

#[test]
fn ui_tabs_dropdown_context_menu_and_sparkline() {
    let theme = UiTheme::default();
    assert!((theme.corner_radius - 4.0).abs() < 1e-6);

    // 1. Tabs: click second tab
    let mut active_tab = 0usize;
    let mut ui = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(200.0, 20.0)), true, true, theme);
    let changed = ui.tabs(&["Performans", "3D Sahne"], &mut active_tab);
    assert!(changed);
    assert_eq!(active_tab, 1);

    // Clicking already-active tab returns false
    let mut ui2 = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(200.0, 20.0)), true, true, theme);
    assert!(!ui2.tabs(&["Performans", "3D Sahne"], &mut active_tab));

    // 2. Dropdown: click box to open, then click item 2 to select
    let mut selected = 0usize;
    let mut dd_open = false;
    let mut ui3 = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(80.0, 42.0)), true, true, theme);
    assert!(!ui3.dropdown("Tema", &["Koyu Uzay", "Okyanus", "Neon"], &mut selected, &mut dd_open));
    assert!(dd_open);

    // Item 2 ("Neon") is at y = box_bottom + 2 + 2 + 2 * item_h
    let item_h = 8.0 * theme.font_scale + 10.0; // 22.0
    let box_bottom = 10.0 + (8.0 * theme.font_scale + 4.0) + 6.0 + (8.0 * theme.font_scale + 12.0);
    let click_y = box_bottom + 4.0 + item_h * 2.5;
    let mut ui4 = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(80.0, click_y)), true, true, theme);
    assert!(ui4.dropdown("Tema", &["Koyu Uzay", "Okyanus", "Neon"], &mut selected, &mut dd_open));
    assert_eq!(selected, 2);
    assert!(!dd_open);

    // 3. Context menu: renders when open, closes when clicked outside
    let mut ctx_open = true;
    let mut clicked_item = false;
    let mut ui5 = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(60.0, 65.0)), true, true, theme);
    ui5.context_menu(Vec2::new(40.0, 40.0), &mut ctx_open, |ui| {
        if ui.button("Sıfırla") {
            clicked_item = true;
        }
    });
    assert!(clicked_item);
    assert!(ctx_open);
    assert!(!ui5.draw_list.quads.is_empty());

    // Click outside closes context menu
    let mut ui6 = UiContext::new(Vec2::new(300.0, 300.0), Some(Vec2::new(10.0, 10.0)), true, true, theme);
    ui6.context_menu(Vec2::new(100.0, 100.0), &mut ctx_open, |ui| {
        ui.label("Menu");
    });
    assert!(!ctx_open);

    // 4. Sparkline: renders bars + handles empty and constant min==max
    let mut ui7 = UiContext::new(Vec2::new(300.0, 300.0), None, false, false, theme);
    let before_quads = ui7.draw_list.quads.len();
    ui7.sparkline("CPU %", &[10.0, 45.0, 80.0, 30.0], 0.0, 100.0);
    assert!(ui7.draw_list.quads.len() > before_quads + 4);
    ui7.sparkline("Empty", &[], 0.0, 100.0);
    ui7.sparkline("Flat", &[5.0, 5.0], 5.0, 5.0);
}

#[test]
fn hd_font_atlas_and_metrics() {
    let metrics = FontMetrics::for_scale(2.0);
    let (w, h) = metrics.measure_text("ABC\nDE");
    assert!((w - 3.0 * 16.0).abs() < 1e-5);
    assert!((h - 2.0 * metrics.line_height).abs() < 1e-5);

    let hd_atlas = build_hd_font_atlas_rgba8();
    assert_eq!(hd_atlas.len(), (HD_FONT_ATLAS_WIDTH * HD_FONT_ATLAS_HEIGHT * 4) as usize);
    assert_eq!(&hd_atlas[0..4], &[255, 255, 255, 255]);

    let uv_a = hd_glyph_uv('A');
    assert!(uv_a[0] < uv_a[2] && uv_a[1] < uv_a[3]);

    let glyph = rasterize_glyph_16x16('ş');
    assert!(glyph.contains(&255));
}

#[test]
fn camera_orbit_pan_and_window_z_push() {
    let mut scene = Scene::new(Camera3D::default());
    let win = scene.add_window(Window3D::new(
        "Spatial",
        Transform3D::from_position(Vec3::ZERO),
        Vec2::new(400.0, 300.0),
    ));

    // Right-mouse drag orbits around camera.target while preserving distance
    let initial_dist = (scene.camera.position - scene.camera.target).length();
    scene.handle_event(&InputEvent::PointerMove { x: 100.0, y: 100.0 }, (800, 600));
    scene.handle_event(
        &InputEvent::PointerButton {
            button: MouseButton::Right,
            pressed: true,
        },
        (800, 600),
    );
    scene.handle_event(&InputEvent::PointerMove { x: 200.0, y: 140.0 }, (800, 600));
    scene.handle_event(
        &InputEvent::PointerButton {
            button: MouseButton::Right,
            pressed: false,
        },
        (800, 600),
    );
    let orbited_dist = (scene.camera.position - scene.camera.target).length();
    assert!((orbited_dist - initial_dist).abs() < 1e-4);
    assert!(scene.camera.position.x.abs() > 0.1);

    // Middle-mouse drag pans both position and target
    let prev_pos = scene.camera.position;
    let prev_target = scene.camera.target;
    scene.handle_event(
        &InputEvent::PointerButton {
            button: MouseButton::Middle,
            pressed: true,
        },
        (800, 600),
    );
    scene.handle_event(&InputEvent::PointerMove { x: 260.0, y: 180.0 }, (800, 600));
    scene.handle_event(
        &InputEvent::PointerButton {
            button: MouseButton::Middle,
            pressed: false,
        },
        (800, 600),
    );
    assert_ne!(scene.camera.position, prev_pos);
    assert_ne!(scene.camera.target, prev_target);

    // Reset camera to default and test Ctrl + Scroll Z-push on hovered window
    scene.camera = Camera3D::default();
    scene.handle_event(&InputEvent::PointerMove { x: 400.0, y: 300.0 }, (800, 600));
    assert_eq!(scene.hovered_window, Some(win));

    let z_before = scene.get_window(win).unwrap().transform.position.z;
    scene.handle_event(
        &InputEvent::Key {
            key: KeyCode::Unknown,
            pressed: true,
            modifiers: Modifiers {
                shift: false,
                ctrl: true,
                alt: false,
            },
        },
        (800, 600),
    );
    scene.handle_event(&InputEvent::Scroll { dx: 0.0, dy: 2.0 }, (800, 600));
    let z_after = scene.get_window(win).unwrap().transform.position.z;
    assert!(z_after > z_before + 0.1);
}

#[test]
fn spatial_window_layouts_arc_tile_and_cascade() {
    let mut scene = Scene::new(Camera3D::default());
    let w1 = scene.add_window(Window3D::new("W1", Transform3D::default(), Vec2::new(300.0, 200.0)));
    let w2 = scene.add_window(Window3D::new("W2", Transform3D::default(), Vec2::new(300.0, 200.0)));
    let w3 = scene.add_window(Window3D::new("W3", Transform3D::default(), Vec2::new(300.0, 200.0)));
    let w4 = scene.add_window(Window3D::new("W4", Transform3D::default(), Vec2::new(300.0, 200.0)));
    let w_min = scene.add_window(Window3D::new(
        "Min",
        Transform3D::from_position(Vec3::new(9.0, 9.0, 9.0)),
        Vec2::new(300.0, 200.0),
    ));
    scene.toggle_minimize(w_min);

    // 1. arrange_arc_3d
    scene.arrange_arc_3d(2.5, 1.2);
    let cam_xz = Vec3::new(scene.camera.position.x, 0.0, scene.camera.position.z);
    for id in [w1, w2, w3, w4] {
        let win = scene.get_window(id).unwrap();
        let dist = (win.transform.position - cam_xz).length();
        assert!((dist - 2.5).abs() < 1e-4, "expected arc radius 2.5, got {}", dist);
        let to_cam = (cam_xz - win.transform.position).normalize_or_zero();
        assert!(
            win.transform.normal().dot(to_cam) > 0.99,
            "window normal should face camera"
        );
    }
    assert!(scene.get_window(w1).unwrap().transform.position.x < scene.get_window(w4).unwrap().transform.position.x);
    assert_eq!(scene.get_window(w_min).unwrap().transform.position, Vec3::new(9.0, 9.0, 9.0));

    // 2. tile_windows (4 visible windows -> 2x2 grid)
    scene.tile_windows();
    let p1 = scene.get_window(w1).unwrap().transform.position;
    let p2 = scene.get_window(w2).unwrap().transform.position;
    let p3 = scene.get_window(w3).unwrap().transform.position;
    let p4 = scene.get_window(w4).unwrap().transform.position;
    assert!(p1.x < p2.x);
    assert!((p1.y - p2.y).abs() < 1e-4);
    assert!(p1.y > p3.y);
    assert!(p3.x < p4.x);
    assert!((p3.y - p4.y).abs() < 1e-4);

    // 3. cascade_windows (stepped X, Y, Z and increasing z_bias)
    scene.cascade_windows();
    let c1 = scene.get_window(w1).unwrap();
    let c2 = scene.get_window(w2).unwrap();
    let c3 = scene.get_window(w3).unwrap();
    assert!(c2.transform.position.x > c1.transform.position.x);
    assert!(c2.transform.position.y < c1.transform.position.y);
    assert!(c2.transform.position.z > c1.transform.position.z);
    assert!(c3.z_bias > c2.z_bias && c2.z_bias > c1.z_bias);
}

#[test]
fn toast_manager_and_render_toasts() {
    let mut toasts = ToastManager::new();
    assert!(toasts.active().is_empty());

    toasts.push("Info msg", ToastLevel::Info, 2.0);
    toasts.push("Saved!", ToastLevel::Success, 1.0);
    toasts.push("Low mem", ToastLevel::Warn, 3.0);
    assert_eq!(toasts.active().len(), 3);
    assert_eq!(
        toasts.active()[0],
        Toast {
            message: "Info msg".into(),
            level: ToastLevel::Info,
            remaining_sec: 2.0,
        }
    );

    toasts.update(1.25);
    assert_eq!(toasts.active().len(), 2);
    assert_eq!(toasts.active()[0].level, ToastLevel::Info);
    assert_eq!(toasts.active()[1].level, ToastLevel::Warn);

    let mut ui = UiContext::new(Vec2::new(400.0, 300.0), None, false, false, UiTheme::default());
    ui.render_toasts(&toasts);
    assert!(!ui.draw_list.quads.is_empty());

    toasts.update(2.0);
    assert!(toasts.active().is_empty());
}

#[test]
fn ui_progress_bar_tooltip_and_text_area() {
    let theme = UiTheme::default();

    // 1. progress_bar + tooltip when hovered
    let mut ui = UiContext::new(
        Vec2::new(320.0, 240.0),
        Some(Vec2::new(40.0, 18.0)),
        false,
        false,
        theme,
    );
    ui.progress_bar(1.5, "75%");
    let quads_after_bar = ui.draw_list.quads.len();
    assert!(quads_after_bar > 2);
    ui.tooltip("Download progress");
    assert!(ui.draw_list.quads.len() > quads_after_bar);

    // Tooltip should not draw when previous widget is not hovered
    let mut ui_no_hover = UiContext::new(
        Vec2::new(320.0, 240.0),
        Some(Vec2::new(300.0, 220.0)),
        false,
        false,
        theme,
    );
    ui_no_hover.progress_bar(-0.2, "0%");
    let q_before_tip = ui_no_hover.draw_list.quads.len();
    ui_no_hover.tooltip("Hidden");
    assert_eq!(ui_no_hover.draw_list.quads.len(), q_before_tip);

    // 2. text_area: Char, Space, Enter, Backspace, clipped inside rect
    let mut text = String::from("Hi");
    let mut active = true;
    let mut ui_ta = UiContext::new(Vec2::new(320.0, 240.0), None, false, false, theme);
    ui_ta.set_input_extras(
        Vec2::ZERO,
        &['!'],
        &[KeyCode::Space, KeyCode::Enter],
        true,
    );
    assert!(ui_ta.text_area(100.0, &mut text, &mut active));
    assert_eq!(text, "Hi! \n");
    assert!(ui_ta.draw_list.quads.iter().any(|q| q.clip_rect.is_some()));

    let mut ui_bs = UiContext::new(Vec2::new(320.0, 240.0), None, false, false, theme);
    ui_bs.set_input_extras(Vec2::ZERO, &[], &[KeyCode::Backspace], true);
    assert!(ui_bs.text_area(100.0, &mut text, &mut active));
    assert_eq!(text, "Hi! ");
}


