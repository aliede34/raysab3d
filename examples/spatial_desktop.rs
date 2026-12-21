use std::time::Instant;

use raysab3d_core::input::{InputEvent, KeyCode};
use raysab3d_core::math::{Quat, Vec2, Vec3};
use raysab3d_core::render::{DrawList3D, Renderer};
use raysab3d_core::scene::{Camera3D, Scene, Transform3D, Window3D, WindowEvent, WindowFlags, WindowId};
use raysab3d_x11::{GlRenderer, X11App};

fn quat_from_y_angle(rad: f32) -> Quat {
    let half = rad * 0.5;
    Quat {
        x: 0.0,
        y: half.sin(),
        z: 0.0,
        w: half.cos(),
    }
}

fn parse_max_frames() -> Option<u64> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--frames" {
            if let Some(val) = args.next() {
                if let Ok(n) = val.parse::<u64>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn main() {
    let max_frames = parse_max_frames();

    let (mut app, gl) =
        X11App::new("raysab3d - Uzamsal Masaüstü", 1280, 720).expect("failed to init X11App");
    let mut renderer = GlRenderer::new(gl).expect("failed to init GlRenderer");

    let camera = Camera3D::new(
        Vec3::new(0.0, 0.15, 4.3),
        Vec3::ZERO,
        Vec3::Y,
        60.0_f32.to_radians(),
        0.1,
        100.0,
    );

    let mut scene = Scene::new(camera);

    let win_sys = scene.add_window(Window3D::new(
        "Sistem İzleyici",
        Transform3D::new(Vec3::new(-1.7, 0.25, 0.35), quat_from_y_angle(0.30), Vec3::ONE),
        Vec2::new(340.0, 310.0),
    ));

    let win_term = scene.add_window(Window3D::new(
        "Uzamsal Konsol",
        Transform3D::new(Vec3::new(0.0, 0.15, 0.0), quat_from_y_angle(0.0), Vec3::ONE),
        Vec2::new(380.0, 320.0),
    ));

    let win_theme = scene.add_window(Window3D::new(
        "Tema & Kamera",
        Transform3D::new(Vec3::new(1.7, 0.25, 0.35), quat_from_y_angle(-0.30), Vec3::ONE),
        Vec2::new(340.0, 300.0),
    ));

    let mut dock_win = Window3D::new(
        "Dock",
        Transform3D::new(Vec3::new(0.0, -1.05, 0.25), quat_from_y_angle(0.0), Vec3::ONE),
        Vec2::new(720.0, 56.0),
    );
    dock_win.flags = WindowFlags::VISIBLE;
    let win_dock = scene.add_window(dock_win);

    let mut extra_windows: Vec<WindowId> = Vec::new();
    let mut draw_list = DrawList3D::new();
    let mut frame_count: u64 = 0;
    let mut auto_orbit = false;
    let mut show_metrics = true;
    let mut camera_dist: f32 = 4.3;
    let mut bg_r: f32 = 16.0;
    let mut bg_g: f32 = 22.0;
    let mut bg_b: f32 = 36.0;

    let mut cmd_input = String::new();
    let mut cmd_active = true;
    let mut cmd_scroll = 0.0f32;
    let mut cmd_log: Vec<String> = vec![
        "raysab3d v0.2 hazır".to_string(),
        "Türkçe UTF-8 & 3D Viewport aktif".to_string(),
        "Pencere köşesinden boyutlandırabilirsin".to_string(),
    ];
    let mut selected_log: Option<usize> = None;

    let start_time = Instant::now();
    let mut last_time = start_time;
    let mut fps: f32 = 60.0;

    while !app.should_close() {
        if let Some(limit) = max_frames {
            if frame_count >= limit {
                break;
            }
        }

        let now = Instant::now();
        let dt = (now - last_time).as_secs_f32().max(0.0001);
        last_time = now;
        fps = fps * 0.9 + (1.0 / dt) * 0.1;

        scene.begin_frame();
        let viewport = app.size();
        for ev in app.poll_events() {
            if let InputEvent::Key {
                key: KeyCode::Escape,
                pressed: true,
                ..
            } = ev
            {
                app.request_close();
            }
            scene.handle_event(&ev, viewport);
        }

        for wev in scene.take_window_events() {
            if let WindowEvent::Closed(id) = wev {
                scene.remove_window(id);
                extra_windows.retain(|&eid| eid != id);
            }
        }

        scene.update(dt);

        let elapsed = start_time.elapsed().as_secs_f32();
        if auto_orbit {
            let t = elapsed * 0.5;
            scene.camera.position.x = t.sin() * camera_dist * 0.35;
            scene.camera.position.z = t.cos() * camera_dist;
        } else {
            scene.camera.position.x = 0.0;
            scene.camera.position.z = camera_dist;
        }

        let mut reset_requested = false;
        let mut quit_requested = false;
        let mut spawn_requested = false;
        let mut dock_focus: Option<WindowId> = None;

        // Snapshot window list for Dock rendering
        let dock_items: Vec<(WindowId, String, bool)> = scene
            .windows
            .iter()
            .filter(|w| w.id != win_dock)
            .map(|w| {
                (
                    w.id,
                    w.title.clone(),
                    w.flags.contains(WindowFlags::MINIMIZED),
                )
            })
            .collect();

        draw_list.clear();
        scene.render_windows(viewport, &mut draw_list, |id, ui| {
            if id == win_sys {
                ui.panel("Telemetri & 3D Önizleme", |ui| {
                    ui.label(&format!("Kare: {frame_count}  FPS: {fps:.1}"));
                    ui.checkbox("Detayları Göster", &mut show_metrics);
                    if show_metrics {
                        ui.label("Arka uç: X11 + OpenGL 3.3");
                    }
                    ui.viewport_3d(110.0, elapsed * 1.1, 0.45, [14, 18, 28, 255], |vp| {
                        vp.push_shaded_cube(0.85);
                    });
                    if ui.button("Kamerayı Sıfırla") {
                        reset_requested = true;
                    }
                });
            } else if id == win_term {
                ui.panel("Etkileşimli Kabuk", |ui| {
                    if ui.text_input("Komut yazın...", &mut cmd_input, &mut cmd_active) {
                        if !cmd_input.trim().is_empty() {
                            cmd_log.push(format!("> {}", cmd_input));
                            cmd_input.clear();
                        }
                    }
                    ui.scroll_area(110.0, &mut cmd_scroll, |ui| {
                        for (idx, line) in cmd_log.iter().enumerate() {
                            if ui.list_item(line, selected_log == Some(idx)) {
                                selected_log = Some(idx);
                            }
                        }
                    });
                    ui.checkbox("Otomatik Kamera Dönüşü", &mut auto_orbit);
                    ui.slider("Kamera Z", &mut camera_dist, 2.5, 7.5);
                });
            } else if id == win_theme {
                ui.panel("Arka Plan Rengi", |ui| {
                    ui.slider("Kırmızı", &mut bg_r, 0.0, 255.0);
                    ui.slider("Yeşil", &mut bg_g, 0.0, 255.0);
                    ui.slider("Mavi", &mut bg_b, 0.0, 255.0);
                    if ui.button("Çıkış") {
                        quit_requested = true;
                    }
                });
            } else if id == win_dock {
                ui.begin_row();
                if ui.button("+ Yeni") {
                    spawn_requested = true;
                }
                for (wid, title, minimized) in &dock_items {
                    let label = if *minimized {
                        format!("[{title}]")
                    } else {
                        title.clone()
                    };
                    if ui.button(&label) {
                        dock_focus = Some(*wid);
                    }
                }
                ui.end_row();
            } else if extra_windows.contains(&id) {
                ui.panel("Not Penceresi", |ui| {
                    ui.label("Dock üzerinden açıldı!");
                    ui.label("Başlıktan sürükle veya kapat.");
                });
            }
        });

        if let Some(wid) = dock_focus {
            scene.focus_window(wid);
        }
        if spawn_requested {
            let idx = extra_windows.len() + 1;
            let new_id = scene.add_window(Window3D::new(
                format!("Pencere #{idx}"),
                Transform3D::new(
                    Vec3::new((idx as f32 - 1.5) * 0.3, 0.4, 0.6),
                    quat_from_y_angle(0.0),
                    Vec3::ONE,
                ),
                Vec2::new(260.0, 170.0),
            ));
            extra_windows.push(new_id);
        }

        if reset_requested {
            camera_dist = 4.3;
            auto_orbit = false;
        }
        if quit_requested {
            app.request_close();
        }

        renderer.render(
            viewport,
            [bg_r as u8, bg_g as u8, bg_b as u8, 255],
            &draw_list,
        );
        app.swap_buffers();
        frame_count += 1;
    }
}
