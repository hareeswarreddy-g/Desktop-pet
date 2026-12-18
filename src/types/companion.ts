export type AnimationState =
  | "idle"
  | "walk"
  | "run"
  | "jump"
  | "fall"
  | "land"
  | "sit"
  | "sleep"
  | "happy"
  | "sad"
  | "surprised"
  | "interact"
  | "dance";

export type MoodId =
  | "happy"
  | "sad"
  | "excited"
  | "sleepy"
  | "angry"
  | "curious"
  | "confused"
  | "shy"
  | "focused"
  | "surprised";

export type ChatterFrequency = "quiet" | "balanced" | "lively";

export type PropId = "none" | "coffee" | "laptop" | "book" | "camera";

export type FacingDirection = "left" | "right";

export type AccessoryId =
  | "none"
  | "headphones"
  | "halo"
  | "crown"
  | "glasses"
  | "bowtie";

export type BehaviourToggleId = "run" | "jump" | "dance" | "sleep" | "sit";

export interface RectDto {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export type TaskbarEdge = "left" | "top" | "right" | "bottom";

export interface TaskbarInfoDto {
  edge: TaskbarEdge;
  rect: RectDto;
}

export interface MonitorInfoDto {
  index: number;
  bounds: RectDto;
  work_area: RectDto;
  dpi_x: number;
  dpi_y: number;
  scale_factor: number;
  is_primary: boolean;
}

export interface HitRegion {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface VisualInsets {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface CompanionPalette {
  primary?: string | null;
  accent?: string | null;
  glow?: string | null;
}

export interface PersonalityTraits {
  playfulness: number;
  chattiness: number;
  curiosity: number;
  energy: number;
}

export interface CustomPersonalityDto {
  id: string;
  name: string;
  tagline: string;
  traits: PersonalityTraits;
  custom_lines: string[];
}

export interface CompanionInstanceConfig {
  id: string;
  character_id: string;
  custom_name: string;
  x: number | null;
  y: number | null;
  size_scale: number;
  speed_scale: number;
  palette: CompanionPalette;
  accessory: AccessoryId | string;
  active_prop: PropId | string;
  mood: MoodId | string;
  personality_id: string;
  chatter_frequency: ChatterFrequency | string;
  xp: number;
  level: number;
  wandering_paused: boolean;
  bounce_enabled: boolean;
  disabled_behaviours: string[];
}

export interface SpriteStateDef {
  row: number;
  frames: number;
  fps: number;
}

export interface SpriteSheetPack {
  id: string;
  name: string;
  frame_width: number;
  frame_height: number;
  image_data_url: string;
  states: Record<string, SpriteStateDef>;
}

export interface LlmProviderConfig {
  mode: "offline" | "ollama" | "openai";
  endpoint: string;
  model: string;
  api_key: string;
  awareness_enabled: boolean;
}

export interface DesktopContextSnapshot {
  awareness_enabled: boolean;
  app_process: string;
  app_category: string;
  window_hint: string;
  idle_secs: number;
  time_bucket: number;
  time_label: string;
  system_ram_used_pct: number;
  system_ram_total_gb: number;
  battery_pct: number | null;
  charging: boolean | null;
}

export interface HabitRecord {
  id: string;
  context_key: string;
  context_label: string;
  action_id: string;
  label: string;
  command_text: string;
  hits: number;
  accepts: number;
  dismissals: number;
  confidence: number;
  auto_run: boolean;
  last_triggered_epoch: number;
}

export interface TaughtMacro {
  id: string;
  trigger_phrase: string;
  action_command: string;
  uses: number;
}

export interface LearnedFact {
  id: string;
  statement: string;
  created_epoch: number;
}

export interface TodoItemDto {
  id: string;
  text: string;
  done: boolean;
  created_epoch: number;
}

export interface ReminderItemDto {
  id: string;
  text: string;
  due_epoch: number;
  fired: boolean;
}

export interface MlBrainSummaryDto {
  training_updates: number;
  vocab_size: number;
  intent_count: number;
  habits: HabitRecord[];
  taught_macros: TaughtMacro[];
  learned_facts: LearnedFact[];
  todos: TodoItemDto[];
  reminders: ReminderItemDto[];
}

export interface AssistantResponseDto {
  reply: string;
  predicted_intent: string;
  confidence: number;
  executed_action: string | null;
  trigger_anim: string | null;
  set_mood: string | null;
  set_prop: string | null;
  start_pomodoro_mins: number | null;
  stop_pomodoro: boolean;
  provider_used: string;
  brain_summary: MlBrainSummaryDto;
}

export interface AppStateConfig {
  schema_version: number;
  theme: "dark" | "light";
  always_on_top: boolean;
  click_through_locked: boolean;
  visible: boolean;
  particles_enabled: boolean;
  shadows_enabled: boolean;
  pause_when_hidden: boolean;
  launch_on_startup: boolean;
  window_perching_enabled: boolean;
  active_instance_id: string;
  instances: CompanionInstanceConfig[];
  custom_packs: SpriteSheetPack[];
  custom_personalities: CustomPersonalityDto[];
  ai_config?: LlmProviderConfig;
}

export interface GlobalSettingsPatch {
  theme?: "dark" | "light";
  always_on_top?: boolean;
  click_through_locked?: boolean;
  visible?: boolean;
  particles_enabled?: boolean;
  shadows_enabled?: boolean;
  pause_when_hidden?: boolean;
  launch_on_startup?: boolean;
  window_perching_enabled?: boolean;
  active_instance_id?: string;
  ai_config?: LlmProviderConfig;
}

export interface InstanceConfigPatch {
  character_id?: string;
  custom_name?: string;
  speed_scale?: number;
  palette?: CompanionPalette;
  accessory?: string;
  active_prop?: string;
  mood?: string;
  personality_id?: string;
  chatter_frequency?: string;
  wandering_paused?: boolean;
  bounce_enabled?: boolean;
  disabled_behaviours?: string[];
}

export interface PeerPositionDto {
  id: string;
  name: string;
  x: number;
  y: number;
  facing: string;
  mood: string;
  state: string;
}

export interface MemoryStatsDto {
  rust_working_set_mb: number;
  webview_working_set_mb: number;
  total_working_set_mb: number;
  total_private_commit_mb: number;
  process_count: number;
  budget_mb: number;
}

export interface WindowSnapshot {
  x: number;
  y: number;
  width: number;
  height: number;
  scale_factor: number;
}

export interface CursorProximityPayload {
  screen_x: number;
  screen_y: number;
  local_x: number;
  local_y: number;
  hovering_character: boolean;
}
