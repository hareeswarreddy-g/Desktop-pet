mod ai;
mod commands;
mod state;
mod tray;
mod win32;
mod windows_mgr;

use state::RuntimeState;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tray::apply_autostart;
use win32::cursor_hit::spawn_hit_test_loop;
use windows_mgr::{init_existing_pet_window, spawn_companion_window};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("project-pet"));

            let runtime = RuntimeState::new(config_dir);
            let initial_cfg = runtime.app_config.lock().unwrap().clone();
            app.manage(runtime);

            // Only register Windows Login Startup automatically from the self-contained
            // release binary so Windows never boots into a broken dev-server URL.
            if !cfg!(debug_assertions) && initial_cfg.launch_on_startup {
                apply_autostart(app.handle(), true);
            }

            for inst in &initial_cfg.instances {
                if inst.id == "pet-main" {
                    init_existing_pet_window(
                        app.handle(),
                        inst,
                        initial_cfg.always_on_top,
                        initial_cfg.visible,
                    );
                } else {
                    let _ = spawn_companion_window(
                        app.handle(),
                        inst,
                        initial_cfg.always_on_top,
                        initial_cfg.visible,
                    );
                }
            }

            app.state::<RuntimeState>().save_config();

            if let Err(err) = tray::setup_tray(app.handle()) {
                eprintln!("[PROJECT:pet] failed setting up tray: {err}");
            }

            spawn_hit_test_loop(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_monitors,
            commands::get_taskbar_info_cmd,
            commands::get_window_ledges,
            commands::get_cursor_pos,
            commands::get_memory_stats,
            commands::get_autostart_status,
            commands::get_config_dir_path,
            commands::get_window_snapshot,
            commands::move_pet_window,
            commands::update_hit_regions,
            commands::set_drag_lock,
            commands::get_app_state,
            commands::update_global_settings,
            commands::update_instance_config,
            commands::award_companion_xp,
            commands::upsert_custom_personality,
            commands::delete_custom_personality,
            commands::report_peer_state,
            commands::spawn_companion_instance,
            commands::remove_companion_instance,
            commands::import_custom_pack,
            commands::trigger_instance_action,
            commands::reset_pet_position,
            commands::open_control_studio,
            commands::hide_to_tray,
            commands::quit_app,
            commands::get_desktop_context,
            commands::ask_companion_ai,
            commands::get_ml_brain_summary,
            commands::check_ml_suggestion,
            commands::respond_ml_suggestion,
            commands::toggle_habit_autorun,
            commands::delete_ml_entry,
            commands::reset_ml_brain,
            commands::manage_todo_item,
            commands::poll_due_reminders,
            commands::prepare_whatsapp_draft,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PROJECT:pet");
}
