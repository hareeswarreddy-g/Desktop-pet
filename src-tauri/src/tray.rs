use crate::state::{AppStateConfig, RuntimeState, TrayMenuHandles};
use crate::win32::monitors::{clamp_window_to_monitors, default_spawn_position};
use crate::win32::window_fx::move_window_no_activate;
use crate::windows_mgr::open_dashboard_window;
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

pub fn sync_tray_and_emit(app: &AppHandle, cfg: &AppStateConfig) {
    let state = app.state::<RuntimeState>();
    let active_inst = cfg
        .instances
        .iter()
        .find(|i| i.id == cfg.active_instance_id)
        .or_else(|| cfg.instances.first());

    if let Ok(guard) = state.tray_handles.lock() {
        if let Some(handles) = guard.as_ref() {
            let vis_label = if cfg.visible {
                "Hide Companions"
            } else {
                "Show Companions"
            };
            let _ = handles.toggle_visibility.set_text(vis_label);
            let _ = handles
                .toggle_wander
                .set_checked(active_inst.map(|i| i.wandering_paused).unwrap_or(false));
            let _ = handles
                .toggle_perching
                .set_checked(cfg.window_perching_enabled);
            let _ = handles.toggle_topmost.set_checked(cfg.always_on_top);
            let _ = handles
                .toggle_click_through
                .set_checked(cfg.click_through_locked);
            let _ = handles.toggle_autostart.set_checked(cfg.launch_on_startup);
        }
    }
    let _ = app.emit("pet://state-changed", cfg.clone());
}

pub fn apply_all_visibility(app: &AppHandle, visible: bool) {
    let state = app.state::<RuntimeState>();
    let cfg_snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        cfg.visible = visible;
        cfg.clone()
    };
    state.save_config();

    for (label, win) in app.webview_windows() {
        if label.starts_with("pet-") {
            if visible {
                let _ = win.show();
            } else {
                let _ = win.hide();
            }
        }
    }
    sync_tray_and_emit(app, &cfg_snapshot);
}

pub fn apply_autostart(app: &AppHandle, enable: bool) {
    let manager = app.autolaunch();
    let res = if enable {
        manager.enable()
    } else {
        manager.disable()
    };
    if let Err(err) = res {
        eprintln!("[PROJECT:pet] autostart update warning: {err}");
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<RuntimeState>();
    let cfg = state.app_config.lock().unwrap().clone();
    let active_inst = cfg
        .instances
        .iter()
        .find(|i| i.id == cfg.active_instance_id)
        .or_else(|| cfg.instances.first());

    let vis_text = if cfg.visible {
        "Hide Companions"
    } else {
        "Show Companions"
    };

    let open_studio = MenuItemBuilder::with_id("open_studio", "Open Control Studio")
        .build(app)
        .map_err(|e| e.to_string())?;

    let toggle_visibility = MenuItemBuilder::with_id("toggle_visibility", vis_text)
        .build(app)
        .map_err(|e| e.to_string())?;

    let toggle_wander = CheckMenuItemBuilder::with_id("toggle_wander", "Pause Wandering")
        .checked(active_inst.map(|i| i.wandering_paused).unwrap_or(false))
        .build(app)
        .map_err(|e| e.to_string())?;

    let toggle_perching =
        CheckMenuItemBuilder::with_id("toggle_perching", "Sit on App Windows")
            .checked(cfg.window_perching_enabled)
            .build(app)
            .map_err(|e| e.to_string())?;

    let toggle_topmost = CheckMenuItemBuilder::with_id("toggle_topmost", "Always on Top")
        .checked(cfg.always_on_top)
        .build(app)
        .map_err(|e| e.to_string())?;

    let toggle_click_through =
        CheckMenuItemBuilder::with_id("toggle_click_through", "Lock Click-Through")
            .checked(cfg.click_through_locked)
            .build(app)
            .map_err(|e| e.to_string())?;

    let toggle_autostart =
        CheckMenuItemBuilder::with_id("toggle_autostart", "Start with Windows")
            .checked(cfg.launch_on_startup)
            .build(app)
            .map_err(|e| e.to_string())?;

    let reset_position = MenuItemBuilder::with_id("reset_position", "Reset Positions")
        .build(app)
        .map_err(|e| e.to_string())?;

    let sep1 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    let quit = MenuItemBuilder::with_id("quit", "Quit PROJECT:pet")
        .build(app)
        .map_err(|e| e.to_string())?;

    let menu = MenuBuilder::new(app)
        .items(&[
            &open_studio,
            &toggle_visibility,
            &sep1,
            &toggle_wander,
            &toggle_perching,
            &toggle_topmost,
            &toggle_click_through,
            &toggle_autostart,
            &reset_position,
            &sep2,
            &quit,
        ])
        .build()
        .map_err(|e| e.to_string())?;

    {
        let mut handles_guard = state.tray_handles.lock().unwrap();
        *handles_guard = Some(TrayMenuHandles {
            toggle_visibility,
            toggle_wander,
            toggle_perching,
            toggle_topmost,
            toggle_click_through,
            toggle_autostart,
        });
    }

    let mut builder = TrayIconBuilder::new()
        .tooltip("PROJECT:pet — Living Pixel Companion")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let next_vis = {
                    let state = app.state::<RuntimeState>();
                    let cfg = state.app_config.lock().unwrap();
                    !cfg.visible
                };
                apply_all_visibility(app, next_vis);
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "open_studio" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = open_dashboard_window(&app_handle);
                    });
                }
                "toggle_visibility" => {
                    let next_vis = {
                        let state = app.state::<RuntimeState>();
                        let cfg = state.app_config.lock().unwrap();
                        !cfg.visible
                    };
                    apply_all_visibility(app, next_vis);
                }
                "toggle_wander" => {
                    let cfg_snapshot = {
                        let state = app.state::<RuntimeState>();
                        let mut cfg = state.app_config.lock().unwrap();
                        let active_id = cfg.active_instance_id.clone();
                        if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == active_id) {
                            inst.wandering_paused = !inst.wandering_paused;
                        }
                        cfg.clone()
                    };
                    app.state::<RuntimeState>().save_config();
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "toggle_perching" => {
                    let cfg_snapshot = {
                        let state = app.state::<RuntimeState>();
                        let mut cfg = state.app_config.lock().unwrap();
                        cfg.window_perching_enabled = !cfg.window_perching_enabled;
                        cfg.clone()
                    };
                    app.state::<RuntimeState>().save_config();
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "toggle_topmost" => {
                    let cfg_snapshot = {
                        let state = app.state::<RuntimeState>();
                        let mut cfg = state.app_config.lock().unwrap();
                        cfg.always_on_top = !cfg.always_on_top;
                        cfg.clone()
                    };
                    app.state::<RuntimeState>().save_config();
                    for (label, win) in app.webview_windows() {
                        if label.starts_with("pet-") {
                            let _ = win.set_always_on_top(cfg_snapshot.always_on_top);
                        }
                    }
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "toggle_click_through" => {
                    let cfg_snapshot = {
                        let state = app.state::<RuntimeState>();
                        let mut cfg = state.app_config.lock().unwrap();
                        cfg.click_through_locked = !cfg.click_through_locked;
                        cfg.clone()
                    };
                    app.state::<RuntimeState>().save_config();
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "toggle_autostart" => {
                    let cfg_snapshot = {
                        let state = app.state::<RuntimeState>();
                        let mut cfg = state.app_config.lock().unwrap();
                        cfg.launch_on_startup = !cfg.launch_on_startup;
                        cfg.clone()
                    };
                    apply_autostart(app, cfg_snapshot.launch_on_startup);
                    app.state::<RuntimeState>().save_config();
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "reset_position" => {
                    let state = app.state::<RuntimeState>();
                    let cfg_snapshot = {
                        let mut cfg = state.app_config.lock().unwrap();
                        cfg.visible = true;
                        let insets_map = state.visual_insets.lock().unwrap().clone();
                        for (idx, inst) in cfg.instances.iter_mut().enumerate() {
                            if let Some(win) = app.get_webview_window(&inst.id) {
                                let insets = insets_map.get(&inst.id).copied().unwrap_or_default();
                                let scale = win.scale_factor().unwrap_or(1.0);
                                let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(340, 340));
                                let (nx, ny) = default_spawn_position(
                                    size.width as i32,
                                    size.height as i32,
                                    insets,
                                    scale,
                                );
                                let offset = -((idx as i32) * (120.0 * scale).round() as i32);
                                let (cx, cy) = clamp_window_to_monitors(
                                    nx + offset,
                                    ny,
                                    size.width as i32,
                                    size.height as i32,
                                    insets,
                                    scale,
                                );
                                let _ = move_window_no_activate(&win, cx, cy);
                                let _ = win.show();
                                inst.x = Some(cx);
                                inst.y = Some(cy);
                                let _ = win.emit("pet://position-reset", (cx, cy));
                            }
                        }
                        cfg.clone()
                    };
                    state.save_config();
                    sync_tray_and_emit(app, &cfg_snapshot);
                }
                "quit" => {
                    app.state::<RuntimeState>().save_config();
                    app.exit(0);
                }
                _ => {}
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app).map_err(|e| e.to_string())?;
    Ok(())
}
