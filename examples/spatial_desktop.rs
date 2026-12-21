use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use raysab3d_core::input::{InputEvent, KeyCode};
use raysab3d_core::math::{Quat, Vec2, Vec3};
use raysab3d_core::render::{DrawList3D, Renderer};
use raysab3d_core::scene::{
    Camera3D, Scene, Transform3D, Window3D, WindowEvent, WindowFlags, WindowId,
};
use raysab3d_core::ui::{ToastLevel, ToastManager, UiTheme};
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

#[derive(Clone)]
struct DirEntryInfo {
    name: String,
    is_dir: bool,
    size: u64,
}

fn read_dir_entries(dir: &Path) -> Vec<DirEntryInfo> {
    let mut entries = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let meta = item.metadata();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            entries.push(DirEntryInfo { name, is_dir, size });
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

fn read_linux_telemetry() -> (f32, f32, String) {
    let cpu_pct = fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f32>().ok()))
        .map(|load1| (load1 * 25.0).clamp(2.0, 100.0))
        .unwrap_or(18.0);

    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }
    }
    let (ram_pct, mem_label) = if total_kb > 0 {
        let used_kb = total_kb.saturating_sub(avail_kb);
        let pct = (used_kb as f32 / total_kb as f32) * 100.0;
        let used_mb = used_kb / 1024;
        let total_mb = total_kb / 1024;
        (pct.clamp(0.0, 100.0), format!("{used_mb}/{total_mb} MB"))
    } else {
        (35.0, "N/A".to_string())
    };

    (cpu_pct, ram_pct, mem_label)
}

fn run_safe_command(raw: &str, cwd: &Path, log: &mut Vec<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    log.push(format!("$ {trimmed}"));
    let mut parts = trimmed.split_whitespace();
    let Some(cmd) = parts.next() else {
        return;
    };
    let args: Vec<&str> = parts.collect();

    match cmd {
        "clear" => {
            log.clear();
            return;
        }
        "help" => {
            log.push("Komutlar: ls, pwd, uname, date, echo, whoami, uptime, clear".to_string());
        }
        "ls" | "pwd" | "uname" | "date" | "echo" | "whoami" | "uptime" | "id" | "hostname" => {
            match Command::new(cmd).args(&args).current_dir(cwd).output() {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    for line in stdout.lines().take(40) {
                        log.push(line.to_string());
                    }
                    for line in stderr.lines().take(10) {
                        log.push(format!("[err] {line}"));
                    }
                    if stdout.trim().is_empty() && stderr.trim().is_empty() {
                        log.push("(çıktı yok)".to_string());
                    }
                }
                Err(e) => {
                    log.push(format!("Hata: {e}"));
                }
            }
        }
        _ => {
            log.push(format!("İzin verilmeyen komut: '{cmd}' (yardım: help)"));
        }
    }

    if log.len() > 160 {
        let drain_count = log.len() - 160;
        log.drain(0..drain_count);
    }
}

fn apply_theme_preset(idx: usize, theme: &mut UiTheme, bg: &mut [f32; 3]) {
    *theme = UiTheme::default();
    match idx {
        0 => {
            // Koyu Uzay
            *bg = [14.0, 18.0, 32.0];
        }
        1 => {
            // Okyanus
            *bg = [10.0, 30.0, 44.0];
            theme.window_bg = [18, 36, 48, 240];
            theme.window_border = [52, 118, 142, 255];
            theme.title_bar_bg = [22, 52, 68, 255];
            theme.title_bar_focused_bg = [26, 110, 134, 255];
            theme.panel_bg = [24, 46, 62, 224];
            theme.accent = [64, 205, 220, 255];
            theme.slider_fill = [48, 175, 195, 255];
            theme.checkbox_check = [80, 225, 235, 255];
        }
        _ => {
            // Neon
            *bg = [18.0, 10.0, 28.0];
            theme.window_bg = [26, 18, 38, 240];
            theme.window_border = [132, 62, 168, 255];
            theme.title_bar_bg = [48, 24, 68, 255];
            theme.title_bar_focused_bg = [136, 36, 152, 255];
            theme.panel_bg = [34, 22, 50, 224];
            theme.accent = [238, 76, 198, 255];
            theme.slider_fill = [212, 64, 180, 255];
            theme.checkbox_check = [84, 245, 210, 255];
        }
    }
}

fn default_window_transforms() -> [(Vec3, Quat, Vec2); 5] {
    [
        (
            Vec3::new(-1.85, 0.38, 0.35),
            quat_from_y_angle(0.28),
            Vec2::new(340.0, 320.0),
        ),
        (
            Vec3::new(-0.55, 0.25, 0.0),
            quat_from_y_angle(0.08),
            Vec2::new(340.0, 320.0),
        ),
        (
            Vec3::new(0.65, 0.25, 0.0),
            quat_from_y_angle(-0.08),
            Vec2::new(350.0, 360.0),
        ),
        (
            Vec3::new(1.85, 0.38, 0.35),
            quat_from_y_angle(-0.28),
            Vec2::new(320.0, 310.0),
        ),
        (
            Vec3::new(-1.15, -0.45, 0.55),
            quat_from_y_angle(0.14),
            Vec2::new(330.0, 240.0),
        ),
    ]
}

fn run_layout_preserving_hud<F: FnOnce(&mut Scene)>(
    scene: &mut Scene,
    fixed_ids: &[WindowId],
    layout_fn: F,
) {
    let mut saved_flags = Vec::with_capacity(fixed_ids.len());
    for &fid in fixed_ids {
        if let Some(w) = scene.get_window_mut(fid) {
            saved_flags.push((fid, w.flags));
            w.flags = WindowFlags(0);
        }
    }
    layout_fn(scene);
    for (fid, flags) in saved_flags {
        if let Some(w) = scene.get_window_mut(fid) {
            w.flags = flags;
        }
    }
}

fn main() {
    let max_frames = parse_max_frames();

    let (mut app, gl) =
        X11App::new("raysab3d - Uzamsal Masaüstü", 1280, 720).expect("failed to init X11App");
    let mut renderer = GlRenderer::new(gl).expect("failed to init GlRenderer");

    let camera = Camera3D::new(
        Vec3::new(0.0, 0.15, 4.6),
        Vec3::ZERO,
        Vec3::Y,
        60.0_f32.to_radians(),
        0.1,
        100.0,
    );

    let mut scene = Scene::new(camera);
    let layouts = default_window_transforms();

    let win_files = scene.add_window(Window3D::new(
        "Dosya Yöneticisi",
        Transform3D::new(layouts[0].0, layouts[0].1, Vec3::ONE),
        layouts[0].2,
    ));
    let win_term = scene.add_window(Window3D::new(
        "Terminal",
        Transform3D::new(layouts[1].0, layouts[1].1, Vec3::ONE),
        layouts[1].2,
    ));
    let win_sys = scene.add_window(Window3D::new(
        "Sistem İzleyici",
        Transform3D::new(layouts[2].0, layouts[2].1, Vec3::ONE),
        layouts[2].2,
    ));
    let win_settings = scene.add_window(Window3D::new(
        "Ayarlar",
        Transform3D::new(layouts[3].0, layouts[3].1, Vec3::ONE),
        layouts[3].2,
    ));
    let win_notepad = scene.add_window(Window3D::new(
        "Not Defteri",
        Transform3D::new(layouts[4].0, layouts[4].1, Vec3::ONE),
        layouts[4].2,
    ));

    let mut dock_win = Window3D::new(
        "Dock",
        Transform3D::new(Vec3::new(0.0, -1.12, 0.35), quat_from_y_angle(0.0), Vec3::ONE),
        Vec2::new(1060.0, 56.0),
    );
    dock_win.flags = WindowFlags::VISIBLE;
    let win_dock = scene.add_window(dock_win);

    let mut hud_win = Window3D::new(
        "Bildirimler",
        Transform3D::new(Vec3::new(1.55, -0.75, 0.85), quat_from_y_angle(-0.18), Vec3::ONE),
        Vec2::new(360.0, 220.0),
    );
    hud_win.flags = WindowFlags::VISIBLE;
    let win_hud = scene.add_window(hud_win);

    let mut extra_windows: Vec<WindowId> = Vec::new();
    let mut draw_list = DrawList3D::new();
    let mut frame_count: u64 = 0;

    // Camera & theme state
    let mut auto_orbit = false;
    let mut camera_dist: f32 = 4.6;
    let mut prev_camera_dist: f32 = camera_dist;
    let mut bg = [14.0f32, 18.0, 32.0];
    let mut theme_idx: usize = 0;
    let mut prev_theme_idx: usize = 0;
    let mut theme_dropdown_open = false;
    apply_theme_preset(theme_idx, &mut scene.theme, &mut bg);

    // Context menu state
    let mut ctx_menu_open = false;
    let mut ctx_menu_window: Option<WindowId> = None;
    let mut ctx_menu_pos = Vec2::new(40.0, 40.0);

    // File manager state
    let mut fm_dir: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut fm_entries = read_dir_entries(&fm_dir);
    let mut fm_scroll: f32 = 0.0;
    let mut fm_selected: Option<usize> = None;
    let mut fm_status = String::from("Hazır");

    // Terminal state
    let mut cmd_input = String::new();
    let mut cmd_active = true;
    let mut cmd_scroll = 0.0f32;
    let mut cmd_log: Vec<String> = vec![
        "raysab3d Terminal v0.3 hazır".to_string(),
        "Yardım için 'help' yazın.".to_string(),
    ];
    let mut selected_log: Option<usize> = None;

    // System monitor state
    let mut sys_tab: usize = 0;
    let (init_cpu, init_ram, mut mem_label) = read_linux_telemetry();
    let mut cpu_history: Vec<f32> = vec![init_cpu; 16];
    let mut ram_history: Vec<f32> = vec![init_ram; 16];
    let mut last_telemetry_sample = Instant::now();

    // Notepad state
    let mut notepad_text =
        String::from("raysab3d Not Defteri\n3D uzamsal masaüstü!\nF11: Tam ekran");
    let mut notepad_active = false;

    // Toast notifications
    let mut toasts = ToastManager::new();
    toasts.push(
        "raysab3d Uzamsal Masaüstü hazır (F11: Tam Ekran)",
        ToastLevel::Info,
        4.0,
    );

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
        toasts.update(dt);

        if now.duration_since(last_telemetry_sample).as_secs_f32() >= 0.25 {
            let (cpu, ram, label) = read_linux_telemetry();
            mem_label = label;
            cpu_history.push(cpu);
            if cpu_history.len() > 32 {
                cpu_history.remove(0);
            }
            ram_history.push(ram);
            if ram_history.len() > 32 {
                ram_history.remove(0);
            }
            last_telemetry_sample = now;
        }

        scene.begin_frame();
        let viewport = app.size();
        for ev in app.poll_events() {
            if let InputEvent::Key {
                key: KeyCode::Escape,
                pressed: true,
                ..
            } = ev
            {
                if ctx_menu_open {
                    ctx_menu_open = false;
                } else {
                    app.request_close();
                }
            }
            scene.handle_event(&ev, viewport);
        }

        if scene.input.right_pressed {
            if let Some(hw) = scene.hovered_window {
                if hw != win_dock && hw != win_hud {
                    ctx_menu_window = Some(hw);
                    ctx_menu_pos = scene.hovered_local_pos.unwrap_or(Vec2::new(40.0, 40.0));
                    ctx_menu_open = true;
                }
            }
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
            let t = elapsed * 0.45;
            scene.camera.position.x = t.sin() * camera_dist * 0.35;
            scene.camera.position.z = t.cos() * camera_dist;
        } else if (camera_dist - prev_camera_dist).abs() > 0.001 {
            let dir = (scene.camera.position - scene.camera.target).normalize_or_zero();
            let dir = if dir.length_squared() < 1e-4 {
                Vec3::Z
            } else {
                dir
            };
            scene.camera.position = scene.camera.target + dir * camera_dist;
            prev_camera_dist = camera_dist;
        }

        let mut reset_camera_requested = false;
        let mut reset_windows_requested = false;
        let mut layout_arc_requested = false;
        let mut layout_tile_requested = false;
        let mut layout_cascade_requested = false;
        let mut quit_requested = false;
        let mut spawn_requested = false;
        let mut dock_focus: Option<WindowId> = None;
        let mut pending_cd: Option<PathBuf> = None;
        let mut refresh_fm = false;
        let mut pending_cmd: Option<String> = None;
        let mut pending_toasts: Vec<(String, ToastLevel)> = Vec::new();

        let dock_items: Vec<(WindowId, String, bool)> = scene
            .windows
            .iter()
            .filter(|w| w.id != win_dock && w.id != win_hud)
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
            if id == win_files {
                let dir_display = fm_dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| fm_dir.display().to_string());
                ui.panel(&format!("Dizin: {dir_display}"), |ui| {
                    ui.begin_row();
                    if ui.button("Üst") {
                        if let Some(parent) = fm_dir.parent() {
                            pending_cd = Some(parent.to_path_buf());
                        }
                    }
                    if ui.button("Yenile") {
                        refresh_fm = true;
                    }
                    ui.end_row();

                    ui.scroll_area(170.0, &mut fm_scroll, |ui| {
                        if fm_dir.parent().is_some() && ui.list_item("[..] Üst Dizin", false) {
                            if let Some(parent) = fm_dir.parent() {
                                pending_cd = Some(parent.to_path_buf());
                            }
                        }
                        for (idx, entry) in fm_entries.iter().enumerate() {
                            let label = if entry.is_dir {
                                format!("[DIR] {}", entry.name)
                            } else {
                                format!("{} ({} B)", entry.name, entry.size)
                            };
                            if ui.list_item(&label, fm_selected == Some(idx)) {
                                fm_selected = Some(idx);
                                if entry.is_dir {
                                    pending_cd = Some(fm_dir.join(&entry.name));
                                } else {
                                    fm_status = format!("{} ({} B)", entry.name, entry.size);
                                }
                            }
                        }
                    });
                    ui.label(&fm_status);
                });
            } else if id == win_term {
                ui.panel("Etkileşimli Kabuk", |ui| {
                    if ui.text_input("Komut (ls, pwd, date...)", &mut cmd_input, &mut cmd_active)
                        && !cmd_input.trim().is_empty()
                    {
                        pending_cmd = Some(cmd_input.clone());
                        cmd_input.clear();
                    }
                    ui.scroll_area(175.0, &mut cmd_scroll, |ui| {
                        for (idx, line) in cmd_log.iter().enumerate() {
                            if ui.list_item(line, selected_log == Some(idx)) {
                                selected_log = Some(idx);
                            }
                        }
                    });
                    ui.begin_row();
                    if ui.button("Temizle") {
                        pending_cmd = Some("clear".to_string());
                    }
                    if ui.button("ls") {
                        pending_cmd = Some("ls".to_string());
                    }
                    if ui.button("uname -a") {
                        pending_cmd = Some("uname -a".to_string());
                    }
                    ui.end_row();
                });
            } else if id == win_sys {
                ui.tabs(&["Performans", "3D Sahne"], &mut sys_tab);
                if sys_tab == 0 {
                    ui.panel("Sistem Telemetrisi", |ui| {
                        let cur_cpu = cpu_history.last().copied().unwrap_or(0.0);
                        let cur_ram = ram_history.last().copied().unwrap_or(0.0);
                        ui.label(&format!("Kare: {frame_count}  FPS: {fps:.1}"));
                        ui.label(&format!("Bellek: {mem_label}"));
                        ui.progress_bar(cur_cpu / 100.0, &format!("CPU: {cur_cpu:.0}%"));
                        ui.progress_bar(cur_ram / 100.0, &format!("RAM: {cur_ram:.0}%"));
                        ui.sparkline("CPU Yükü (%)", &cpu_history, 0.0, 100.0);
                        ui.sparkline("RAM (%)", &ram_history, 0.0, 100.0);
                    });
                } else {
                    ui.panel("3D Küp Önizleme", |ui| {
                        ui.label("Arka uç: X11 + OpenGL 3.3");
                        ui.viewport_3d(175.0, elapsed * 1.1, 0.45, [14, 18, 28, 255], |vp| {
                            vp.push_shaded_cube(0.9);
                        });
                    });
                }
            } else if id == win_settings {
                ui.panel("Görünüm & Kamera", |ui| {
                    if ui.dropdown(
                        "Tema",
                        &["Koyu Uzay", "Okyanus", "Neon"],
                        &mut theme_idx,
                        &mut theme_dropdown_open,
                    ) {
                        // Applied after render_windows
                    }
                    ui.slider("Kırmızı", &mut bg[0], 0.0, 255.0);
                    ui.slider("Yeşil", &mut bg[1], 0.0, 255.0);
                    ui.slider("Mavi", &mut bg[2], 0.0, 255.0);
                    ui.checkbox("Otomatik Kamera Dönüşü", &mut auto_orbit);
                    ui.slider("Kamera Z", &mut camera_dist, 2.5, 8.0);
                    ui.begin_row();
                    if ui.button("Kamerayı Sıfırla") {
                        reset_camera_requested = true;
                    }
                    if ui.button("Çıkış") {
                        quit_requested = true;
                    }
                    ui.end_row();
                });
            } else if id == win_notepad {
                ui.panel("Hızlı Notlar", |ui| {
                    ui.text_area(135.0, &mut notepad_text, &mut notepad_active);
                    ui.begin_row();
                    if ui.button("Temizle") {
                        notepad_text.clear();
                        pending_toasts
                            .push(("Not Defteri temizlendi".to_string(), ToastLevel::Warn));
                    }
                    ui.label(&format!("{} satır", notepad_text.split('\n').count()));
                    ui.end_row();
                });
            } else if id == win_dock {
                ui.begin_row();
                if ui.button("+ Yeni") {
                    spawn_requested = true;
                }
                if ui.button("3D Yay") {
                    layout_arc_requested = true;
                }
                if ui.button("Izgara") {
                    layout_tile_requested = true;
                }
                if ui.button("Kademe") {
                    layout_cascade_requested = true;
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
            } else if id == win_hud {
                ui.render_toasts(&toasts);
            } else if extra_windows.contains(&id) {
                ui.panel("Not Penceresi", |ui| {
                    ui.label("Dock veya sağ tık menüsünden açıldı.");
                    ui.label("Sağ sürükle: kamera döndür");
                    ui.label("Orta sürükle: kamera kaydır");
                    ui.label("Ctrl+Tekerlek: pencere Z derinliği");
                });
            }

            if ctx_menu_open && ctx_menu_window == Some(id) {
                let mut close_ctx_menu = false;
                ui.context_menu(ctx_menu_pos, &mut ctx_menu_open, |ui| {
                    if ui.list_item("+ Yeni Pencere", false) {
                        spawn_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("3D Yay", false) {
                        layout_arc_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Izgara", false) {
                        layout_tile_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Kademe", false) {
                        layout_cascade_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Pencereleri Sıfırla", false) {
                        reset_windows_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Kamerayı Sıfırla", false) {
                        reset_camera_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Menüyü Kapat", false) {
                        close_ctx_menu = true;
                    }
                });
                if close_ctx_menu {
                    ctx_menu_open = false;
                }
            }
        });

        for (msg, level) in pending_toasts {
            toasts.push(msg, level, 3.0);
        }

        if prev_theme_idx != theme_idx {
            prev_theme_idx = theme_idx;
            apply_theme_preset(theme_idx, &mut scene.theme, &mut bg);
            toasts.push("Tema güncellendi", ToastLevel::Info, 2.5);
        }

        if let Some(new_dir) = pending_cd {
            fm_dir = new_dir;
            fm_entries = read_dir_entries(&fm_dir);
            fm_scroll = 0.0;
            fm_selected = None;
            fm_status = format!("{} öğe", fm_entries.len());
        } else if refresh_fm {
            fm_entries = read_dir_entries(&fm_dir);
            fm_status = format!("{} öğe", fm_entries.len());
        }

        if let Some(cmd) = pending_cmd {
            run_safe_command(&cmd, &fm_dir, &mut cmd_log);
            toasts.push(format!("Komut çalıştırıldı: {cmd}"), ToastLevel::Info, 2.5);
        }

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
                Vec2::new(280.0, 180.0),
            ));
            extra_windows.push(new_id);
            toasts.push(format!("Pencere #{idx} açıldı"), ToastLevel::Success, 3.0);
        }

        if layout_arc_requested {
            run_layout_preserving_hud(&mut scene, &[win_dock, win_hud], |s| {
                s.arrange_arc_3d(3.8, 1.4);
            });
            toasts.push("Düzen: 3D Yay", ToastLevel::Success, 2.5);
        }
        if layout_tile_requested {
            run_layout_preserving_hud(&mut scene, &[win_dock, win_hud], |s| {
                s.tile_windows();
            });
            toasts.push("Düzen: Izgara", ToastLevel::Success, 2.5);
        }
        if layout_cascade_requested {
            run_layout_preserving_hud(&mut scene, &[win_dock, win_hud], |s| {
                s.cascade_windows();
            });
            toasts.push("Düzen: Kademe", ToastLevel::Success, 2.5);
        }

        if reset_windows_requested {
            let targets = [win_files, win_term, win_sys, win_settings, win_notepad];
            for (wid, (pos, rot, size)) in targets.iter().zip(layouts.iter()) {
                if let Some(w) = scene.get_window_mut(*wid) {
                    w.transform = Transform3D::new(*pos, *rot, Vec3::ONE);
                    w.logical_size = *size;
                    w.flags = WindowFlags::default();
                }
            }
            toasts.push("Pencereler sıfırlandı", ToastLevel::Info, 2.5);
        }

        if reset_camera_requested {
            camera_dist = 4.6;
            prev_camera_dist = 4.6;
            auto_orbit = false;
            scene.camera.position = Vec3::new(0.0, 0.15, 4.6);
            scene.camera.target = Vec3::ZERO;
            toasts.push("Kamera sıfırlandı", ToastLevel::Info, 2.5);
        }
        if quit_requested {
            app.request_close();
        }

        renderer.render(
            viewport,
            [bg[0] as u8, bg[1] as u8, bg[2] as u8, 255],
            &draw_list,
        );
        app.swap_buffers();
        frame_count += 1;
    }
}
