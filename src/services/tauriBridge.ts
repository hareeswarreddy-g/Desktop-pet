import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppStateConfig,
  AnimationState,
  AssistantResponseDto,
  CursorProximityPayload,
  CustomPersonalityDto,
  DesktopContextSnapshot,
  GlobalSettingsPatch,
  HabitRecord,
  HitRegion,
  InstanceConfigPatch,
  MemoryStatsDto,
  MlBrainSummaryDto,
  MonitorInfoDto,
  PeerPositionDto,
  RectDto,
  ReminderItemDto,
  SpriteSheetPack,
  TaskbarInfoDto,
  VisualInsets,
  WindowSnapshot,
} from "../types/companion";

export const tauriBridge = {
  getMonitors: (): Promise<MonitorInfoDto[]> => invoke("get_monitors"),
  getTaskbarInfo: (): Promise<TaskbarInfoDto | null> => invoke("get_taskbar_info_cmd"),
  getWindowLedges: (): Promise<RectDto[]> => invoke("get_window_ledges"),
  getCursorPos: (): Promise<[number, number] | null> => invoke("get_cursor_pos"),
  getMemoryStats: (): Promise<MemoryStatsDto> => invoke("get_memory_stats"),
  getAutostartStatus: (): Promise<boolean> => invoke("get_autostart_status"),
  getConfigDirPath: (): Promise<string> => invoke("get_config_dir_path"),

  getWindowSnapshot: (instanceId: string): Promise<WindowSnapshot> =>
    invoke("get_window_snapshot", { instanceId }),

  movePetWindow: (
    instanceId: string,
    x: number,
    y: number,
    persist = false
  ): Promise<[number, number]> =>
    invoke("move_pet_window", { instanceId, x: Math.round(x), y: Math.round(y), persist }),

  updateHitRegions: (
    instanceId: string,
    regions: HitRegion[],
    insets?: VisualInsets
  ): Promise<void> => invoke("update_hit_regions", { instanceId, regions, insets }),

  setDragLock: (instanceId: string, locked: boolean): Promise<void> =>
    invoke("set_drag_lock", { instanceId, locked }),

  getAppState: (): Promise<AppStateConfig> => invoke("get_app_state"),

  updateGlobalSettings: (patch: GlobalSettingsPatch): Promise<AppStateConfig> =>
    invoke("update_global_settings", { patch }),

  updateInstanceConfig: (
    instanceId: string,
    patch: InstanceConfigPatch
  ): Promise<AppStateConfig> => invoke("update_instance_config", { instanceId, patch }),

  awardCompanionXp: (instanceId: string, deltaXp: number): Promise<AppStateConfig> =>
    invoke("award_companion_xp", { instanceId, deltaXp }),

  upsertCustomPersonality: (
    personality: CustomPersonalityDto,
    applyToInstanceId?: string
  ): Promise<AppStateConfig> =>
    invoke("upsert_custom_personality", { personality, applyToInstanceId }),

  deleteCustomPersonality: (personalityId: string): Promise<AppStateConfig> =>
    invoke("delete_custom_personality", { personalityId }),

  reportPeerState: (peer: PeerPositionDto): Promise<void> =>
    invoke("report_peer_state", { peer }),

  spawnCompanionInstance: (
    characterId?: string,
    customName?: string
  ): Promise<AppStateConfig> =>
    invoke("spawn_companion_instance", { characterId, customName }),

  removeCompanionInstance: (instanceId: string): Promise<AppStateConfig> =>
    invoke("remove_companion_instance", { instanceId }),

  importCustomPack: (
    pack: SpriteSheetPack,
    applyToInstanceId?: string
  ): Promise<AppStateConfig> =>
    invoke("import_custom_pack", { pack, applyToInstanceId }),

  triggerInstanceAction: (instanceId: string, action: AnimationState): Promise<void> =>
    invoke("trigger_instance_action", { instanceId, action }),

  resetPetPosition: (instanceId: string): Promise<[number, number]> =>
    invoke("reset_pet_position", { instanceId }),

  openControlStudio: (): Promise<void> => invoke("open_control_studio"),

  hideToTray: (): Promise<void> => invoke("hide_to_tray"),

  quitApp: (): Promise<void> => invoke("quit_app"),

  onStateChanged: (cb: (cfg: AppStateConfig) => void): Promise<UnlistenFn> =>
    listen<AppStateConfig>("pet://state-changed", (e) => cb(e.payload)),

  onCursorProximity: (cb: (payload: CursorProximityPayload) => void): Promise<UnlistenFn> =>
    listen<CursorProximityPayload>("pet://cursor-proximity", (e) => cb(e.payload)),

  onPositionReset: (cb: (pos: [number, number]) => void): Promise<UnlistenFn> =>
    listen<[number, number]>("pet://position-reset", (e) => cb(e.payload)),

  onTriggerAction: (cb: (action: AnimationState) => void): Promise<UnlistenFn> =>
    listen<AnimationState>("pet://trigger-action", (e) => cb(e.payload)),

  onPeersUpdated: (cb: (peers: PeerPositionDto[]) => void): Promise<UnlistenFn> =>
    listen<PeerPositionDto[]>("pet://peers-updated", (e) => cb(e.payload)),

  onLeveledUp: (cb: (payload: [string, number]) => void): Promise<UnlistenFn> =>
    listen<[string, number]>("pet://leveled-up", (e) => cb(e.payload)),

  onPomodoroCommand: (
    cb: (payload: { action: "start" | "stop"; minutes?: number }) => void
  ): Promise<UnlistenFn> =>
    listen<{ action: "start" | "stop"; minutes?: number }>("pet://pomodoro-command", (e) =>
      cb(e.payload)
    ),

  getDesktopContext: (): Promise<DesktopContextSnapshot> => invoke("get_desktop_context"),

  askCompanionAi: (instanceId: string, prompt: string): Promise<AssistantResponseDto> =>
    invoke("ask_companion_ai", { instanceId, prompt }),

  getMlBrainSummary: (): Promise<MlBrainSummaryDto> => invoke("get_ml_brain_summary"),

  checkMlSuggestion: (): Promise<HabitRecord | null> => invoke("check_ml_suggestion"),

  respondMlSuggestion: (
    instanceId: string,
    habitId: string,
    accept: boolean
  ): Promise<AssistantResponseDto | null> =>
    invoke("respond_ml_suggestion", { instanceId, habitId, accept }),

  toggleHabitAutorun: (habitId: string, autoRun: boolean): Promise<MlBrainSummaryDto> =>
    invoke("toggle_habit_autorun", { habitId, autoRun }),

  deleteMlEntry: (
    kind: "habit" | "macro" | "fact",
    id: string
  ): Promise<MlBrainSummaryDto> => invoke("delete_ml_entry", { kind, id }),

  resetMlBrain: (): Promise<MlBrainSummaryDto> => invoke("reset_ml_brain"),

  manageTodoItem: (
    action: "add" | "toggle" | "remove",
    id?: string,
    text?: string
  ): Promise<MlBrainSummaryDto> => invoke("manage_todo_item", { action, id, text }),

  pollDueReminders: (): Promise<ReminderItemDto[]> => invoke("poll_due_reminders"),

  prepareWhatsappDraft: (
    instanceId: string,
    contactName: string,
    message: string
  ): Promise<string> =>
    invoke("prepare_whatsapp_draft", { instanceId, contactName, message }),
};
