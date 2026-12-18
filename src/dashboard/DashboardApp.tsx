import React, { useCallback, useEffect, useRef, useState } from "react";
import { CHARACTER_CATALOG, getCharacterById } from "../characters/registry";
import {
  getEvolutionTitle,
  getLevelProgress,
  UNLOCKABLE_ACCESSORIES,
  UNLOCKABLE_PROPS,
} from "../engine/evolution";
import {
  ALL_MOODS,
  BUILTIN_PERSONALITIES,
  resolvePersonality,
} from "../engine/personality";
import { tauriBridge } from "../services/tauriBridge";
import type {
  AnimationState,
  AppStateConfig,
  BehaviourToggleId,
  ChatterFrequency,
  CompanionInstanceConfig,
  CustomPersonalityDto,
  DesktopContextSnapshot,
  GlobalSettingsPatch,
  InstanceConfigPatch,
  LlmProviderConfig,
  MemoryStatsDto,
  MlBrainSummaryDto,
  MoodId,
  PropId,
  SpriteSheetPack,
} from "../types/companion";
import { CharacterPreview } from "./CharacterPreview";
import {
  AppearanceIcon,
  ChatIcon,
  HomeIcon,
  PersonalityIcon,
  ProductivityIcon,
  SettingsIcon,
  StudioIcon,
  WhatsAppIcon,
} from "./Icons";
import "./dashboard.css";

type NavSection =
  | "home"
  | "studio"
  | "personality"
  | "chat"
  | "productivity"
  | "appearance"
  | "settings";

const DEFAULT_AI_CFG: LlmProviderConfig = {
  mode: "offline",
  endpoint: "http://127.0.0.1:11434",
  model: "llama3.2",
  api_key: "",
  awareness_enabled: true,
};

interface ChatEntry {
  id: string;
  role: "user" | "assistant";
  text: string;
  meta?: string;
}

const BEHAVIOURS: Array<{ id: BehaviourToggleId; label: string; desc: string }> = [
  { id: "run", label: "Sprint Dash", desc: "Occasional brisk dashes across the desktop" },
  { id: "jump", label: "Playful Hops", desc: "Spontaneous upward hops onto window edges" },
  { id: "dance", label: "Mini Dance", desc: "Cheerful rhythmic groove with floating notes" },
  { id: "sit", label: "Relax & Sit", desc: "Settles on desktop or window edges for calm breaks" },
  { id: "sleep", label: "Idle Nap", desc: "Cozy naps with drifting Zzz animation" },
];

export function DashboardApp() {
  const [section, setSection] = useState<NavSection>("home");
  const [appState, setAppState] = useState<AppStateConfig | null>(null);
  const [memoryStats, setMemoryStats] = useState<MemoryStatsDto | null>(null);
  const [autostartReal, setAutostartReal] = useState<boolean>(false);
  const [configDir, setConfigDir] = useState<string>("");
  const [previewAnim, setPreviewAnim] = useState<AnimationState>("idle");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  // Pack importer form state
  const [packName, setPackName] = useState("");
  const [packFrameW, setPackFrameW] = useState(64);
  const [packFrameH, setPackFrameH] = useState(64);
  const [packFrames, setPackFrames] = useState(4);
  const [packImageUrl, setPackImageUrl] = useState("");
  const [packImportError, setPackImportError] = useState<string | null>(null);

  // Custom personality creator state
  const [customPersName, setCustomPersName] = useState("");
  const [customPersTagline, setCustomPersTagline] = useState("");
  const [traitPlay, setTraitPlay] = useState(75);
  const [traitChat, setTraitChat] = useState(60);
  const [traitCuriosity, setTraitCuriosity] = useState(80);
  const [traitEnergy, setTraitEnergy] = useState(70);
  const [customLinesText, setCustomLinesText] = useState(
    "Let's crush this task!\nTime for a cozy coffee break?"
  );

  // AI Chat, Desktop Awareness & ML Brain state
  const [mlSummary, setMlSummary] = useState<MlBrainSummaryDto | null>(null);
  const [desktopCtx, setDesktopCtx] = useState<DesktopContextSnapshot | null>(null);
  const [chatInput, setChatInput] = useState("");
  const [chatBusy, setChatBusy] = useState(false);
  const [chatLog, setChatLog] = useState<ChatEntry[]>([
    {
      id: "welcome",
      role: "assistant",
      text: "Hi! Ask me to calculate math (`15% of 2400`), open apps (`open notepad`, `open calculator`), start a timer (`timer 25m`), answer questions, or teach me shortcuts (`when I say focus mode, open vscode and timer 25m`).",
      meta: "Offline AI + On-Device ML",
    },
  ]);
  const [macroTrigger, setMacroTrigger] = useState("");
  const [macroCommand, setMacroCommand] = useState("");
  const [aiDraft, setAiDraft] = useState<LlmProviderConfig>(DEFAULT_AI_CFG);

  // Productivity & Pomodoro state
  const [todoInput, setTodoInput] = useState("");
  const [pomSecondsLeft, setPomSecondsLeft] = useState(25 * 60);
  const [pomRunning, setPomRunning] = useState(false);
  const [pomModeLabel, setPomModeLabel] = useState<"Focus" | "Break">("Focus");
  const [waStage, setWaStage] = useState<"closed" | "compose" | "confirm">("closed");
  const [waName, setWaName] = useState("");
  const [waMsg, setWaMsg] = useState("");
  const [waBusy, setWaBusy] = useState(false);
  const chatScrollRef = useRef<HTMLDivElement | null>(null);

  const refreshMemory = useCallback(async () => {
    try {
      const [mem, ctx, brain] = await Promise.all([
        tauriBridge.getMemoryStats(),
        tauriBridge.getDesktopContext(),
        tauriBridge.getMlBrainSummary(),
      ]);
      setMemoryStats(mem);
      setDesktopCtx(ctx);
      setMlSummary(brain);
    } catch {
      // Ignore transient telemetry query errors
    }
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    let unlistenPomo: (() => void) | undefined;

    (async () => {
      try {
        const [cfg, mem, autoOk, dir, brain, ctx] = await Promise.all([
          tauriBridge.getAppState(),
          tauriBridge.getMemoryStats(),
          tauriBridge.getAutostartStatus(),
          tauriBridge.getConfigDirPath(),
          tauriBridge.getMlBrainSummary(),
          tauriBridge.getDesktopContext(),
        ]);
        if (!active) return;
        setAppState(cfg);
        setAiDraft(cfg.ai_config ?? DEFAULT_AI_CFG);
        setMemoryStats(mem);
        setAutostartReal(autoOk);
        setConfigDir(dir);
        setMlSummary(brain);
        setDesktopCtx(ctx);
      } catch (err) {
        if (active) {
          setStatusMsg(`Failed to load studio state: ${String(err)}`);
        }
      }

      unlisten = await tauriBridge.onStateChanged((next) => {
        setAppState(next);
        if (next.ai_config) {
          setAiDraft(next.ai_config);
        }
      });
      unlistenPomo = await tauriBridge.onPomodoroCommand((cmd) => {
        if (cmd.action === "start") {
          setPomModeLabel("Focus");
          setPomSecondsLeft((cmd.minutes || 25) * 60);
          setPomRunning(true);
        } else {
          setPomRunning(false);
        }
      });
    })();

    const memTimer = window.setInterval(refreshMemory, 3500);
    return () => {
      active = false;
      window.clearInterval(memTimer);
      if (unlisten) unlisten();
      if (unlistenPomo) unlistenPomo();
    };
  }, [refreshMemory]);

  useEffect(() => {
    if (!pomRunning) return;
    const t = window.setInterval(() => {
      setPomSecondsLeft((prev) => {
        if (prev <= 1) {
          setPomRunning(false);
          if (appState?.active_instance_id) {
            void tauriBridge.triggerInstanceAction(appState.active_instance_id, "happy");
            void tauriBridge.awardCompanionXp(appState.active_instance_id, 25);
          }
          showToast(`${pomModeLabel} session finished! +25 XP`);
          return pomModeLabel === "Focus" ? 5 * 60 : 25 * 60;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(t);
  }, [pomRunning, pomModeLabel, appState?.active_instance_id]);

  useEffect(() => {
    if (chatScrollRef.current) {
      chatScrollRef.current.scrollTop = chatScrollRef.current.scrollHeight;
    }
  }, [chatLog, section]);

  const showToast = useCallback((msg: string) => {
    setStatusMsg(msg);
    window.setTimeout(() => {
      setStatusMsg((cur) => (cur === msg ? null : cur));
    }, 2800);
  }, []);

  const updateGlobal = useCallback(async (patch: GlobalSettingsPatch) => {
    const next = await tauriBridge.updateGlobalSettings(patch);
    setAppState(next);
    if (patch.launch_on_startup !== undefined) {
      const real = await tauriBridge.getAutostartStatus();
      setAutostartReal(real);
    }
  }, []);

  const updateActiveInstance = useCallback(
    async (instanceId: string, patch: InstanceConfigPatch) => {
      const next = await tauriBridge.updateInstanceConfig(instanceId, patch);
      setAppState(next);
    },
    []
  );

  if (!appState) {
    return (
      <div className="studio-shell is-dark">
        <div className="studio-loading">Loading Control Studio...</div>
      </div>
    );
  }

  const activeInst: CompanionInstanceConfig =
    appState.instances.find((i) => i.id === appState.active_instance_id) ?? appState.instances[0];
  const activeDesc = getCharacterById(activeInst.character_id, appState.custom_packs);
  const lvlProg = getLevelProgress(activeInst.xp, activeInst.level);
  const currentPersonality = resolvePersonality(
    activeInst.personality_id,
    appState.custom_personalities
  );

  const handleToggleBehaviour = (id: BehaviourToggleId) => {
    const disabled = new Set(activeInst.disabled_behaviours);
    if (disabled.has(id)) {
      disabled.delete(id);
    } else {
      disabled.add(id);
    }
    void updateActiveInstance(activeInst.id, { disabled_behaviours: Array.from(disabled) });
  };

  const handlePackPngSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setPackImportError(null);
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        setPackImageUrl(reader.result);
        if (!packName) {
          setPackName(file.name.replace(/\.[^.]+$/, ""));
        }
      }
    };
    reader.readAsDataURL(file);
  };

  const handlePackJsonSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setPackImportError(null);
    const reader = new FileReader();
    reader.onload = async () => {
      try {
        const parsed = JSON.parse(String(reader.result)) as SpriteSheetPack;
        if (!parsed.id || !parsed.name || !parsed.image_data_url) {
          setPackImportError("Manifest JSON must contain id, name, and image_data_url.");
          return;
        }
        const next = await tauriBridge.importCustomPack(parsed, activeInst.id);
        setAppState(next);
        showToast(`Imported & applied pack "${parsed.name}"`);
      } catch (err) {
        setPackImportError(`Invalid JSON pack: ${String(err)}`);
      }
    };
    reader.readAsText(file);
  };

  const handleImportSheetPack = async () => {
    if (!packName.trim() || !packImageUrl) {
      setPackImportError("Provide a pack name and select a PNG sprite sheet.");
      return;
    }
    setPackImportError(null);
    const id =
      packName
        .trim()
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "") || `custom-${Date.now()}`;

    const pack: SpriteSheetPack = {
      id,
      name: packName.trim(),
      frame_width: Math.max(8, packFrameW),
      frame_height: Math.max(8, packFrameH),
      image_data_url: packImageUrl,
      states: {
        idle: { row: 0, frames: Math.max(1, packFrames), fps: 6 },
        walk: { row: 0, frames: Math.max(1, packFrames), fps: 8 },
      },
    };
    try {
      const next = await tauriBridge.importCustomPack(pack, activeInst.id);
      setAppState(next);
      setPackName("");
      setPackImageUrl("");
      showToast(`Imported "${pack.name}"`);
    } catch (err) {
      setPackImportError(String(err));
    }
  };

  const handleCreateCustomPersonality = async () => {
    if (!customPersName.trim()) {
      showToast("Enter a name for your custom personality");
      return;
    }
    const id =
      customPersName
        .trim()
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "") || `custom-${Date.now()}`;
    const lines = customLinesText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);

    const dto: CustomPersonalityDto = {
      id,
      name: customPersName.trim(),
      tagline: customPersTagline.trim() || "Custom user personality profile",
      traits: {
        playfulness: traitPlay,
        chattiness: traitChat,
        curiosity: traitCuriosity,
        energy: traitEnergy,
      },
      custom_lines: lines.length > 0 ? lines : ["Doing great today!"],
    };
    const next = await tauriBridge.upsertCustomPersonality(dto, activeInst.id);
    setAppState(next);
    setCustomPersName("");
    setCustomPersTagline("");
    showToast(`Created & applied "${dto.name}"`);
  };

  const ramPercent = memoryStats
    ? Math.min(100, (memoryStats.total_working_set_mb / memoryStats.budget_mb) * 100)
    : 0;

  return (
    <div className={`studio-shell ${appState.theme === "light" ? "is-light" : "is-dark"}`}>
      <aside className="studio-nav">
        <div className="studio-brand">
          <div className="studio-brand__mark" />
          <div>
            <div className="studio-brand__title">PROJECT:pet</div>
            <div className="studio-brand__sub">Control Studio</div>
          </div>
        </div>

        <nav className="studio-nav__list">
          <NavBtn active={section === "home"} onClick={() => setSection("home")} icon={<HomeIcon />} label="Home" />
          <NavBtn active={section === "studio"} onClick={() => setSection("studio")} icon={<StudioIcon />} label="Character Studio" />
          <NavBtn active={section === "personality"} onClick={() => setSection("personality")} icon={<PersonalityIcon />} label="Personality" />
          <NavBtn active={section === "chat"} onClick={() => setSection("chat")} icon={<ChatIcon />} label="AI & ML Brain" badge="Live" />
          <NavBtn active={section === "productivity"} onClick={() => setSection("productivity")} icon={<ProductivityIcon />} label="Productivity" />
          <NavBtn active={section === "appearance"} onClick={() => setSection("appearance")} icon={<AppearanceIcon />} label="Appearance" />
          <NavBtn active={section === "settings"} onClick={() => setSection("settings")} icon={<SettingsIcon />} label="Settings" />
        </nav>

        <div className="studio-ram-pill">
          <div className="studio-ram-pill__row">
            <span>Total RAM</span>
            <strong>{memoryStats ? `${memoryStats.total_working_set_mb.toFixed(0)} MB` : "—"}</strong>
          </div>
          <div className="studio-ram-bar">
            <div className="studio-ram-bar__fill" style={{ width: `${ramPercent}%` }} />
          </div>
          <div className="studio-ram-pill__sub">Target &lt; 2048 MB ({memoryStats?.process_count ?? 1} procs)</div>
        </div>
      </aside>

      <main className="studio-main">
        {statusMsg && <div className="studio-toast">{statusMsg}</div>}

        {section === "home" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Desktop Companion Home</h1>
                <p>Illustrated companion running at Size L with window-edge perching &amp; XP progression.</p>
              </div>
              <div className="studio-header__actions">
                <button
                  className="btn-secondary"
                  onClick={() => void updateGlobal({ visible: !appState.visible })}
                >
                  {appState.visible ? "Hide Companions" : "Show Companions"}
                </button>
                <button
                  className="btn-primary"
                  onClick={async () => {
                    try {
                      const next = await tauriBridge.spawnCompanionInstance("mika");
                      setAppState(next);
                      showToast("Spawned another pixel companion! They greet when close.");
                    } catch (err) {
                      showToast(String(err));
                    }
                  }}
                >
                  + Add Companion
                </button>
              </div>
            </header>

            <section className="hero-card">
              <div className="hero-card__preview">
                <CharacterPreview
                  characterId={activeInst.character_id}
                  customPacks={appState.custom_packs}
                  palette={activeInst.palette}
                  accessory={activeInst.accessory}
                  mood={activeInst.mood}
                  prop={activeInst.active_prop as PropId}
                  state={previewAnim}
                  width={162}
                  height={178}
                />
              </div>
              <div className="hero-card__info">
                <div className="hero-card__eyebrow">
                  Lv.{activeInst.level} {getEvolutionTitle(activeInst.level)} • {currentPersonality.name} • Size L
                </div>
                <h2>{activeInst.custom_name}</h2>
                <div className="xp-bar-wrap">
                  <div className="xp-bar">
                    <div className="xp-bar__fill" style={{ width: `${lvlProg.percent}%` }} />
                  </div>
                  <span className="xp-bar__text">
                    {lvlProg.currentInLevel} / {lvlProg.neededForNext} XP to Lv.{activeInst.level + 1}
                  </span>
                </div>

                <div className="quick-triggers">
                  {(["interact", "happy", "sit", "dance", "jump", "sleep"] as AnimationState[]).map((anim) => (
                    <button
                      key={anim}
                      className="chip-btn"
                      onClick={() => {
                        setPreviewAnim(anim);
                        void tauriBridge.triggerInstanceAction(activeInst.id, anim);
                      }}
                    >
                      {anim === "interact" ? "Wave" : anim === "happy" ? "Can-Do!" : anim.charAt(0).toUpperCase() + anim.slice(1)}
                    </button>
                  ))}
                </div>

                <div className="quick-triggers">
                  {UNLOCKABLE_PROPS.map((propItem) => {
                    const locked = activeInst.level < propItem.requiredLevel;
                    const active = activeInst.active_prop === propItem.id;
                    return (
                      <button
                        key={propItem.id}
                        disabled={locked}
                        className={`chip-btn ${active ? "is-active" : ""}`}
                        title={locked ? `Unlocks at Lv.${propItem.requiredLevel}` : propItem.label}
                        onClick={() =>
                          void updateActiveInstance(activeInst.id, { active_prop: propItem.id })
                        }
                      >
                        {propItem.label}
                        {locked ? ` (Lv.${propItem.requiredLevel})` : ""}
                      </button>
                    );
                  })}
                </div>

                <div className="hero-card__controls">
                  <button
                    className="btn-secondary"
                    onClick={() =>
                      void updateActiveInstance(activeInst.id, {
                        wandering_paused: !activeInst.wandering_paused,
                      })
                    }
                  >
                    {activeInst.wandering_paused ? "Resume Walking" : "Pause Walking"}
                  </button>
                  <button
                    className="btn-secondary"
                    onClick={async () => {
                      await tauriBridge.resetPetPosition(activeInst.id);
                      showToast("Reset position to primary desktop");
                    }}
                  >
                    Reset Position
                  </button>
                  <button className="btn-secondary" onClick={() => setSection("personality")}>
                    Mood &amp; Personality
                  </button>
                </div>
              </div>
            </section>

            <section className="studio-grid-2">
              <div className="card">
                <div className="card__title">Active Desktop Companions ({appState.instances.length}/6)</div>
                <div className="instance-list">
                  {appState.instances.map((inst) => {
                    const isSelected = inst.id === activeInst.id;
                    const d = getCharacterById(inst.character_id, appState.custom_packs);
                    return (
                      <div
                        key={inst.id}
                        className={`instance-row ${isSelected ? "is-selected" : ""}`}
                        onClick={() => void updateGlobal({ active_instance_id: inst.id })}
                      >
                        <div>
                          <div className="instance-row__name">
                            {inst.custom_name} (Lv.{inst.level})
                          </div>
                          <div className="instance-row__meta">
                            {d.name} • Mood: {inst.mood} • Size L
                          </div>
                        </div>
                        <div className="instance-row__actions">
                          {inst.id !== "pet-main" && (
                            <button
                              className="btn-danger-ghost"
                              onClick={(e) => {
                                e.stopPropagation();
                                void tauriBridge.removeCompanionInstance(inst.id).then(setAppState);
                              }}
                            >
                              Remove
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="card">
                <div className="card__title">Live Memory &amp; System Budget</div>
                {memoryStats ? (
                  <div className="metrics-list">
                    <div className="metric-row">
                      <span>Rust Core Host</span>
                      <strong>{memoryStats.rust_working_set_mb.toFixed(1)} MB</strong>
                    </div>
                    <div className="metric-row">
                      <span>WebView2 Processes ({Math.max(0, memoryStats.process_count - 1)})</span>
                      <strong>{memoryStats.webview_working_set_mb.toFixed(1)} MB</strong>
                    </div>
                    <div className="metric-row">
                      <span>Total Working Set</span>
                      <strong>{memoryStats.total_working_set_mb.toFixed(1)} MB / 2048 MB</strong>
                    </div>
                    <div className="metric-row">
                      <span>Private Commit</span>
                      <strong>{memoryStats.total_private_commit_mb.toFixed(1)} MB</strong>
                    </div>
                  </div>
                ) : (
                  <p className="muted">Reading process memory...</p>
                )}
              </div>
            </section>
          </div>
        )}

        {section === "studio" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Character Studio</h1>
                <p>Customize {activeInst.custom_name}&apos;s sweater palette, unlockable accessories, speed, or import packs (Size locked at L).</p>
              </div>
              <select
                className="select-input"
                value={activeInst.id}
                onChange={(e) => void updateGlobal({ active_instance_id: e.target.value })}
              >
                {appState.instances.map((i) => (
                  <option key={i.id} value={i.id}>
                    Editing: {i.custom_name} ({i.id})
                  </option>
                ))}
              </select>
            </header>

            <section className="card">
              <div className="card__title">Active Character &amp; Imported Packs</div>
              <div className="char-grid">
                {CHARACTER_CATALOG.map((ch) => {
                  const selected = activeInst.character_id === ch.id;
                  return (
                    <button
                      key={ch.id}
                      className={`char-card ${selected ? "is-selected" : ""}`}
                      onClick={() =>
                        void updateActiveInstance(activeInst.id, {
                          character_id: ch.id,
                          palette: { primary: null, accent: null, glow: null },
                        })
                      }
                    >
                      <CharacterPreview characterId={ch.id} width={116} height={128} scale={0.95} animated={selected} />
                      <div className="char-card__name">{ch.name}</div>
                      <div className="char-card__role">{ch.archetype}</div>
                    </button>
                  );
                })}
                {appState.custom_packs.map((pack) => {
                  const packCharId = `pack:${pack.id}`;
                  const selected = activeInst.character_id === packCharId;
                  return (
                    <button
                      key={pack.id}
                      className={`char-card ${selected ? "is-selected" : ""}`}
                      onClick={() =>
                        void updateActiveInstance(activeInst.id, {
                          character_id: packCharId,
                          custom_name: pack.name,
                        })
                      }
                    >
                      <CharacterPreview
                        characterId={packCharId}
                        customPacks={appState.custom_packs}
                        width={116}
                        height={128}
                        scale={0.95}
                        animated={selected}
                      />
                      <div className="char-card__name">{pack.name}</div>
                      <div className="char-card__role">Custom Pack</div>
                    </button>
                  );
                })}
              </div>
            </section>

            <section className="studio-grid-2">
              <div className="card">
                <div className="card__title">Identity, Palette &amp; Unlockable Accessories (Lv.{activeInst.level})</div>
                <div className="form-group">
                  <label>Companion Name</label>
                  <input
                    className="text-input"
                    value={activeInst.custom_name}
                    maxLength={24}
                    onChange={(e) =>
                      void updateActiveInstance(activeInst.id, { custom_name: e.target.value })
                    }
                  />
                </div>

                <div className="color-row">
                  <div className="color-picker-item">
                    <label>Sweater A</label>
                    <input
                      type="color"
                      value={activeInst.palette.primary || activeDesc.defaultPrimary}
                      onChange={(e) =>
                        void updateActiveInstance(activeInst.id, {
                          palette: { ...activeInst.palette, primary: e.target.value },
                        })
                      }
                    />
                  </div>
                  <div className="color-picker-item">
                    <label>Sweater B</label>
                    <input
                      type="color"
                      value={activeInst.palette.accent || activeDesc.accentColor}
                      onChange={(e) =>
                        void updateActiveInstance(activeInst.id, {
                          palette: { ...activeInst.palette, accent: e.target.value },
                        })
                      }
                    />
                  </div>
                  <div className="color-picker-item">
                    <label>Sparkle</label>
                    <input
                      type="color"
                      value={activeInst.palette.glow || activeDesc.defaultGlow}
                      onChange={(e) =>
                        void updateActiveInstance(activeInst.id, {
                          palette: { ...activeInst.palette, glow: e.target.value },
                        })
                      }
                    />
                  </div>
                  <button
                    className="btn-secondary"
                    onClick={() =>
                      void updateActiveInstance(activeInst.id, {
                        palette: { primary: null, accent: null, glow: null },
                      })
                    }
                  >
                    Reset Colors
                  </button>
                </div>

                <div className="form-group">
                  <label>Accessories (earn XP by interacting &amp; window perching to unlock)</label>
                  <div className="chip-grid">
                    {UNLOCKABLE_ACCESSORIES.map((acc) => {
                      const locked = activeInst.level < acc.requiredLevel;
                      return (
                        <button
                          key={acc.id}
                          disabled={locked}
                          className={`chip-btn ${activeInst.accessory === acc.id ? "is-active" : ""}`}
                          title={locked ? `Unlocks at Level ${acc.requiredLevel}` : acc.label}
                          onClick={() =>
                            void updateActiveInstance(activeInst.id, { accessory: acc.id })
                          }
                        >
                          {acc.label}
                          {locked ? ` (Lv.${acc.requiredLevel})` : ""}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>

              <div className="card">
                <div className="card__title">Speed &amp; Autonomous Behaviours</div>
                <p className="muted">Character size is locked at Size L (1.25x) for optimal illustrated proportions.</p>

                <div className="slider-group">
                  <div className="slider-label">
                    <span>Movement Speed</span>
                    <strong>{activeInst.speed_scale.toFixed(2)}x</strong>
                  </div>
                  <input
                    type="range"
                    min="0.4"
                    max="2.0"
                    step="0.1"
                    value={activeInst.speed_scale}
                    onChange={(e) =>
                      void updateActiveInstance(activeInst.id, {
                        speed_scale: parseFloat(e.target.value),
                      })
                    }
                  />
                </div>

                <div className="toggle-list">
                  {BEHAVIOURS.map((b) => {
                    const enabled = !activeInst.disabled_behaviours.includes(b.id);
                    return (
                      <label key={b.id} className="toggle-row">
                        <div>
                          <div className="toggle-row__label">{b.label}</div>
                          <div className="toggle-row__sub">{b.desc}</div>
                        </div>
                        <input
                          type="checkbox"
                          checked={enabled}
                          onChange={() => handleToggleBehaviour(b.id)}
                        />
                      </label>
                    );
                  })}
                </div>
              </div>
            </section>

            <section className="card">
              <div className="card__title">Import Custom Character &amp; Animation Pack</div>
              <p className="muted">
                Import a PNG sprite sheet or JSON manifest pack. Marketplace schema v2 supports future downloadable packs.
              </p>
              <div className="pack-import-grid">
                <input
                  className="text-input"
                  placeholder="Pack name (e.g. Pixel Buddy)"
                  value={packName}
                  onChange={(e) => setPackName(e.target.value)}
                />
                <input
                  className="text-input"
                  type="number"
                  min={8}
                  value={packFrameW}
                  onChange={(e) => setPackFrameW(Number(e.target.value))}
                  title="Frame width (px)"
                />
                <input
                  className="text-input"
                  type="number"
                  min={8}
                  value={packFrameH}
                  onChange={(e) => setPackFrameH(Number(e.target.value))}
                  title="Frame height (px)"
                />
                <input
                  className="text-input"
                  type="number"
                  min={1}
                  value={packFrames}
                  onChange={(e) => setPackFrames(Number(e.target.value))}
                  title="Frame count"
                />
              </div>
              <div className="pack-import-actions">
                <label className="btn-secondary file-btn">
                  Choose PNG Sheet
                  <input type="file" accept="image/png,image/webp" onChange={handlePackPngSelect} />
                </label>
                <button className="btn-primary" onClick={handleImportSheetPack}>
                  Import Sprite Pack
                </button>
                <label className="btn-secondary file-btn">
                  Import JSON Manifest
                  <input type="file" accept="application/json" onChange={handlePackJsonSelect} />
                </label>
              </div>
              {packImportError && <div className="error-text">{packImportError}</div>}
            </section>
          </div>
        )}

        {section === "personality" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Personality, Moods &amp; Speech</h1>
                <p>Configure {activeInst.custom_name}&apos;s mood, speech frequency, and custom personality profiles.</p>
              </div>
            </header>

            <section className="studio-grid-2">
              <div className="card">
                <div className="card__title">Current Mood (10 Expressions)</div>
                <div className="chip-grid">
                  {ALL_MOODS.map((m) => (
                    <button
                      key={m.id}
                      className={`chip-btn ${activeInst.mood === m.id ? "is-active" : ""}`}
                      onClick={() =>
                        void updateActiveInstance(activeInst.id, { mood: m.id as MoodId })
                      }
                    >
                      <span
                        className="mood-dot"
                        style={{ background: m.color }}
                      />
                      {m.label}
                    </button>
                  ))}
                </div>

                <div className="card__title" style={{ marginTop: 16 }}>
                  Interaction &amp; Speech Bubble Frequency
                </div>
                <div className="chip-grid">
                  {(
                    [
                      { id: "quiet", label: "Quiet (Reactive Only)" },
                      { id: "balanced", label: "Balanced" },
                      { id: "lively", label: "Lively" },
                    ] as Array<{ id: ChatterFrequency; label: string }>
                  ).map((f) => (
                    <button
                      key={f.id}
                      className={`chip-btn ${activeInst.chatter_frequency === f.id ? "is-active" : ""}`}
                      onClick={() =>
                        void updateActiveInstance(activeInst.id, { chatter_frequency: f.id })
                      }
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="card">
                <div className="card__title">Active Personality Profile</div>
                <div className="instance-list">
                  {[...BUILTIN_PERSONALITIES, ...appState.custom_personalities].map((p) => {
                    const selected = activeInst.personality_id === p.id;
                    const isCustom = appState.custom_personalities.some((cp) => cp.id === p.id);
                    return (
                      <div
                        key={p.id}
                        className={`instance-row ${selected ? "is-selected" : ""}`}
                        onClick={() =>
                          void updateActiveInstance(activeInst.id, { personality_id: p.id })
                        }
                      >
                        <div>
                          <div className="instance-row__name">{p.name}</div>
                          <div className="instance-row__meta">{p.tagline}</div>
                        </div>
                        {isCustom && (
                          <button
                            className="btn-danger-ghost"
                            onClick={(e) => {
                              e.stopPropagation();
                              void tauriBridge.deleteCustomPersonality(p.id).then(setAppState);
                            }}
                          >
                            Delete
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            </section>

            <section className="card">
              <div className="card__title">Create Custom Personality</div>
              <div className="studio-grid-2">
                <div>
                  <div className="form-group">
                    <label>Personality Name</label>
                    <input
                      className="text-input"
                      placeholder="e.g. Late-Night Coder"
                      value={customPersName}
                      onChange={(e) => setCustomPersName(e.target.value)}
                    />
                  </div>
                  <div className="form-group">
                    <label>Tagline</label>
                    <input
                      className="text-input"
                      placeholder="Calm, witty, and loves clean builds"
                      value={customPersTagline}
                      onChange={(e) => setCustomPersTagline(e.target.value)}
                    />
                  </div>
                  <div className="form-group">
                    <label>Custom Speech Lines (one per line)</label>
                    <textarea
                      className="text-input"
                      rows={3}
                      value={customLinesText}
                      onChange={(e) => setCustomLinesText(e.target.value)}
                    />
                  </div>
                </div>
                <div>
                  {[
                    { label: "Playfulness", val: traitPlay, set: setTraitPlay },
                    { label: "Chattiness", val: traitChat, set: setTraitChat },
                    { label: "Curiosity", val: traitCuriosity, set: setTraitCuriosity },
                    { label: "Energy", val: traitEnergy, set: setTraitEnergy },
                  ].map((t) => (
                    <div className="slider-group" key={t.label}>
                      <div className="slider-label">
                        <span>{t.label}</span>
                        <strong>{t.val}%</strong>
                      </div>
                      <input
                        type="range"
                        min="10"
                        max="100"
                        step="5"
                        value={t.val}
                        onChange={(e) => t.set(Number(e.target.value))}
                      />
                    </div>
                  ))}
                  <button className="btn-primary" onClick={handleCreateCustomPersonality}>
                    Save &amp; Apply Personality
                  </button>
                </div>
              </div>
            </section>
          </div>
        )}

        {section === "appearance" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Appearance &amp; Window Interaction</h1>
                <p>Control Windows 11 theme, window-edge sitting, and visual effects.</p>
              </div>
            </header>

            <section className="card">
              <div className="card__title">Interface Theme</div>
              <div className="chip-grid">
                <button
                  className={`chip-btn ${appState.theme === "dark" ? "is-active" : ""}`}
                  onClick={() => void updateGlobal({ theme: "dark" })}
                >
                  Pure Black (OLED)
                </button>
                <button
                  className={`chip-btn ${appState.theme === "light" ? "is-active" : ""}`}
                  onClick={() => void updateGlobal({ theme: "light" })}
                >
                  Light Mica
                </button>
              </div>
            </section>

            <section className="card">
              <div className="card__title">Overlay &amp; Physics Controls</div>
              <div className="toggle-list">
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Sit on Application Window Edges</div>
                    <div className="toggle-row__sub">Drop Mika over any visible window titlebar to perch and walk across it</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.window_perching_enabled}
                    onChange={(e) =>
                      void updateGlobal({ window_perching_enabled: e.target.checked })
                    }
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Always on Top</div>
                    <div className="toggle-row__sub">Keep desktop companions floating above normal windows</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.always_on_top}
                    onChange={(e) => void updateGlobal({ always_on_top: e.target.checked })}
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Lock Click-Through</div>
                    <div className="toggle-row__sub">Pass all mouse clicks through companions (toggle off via Tray)</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.click_through_locked}
                    onChange={(e) => void updateGlobal({ click_through_locked: e.target.checked })}
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Physics Bounce</div>
                    <div className="toggle-row__sub">Elastic bounces off screen edges, floor, and right-side taskbar</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={activeInst.bounce_enabled}
                    onChange={(e) =>
                      void updateActiveInstance(activeInst.id, { bounce_enabled: e.target.checked })
                    }
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Ambient Particles</div>
                    <div className="toggle-row__sub">Pixel sparkles, sleep Zzz, dance notes, and landing dust</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.particles_enabled}
                    onChange={(e) => void updateGlobal({ particles_enabled: e.target.checked })}
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Floor Drop Shadows</div>
                    <div className="toggle-row__sub">Soft dynamic shadow beneath grounded companions</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.shadows_enabled}
                    onChange={(e) => void updateGlobal({ shadows_enabled: e.target.checked })}
                  />
                </label>
              </div>
            </section>
          </div>
        )}

        {section === "settings" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Settings, Startup &amp; Memory</h1>
                <p>Configure Windows login startup, performance, and local persistence.</p>
              </div>
            </header>

            <section className="card">
              <div className="card__title">Windows Startup &amp; Performance</div>
              <div className="toggle-list">
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Start automatically when logging in to Windows</div>
                    <div className="toggle-row__sub">
                      Registry startup status: <strong>{autostartReal ? "Enabled" : "Not registered (dev mode or disabled)"}</strong>
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.launch_on_startup}
                    onChange={(e) => void updateGlobal({ launch_on_startup: e.target.checked })}
                  />
                </label>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Pause animations when hidden to tray</div>
                    <div className="toggle-row__sub">Stops render frames while companions are hidden for near-zero idle CPU</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={appState.pause_when_hidden}
                    onChange={(e) => void updateGlobal({ pause_when_hidden: e.target.checked })}
                  />
                </label>
              </div>
            </section>

            <section className="card">
              <div className="card__title">Privacy &amp; Local Storage</div>
              <p className="muted">
                All preferences, XP progression, custom personalities, and positions are stored locally in <code>{configDir || "AppData"}</code>. Zero keystroke logging, zero screen recording, and 100% offline core operation.
              </p>
              <div className="hero-card__controls">
                <button
                  className="btn-secondary"
                  onClick={async () => {
                    for (const inst of appState.instances) {
                      await tauriBridge.resetPetPosition(inst.id);
                    }
                    showToast("Reset all companion positions");
                  }}
                >
                  Reset All Companion Positions
                </button>
              </div>
            </section>
          </div>
        )}

        {section === "chat" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>AI Assistant &amp; On-Device ML Brain</h1>
                <p>Execute desktop tasks, solve math &amp; units, answer questions, and train Mika&apos;s adaptive habit learner.</p>
              </div>
              {desktopCtx && (
                <div className="chip-btn is-active" title="Live opt-in desktop awareness">
                  {desktopCtx.awareness_enabled
                    ? `${desktopCtx.time_label} • ${desktopCtx.app_category} (${desktopCtx.app_process})`
                    : "Awareness Paused"}
                </div>
              )}
            </header>

            <section className="card">
              <div className="card__title">Chat &amp; Desktop Command Console</div>
              <div ref={chatScrollRef} className="chat-box">
                {chatLog.map((msg) => (
                  <div key={msg.id} className={`chat-msg ${msg.role === "user" ? "is-user" : "is-assistant"}`}>
                    {msg.meta && <div className="chat-msg__meta">{msg.meta}</div>}
                    <div>{msg.text}</div>
                  </div>
                ))}
              </div>
              <div className="wa-tile-row">
                <button
                  type="button"
                  className={`wa-tile ${waStage !== "closed" ? "is-active" : ""}`}
                  onClick={() => setWaStage((prev) => (prev === "closed" ? "compose" : "closed"))}
                >
                  <span className="wa-tile__icon">
                    <WhatsAppIcon size={20} />
                  </span>
                  <span className="wa-tile__text">
                    <span className="wa-tile__title">WhatsApp Message</span>
                    <span className="wa-tile__sub">Draft to Name &amp; Message — waits before sending</span>
                  </span>
                </button>
              </div>

              {waStage === "compose" && (
                <div className="wa-card">
                  <div className="wa-card__header">
                    <WhatsAppIcon size={18} />
                    <span>Prepare WhatsApp Draft</span>
                  </div>
                  <div className="wa-card__grid">
                    <label className="wa-card__field">
                      <span>1. Name</span>
                      <input
                        className="text-input"
                        placeholder="Contact name to search in WhatsApp..."
                        value={waName}
                        onChange={(e) => setWaName(e.target.value)}
                        autoFocus
                      />
                    </label>
                    <label className="wa-card__field">
                      <span>2. Message</span>
                      <input
                        className="text-input"
                        placeholder="Message to type (will stop without sending)..."
                        value={waMsg}
                        onChange={(e) => setWaMsg(e.target.value)}
                      />
                    </label>
                  </div>
                  <div className="wa-card__actions">
                    <button
                      type="button"
                      className="btn-whatsapp"
                      disabled={!waName.trim() || !waMsg.trim()}
                      onClick={() => setWaStage("confirm")}
                    >
                      Review &amp; Confirm
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => setWaStage("closed")}
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              )}

              {waStage === "confirm" && (
                <div className="wa-card wa-card--confirm">
                  <div className="wa-card__header">
                    <WhatsAppIcon size={18} />
                    <span>Confirm before opening WhatsApp</span>
                  </div>
                  <div className="wa-card__preview">
                    <div>
                      <strong>1. Name:</strong> {waName.trim()}
                    </div>
                    <div>
                      <strong>2. Message:</strong> {waMsg.trim()}
                    </div>
                  </div>
                  <div className="wa-card__note">
                    I will open WhatsApp Desktop, search &ldquo;{waName.trim()}&rdquo;, type the message, and STOP without pressing Send.
                  </div>
                  <div className="wa-card__actions">
                    <button
                      type="button"
                      className="btn-whatsapp"
                      disabled={waBusy}
                      onClick={async () => {
                        const targetName = waName.trim();
                        const targetMsg = waMsg.trim();
                        if (!targetName || !targetMsg || waBusy) return;
                        setWaBusy(true);
                        setChatLog((prev) => [
                          ...prev,
                          {
                            id: `u-wa-${Date.now()}`,
                            role: "user",
                            text: `WhatsApp draft to ${targetName}: "${targetMsg}"`,
                          },
                        ]);
                        try {
                          const status = await tauriBridge.prepareWhatsappDraft(
                            activeInst.id,
                            targetName,
                            targetMsg
                          );
                          setChatLog((prev) => [
                            ...prev,
                            {
                              id: `a-wa-${Date.now()}`,
                              role: "assistant",
                              text: status,
                              meta: "whatsapp • stopped before send",
                            },
                          ]);
                          setWaStage("closed");
                          setWaName("");
                          setWaMsg("");
                        } catch (err) {
                          setChatLog((prev) => [
                            ...prev,
                            {
                              id: `e-wa-${Date.now()}`,
                              role: "assistant",
                              text: `WhatsApp draft failed: ${String(err)}`,
                            },
                          ]);
                        } finally {
                          setWaBusy(false);
                        }
                      }}
                    >
                      {waBusy ? "Typing in WhatsApp..." : "Confirm & Type in WhatsApp"}
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      disabled={waBusy}
                      onClick={() => setWaStage("compose")}
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      disabled={waBusy}
                      onClick={() => {
                        setWaStage("closed");
                        setWaName("");
                        setWaMsg("");
                      }}
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              )}

              <div className="chip-grid" style={{ marginBottom: 10 }}>
                {[
                  "System status",
                  "Open calculator",
                  "Open notepad",
                  "Open youtube in chrome and play animator vs animations",
                  "15% of 2400",
                  "Timer 25m",
                  "What time is it?",
                ].map((sample) => (
                  <button
                    key={sample}
                    className="chip-btn"
                    onClick={() => setChatInput(sample)}
                  >
                    {sample}
                  </button>
                ))}
              </div>
              <form
                className="chat-compose"
                onSubmit={async (e) => {
                  e.preventDefault();
                  const q = chatInput.trim();
                  if (!q || chatBusy) return;

                  const lower = q.toLowerCase();
                  if (
                    lower.includes("whatsapp") &&
                    (lower.includes("text ") ||
                      lower.includes("message ") ||
                      lower.includes("send ") ||
                      lower.includes("draft "))
                  ) {
                    setChatInput("");
                    const toMatch = q.match(/(?:to|for)\s+([a-z0-9 _.-]+?)(?:\s+(?:saying|message|msg|text|that|:)\s+(.+))?$/i);
                    const parsedName = toMatch?.[1]?.trim() ?? "";
                    const parsedMsg = toMatch?.[2]?.trim() ?? "";
                    if (parsedName) setWaName(parsedName);
                    if (parsedMsg) setWaMsg(parsedMsg);
                    setWaStage(parsedName && parsedMsg ? "confirm" : "compose");
                    setChatLog((prev) => [
                      ...prev,
                      { id: `u-${Date.now()}`, role: "user", text: q },
                      {
                        id: `a-${Date.now()}`,
                        role: "assistant",
                        text:
                          parsedName && parsedMsg
                            ? `Please review and confirm below before I open WhatsApp Desktop for ${parsedName}.`
                            : "Enter 1. Name and 2. Message in the WhatsApp composer above, then confirm before I type it.",
                        meta: "whatsapp • awaiting confirmation",
                      },
                    ]);
                    return;
                  }

                  setChatInput("");
                  setChatBusy(true);
                  const uid = `u-${Date.now()}`;
                  setChatLog((prev) => [...prev, { id: uid, role: "user", text: q }]);
                  try {
                    const resp = await tauriBridge.askCompanionAi(activeInst.id, q);
                    setMlSummary(resp.brain_summary);
                    setChatLog((prev) => [
                      ...prev,
                      {
                        id: `a-${Date.now()}`,
                        role: "assistant",
                        text: resp.reply,
                        meta: `${resp.provider_used} • intent: ${resp.predicted_intent} (${Math.round(resp.confidence * 100)}%)`,
                      },
                    ]);
                  } catch (err) {
                    setChatLog((prev) => [
                      ...prev,
                      { id: `e-${Date.now()}`, role: "assistant", text: `Error: ${String(err)}` },
                    ]);
                  } finally {
                    setChatBusy(false);
                  }
                }}
              >
                <input
                  className="text-input"
                  placeholder="Ask anything, calculate math, open apps, or say 'when I say work mode, open vscode and timer 25m'..."
                  value={chatInput}
                  onChange={(e) => setChatInput(e.target.value)}
                  disabled={chatBusy}
                />
                <button className="btn-primary" type="submit" disabled={chatBusy}>
                  {chatBusy ? "Running..." : "Send"}
                </button>
              </form>
            </section>

            <section className="studio-grid-2">
              <div className="card">
                <div className="card__title">
                  Learned Habits &amp; Autonomous ML ({mlSummary?.training_updates ?? 0} ML updates • {mlSummary?.vocab_size ?? 0} tokens)
                </div>
                <p className="muted">
                  Mika tracks context rewards (Accept vs Dismiss) per time &amp; active app category. Toggle <strong>Auto-Run</strong> only on trusted routines you want her to run automatically.
                </p>
                {mlSummary && mlSummary.habits.length > 0 ? (
                  <div className="instance-list">
                    {mlSummary.habits.map((h) => (
                      <div key={h.id} className="instance-row">
                        <div>
                          <div className="instance-row__name">{h.label}</div>
                          <div className="instance-row__meta">
                            {h.context_label} • Confidence {Math.round(h.confidence * 100)}% • Hits {h.hits}
                          </div>
                        </div>
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          <label className="chip-btn" style={{ display: "flex", alignItems: "center", gap: 4 }}>
                            <input
                              type="checkbox"
                              checked={h.auto_run}
                              onChange={async (e) => {
                                const next = await tauriBridge.toggleHabitAutorun(h.id, e.target.checked);
                                setMlSummary(next);
                              }}
                            />
                            Auto-Run
                          </label>
                          <button
                            className="chip-btn"
                            onClick={async () => {
                              const resp = await tauriBridge.respondMlSuggestion(activeInst.id, h.id, true);
                              if (resp) {
                                setMlSummary(resp.brain_summary);
                                showToast(resp.reply);
                              }
                            }}
                          >
                            Run
                          </button>
                          <button
                            className="btn-danger-ghost"
                            onClick={async () => {
                              const next = await tauriBridge.deleteMlEntry("habit", h.id);
                              setMlSummary(next);
                            }}
                          >
                            ×
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="muted">Run tasks or apps via Mika to start building personalized habit patterns.</p>
                )}

                <div className="hero-card__controls" style={{ marginTop: 12 }}>
                  <button
                    className="btn-danger-ghost"
                    onClick={async () => {
                      const next = await tauriBridge.resetMlBrain();
                      setMlSummary(next);
                      showToast("Reset on-device ML weights to clean baseline");
                    }}
                  >
                    Reset ML Brain
                  </button>
                </div>
              </div>

              <div className="card">
                <div className="card__title">Teach Custom ML Shortcut &amp; Provider Config</div>
                <div className="form-group">
                  <label>When I say (Trigger Phrase)</label>
                  <input
                    className="text-input"
                    placeholder="e.g. coding time"
                    value={macroTrigger}
                    onChange={(e) => setMacroTrigger(e.target.value)}
                  />
                </div>
                <div className="form-group">
                  <label>Perform Action(s)</label>
                  <input
                    className="text-input"
                    placeholder="e.g. open vscode and timer 25m"
                    value={macroCommand}
                    onChange={(e) => setMacroCommand(e.target.value)}
                  />
                </div>
                <button
                  className="btn-secondary"
                  style={{ marginBottom: 14 }}
                  onClick={async () => {
                    if (!macroTrigger.trim() || !macroCommand.trim()) return;
                    const resp = await tauriBridge.askCompanionAi(
                      activeInst.id,
                      `when I say ${macroTrigger.trim()}, ${macroCommand.trim()}`
                    );
                    setMlSummary(resp.brain_summary);
                    setMacroTrigger("");
                    setMacroCommand("");
                    showToast("Taught new shortcut macro!");
                  }}
                >
                  Teach Shortcut to ML Brain
                </button>

                {mlSummary && mlSummary.taught_macros.length > 0 && (
                  <div className="instance-list" style={{ marginBottom: 14 }}>
                    {mlSummary.taught_macros.map((m) => (
                      <div key={m.id} className="instance-row">
                        <div>
                          <div className="instance-row__name">&ldquo;{m.trigger_phrase}&rdquo;</div>
                          <div className="instance-row__meta">-&gt; {m.action_command} ({m.uses} uses)</div>
                        </div>
                        <button
                          className="btn-danger-ghost"
                          onClick={async () => setMlSummary(await tauriBridge.deleteMlEntry("macro", m.id))}
                        >
                          Remove
                        </button>
                      </div>
                    ))}
                  </div>
                )}

                <div className="card__title">AI Provider Backend</div>
                <div className="chip-grid" style={{ marginBottom: 10 }}>
                  {(["offline", "ollama", "openai"] as const).map((mode) => (
                    <button
                      key={mode}
                      className={`chip-btn ${aiDraft.mode === mode ? "is-active" : ""}`}
                      onClick={() => {
                        const updated: LlmProviderConfig = {
                          ...aiDraft,
                          mode,
                          endpoint:
                            mode === "ollama"
                              ? "http://127.0.0.1:11434"
                              : mode === "openai" && aiDraft.endpoint.includes("11434")
                                ? "https://api.openai.com/v1"
                                : aiDraft.endpoint,
                        };
                        setAiDraft(updated);
                        void updateGlobal({ ai_config: updated });
                      }}
                    >
                      {mode === "offline" ? "Offline Built-in" : mode === "ollama" ? "Ollama Local" : "OpenAI-Compatible"}
                    </button>
                  ))}
                </div>
                {aiDraft.mode !== "offline" && (
                  <div>
                    <div className="form-group">
                      <label>Endpoint URL</label>
                      <input
                        className="text-input"
                        value={aiDraft.endpoint}
                        onChange={(e) => setAiDraft({ ...aiDraft, endpoint: e.target.value })}
                      />
                    </div>
                    <div className="form-group">
                      <label>Model Name</label>
                      <input
                        className="text-input"
                        value={aiDraft.model}
                        onChange={(e) => setAiDraft({ ...aiDraft, model: e.target.value })}
                      />
                    </div>
                    {aiDraft.mode === "openai" && (
                      <div className="form-group">
                        <label>API Key (Stored locally on your PC, never hardcoded)</label>
                        <input
                          className="text-input"
                          type="password"
                          value={aiDraft.api_key}
                          onChange={(e) => setAiDraft({ ...aiDraft, api_key: e.target.value })}
                        />
                      </div>
                    )}
                    <button
                      className="btn-primary"
                      onClick={async () => {
                        await updateGlobal({ ai_config: aiDraft });
                        showToast("Saved AI provider settings");
                      }}
                    >
                      Save AI Settings
                    </button>
                  </div>
                )}
              </div>
            </section>
          </div>
        )}

        {section === "productivity" && (
          <div className="studio-page">
            <header className="studio-header">
              <div>
                <h1>Productivity, Pomodoro &amp; Desktop Awareness</h1>
                <p>Stay focused with Mika, track daily tasks for XP, set reminders, and control privacy-safe context sensing.</p>
              </div>
            </header>

            <section className="studio-grid-2">
              <div className="card">
                <div className="card__title">Pomodoro Focus Timer ({pomModeLabel})</div>
                <div className="pomo-clock">
                  {String(Math.floor(pomSecondsLeft / 60)).padStart(2, "0")}:
                  {String(pomSecondsLeft % 60).padStart(2, "0")}
                </div>
                <div className="hero-card__controls">
                  <button
                    className="btn-primary"
                    onClick={() => {
                      const next = !pomRunning;
                      setPomRunning(next);
                      if (next) {
                        void updateActiveInstance(activeInst.id, { active_prop: "laptop", mood: "focused" });
                      }
                    }}
                  >
                    {pomRunning ? "Pause Timer" : "Start Timer"}
                  </button>
                  <button
                    className="btn-secondary"
                    onClick={() => {
                      setPomRunning(false);
                      setPomModeLabel("Focus");
                      setPomSecondsLeft(25 * 60);
                    }}
                  >
                    25m Focus
                  </button>
                  <button
                    className="btn-secondary"
                    onClick={() => {
                      setPomRunning(false);
                      setPomModeLabel("Break");
                      setPomSecondsLeft(5 * 60);
                    }}
                  >
                    5m Break
                  </button>
                </div>

                <div className="card__title" style={{ marginTop: 18 }}>
                  Opt-In Desktop Awareness (Zero Keylogging)
                </div>
                <label className="toggle-row">
                  <div>
                    <div className="toggle-row__label">Allow Context Awareness</div>
                    <div className="toggle-row__sub">
                      Detects active app category, system RAM &amp; idle breaks without capturing keystrokes or screenshots
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={aiDraft.awareness_enabled}
                    onChange={(e) => {
                      const next = { ...aiDraft, awareness_enabled: e.target.checked };
                      setAiDraft(next);
                      void updateGlobal({ ai_config: next });
                    }}
                  />
                </label>
                {desktopCtx && (
                  <div className="metrics-list" style={{ marginTop: 10 }}>
                    <div className="metric-row">
                      <span>Foreground App Category</span>
                      <strong>{desktopCtx.app_category} ({desktopCtx.app_process})</strong>
                    </div>
                    <div className="metric-row">
                      <span>Time Bucket / Idle</span>
                      <strong>{desktopCtx.time_label} • {desktopCtx.idle_secs}s idle</strong>
                    </div>
                  </div>
                )}
              </div>

              <div className="card">
                <div className="card__title">Daily Tasks (+15 XP per completed task)</div>
                <form
                  className="chat-compose"
                  style={{ marginBottom: 10 }}
                  onSubmit={async (e) => {
                    e.preventDefault();
                    if (!todoInput.trim()) return;
                    const next = await tauriBridge.manageTodoItem("add", undefined, todoInput.trim());
                    setMlSummary(next);
                    setTodoInput("");
                  }}
                >
                  <input
                    className="text-input"
                    placeholder="Add a daily task..."
                    value={todoInput}
                    onChange={(e) => setTodoInput(e.target.value)}
                  />
                  <button className="btn-primary" type="submit">Add</button>
                </form>

                <div className="instance-list">
                  {mlSummary && mlSummary.todos.length > 0 ? (
                    mlSummary.todos.map((t) => (
                      <div key={t.id} className={`todo-item ${t.done ? "is-done" : ""}`}>
                        <label style={{ display: "flex", alignItems: "center", gap: 8, cursor: "pointer", flex: 1 }}>
                          <input
                            type="checkbox"
                            checked={t.done}
                            onChange={async () => {
                              const next = await tauriBridge.manageTodoItem("toggle", t.id);
                              setMlSummary(next);
                              if (!t.done) {
                                void tauriBridge.triggerInstanceAction(activeInst.id, "happy");
                                showToast("Task completed! +15 XP");
                              }
                            }}
                          />
                          <span>{t.text}</span>
                        </label>
                        <button
                          className="btn-danger-ghost"
                          onClick={async () => setMlSummary(await tauriBridge.manageTodoItem("remove", t.id))}
                        >
                          Remove
                        </button>
                      </div>
                    ))
                  ) : (
                    <p className="muted">No tasks yet. Add one above or tell Mika &ldquo;add task ...&rdquo;!</p>
                  )}
                </div>

                <div className="card__title" style={{ marginTop: 18 }}>Active Reminders</div>
                <div className="chip-grid" style={{ marginBottom: 8 }}>
                  {[5, 10, 20].map((m) => (
                    <button
                      key={m}
                      className="chip-btn"
                      onClick={async () => {
                        const r = await tauriBridge.askCompanionAi(
                          activeInst.id,
                          `remind me in ${m} minutes to stretch and hydrate`
                        );
                        setMlSummary(r.brain_summary);
                        showToast(r.reply);
                      }}
                    >
                      +{m}m Break Reminder
                    </button>
                  ))}
                </div>
                {mlSummary && mlSummary.reminders.filter((r) => !r.fired).length > 0 && (
                  <div className="instance-list">
                    {mlSummary.reminders
                      .filter((r) => !r.fired)
                      .map((r) => (
                        <div key={r.id} className="instance-row">
                          <div className="instance-row__name">{r.text}</div>
                          <div className="instance-row__meta">Scheduled</div>
                        </div>
                      ))}
                  </div>
                )}
              </div>
            </section>
          </div>
        )}
      </main>
    </div>
  );
}

interface NavBtnProps {
  active: boolean;
  icon: React.ReactNode;
  label: string;
  badge?: string;
  onClick: () => void;
}

const NavBtn: React.FC<NavBtnProps> = ({ active, icon, label, badge, onClick }) => (
  <button className={`studio-nav__btn ${active ? "is-active" : ""}`} onClick={onClick}>
    <span className="studio-nav__icon">{icon}</span>
    <span className="studio-nav__label">{label}</span>
    {badge && <span className="studio-nav__badge">{badge}</span>}
  </button>
);

export default DashboardApp;
