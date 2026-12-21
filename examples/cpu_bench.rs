use std::time::Instant;

use raysab3d_core::math::{Quat, Vec2, Vec3};
use raysab3d_core::render::DrawList3D;
use raysab3d_core::scene::{Camera3D, Scene, Transform3D, Window3D};
use raysab3d_fb::{draw_software_cursor, FramebufferBackend, FramebufferTarget, PixelFormat};

fn quat_from_y(rad: f32) -> Quat {
    let h = rad * 0.5;
    Quat::from_xyzw(0.0, h.sin(), 0.0, h.cos())
}

fn main() {
    let width = 1280u32;
    let height = 720u32;
    let frames = 100u32;

    let mut fb_mem = vec![0u32; (width * height) as usize];
    let mut fb_backend = FramebufferBackend::new();
    let mut draw_list = DrawList3D::new();

    let camera = Camera3D::new(
        Vec3::new(0.0, 0.15, 4.3),
        Vec3::ZERO,
        Vec3::Y,
        60.0_f32.to_radians(),
        0.1,
        100.0,
    );
    let mut scene = Scene::new(camera);
    let w1 = scene.add_window(Window3D::new(
        "Sistem İzleyici",
        Transform3D::new(Vec3::new(-1.6, 0.2, 0.3), quat_from_y(0.28), Vec3::ONE),
        Vec2::new(340.0, 300.0),
    ));
    let w2 = scene.add_window(Window3D::new(
        "Uzamsal Konsol",
        Transform3D::new(Vec3::new(0.0, 0.1, 0.0), quat_from_y(0.0), Vec3::ONE),
        Vec2::new(380.0, 310.0),
    ));
    let w3 = scene.add_window(Window3D::new(
        "Ayarlar",
        Transform3D::new(Vec3::new(1.6, 0.2, 0.3), quat_from_y(-0.28), Vec3::ONE),
        Vec2::new(340.0, 290.0),
    ));

    let mut checked = true;
    let mut slider = 0.65f32;
    let mut scroll = 0.0f32;
    let mut text = String::from("raysab3d cpu");
    let mut active = true;
    let samples = [0.2f32, 0.4, 0.35, 0.7, 0.6, 0.8, 0.55, 0.65];

    let mut total_ui_ns = 0u128;
    let mut total_present_ns = 0u128;

    for f in 0..frames {
        let t0 = Instant::now();
        draw_list.clear();
        scene.render_windows((width, height), &mut draw_list, |id, ui| {
            if id == w1 {
                ui.panel("Telemetri", |ui| {
                    ui.label(&format!("Kare: {f}"));
                    ui.sparkline("CPU", &samples, 0.0, 1.0);
                    ui.progress_bar(0.62, "RAM %62");
                    ui.viewport_3d(100.0, f as f32 * 0.05, 0.4, [14, 18, 28, 255], |vp| {
                        vp.push_shaded_cube(0.8);
                    });
                });
            } else if id == w2 {
                ui.panel("Konsol", |ui| {
                    let _ = ui.text_input("Komut...", &mut text, &mut active);
                    ui.scroll_area(110.0, &mut scroll, |ui| {
                        for i in 0..8 {
                            ui.label(&format!("Satır {i}: hazır"));
                        }
                    });
                });
            } else if id == w3 {
                ui.panel("Kontroller", |ui| {
                    ui.checkbox("Etkin", &mut checked);
                    ui.slider("Ölçek", &mut slider, 0.0, 1.0);
                    let _ = ui.button("Uygula");
                });
            }
        });
        let t1 = Instant::now();

        let mut target = FramebufferTarget::from_u32_slice(
            &mut fb_mem,
            width,
            height,
            width,
            PixelFormat::Xrgb8888,
        );
        fb_backend.render_to_target(&mut target, [16, 22, 36, 255], &draw_list);
        draw_software_cursor(&mut target, 640, 360, [255, 255, 255, 255]);
        let t2 = Instant::now();

        total_ui_ns += (t1 - t0).as_nanos();
        total_present_ns += (t2 - t1).as_nanos();
    }

    let n = frames as f64;
    let ui_ms = (total_ui_ns as f64 / n) / 1_000_000.0;
    let present_ms = (total_present_ns as f64 / n) / 1_000_000.0;
    let total_ms = ui_ms + present_ms;
    println!(
        "CPU 1280x720 ({frames} kare ortalaması): UI/Scene={ui_ms:.3} ms, SwRaster+Blit={present_ms:.3} ms, TOPLAM={total_ms:.3} ms ({:.1} FPS)",
        1000.0 / total_ms
    );
}
