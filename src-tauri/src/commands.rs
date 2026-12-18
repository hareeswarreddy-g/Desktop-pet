use crate::ai::ml_engine::{now_epoch, HabitRecord, MlBrain, MlBrainSummaryDto, ReminderItemDto, TodoItemDto};
use crate::ai::{check_proactive_habit, process_assistant_prompt, AssistantResponseDto};
use crate::state::{
    AppStateConfig, CompanionInstanceConfig, CustomPersonalityDto, GlobalSettingsPatch, HitRegion,
    InstanceConfigPatch, MemoryStatsDto, MonitorInfoDto, PeerPositionDto, RectDto, RuntimeState,
    SpriteSheetPack, TaskbarInfoDto, VisualInsets,
};
use crate::tray::{apply_all_visibility, apply_autostart, sync_tray_and_emit};
use crate::win32::app_windows::get_visible_window_ledges;
use crate::win32::awareness::{read_desktop_context, DesktopContextSnapshot};
use crate::win32::cursor_hit::get_cursor_screen_pos;
use crate::win32::memory::get_process_tree_memory;
use crate::win32::monitors::{
    clamp_window_to_monitors, default_spawn_position, get_all_monitors, get_taskbar_info,
};
use crate::win32::window_fx::{apply_window_theme_frame, move_window_no_activate};
use crate::windows_mgr::{open_dashboard_window, spawn_companion_window};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[derive(serde::Serialize)]
pub struct WindowSnapshotDto {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

#[tauri::command]
pub fn get_monitors() -> Vec<MonitorInfoDto> {
    get_all_monitors()
}

#[tauri::command]
pub fn get_taskbar_info_cmd() -> Option<TaskbarInfoDto> {
    get_taskbar_info()
}

#[tauri::command]
pub fn get_window_ledges() -> Vec<RectDto> {
    get_visible_window_ledges()
}

#[tauri::command]
pub fn get_cursor_pos() -> Option<(i32, i32)> {
    get_cursor_screen_pos()
}

#[tauri::command]
pub fn get_memory_stats() -> MemoryStatsDto {
    get_process_tree_memory()
}

#[tauri::command]
pub fn get_autostart_status(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn get_config_dir_path(state: State<RuntimeState>) -> String {
    state.config_dir().to_string_lossy().to_string()
}

#[tauri::command]
pub fn get_window_snapshot(app: AppHandle, instance_id: String) -> Result<WindowSnapshotDto, String> {
    let win = app
        .get_webview_window(&instance_id)
        .ok_or_else(|| format!("Companion window '{instance_id}' not found"))?;
    let pos = win.outer_position().map_err(|e| e.to_string())?;
    let size = win.outer_size().map_err(|e| e.to_string())?;
    let scale_factor = win.scale_factor().map_err(|e| e.to_string())?;

    Ok(WindowSnapshotDto {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        scale_factor,
    })
}

#[tauri::command]
pub fn move_pet_window(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
    x: i32,
    y: i32,
    persist: Option<bool>,
) -> Result<(i32, i32), String> {
    let win = app
        .get_webview_window(&instance_id)
        .ok_or_else(|| format!("Companion window '{instance_id}' not found"))?;
    let size = win.outer_size().map_err(|e| e.to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let insets = state
        .visual_insets
        .lock()
        .unwrap()
        .get(&instance_id)
        .copied()
        .unwrap_or_default();

    let (cx, cy) =
        clamp_window_to_monitors(x, y, size.width as i32, size.height as i32, insets, scale);
    move_window_no_activate(&win, cx, cy)?;

    {
        let mut cfg = state.app_config.lock().unwrap();
        if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == instance_id) {
            inst.x = Some(cx);
            inst.y = Some(cy);
        }
    }
    if persist.unwrap_or(false) {
        state.save_config();
    }

    Ok((cx, cy))
}

#[tauri::command]
pub fn update_hit_regions(
    state: State<RuntimeState>,
    instance_id: String,
    regions: Vec<HitRegion>,
    insets: Option<VisualInsets>,
) {
    if let Ok(mut guard) = state.hit_regions.lock() {
        guard.insert(instance_id.clone(), regions);
    }
    if let Some(next_insets) = insets {
        if let Ok(mut guard) = state.visual_insets.lock() {
            guard.insert(instance_id, next_insets);
        }
    }
}

#[tauri::command]
pub fn set_drag_lock(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
    locked: bool,
) {
    if let Ok(mut set) = state.drag_locked.lock() {
        if locked {
            set.insert(instance_id.clone());
        } else {
            set.remove(&instance_id);
        }
    }
    if locked {
        if let Some(win) = app.get_webview_window(&instance_id) {
            if let Ok(mut guard) = state.last_ignore_state.lock() {
                guard.insert(instance_id, false);
            }
            let _ = win.set_ignore_cursor_events(false);
        }
    }
}

#[tauri::command]
pub fn get_app_state(state: State<RuntimeState>) -> AppStateConfig {
    state.app_config.lock().unwrap().clone()
}

#[tauri::command]
pub fn update_global_settings(
    app: AppHandle,
    state: State<RuntimeState>,
    patch: GlobalSettingsPatch,
) -> Result<AppStateConfig, String> {
    let mut theme_changed = None;
    let mut topmost_changed = None;
    let mut vis_changed = None;
    let mut autostart_changed = None;

    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        if let Some(theme) = patch.theme {
            if (theme == "dark" || theme == "light") && cfg.theme != theme {
                cfg.theme = theme.clone();
                theme_changed = Some(theme);
            }
        }
        if let Some(topmost) = patch.always_on_top {
            if cfg.always_on_top != topmost {
                cfg.always_on_top = topmost;
                topmost_changed = Some(topmost);
            }
        }
        if let Some(locked) = patch.click_through_locked {
            cfg.click_through_locked = locked;
        }
        if let Some(vis) = patch.visible {
            if cfg.visible != vis {
                cfg.visible = vis;
                vis_changed = Some(vis);
            }
        }
        if let Some(p) = patch.particles_enabled {
            cfg.particles_enabled = p;
        }
        if let Some(s) = patch.shadows_enabled {
            cfg.shadows_enabled = s;
        }
        if let Some(pause_hidden) = patch.pause_when_hidden {
            cfg.pause_when_hidden = pause_hidden;
        }
        if let Some(perching) = patch.window_perching_enabled {
            cfg.window_perching_enabled = perching;
        }
        if let Some(startup) = patch.launch_on_startup {
            if cfg.launch_on_startup != startup {
                cfg.launch_on_startup = startup;
                autostart_changed = Some(startup);
            }
        }
        if let Some(active_id) = patch.active_instance_id {
            if cfg.instances.iter().any(|i| i.id == active_id) {
                cfg.active_instance_id = active_id;
            }
        }
        if let Some(ai_cfg) = patch.ai_config {
            cfg.ai_config = ai_cfg;
        }
        cfg.clone()
    };

    if let Some(startup) = autostart_changed {
        apply_autostart(&app, startup);
    }

    state.save_config();

    if let Some(theme) = theme_changed {
        if let Some(dash) = app.get_webview_window("dashboard") {
            apply_window_theme_frame(&dash, theme != "light");
        }
    }

    if let Some(topmost) = topmost_changed {
        for (label, win) in app.webview_windows() {
            if label.starts_with("pet-") {
                let _ = win.set_always_on_top(topmost);
            }
        }
    }

    if let Some(vis) = vis_changed {
        apply_all_visibility(&app, vis);
        return Ok(snapshot);
    }

    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn update_instance_config(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
    patch: InstanceConfigPatch,
) -> Result<AppStateConfig, String> {
    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        let inst = cfg
            .instances
            .iter_mut()
            .find(|i| i.id == instance_id)
            .ok_or_else(|| format!("Instance '{instance_id}' not found"))?;

        if let Some(char_id) = patch.character_id {
            if !char_id.trim().is_empty() {
                inst.character_id = char_id;
            }
        }
        if let Some(name) = patch.custom_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                inst.custom_name = trimmed.chars().take(24).collect();
            }
        }
        if let Some(speed) = patch.speed_scale {
            inst.speed_scale = speed.clamp(0.4, 2.2);
        }
        if let Some(pal) = patch.palette {
            inst.palette = pal;
        }
        if let Some(acc) = patch.accessory {
            inst.accessory = acc;
        }
        if let Some(prop) = patch.active_prop {
            inst.active_prop = prop;
        }
        if let Some(mood) = patch.mood {
            inst.mood = mood;
        }
        if let Some(pid) = patch.personality_id {
            inst.personality_id = pid;
        }
        if let Some(freq) = patch.chatter_frequency {
            inst.chatter_frequency = freq;
        }
        if let Some(paused) = patch.wandering_paused {
            inst.wandering_paused = paused;
        }
        if let Some(bounce) = patch.bounce_enabled {
            inst.bounce_enabled = bounce;
        }
        if let Some(disabled) = patch.disabled_behaviours {
            inst.disabled_behaviours = disabled;
        }

        // Keep fixed Size L (1.25x) as requested
        inst.size_scale = 1.25;
        cfg.clone()
    };

    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn award_companion_xp(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
    delta_xp: u32,
) -> Result<AppStateConfig, String> {
    let mut leveled_up_to: Option<u32> = None;
    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        let inst = cfg
            .instances
            .iter_mut()
            .find(|i| i.id == instance_id)
            .ok_or_else(|| format!("Instance '{instance_id}' not found"))?;

        inst.xp = inst.xp.saturating_add(delta_xp.min(50));
        // Progressive XP thresholds: Lv2=80, Lv3=200, Lv4=360, Lv5=560...
        let next_level = (1..=20)
            .rev()
            .find(|&lvl| {
                let req = if lvl <= 1 { 0 } else { 40 * lvl * (lvl - 1) };
                inst.xp >= req
            })
            .unwrap_or(1);
        if next_level > inst.level {
            inst.level = next_level;
            leveled_up_to = Some(next_level);
        }
        cfg.clone()
    };

    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    if let Some(lvl) = leveled_up_to {
        let _ = app.emit("pet://leveled-up", (instance_id, lvl));
    }
    Ok(snapshot)
}

#[tauri::command]
pub fn upsert_custom_personality(
    app: AppHandle,
    state: State<RuntimeState>,
    personality: CustomPersonalityDto,
    apply_to_instance_id: Option<String>,
) -> Result<AppStateConfig, String> {
    if personality.id.trim().is_empty() || personality.name.trim().is_empty() {
        return Err("Personality requires an id and name".to_string());
    }
    let pid = personality.id.clone();
    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        cfg.custom_personalities.retain(|p| p.id != pid);
        cfg.custom_personalities.push(personality);
        if let Some(target_id) = apply_to_instance_id {
            if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == target_id) {
                inst.personality_id = pid;
            }
        }
        cfg.clone()
    };
    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn delete_custom_personality(
    app: AppHandle,
    state: State<RuntimeState>,
    personality_id: String,
) -> Result<AppStateConfig, String> {
    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        cfg.custom_personalities.retain(|p| p.id != personality_id);
        for inst in &mut cfg.instances {
            if inst.personality_id == personality_id {
                inst.personality_id = "sunny".to_string();
            }
        }
        cfg.clone()
    };
    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn report_peer_state(
    app: AppHandle,
    state: State<RuntimeState>,
    peer: PeerPositionDto,
) {
    let list: Vec<PeerPositionDto> = {
        let mut map = state.peer_positions.lock().unwrap();
        map.insert(peer.id.clone(), peer);
        map.values().cloned().collect()
    };
    if list.len() > 1 {
        for (label, win) in app.webview_windows() {
            if label.starts_with("pet-") {
                let _ = win.emit("pet://peers-updated", &list);
            }
        }
    }
}

#[tauri::command]
pub fn spawn_companion_instance(
    app: AppHandle,
    state: State<RuntimeState>,
    character_id: Option<String>,
    custom_name: Option<String>,
) -> Result<AppStateConfig, String> {
    let (new_inst, always_on_top, visible) = {
        let mut cfg = state.app_config.lock().unwrap();
        if cfg.instances.len() >= 6 {
            return Err("Maximum of 6 concurrent companions keeps total RAM below 2 GB".to_string());
        }
        let next_num = (2..=99)
            .find(|n| !cfg.instances.iter().any(|i| i.id == format!("pet-{n}")))
            .unwrap_or(cfg.instances.len() + 1);
        let new_id = format!("pet-{next_num}");
        let char_id = character_id.unwrap_or_else(|| "mika".to_string());
        let name = custom_name.unwrap_or_else(|| format!("Mika #{next_num}"));

        let inst = CompanionInstanceConfig {
            id: new_id.clone(),
            character_id: char_id,
            custom_name: name,
            size_scale: 1.25,
            ..CompanionInstanceConfig::default()
        };
        cfg.instances.push(inst.clone());
        cfg.active_instance_id = new_id;
        cfg.visible = true;
        (inst, cfg.always_on_top, cfg.visible)
    };

    state.hit_regions.lock().unwrap().insert(
        new_inst.id.clone(),
        vec![HitRegion {
            x: 104.0,
            y: 160.0,
            width: 132.0,
            height: 166.0,
        }],
    );
    state
        .visual_insets
        .lock()
        .unwrap()
        .insert(new_inst.id.clone(), VisualInsets::default());

    spawn_companion_window(&app, &new_inst, always_on_top, visible)?;
    state.save_config();
    let updated = state.app_config.lock().unwrap().clone();
    sync_tray_and_emit(&app, &updated);
    Ok(updated)
}

#[tauri::command]
pub fn remove_companion_instance(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
) -> Result<AppStateConfig, String> {
    if instance_id == "pet-main" {
        return Err("Primary companion cannot be removed; hide it to tray instead".to_string());
    }

    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        cfg.instances.retain(|i| i.id != instance_id);
        if cfg.active_instance_id == instance_id {
            cfg.active_instance_id = cfg
                .instances
                .first()
                .map(|i| i.id.clone())
                .unwrap_or_else(|| "pet-main".to_string());
        }
        cfg.clone()
    };

    if let Some(win) = app.get_webview_window(&instance_id) {
        let _ = win.close();
    }
    state.hit_regions.lock().unwrap().remove(&instance_id);
    state.visual_insets.lock().unwrap().remove(&instance_id);
    state.last_ignore_state.lock().unwrap().remove(&instance_id);
    state.drag_locked.lock().unwrap().remove(&instance_id);
    state.peer_positions.lock().unwrap().remove(&instance_id);

    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn import_custom_pack(
    app: AppHandle,
    state: State<RuntimeState>,
    pack: SpriteSheetPack,
    apply_to_instance_id: Option<String>,
) -> Result<AppStateConfig, String> {
    if pack.id.trim().is_empty() || pack.name.trim().is_empty() {
        return Err("Invalid character pack manifest".to_string());
    }
    if !pack.image_data_url.starts_with("data:image/") {
        return Err("Pack sprite sheet must be a valid image data URL".to_string());
    }

    let pack_char_id = format!("pack:{}", pack.id);
    let snapshot = {
        let mut cfg = state.app_config.lock().unwrap();
        cfg.custom_packs.retain(|p| p.id != pack.id);
        let pack_name = pack.name.clone();
        cfg.custom_packs.push(pack);

        if let Some(target_id) = apply_to_instance_id {
            if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == target_id) {
                inst.character_id = pack_char_id;
                inst.custom_name = pack_name;
            }
        }
        cfg.clone()
    };

    state.save_config();
    sync_tray_and_emit(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn trigger_instance_action(
    app: AppHandle,
    instance_id: String,
    action: String,
) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(&instance_id) {
        win.emit("pet://trigger-action", action)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn reset_pet_position(
    app: AppHandle,
    state: State<RuntimeState>,
    instance_id: String,
) -> Result<(i32, i32), String> {
    let win = app
        .get_webview_window(&instance_id)
        .ok_or_else(|| format!("Companion window '{instance_id}' not found"))?;
    let size = win.outer_size().map_err(|e| e.to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let insets = state
        .visual_insets
        .lock()
        .unwrap()
        .get(&instance_id)
        .copied()
        .unwrap_or_default();
    let (dx, dy) = default_spawn_position(size.width as i32, size.height as i32, insets, scale);
    let (cx, cy) =
        clamp_window_to_monitors(dx, dy, size.width as i32, size.height as i32, insets, scale);
    move_window_no_activate(&win, cx, cy)?;

    {
        let mut cfg = state.app_config.lock().unwrap();
        if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == instance_id) {
            inst.x = Some(cx);
            inst.y = Some(cy);
        }
    }
    state.save_config();
    let _ = win.emit("pet://position-reset", (cx, cy));

    Ok((cx, cy))
}

#[tauri::command]
pub async fn open_control_studio(app: AppHandle) -> Result<(), String> {
    open_dashboard_window(&app)
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle) {
    apply_all_visibility(&app, false);
}

#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<RuntimeState>) {
    state.save_config();
    if let Ok(brain) = state.ml_brain.lock() {
        let _ = brain.save(&state.config_dir());
    }
    app.exit(0);
}

#[tauri::command]
pub fn get_desktop_context(state: State<RuntimeState>) -> DesktopContextSnapshot {
    let awareness_enabled = state
        .app_config
        .lock()
        .unwrap()
        .ai_config
        .awareness_enabled;
    read_desktop_context(awareness_enabled)
}

#[tauri::command]
pub async fn ask_companion_ai(
    app: AppHandle,
    state: State<'_, RuntimeState>,
    instance_id: String,
    prompt: String,
) -> Result<AssistantResponseDto, String> {
    let (ai_cfg, companion_name) = {
        let cfg = state.app_config.lock().unwrap();
        let name = cfg
            .instances
            .iter()
            .find(|i| i.id == instance_id)
            .map(|i| i.custom_name.clone())
            .unwrap_or_else(|| "Mika".to_string());
        (cfg.ai_config.clone(), name)
    };
    let config_dir = state.config_dir();
    let app_handle = app.clone();

    let resp = tauri::async_runtime::spawn_blocking(move || {
        let st = app_handle.state::<RuntimeState>();
        process_assistant_prompt(&st.ml_brain, &config_dir, &ai_cfg, &companion_name, &prompt)
    })
    .await
    .map_err(|e| e.to_string())?;

    // Sync companion mood, prop, or animation live on desktop!
    let mut dirty = false;
    {
        let mut cfg = state.app_config.lock().unwrap();
        if let Some(inst) = cfg.instances.iter_mut().find(|i| i.id == instance_id) {
            if let Some(ref m) = resp.set_mood {
                inst.mood = m.clone();
                dirty = true;
            }
            if let Some(ref p) = resp.set_prop {
                inst.active_prop = p.clone();
                dirty = true;
            }
        }
    }
    if dirty {
        let snapshot = state.app_config.lock().unwrap().clone();
        state.save_config();
        sync_tray_and_emit(&app, &snapshot);
    }

    if let Some(ref anim) = resp.trigger_anim {
        if let Some(win) = app.get_webview_window(&instance_id) {
            let _ = win.emit("pet://trigger-action", anim.clone());
        }
    }
    if let Some(mins) = resp.start_pomodoro_mins {
        let _ = app.emit("pet://pomodoro-command", serde_json::json!({ "action": "start", "minutes": mins }));
    } else if resp.stop_pomodoro {
        let _ = app.emit("pet://pomodoro-command", serde_json::json!({ "action": "stop" }));
    }

    Ok(resp)
}

#[tauri::command]
pub fn get_ml_brain_summary(state: State<RuntimeState>) -> MlBrainSummaryDto {
    state.ml_brain.lock().unwrap().summary()
}

#[tauri::command]
pub fn check_ml_suggestion(state: State<RuntimeState>) -> Option<HabitRecord> {
    let awareness_enabled = state.app_config.lock().unwrap().ai_config.awareness_enabled;
    check_proactive_habit(&state.ml_brain, awareness_enabled)
}

#[tauri::command]
pub async fn respond_ml_suggestion(
    app: AppHandle,
    state: State<'_, RuntimeState>,
    instance_id: String,
    habit_id: String,
    accept: bool,
) -> Result<Option<AssistantResponseDto>, String> {
    let cmd_opt = {
        let mut brain = state.ml_brain.lock().unwrap();
        brain.record_habit_feedback(&habit_id, accept);
        let cmd = if accept {
            brain
                .habits
                .iter()
                .find(|h| h.id == habit_id)
                .map(|h| h.command_text.clone())
        } else {
            None
        };
        let _ = brain.save(&state.config_dir());
        cmd
    };

    if let Some(cmd) = cmd_opt {
        let resp = ask_companion_ai(app, state, instance_id, cmd).await?;
        Ok(Some(resp))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub fn toggle_habit_autorun(
    state: State<RuntimeState>,
    habit_id: String,
    auto_run: bool,
) -> MlBrainSummaryDto {
    let mut brain = state.ml_brain.lock().unwrap();
    if let Some(h) = brain.habits.iter_mut().find(|x| x.id == habit_id) {
        h.auto_run = auto_run;
    }
    let _ = brain.save(&state.config_dir());
    brain.summary()
}

#[tauri::command]
pub fn delete_ml_entry(state: State<RuntimeState>, kind: String, id: String) -> MlBrainSummaryDto {
    let mut brain = state.ml_brain.lock().unwrap();
    match kind.as_str() {
        "habit" => brain.habits.retain(|h| h.id != id),
        "macro" => brain.taught_macros.retain(|m| m.id != id),
        "fact" => brain.learned_facts.retain(|f| f.id != id),
        _ => {}
    }
    let _ = brain.save(&state.config_dir());
    brain.summary()
}

#[tauri::command]
pub fn reset_ml_brain(state: State<RuntimeState>) -> MlBrainSummaryDto {
    let mut brain = state.ml_brain.lock().unwrap();
    *brain = MlBrain::default();
    let _ = brain.save(&state.config_dir());
    brain.summary()
}

#[tauri::command]
pub fn manage_todo_item(
    app: AppHandle,
    state: State<RuntimeState>,
    action: String,
    id: Option<String>,
    text: Option<String>,
) -> MlBrainSummaryDto {
    let mut award_xp_for_completion = false;
    let summary = {
        let mut brain = state.ml_brain.lock().unwrap();
        match action.as_str() {
            "add" => {
                if let Some(t) = text {
                    let clean = t.trim().to_string();
                    if !clean.is_empty() {
                        brain.todos.push(TodoItemDto {
                            id: format!("todo-{}", now_epoch()),
                            text: clean,
                            done: false,
                            created_epoch: now_epoch(),
                        });
                    }
                }
            }
            "toggle" => {
                if let Some(tid) = id {
                    if let Some(item) = brain.todos.iter_mut().find(|x| x.id == tid) {
                        item.done = !item.done;
                        if item.done {
                            award_xp_for_completion = true;
                        }
                    }
                }
            }
            "remove" => {
                if let Some(tid) = id {
                    brain.todos.retain(|x| x.id != tid);
                }
            }
            _ => {}
        }
        let _ = brain.save(&state.config_dir());
        brain.summary()
    };

    if award_xp_for_completion {
        let active_id = state.app_config.lock().unwrap().active_instance_id.clone();
        let _ = award_companion_xp(app, state, active_id, 15);
    }

    summary
}

#[tauri::command]
pub fn poll_due_reminders(state: State<RuntimeState>) -> Vec<ReminderItemDto> {
    let now = now_epoch();
    let mut brain = state.ml_brain.lock().unwrap();
    let mut due = Vec::new();
    for r in &mut brain.reminders {
        if !r.fired && r.due_epoch <= now {
            r.fired = true;
            due.push(r.clone());
        }
    }
    if !due.is_empty() {
        let _ = brain.save(&state.config_dir());
    }
    due
}

#[tauri::command]
pub async fn prepare_whatsapp_draft(
    app: AppHandle,
    state: State<'_, RuntimeState>,
    instance_id: String,
    contact_name: String,
    message: String,
) -> Result<String, String> {
    let config_dir = state.config_dir();
    let app_handle = app.clone();
    let c_copy = contact_name.clone();
    let m_copy = message.clone();
    let awareness_enabled = state.app_config.lock().unwrap().ai_config.awareness_enabled;

    let result_msg = tauri::async_runtime::spawn_blocking(move || {
        crate::ai::whatsapp::prepare_whatsapp_draft(&c_copy, &m_copy)
    })
    .await
    .map_err(|e| e.to_string())??;

    // Record ML habit observation for WhatsApp drafting
    {
        let ctx = read_desktop_context(awareness_enabled);
        let mut brain = state.ml_brain.lock().unwrap();
        brain.record_context_action(
            &ctx.time_label,
            &ctx.app_category,
            "draft:whatsapp",
            &format!("Draft WhatsApp message for {}", contact_name.trim()),
            &format!("whatsapp {}", contact_name.trim()),
        );
        let _ = brain.save(&config_dir);
    }

    if let Some(win) = app_handle.get_webview_window(&instance_id) {
        let _ = win.emit("pet://trigger-action", "interact".to_string());
    }

    Ok(result_msg)
}
