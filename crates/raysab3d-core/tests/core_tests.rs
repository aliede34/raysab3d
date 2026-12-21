use raysab3d_core::{
    build_font_atlas_rgba8, glyph_uv, Camera3D, DrawCmd, DrawList3D, InputEvent, Mat4, MouseButton,
    Quat, Ray, Renderer, Scene, SoftwareRenderer, TextureFormat, TextureId, Transform3D, Vec2,
    Vec3, Vertex3D, Window3D, FONT_ATLAS_HEIGHT, FONT_ATLAS_WIDTH, WHITE_UV,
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
