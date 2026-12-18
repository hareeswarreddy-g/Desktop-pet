use crate::ai::llm::LlmProviderConfig;
use crate::ai::ml_engine::MlBrain;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, MenuItem};
use tauri::Wry;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RectDto {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarEdge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskbarInfoDto {
    pub edge: TaskbarEdge,
    pub rect: RectDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfoDto {
    pub index: usize,
    pub bounds: RectDto,
    pub work_area: RectDto,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HitRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VisualInsets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Default for VisualInsets {
    fn default() -> Self {
        Self {
            left: 116.0,
            top: 164.0,
            right: 116.0,
            bottom: 14.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CompanionPalette {
    pub primary: Option<String>,
    pub accent: Option<String>,
    pub glow: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalityTraits {
    pub playfulness: u8,
    pub chattiness: u8,
    pub curiosity: u8,
    pub energy: u8,
}

impl Default for PersonalityTraits {
    fn default() -> Self {
        Self {
            playfulness: 75,
            chattiness: 60,
            curiosity: 75,
            energy: 70,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomPersonalityDto {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub traits: PersonalityTraits,
    pub custom_lines: Vec<String>,
}

impl Default for CustomPersonalityDto {
    fn default() -> Self {
        Self {
            id: "custom-1".to_string(),
            name: "Cozy Helper".to_string(),
            tagline: "Warm, upbeat, and always cheering you on.".to_string(),
            traits: PersonalityTraits::default(),
            custom_lines: vec![
                "You've got this! One step at a time.".to_string(),
                "Remember to sip some water!".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionInstanceConfig {
    pub id: String,
    pub character_id: String,
    pub custom_name: String,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub size_scale: f64,
    pub speed_scale: f64,
    pub palette: CompanionPalette,
    pub accessory: String,
    pub active_prop: String,
    pub mood: String,
    pub personality_id: String,
    pub chatter_frequency: String,
    pub xp: u32,
    pub level: u32,
    pub wandering_paused: bool,
    pub bounce_enabled: bool,
    pub disabled_behaviours: Vec<String>,
}

impl Default for CompanionInstanceConfig {
    fn default() -> Self {
        Self {
            id: "pet-main".to_string(),
            character_id: "mika".to_string(),
            custom_name: "Mika".to_string(),
            x: None,
            y: None,
            size_scale: 1.25,
            speed_scale: 1.0,
            palette: CompanionPalette::default(),
            accessory: "none".to_string(),
            active_prop: "none".to_string(),
            mood: "happy".to_string(),
            personality_id: "sunny".to_string(),
            chatter_frequency: "balanced".to_string(),
            xp: 0,
            level: 1,
            wandering_paused: false,
            bounce_enabled: true,
            disabled_behaviours: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteStateDef {
    pub row: u32,
    pub frames: u32,
    pub fps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteSheetPack {
    pub id: String,
    pub name: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub image_data_url: String,
    pub states: HashMap<String, SpriteStateDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppStateConfig {
    #[serde(default = "legacy_schema_version")]
    pub schema_version: u32,
    pub theme: String,
    pub always_on_top: bool,
    pub click_through_locked: bool,
    pub visible: bool,
    pub particles_enabled: bool,
    pub shadows_enabled: bool,
    pub pause_when_hidden: bool,
    pub launch_on_startup: bool,
    pub window_perching_enabled: bool,
    pub active_instance_id: String,
    pub instances: Vec<CompanionInstanceConfig>,
    pub custom_packs: Vec<SpriteSheetPack>,
    pub custom_personalities: Vec<CustomPersonalityDto>,
    pub ai_config: LlmProviderConfig,
}

fn legacy_schema_version() -> u32 {
    1
}

impl Default for AppStateConfig {
    fn default() -> Self {
        Self {
            schema_version: 2,
            theme: "dark".to_string(),
            always_on_top: true,
            click_through_locked: false,
            visible: true,
            particles_enabled: true,
            shadows_enabled: true,
            pause_when_hidden: true,
            launch_on_startup: true,
            window_perching_enabled: true,
            active_instance_id: "pet-main".to_string(),
            instances: vec![CompanionInstanceConfig::default()],
            custom_packs: Vec::new(),
            custom_personalities: Vec::new(),
            ai_config: LlmProviderConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GlobalSettingsPatch {
    pub theme: Option<String>,
    pub always_on_top: Option<bool>,
    pub click_through_locked: Option<bool>,
    pub visible: Option<bool>,
    pub particles_enabled: Option<bool>,
    pub shadows_enabled: Option<bool>,
    pub pause_when_hidden: Option<bool>,
    pub launch_on_startup: Option<bool>,
    pub window_perching_enabled: Option<bool>,
    pub active_instance_id: Option<String>,
    pub ai_config: Option<LlmProviderConfig>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct InstanceConfigPatch {
    pub character_id: Option<String>,
    pub custom_name: Option<String>,
    pub speed_scale: Option<f64>,
    pub palette: Option<CompanionPalette>,
    pub accessory: Option<String>,
    pub active_prop: Option<String>,
    pub mood: Option<String>,
    pub personality_id: Option<String>,
    pub chatter_frequency: Option<String>,
    pub wandering_paused: Option<bool>,
    pub bounce_enabled: Option<bool>,
    pub disabled_behaviours: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerPositionDto {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub facing: String,
    pub mood: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemoryStatsDto {
    pub rust_working_set_mb: f64,
    pub webview_working_set_mb: f64,
    pub total_working_set_mb: f64,
    pub total_private_commit_mb: f64,
    pub process_count: usize,
    pub budget_mb: f64,
}

pub struct TrayMenuHandles {
    pub toggle_visibility: MenuItem<Wry>,
    pub toggle_wander: CheckMenuItem<Wry>,
    pub toggle_perching: CheckMenuItem<Wry>,
    pub toggle_topmost: CheckMenuItem<Wry>,
    pub toggle_click_through: CheckMenuItem<Wry>,
    pub toggle_autostart: CheckMenuItem<Wry>,
}

pub struct RuntimeState {
    pub app_config: Mutex<AppStateConfig>,
    pub config_path: PathBuf,
    pub hit_regions: Mutex<HashMap<String, Vec<HitRegion>>>,
    pub visual_insets: Mutex<HashMap<String, VisualInsets>>,
    pub drag_locked: Mutex<HashSet<String>>,
    pub last_ignore_state: Mutex<HashMap<String, bool>>,
    pub peer_positions: Mutex<HashMap<String, PeerPositionDto>>,
    pub tray_handles: Mutex<Option<TrayMenuHandles>>,
    pub ml_brain: Mutex<MlBrain>,
}

impl RuntimeState {
    pub fn new(config_dir: PathBuf) -> Self {
        let ml_brain = MlBrain::load_or_init(&config_dir);
        let config_path = config_dir.join("app_state.json");
        let mut app_config = load_app_config(&config_path);
        if app_config.instances.is_empty() {
            app_config.instances.push(CompanionInstanceConfig::default());
        }
        // Migrate Phase 1-3 pre-pixel config cleanly to Mika at Size L (1.25x)
        if app_config.schema_version < 2 {
            app_config.schema_version = 2;
            app_config.window_perching_enabled = true;
            for inst in &mut app_config.instances {
                if !inst.character_id.starts_with("pack:") {
                    inst.character_id = "mika".to_string();
                    if inst.custom_name == "Byte" || inst.custom_name.is_empty() {
                        inst.custom_name = "Mika".to_string();
                    }
                }
                inst.size_scale = 1.25;
                inst.wandering_paused = false;
            }
            app_config.visible = true;
        }
        if !app_config
            .instances
            .iter()
            .any(|i| i.id == app_config.active_instance_id)
        {
            app_config.active_instance_id = app_config.instances[0].id.clone();
        }

        let mut hit_regions = HashMap::new();
        let mut visual_insets = HashMap::new();
        for inst in &app_config.instances {
            hit_regions.insert(
                inst.id.clone(),
                vec![HitRegion {
                    x: 104.0,
                    y: 160.0,
                    width: 132.0,
                    height: 166.0,
                }],
            );
            visual_insets.insert(inst.id.clone(), VisualInsets::default());
        }

        Self {
            app_config: Mutex::new(app_config),
            config_path,
            hit_regions: Mutex::new(hit_regions),
            visual_insets: Mutex::new(visual_insets),
            drag_locked: Mutex::new(HashSet::new()),
            last_ignore_state: Mutex::new(HashMap::new()),
            peer_positions: Mutex::new(HashMap::new()),
            tray_handles: Mutex::new(None),
            ml_brain: Mutex::new(ml_brain),
        }
    }

    pub fn save_config(&self) {
        if let Ok(cfg) = self.app_config.lock() {
            if let Err(err) = save_config_file(&self.config_path, &cfg) {
                eprintln!("[PROJECT:pet] failed saving config: {err}");
            }
        }
    }

    pub fn config_dir(&self) -> PathBuf {
        self.config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    }
}

fn load_app_config(path: &Path) -> AppStateConfig {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<AppStateConfig>(&raw) {
            return parsed;
        }
    }
    AppStateConfig::default()
}

fn save_config_file(path: &Path, cfg: &AppStateConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}
