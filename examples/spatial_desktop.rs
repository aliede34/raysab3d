use std::time::Instant;

use raysab3d_core::input::{InputEvent, KeyCode};
use raysab3d_core::math::{Quat, Vec2, Vec3};
use raysab3d_core::render::{DrawList3D, Renderer};
use raysab3d_core::scene::{Camera3D, Scene, Transform3D, Window3D};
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
        X11App::new("raysab3d - Spatial Desktop Demo", 1280, 720).expect("failed to init X11App");
    let mut renderer = GlRenderer::new(gl).expect("failed to init GlRenderer");

    let camera = Camera3D::new(
        Vec3 {
            x: 0.0,
            y: 0.15,
            z: 4.2,
        },
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        Vec3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        60.0_f32.to_radians(),
        0.1,
        100.0,
    );

    let mut scene = Scene::new(camera);

    let win_sys = scene.add_window(Window3D::new(
        "System Monitor",
        Transform3D::new(
            Vec3 {
                x: -1.65,
                y: 0.15,
                z: 0.35,
            },
            quat_from_y_angle(0.32),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        ),
        Vec2 { x: 340.0, y: 260.0 },
    ));

    let win_term = scene.add_window(Window3D::new(
        "Spatial Console",
        Transform3D::new(
            Vec3 {
                x: 0.0,
                y: -0.05,
                z: 0.0,
            },
            quat_from_y_angle(0.0),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        ),
        Vec2 { x: 380.0, y: 280.0 },
    ));

    let win_theme = scene.add_window(Window3D::new(
        "Theme & Camera",
        Transform3D::new(
            Vec3 {
                x: 1.65,
                y: 0.15,
                z: 0.35,
            },
            quat_from_y_angle(-0.32),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        ),
        Vec2 { x: 340.0, y: 260.0 },
    ));

    let mut draw_list = DrawList3D::new();
    let mut frame_count: u64 = 0;
    let mut echo_count: u32 = 0;
    let mut auto_orbit = false;
    let mut show_metrics = true;
    let mut camera_dist: f32 = 4.2;
    let mut bg_r: f32 = 18.0;
    let mut bg_g: f32 = 24.0;
    let mut bg_b: f32 = 38.0;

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

        if auto_orbit {
            let t = start_time.elapsed().as_secs_f32() * 0.5;
            scene.camera.position.x = t.sin() * camera_dist * 0.35;
            scene.camera.position.z = t.cos() * camera_dist;
        } else {
            scene.camera.position.x = 0.0;
            scene.camera.position.z = camera_dist;
        }

        let mut reset_requested = false;
        let mut quit_requested = false;

        draw_list.clear();
        scene.render_windows(viewport, &mut draw_list, |id, ui| {
            if id == win_sys {
                ui.panel("Telemetry", |ui| {
                    ui.label(&format!("Frame: {frame_count}"));
                    ui.label(&format!("FPS: {fps:.1}"));
                    ui.label(&format!("Viewport: {}x{}", viewport.0, viewport.1));
                    ui.checkbox("Show Diagnostics", &mut show_metrics);
                    if show_metrics {
                        ui.label("Backend: X11 + OpenGL 3.3 Core");
                    }
                    if ui.button("Reset Camera") {
                        reset_requested = true;
                    }
                });
            } else if id == win_term {
                ui.panel("Interactive Shell", |ui| {
                    ui.label("raysab3d spatial compositor");
                    ui.label(&format!("Events triggered: {echo_count}"));
                    if ui.button("Trigger Action") {
                        echo_count += 1;
                    }
                    ui.checkbox("Auto-Orbit Camera", &mut auto_orbit);
                    ui.slider("Camera Z", &mut camera_dist, 2.5, 7.5);
                });
            } else if id == win_theme {
                ui.panel("Clear Color", |ui| {
                    ui.slider("Red", &mut bg_r, 0.0, 255.0);
                    ui.slider("Green", &mut bg_g, 0.0, 255.0);
                    ui.slider("Blue", &mut bg_b, 0.0, 255.0);
                    if ui.button("Quit Demo") {
                        quit_requested = true;
                    }
                });
            }
        });

        if reset_requested {
            auto_orbit = false;
            camera_dist = 4.2;
        }
        if quit_requested {
            app.request_close();
        }

        let clear_color = [
            bg_r.clamp(0.0, 255.0) as u8,
            bg_g.clamp(0.0, 255.0) as u8,
            bg_b.clamp(0.0, 255.0) as u8,
            255,
        ];
        renderer.render(viewport, clear_color, &draw_list);
        app.swap_buffers();

        frame_count += 1;
    }
}
