use crate::state::{CompanionInstanceConfig, RuntimeState, VisualInsets};
use crate::win32::monitors::{clamp_window_to_monitors, default_spawn_position};
use crate::win32::window_fx::{apply_window_theme_frame, move_window_no_activate};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn init_existing_pet_window(
    app: &AppHandle,
    inst: &CompanionInstanceConfig,
    always_on_top: bool,
    visible: bool,
) {
    let Some(win) = app.get_webview_window(&inst.id) else {
        return;
    };

    let state = app.state::<RuntimeState>();
    let insets = state
        .visual_insets
        .lock()
        .unwrap()
        .get(&inst.id)
        .copied()
        .unwrap_or_else(VisualInsets::default);

    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(340, 340));

    let (raw_x, raw_y) = match (inst.x, inst.y) {
        (Some(sx), Some(sy)) => (sx, sy),
        _ => {
            let (dx, dy) =
                default_spawn_position(size.width as i32, size.height as i32, insets, scale);
            // Offset additional companions horizontally so they don't overlap on spawn
            let offset = if inst.id == "pet-main" { 0 } else { -130 };
            (dx + (offset as f64 * scale).round() as i32, dy)
        }
    };

    let (clamped_x, clamped_y) = clamp_window_to_monitors(
        raw_x,
        raw_y,
        size.width as i32,
        size.height as i32,
        insets,
        scale,
    );

    let _ = move_window_no_activate(&win, clamped_x, clamped_y);
    let _ = win.set_always_on_top(always_on_top);
    let _ = win.set_ignore_cursor_events(true);

    {
        let mut cfg = state.app_config.lock().unwrap();
        if let Some(found) = cfg.instances.iter_mut().find(|i| i.id == inst.id) {
            found.x = Some(clamped_x);
            found.y = Some(clamped_y);
        }
    }

    if visible {
        let _ = win.show();
    }
}

pub fn spawn_companion_window(
    app: &AppHandle,
    inst: &CompanionInstanceConfig,
    always_on_top: bool,
    visible: bool,
) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(&inst.id) {
        if visible {
            let _ = existing.show();
        }
        return Ok(());
    }

    let url = format!("index.html?mode=pet&id={}", inst.id);
    WebviewWindowBuilder::new(app, &inst.id, WebviewUrl::App(url.into()))
        .title(format!("PROJECT:pet — {}", inst.custom_name))
        .inner_size(340.0, 340.0)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(always_on_top)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .no_redirection_bitmap(true)
        .build()
        .map_err(|e| e.to_string())?;

    init_existing_pet_window(app, inst, always_on_top, visible);
    Ok(())
}

pub fn open_dashboard_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("dashboard") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return Ok(());
    }

    let is_dark = app
        .state::<RuntimeState>()
        .app_config
        .lock()
        .unwrap()
        .theme
        != "light";

    let bg = if is_dark {
        tauri::window::Color(4, 4, 5, 255)
    } else {
        tauri::window::Color(241, 245, 251, 255)
    };

    let win = WebviewWindowBuilder::new(
        app,
        "dashboard",
        WebviewUrl::App("index.html?mode=dashboard".into()),
    )
    .title("PROJECT:pet — Control Studio")
    .inner_size(940.0, 640.0)
    .min_inner_size(760.0, 540.0)
    .background_color(bg)
    .center()
    .resizable(true)
    .decorations(true)
    .build()
    .map_err(|e| e.to_string())?;

    apply_window_theme_frame(&win, is_dark);

    let _ = win.set_focus();
    Ok(())
}
