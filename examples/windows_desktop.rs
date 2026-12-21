#[cfg(windows)]
fn main() {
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
    use raysab3d_win32::{GlRenderer, Win32App};

    fn quat_from_y_angle(rad: f32) -> Quat {
        let half = rad * 0.5;
        Quat {
            x: 0.0,
            y: half.sin(),
            z: 0.0,
            w: half.cos(),
        }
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

    fn run_safe_win_command(raw: &str, cwd: &Path, log: &mut Vec<String>) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        log.push(format!("> {trimmed}"));
        let mut parts = trimmed.split_whitespace();
        let Some(cmd) = parts.next() else {
            return;
        };
        let args: Vec<&str> = parts.collect();

        match cmd {
            "clear" | "cls" => {
                log.clear();
            }
            "help" => {
                log.push("Komutlar: dir, pwd, hostname, ver, echo, date, clear".to_string());
            }
            "pwd" => {
                log.push(cwd.display().to_string());
            }
            "dir" | "hostname" | "ver" | "echo" => {
                let mut command = Command::new("cmd");
                command.arg("/C").arg(cmd).args(&args).current_dir(cwd);
                match command.output() {
                    Ok(out) => {
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        for line in stdout.lines().take(30) {
                            log.push(line.to_string());
                        }
                        for line in stderr.lines().take(10) {
                            log.push(format!("[err] {line}"));
                        }
                    }
                    Err(e) => log.push(format!("Hata: {e}")),
                }
            }
            _ => {
                log.push(format!("İzin verilmeyen komut: '{cmd}' (yardım: help)"));
            }
        }
        if log.len() > 140 {
            let drain_count = log.len() - 140;
            log.drain(0..drain_count);
        }
    }

    fn apply_theme_preset(idx: usize, theme: &mut UiTheme, bg: &mut [f32; 3]) {
        *theme = UiTheme::default();
        match idx {
            0 => {
                *bg = [14.0, 18.0, 32.0];
            }
            1 => {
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

    let max_frames: Option<u64> = {
        let mut args = std::env::args().skip(1);
        let mut limit = None;
        while let Some(arg) = args.next() {
            if arg == "--frames" {
                if let Some(val) = args.next() {
                    if let Ok(n) = val.parse::<u64>() {
                        limit = Some(n);
                    }
                }
            }
        }
        limit
    };

    let (mut app, gl) =
        Win32App::new("raysab3d - Windows 3D Masaüstü", 1280, 720).expect("Win32App failed");
    let mut renderer = GlRenderer::new(gl).expect("GlRenderer failed");

    let camera = Camera3D::new(
        Vec3::new(0.0, 0.15, 4.6),
        Vec3::ZERO,
        Vec3::Y,
        60.0_f32.to_radians(),
        0.1,
        100.0,
    );
    let mut scene = Scene::new(camera);

    let layouts = [
        (
            Vec3::new(-1.85, 0.35, 0.35),
            quat_from_y_angle(0.28),
            Vec2::new(340.0, 320.0),
        ),
        (
            Vec3::new(-0.55, 0.15, 0.0),
            quat_from_y_angle(0.08),
            Vec2::new(340.0, 320.0),
        ),
        (
            Vec3::new(0.65, 0.15, 0.0),
            quat_from_y_angle(-0.08),
            Vec2::new(350.0, 320.0),
        ),
        (
            Vec3::new(1.85, 0.35, 0.35),
            quat_from_y_angle(-0.28),
            Vec2::new(320.0, 310.0),
        ),
    ];

    let win_files = scene.add_window(Window3D::new(
        "Dosya Yöneticisi",
        Transform3D::new(layouts[0].0, layouts[0].1, Vec3::ONE),
        layouts[0].2,
    ));
    let win_term = scene.add_window(Window3D::new(
        "Windows Konsol",
        Transform3D::new(layouts[1].0, layouts[1].1, Vec3::ONE),
        layouts[1].2,
    ));
    let win_sys = scene.add_window(Window3D::new(
        "Sistem İzleyici (Win32)",
        Transform3D::new(layouts[2].0, layouts[2].1, Vec3::ONE),
        layouts[2].2,
    ));
    let win_theme = scene.add_window(Window3D::new(
        "Ayarlar",
        Transform3D::new(layouts[3].0, layouts[3].1, Vec3::ONE),
        layouts[3].2,
    ));
    let notes_layout = (
        Vec3::new(0.0, 0.92, -0.35),
        quat_from_y_angle(0.0),
        Vec2::new(340.0, 290.0),
    );
    let win_notes = scene.add_window(Window3D::new(
        "Not Defteri",
        Transform3D::new(notes_layout.0, notes_layout.1, Vec3::ONE),
        notes_layout.2,
    ));

    let mut dock_win = Window3D::new(
        "Dock",
        Transform3D::new(Vec3::new(0.0, -1.08, 0.25), quat_from_y_angle(0.0), Vec3::ONE),
        Vec2::new(960.0, 56.0),
    );
    dock_win.flags = WindowFlags::VISIBLE;
    let win_dock = scene.add_window(dock_win);

    let mut extra_windows: Vec<WindowId> = Vec::new();
    let mut draw_list = DrawList3D::new();
    let mut frame_count: u64 = 0;

    let mut toasts = ToastManager::new();
    toasts.push(
        "raysab3d Win32 Masaüstü hazır (F11: Tam Ekran)",
        ToastLevel::Success,
        4.0,
    );

    let mut auto_orbit = false;
    let mut camera_dist: f32 = 4.6;
    let mut prev_camera_dist: f32 = camera_dist;
    let mut bg = [14.0f32, 18.0, 32.0];
    let mut theme_idx: usize = 0;
    let mut prev_theme_idx: usize = 0;
    let mut theme_dropdown_open = false;
    apply_theme_preset(theme_idx, &mut scene.theme, &mut bg);

    let mut ctx_menu_open = false;
    let mut ctx_menu_window: Option<WindowId> = None;
    let mut ctx_menu_pos = Vec2::new(40.0, 40.0);

    let mut fm_dir: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut fm_entries = read_dir_entries(&fm_dir);
    let mut fm_scroll: f32 = 0.0;
    let mut fm_selected: Option<usize> = None;
    let mut fm_status = String::from("Hazır");

    let mut cmd_input = String::new();
    let mut cmd_active = true;
    let mut cmd_scroll = 0.0f32;
    let mut cmd_log: Vec<String> = vec![
        "raysab3d Win32 + WGL OpenGL 3.3 hazır".to_string(),
        "Yardım için 'help' yazın.".to_string(),
    ];
    let mut selected_log: Option<usize> = None;

    let mut notes_text = String::from(
        "raysab3d Not Defteri\nWin32 + WGL OpenGL 3.3\nF11: Tam Ekran\nSağ tık: Bağlam menüsü",
    );
    let mut notes_active = false;

    let mut sys_tab: usize = 0;
    let mut fps_history: Vec<f32> = vec![60.0; 16];
    let mut frame_ms_history: Vec<f32> = vec![16.6; 16];
    let mut last_sample = Instant::now();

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

        if now.duration_since(last_sample).as_secs_f32() >= 0.25 {
            fps_history.push(fps.clamp(0.0, 144.0));
            if fps_history.len() > 32 {
                fps_history.remove(0);
            }
            frame_ms_history.push((dt * 1000.0).clamp(0.0, 50.0));
            if frame_ms_history.len() > 32 {
                frame_ms_history.remove(0);
            }
            last_sample = now;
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
                if hw != win_dock {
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
                toasts.push("Pencere kapatıldı", ToastLevel::Warn, 2.5);
            }
        }

        scene.update(dt);
        toasts.update(dt);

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

        #[derive(Clone, Copy)]
        enum LayoutAction {
            Arc,
            Tile,
            Cascade,
        }

        let mut reset_camera_requested = false;
        let mut reset_windows_requested = false;
        let mut quit_requested = false;
        let mut spawn_requested = false;
        let mut layout_requested: Option<LayoutAction> = None;
        let mut dock_focus: Option<WindowId> = None;
        let mut pending_cd: Option<PathBuf> = None;
        let mut refresh_fm = false;
        let mut pending_cmd: Option<String> = None;
        let mut notes_toast: Option<(&'static str, ToastLevel)> = None;

        let dock_items: Vec<(WindowId, String, bool)> = scene
            .windows
            .iter()
            .filter(|w| w.id != win_dock)
            .map(|w| (w.id, w.title.clone(), w.flags.contains(WindowFlags::MINIMIZED)))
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
                ui.panel("Komut Satırı", |ui| {
                    if ui.text_input("Komut (dir, pwd, ver...)", &mut cmd_input, &mut cmd_active)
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
                    if ui.button("dir") {
                        pending_cmd = Some("dir".to_string());
                    }
                    ui.end_row();
                });
            } else if id == win_sys {
                ui.tabs(&["Performans", "3D Sahne"], &mut sys_tab);
                if sys_tab == 0 {
                    ui.panel("Win32 Telemetri", |ui| {
                        ui.label(&format!("Kare: {frame_count}  FPS: {fps:.1}"));
                        ui.progress_bar(
                            (fps / 144.0).clamp(0.0, 1.0),
                            &format!("FPS: {fps:.0}/144"),
                        );
                        ui.progress_bar(
                            ((dt * 1000.0) / 33.3).clamp(0.0, 1.0),
                            &format!("Kare: {:.1} ms", dt * 1000.0),
                        );
                        ui.sparkline("FPS", &fps_history, 0.0, 144.0);
                        ui.sparkline("Kare Süresi (ms)", &frame_ms_history, 0.0, 50.0);
                    });
                } else {
                    ui.panel("3D Küp Önizleme", |ui| {
                        ui.label("Arka uç: Win32 + WGL OpenGL 3.3");
                        ui.viewport_3d(175.0, elapsed * 1.1, 0.45, [14, 18, 28, 255], |vp| {
                            vp.push_shaded_cube(0.9);
                        });
                    });
                }
            } else if id == win_theme {
                ui.panel("Görünüm & Kamera", |ui| {
                    ui.dropdown(
                        "Tema",
                        &["Koyu Uzay", "Okyanus", "Neon"],
                        &mut theme_idx,
                        &mut theme_dropdown_open,
                    );
                    ui.slider("Kırmızı", &mut bg[0], 0.0, 255.0);
                    ui.slider("Yeşil", &mut bg[1], 0.0, 255.0);
                    ui.slider("Mavi", &mut bg[2], 0.0, 255.0);
                    ui.checkbox("Otomatik Kamera", &mut auto_orbit);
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
            } else if id == win_notes {
                ui.panel("Not Defteri", |ui| {
                    ui.text_area(175.0, &mut notes_text, &mut notes_active);
                    ui.begin_row();
                    if ui.button("Kaydet") {
                        notes_toast = Some(("Not kaydedildi", ToastLevel::Success));
                    }
                    if ui.button("Temizle") {
                        notes_text.clear();
                        notes_toast = Some(("Not defteri temizlendi", ToastLevel::Info));
                    }
                    ui.end_row();
                });
            } else if id == win_dock {
                ui.begin_row();
                if ui.button("+ Yeni") {
                    spawn_requested = true;
                }
                if ui.button("3D Yay") {
                    layout_requested = Some(LayoutAction::Arc);
                }
                if ui.button("Izgara") {
                    layout_requested = Some(LayoutAction::Tile);
                }
                if ui.button("Kademe") {
                    layout_requested = Some(LayoutAction::Cascade);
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
                ui.render_toasts(&toasts);
            } else if extra_windows.contains(&id) {
                ui.panel("Yeni Pencere", |ui| {
                    ui.label("Windows 3D pencere!");
                });
            }

            if ctx_menu_open && ctx_menu_window == Some(id) {
                let mut close_ctx_menu = false;
                ui.context_menu(ctx_menu_pos, &mut ctx_menu_open, |ui| {
                    if ui.list_item("+ Yeni Pencere", false) {
                        spawn_requested = true;
                        close_ctx_menu = true;
                    }
                    if ui.list_item("3D Yay Düzeni", false) {
                        layout_requested = Some(LayoutAction::Arc);
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Izgara Düzeni", false) {
                        layout_requested = Some(LayoutAction::Tile);
                        close_ctx_menu = true;
                    }
                    if ui.list_item("Kademe Düzeni", false) {
                        layout_requested = Some(LayoutAction::Cascade);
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

        if prev_theme_idx != theme_idx {
            prev_theme_idx = theme_idx;
            apply_theme_preset(theme_idx, &mut scene.theme, &mut bg);
            let name = match theme_idx {
                0 => "Koyu Uzay",
                1 => "Okyanus",
                _ => "Neon",
            };
            toasts.push(format!("Tema değiştirildi: {name}"), ToastLevel::Info, 2.5);
        }

        if let Some((msg, level)) = notes_toast {
            toasts.push(msg, level, 2.5);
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
            toasts.push("Dosya listesi yenilendi", ToastLevel::Info, 2.0);
        }

        if let Some(cmd) = pending_cmd {
            run_safe_win_command(&cmd, &fm_dir, &mut cmd_log);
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
                Vec2::new(260.0, 170.0),
            ));
            extra_windows.push(new_id);
            toasts.push(
                format!("Pencere #{idx} oluşturuldu"),
                ToastLevel::Success,
                2.5,
            );
        }
        if let Some(action) = layout_requested {
            if let Some(dock) = scene.get_window_mut(win_dock) {
                dock.flags = WindowFlags::NONE;
            }
            match action {
                LayoutAction::Arc => {
                    scene.arrange_arc_3d(4.1, 1.45);
                    toasts.push("3D Yay düzeni uygulandı", ToastLevel::Info, 2.5);
                }
                LayoutAction::Tile => {
                    scene.tile_windows();
                    toasts.push("Izgara düzeni uygulandı", ToastLevel::Info, 2.5);
                }
                LayoutAction::Cascade => {
                    scene.cascade_windows();
                    toasts.push("Kademe düzeni uygulandı", ToastLevel::Info, 2.5);
                }
            }
            if let Some(dock) = scene.get_window_mut(win_dock) {
                dock.flags = WindowFlags::VISIBLE;
            }
        }
        if reset_windows_requested {
            let targets = [win_files, win_term, win_sys, win_theme, win_notes];
            let all_layouts = [
                layouts[0],
                layouts[1],
                layouts[2],
                layouts[3],
                notes_layout,
            ];
            for (wid, (pos, rot, size)) in targets.iter().zip(all_layouts.iter()) {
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
            toasts.push("Kamera sıfırlandı", ToastLevel::Info, 2.0);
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

#[cfg(not(windows))]
fn main() {
    println!("windows_desktop example is built for Windows (x86_64-pc-windows-gnu).");
}
