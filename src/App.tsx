import React, { useCallback, useEffect, useRef, useState } from "react";
import { getCharacterById } from "./characters/registry";
import { QuickContextMenu } from "./components/QuickContextMenu";
import { SpeechBubble } from "./components/SpeechBubble";
import { ParticleSystem } from "./engine/particles";
import {
  getChatterIntervalRangeSec,
  pickDialogueLine,
  resolvePersonality,
} from "./engine/personality";
import { stepAirbornePhysics, VelocityTracker } from "./engine/physics";
import { tauriBridge } from "./services/tauriBridge";
import type {
  AnimationState,
  AppStateConfig,
  CompanionInstanceConfig,
  FacingDirection,
  GlobalSettingsPatch,
  HabitRecord,
  HitRegion,
  InstanceConfigPatch,
  MonitorInfoDto,
  PeerPositionDto,
  PropId,
  RectDto,
} from "./types/companion";

const CANVAS_W = 340;
const CANVAS_H = 340;
const BASE_WALK_SPEED_PX_SEC = 86;
const BASE_RUN_SPEED_PX_SEC = 164;

interface AppProps {
  instanceId: string;
}

interface SimState {
  winX: number;
  winY: number;
  winW: number;
  winH: number;
  scaleFactor: number;
  animState: AnimationState;
  stateTimeSec: number;
  nextActionInSec: number;
  particleTimerSec: number;
  chatterInSec: number;
  facing: FacingDirection;
  vx: number;
  vy: number;
  squashX: number;
  squashY: number;
  grounded: boolean;
  perchedLedge: RectDto | null;
  altitudePx: number;
  lookX: number;
  lookY: number;
  targetLookX: number;
  targetLookY: number;
  hovered: boolean;
  dragging: boolean;
  dragMoved: boolean;
  dragStartCursorX: number;
  dragStartCursorY: number;
  dragStartWinX: number;
  dragStartWinY: number;
  lastDragWinX: number;
  lastDragTimeMs: number;
  dragSpeed: number;
  lastPeerGreetMs: number;
}

const DEFAULT_INSTANCE: CompanionInstanceConfig = {
  id: "pet-main",
  character_id: "mika",
  custom_name: "Mika",
  x: null,
  y: null,
  size_scale: 1.25,
  speed_scale: 1.0,
  palette: {},
  accessory: "none",
  active_prop: "none",
  mood: "happy",
  personality_id: "sunny",
  chatter_frequency: "balanced",
  xp: 0,
  level: 1,
  wandering_paused: false,
  bounce_enabled: true,
  disabled_behaviours: [],
};

const DEFAULT_APP_STATE: AppStateConfig = {
  schema_version: 2,
  theme: "dark",
  always_on_top: true,
  click_through_locked: false,
  visible: true,
  particles_enabled: true,
  shadows_enabled: true,
  pause_when_hidden: true,
  launch_on_startup: true,
  window_perching_enabled: true,
  active_instance_id: "pet-main",
  instances: [DEFAULT_INSTANCE],
  custom_packs: [],
  custom_personalities: [],
};

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function findCurrentMonitor(
  x: number,
  y: number,
  w: number,
  h: number,
  monitors: MonitorInfoDto[]
): MonitorInfoDto | null {
  if (monitors.length === 0) return null;
  const cx = x + w / 2;
  const cy = y + h / 2;
  let best = monitors[0];
  let bestDist = Infinity;

  for (const m of monitors) {
    const r = m.work_area;
    const dx = cx < r.left ? r.left - cx : cx > r.right ? cx - r.right : 0;
    const dy = cy < r.top ? r.top - cy : cy > r.bottom ? cy - r.bottom : 0;
    const d = dx * dx + dy * dy;
    if (d < bestDist) {
      bestDist = d;
      best = m;
    }
  }
  return best;
}

export function App({ instanceId }: AppProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [appState, setAppState] = useState<AppStateConfig>(DEFAULT_APP_STATE);
  const appStateRef = useRef<AppStateConfig>(appState);
  appStateRef.current = appState;

  const instanceConfig: CompanionInstanceConfig =
    appState.instances.find((i) => i.id === instanceId) ??
    appState.instances[0] ??
    DEFAULT_INSTANCE;
  const instRef = useRef<CompanionInstanceConfig>(instanceConfig);
  instRef.current = instanceConfig;

  const [menuOpen, setMenuOpen] = useState(false);
  const [bubbleText, setBubbleText] = useState<string | null>(null);
  const [bubbleOffsetX, setBubbleOffsetX] = useState(0);
  const [menuOffsetX, setMenuOffsetX] = useState(0);
  const [currentAnimUi, setCurrentAnimUi] = useState<AnimationState>("idle");
  const [suggestedHabit, setSuggestedHabit] = useState<HabitRecord | null>(null);
  const menuOpenRef = useRef(false);
  menuOpenRef.current = menuOpen;

  const menuRectRef = useRef<HitRegion | null>(null);
  const bubbleRectRef = useRef<HitRegion | null>(null);
  const monitorsRef = useRef<MonitorInfoDto[]>([]);
  const ledgesRef = useRef<RectDto[]>([]);
  const peersRef = useRef<PeerPositionDto[]>([]);
  const velocityTrackerRef = useRef(new VelocityTracker());
  const particlesRef = useRef(new ParticleSystem());
  const wakeLoopRef = useRef<(() => void) | null>(null);
  const bubbleTimerRef = useRef<number | null>(null);

  const simRef = useRef<SimState>({
    winX: 300,
    winY: 300,
    winW: 340,
    winH: 340,
    scaleFactor: 1,
    animState: "idle",
    stateTimeSec: 0,
    nextActionInSec: 2.2,
    particleTimerSec: 0,
    chatterInSec: 32,
    facing: "left",
    vx: 0,
    vy: 0,
    squashX: 1,
    squashY: 1,
    grounded: true,
    perchedLedge: null,
    altitudePx: 0,
    lookX: 0,
    lookY: 0,
    targetLookX: 0,
    targetLookY: 0,
    hovered: false,
    dragging: false,
    dragMoved: false,
    dragStartCursorX: 0,
    dragStartCursorY: 0,
    dragStartWinX: 0,
    dragStartWinY: 0,
    lastDragWinX: 0,
    lastDragTimeMs: 0,
    dragSpeed: 0,
    lastPeerGreetMs: 0,
  });

  const computePopupOffsetX = useCallback((halfWidth: number) => {
    const s = simRef.current;
    const mon = findCurrentMonitor(s.winX, s.winY, s.winW, s.winH, monitorsRef.current);
    if (!mon) return 0;
    const scale = Math.max(1, s.scaleFactor);
    const winLeftDip = s.winX / scale;
    const defaultLeft = winLeftDip + CANVAS_W / 2 - halfWidth;
    const defaultRight = winLeftDip + CANVAS_W / 2 + halfWidth;
    const safeLeft = mon.work_area.left / scale + 8;
    const safeRight = mon.work_area.right / scale - 8;

    let shift = 0;
    if (defaultRight > safeRight) {
      shift = safeRight - defaultRight;
    } else if (defaultLeft < safeLeft) {
      shift = safeLeft - defaultLeft;
    }
    return clamp(shift, -(CANVAS_W / 2 - halfWidth - 4), CANVAS_W / 2 - halfWidth - 4);
  }, []);

  const showBubble = useCallback(
    (text: string, durationMs = 4600) => {
      if (menuOpenRef.current) return;
      setBubbleOffsetX(computePopupOffsetX(112));
      setBubbleText(text);
      if (bubbleTimerRef.current) {
        window.clearTimeout(bubbleTimerRef.current);
      }
      bubbleTimerRef.current = window.setTimeout(() => {
        setBubbleText(null);
      }, durationMs);
    },
    [computePopupOffsetX]
  );

  const syncHitRegions = useCallback(
    (state: AppStateConfig, inst: CompanionInstanceConfig) => {
      const desc = getCharacterById(inst.character_id, state.custom_packs);
      const charHit = desc.renderer.getHitRegion(CANVAS_W, CANVAS_H, inst.size_scale);
      const insets = desc.renderer.getVisualInsets(CANVAS_W, CANVAS_H, inst.size_scale);
      const regions: HitRegion[] = [charHit];
      if (menuRectRef.current) {
        regions.push(menuRectRef.current);
      }
      if (bubbleRectRef.current) {
        regions.push(bubbleRectRef.current);
      }
      void tauriBridge.updateHitRegions(instanceId, regions, insets);
    },
    [instanceId]
  );

  const handleMenuBoundsChange = useCallback(
    (domRect: DOMRect | null) => {
      menuRectRef.current = domRect
        ? { x: domRect.left, y: domRect.top, width: domRect.width, height: domRect.height }
        : null;
      syncHitRegions(appStateRef.current, instRef.current);
    },
    [syncHitRegions]
  );

  const handleBubbleBoundsChange = useCallback(
    (domRect: DOMRect | null) => {
      bubbleRectRef.current = domRect
        ? { x: domRect.left, y: domRect.top, width: domRect.width, height: domRect.height }
        : null;
      syncHitRegions(appStateRef.current, instRef.current);
    },
    [syncHitRegions]
  );

  const triggerAnimation = useCallback(
    (anim: AnimationState, silent = false) => {
      const s = simRef.current;
      const inst = instRef.current;
      const cfg = appStateRef.current;
      const ch = getCharacterById(inst.character_id, cfg.custom_packs);
      const footY = CANVAS_H - 14;
      const personality = resolvePersonality(inst.personality_id, cfg.custom_personalities);

      if (anim === "jump") {
        if (s.grounded) {
          s.grounded = false;
          s.perchedLedge = null;
          s.vy = -560 * Math.max(1, s.scaleFactor);
          s.vx = (s.facing === "right" ? 1 : -1) * 95 * Math.max(1, s.scaleFactor);
          s.squashX = 0.85;
          s.squashY = 1.18;
          s.animState = "jump";
          s.stateTimeSec = 0;
          if (cfg.particles_enabled) {
            particlesRef.current.spawnBurst("dust", CANVAS_W / 2, footY, 5, "rgba(220,235,255,0.65)", 45);
          }
        }
        setCurrentAnimUi("jump");
        return;
      }

      s.animState = anim;
      s.stateTimeSec = 0;
      s.particleTimerSec = 0;

      if (anim === "interact") {
        s.squashX = 0.92;
        s.squashY = 1.1;
        s.nextActionInSec = 1.75;
        if (cfg.particles_enabled) {
          particlesRef.current.spawnBurst("heart", CANVAS_W / 2, footY - 130, 3, "#FF85B3", 38);
        }
        if (!silent) {
          showBubble(pickDialogueLine(inst.mood, personality, "wave"));
          void tauriBridge.awardCompanionXp(instanceId, 10);
          void tauriBridge.updateInstanceConfig(instanceId, { mood: "happy" });
        }
      } else if (anim === "dance") {
        s.squashX = 1.12;
        s.squashY = 0.9;
        s.nextActionInSec = 4.0;
        if (cfg.particles_enabled) {
          particlesRef.current.spawnBurst("note", CANVAS_W / 2, footY - 130, 3, ch.accentColor, 48);
        }
        if (!silent) {
          void tauriBridge.awardCompanionXp(instanceId, 12);
          void tauriBridge.updateInstanceConfig(instanceId, { mood: "excited" });
        }
      } else if (anim === "happy") {
        s.squashX = 0.88;
        s.squashY = 1.15;
        s.nextActionInSec = 2.4;
        if (cfg.particles_enabled) {
          particlesRef.current.spawnBurst("spark", CANVAS_W / 2, footY - 125, 6, ch.accentColor, 65);
        }
      } else if (anim === "sit") {
        s.squashX = 1.1;
        s.squashY = 0.9;
        s.nextActionInSec = 7.0;
      } else if (anim === "sleep") {
        s.squashX = 1.08;
        s.squashY = 0.92;
        s.nextActionInSec = 9.0;
        if (!silent) {
          void tauriBridge.updateInstanceConfig(instanceId, { mood: "sleepy" });
        }
      } else {
        s.nextActionInSec = 2.0;
      }
      setCurrentAnimUi(anim);
    },
    [instanceId, showBubble]
  );

  useEffect(() => {
    let active = true;
    const unlisteners: Array<() => void> = [];

    (async () => {
      const [cfg, monitors, snap, ledges] = await Promise.all([
        tauriBridge.getAppState(),
        tauriBridge.getMonitors(),
        tauriBridge.getWindowSnapshot(instanceId),
        tauriBridge.getWindowLedges(),
      ]);
      if (!active) return;
      monitorsRef.current = monitors;
      ledgesRef.current = ledges;
      setAppState(cfg);
      appStateRef.current = cfg;

      const myInst = cfg.instances.find((i) => i.id === instanceId) ?? cfg.instances[0] ?? DEFAULT_INSTANCE;
      instRef.current = myInst;

      const s = simRef.current;
      s.winX = snap.x;
      s.winY = snap.y;
      s.winW = snap.width;
      s.winH = snap.height;
      s.scaleFactor = snap.scale_factor;

      syncHitRegions(cfg, myInst);

      unlisteners.push(
        await tauriBridge.onStateChanged((nextCfg) => {
          const prevVisible = appStateRef.current.visible;
          const nextInst =
            nextCfg.instances.find((i) => i.id === instanceId) ??
            nextCfg.instances[0] ??
            DEFAULT_INSTANCE;

          setAppState(nextCfg);
          appStateRef.current = nextCfg;
          instRef.current = nextInst;
          syncHitRegions(nextCfg, nextInst);

          if (!prevVisible && nextCfg.visible && wakeLoopRef.current) {
            wakeLoopRef.current();
          }
        })
      );

      unlisteners.push(
        await tauriBridge.onPositionReset(([rx, ry]) => {
          simRef.current.winX = rx;
          simRef.current.winY = ry;
          simRef.current.vx = 0;
          simRef.current.vy = 0;
          simRef.current.perchedLedge = null;
          simRef.current.grounded = true;
          simRef.current.animState = "idle";
        })
      );

      unlisteners.push(
        await tauriBridge.onTriggerAction((action) => {
          triggerAnimation(action);
        })
      );

      unlisteners.push(
        await tauriBridge.onLeveledUp(([leveledId, newLevel]) => {
          if (leveledId === instanceId) {
            const p = resolvePersonality(instRef.current.personality_id, appStateRef.current.custom_personalities);
            showBubble(pickDialogueLine("excited", p, "levelUp", String(newLevel)), 5500);
            triggerAnimation("happy", true);
          }
        })
      );

      unlisteners.push(
        await tauriBridge.onPeersUpdated((peers) => {
          peersRef.current = peers;
        })
      );

      unlisteners.push(
        await tauriBridge.onCursorProximity((payload) => {
          const sim = simRef.current;
          sim.hovered = payload.hovering_character;
          const charCenterX = CANVAS_W / 2;
          const charCenterY = CANVAS_H - 110;
          sim.targetLookX = clamp((payload.local_x - charCenterX) / 140, -1, 1);
          sim.targetLookY = clamp((payload.local_y - charCenterY) / 140, -1, 1);
        })
      );
    })();

    const refreshEnvInterval = window.setInterval(async () => {
      if (!appStateRef.current.visible && appStateRef.current.pause_when_hidden) return;
      try {
        const [mons, ledges] = await Promise.all([
          tauriBridge.getMonitors(),
          appStateRef.current.window_perching_enabled ? tauriBridge.getWindowLedges() : Promise.resolve([]),
        ]);
        monitorsRef.current = mons;
        ledgesRef.current = ledges;
      } catch {
        // Ignore transient Win32 display query errors
      }
    }, 900);

    const peerReportInterval = window.setInterval(() => {
      if (!appStateRef.current.visible || appStateRef.current.instances.length < 2) return;
      const s = simRef.current;
      const inst = instRef.current;
      void tauriBridge.reportPeerState({
        id: instanceId,
        name: inst.custom_name,
        x: Math.round(s.winX + s.winW / 2),
        y: Math.round(s.winY + s.winH),
        facing: s.facing,
        mood: inst.mood,
        state: s.animState,
      });
    }, 280);

    return () => {
      active = false;
      window.clearInterval(refreshEnvInterval);
      window.clearInterval(peerReportInterval);
      if (bubbleTimerRef.current) window.clearTimeout(bubbleTimerRef.current);
      for (const unlisten of unlisteners) unlisten();
    };
  }, [instanceId, showBubble, syncHitRegions, triggerAnimation]);

  // Main physics, window-edge perching, peer greeting, chatter & render loop
  useEffect(() => {
    let rafId = 0;
    let sleeping = false;
    let lastMs = performance.now();
    let moveInFlight = false;
    let persistAccumSec = 0;

    const tick = (nowMs: number) => {
      const cfg = appStateRef.current;
      if (!cfg.visible && cfg.pause_when_hidden) {
        sleeping = true;
        rafId = 0;
        return;
      }
      sleeping = false;
      rafId = requestAnimationFrame(tick);

      if (!cfg.visible) {
        lastMs = nowMs;
        return;
      }

      const inst = instRef.current;
      const dt = Math.min(0.05, Math.max(0.001, (nowMs - lastMs) / 1000));
      lastMs = nowMs;
      const timeSec = nowMs / 1000;
      const s = simRef.current;
      const charDesc = getCharacterById(inst.character_id, cfg.custom_packs);
      const particles = particlesRef.current;
      const personality = resolvePersonality(inst.personality_id, cfg.custom_personalities);

      s.stateTimeSec += dt;
      particles.update(dt);

      s.lookX += (s.targetLookX - s.lookX) * Math.min(1, dt * 8);
      s.lookY += (s.targetLookY - s.lookY) * Math.min(1, dt * 8);
      s.squashX += (1 - s.squashX) * Math.min(1, dt * 11);
      s.squashY += (1 - s.squashY) * Math.min(1, dt * 11);

      const insets = charDesc.renderer.getVisualInsets(CANVAS_W, CANVAS_H, inst.size_scale);
      const mon = findCurrentMonitor(s.winX, s.winY, s.winW, s.winH, monitorsRef.current);
      const sf = Math.max(1, s.scaleFactor);
      const bottomInsetPhys = Math.round(insets.bottom * sf);
      const leftInsetPhys = Math.round(insets.left * sf);
      const rightInsetPhys = Math.round(insets.right * sf);
      const topInsetPhys = Math.round(insets.top * sf);

      const desktopFloorY = mon ? mon.work_area.bottom - s.winH + bottomInsetPhys : s.winY;
      const desktopMinX = mon ? mon.work_area.left - leftInsetPhys : s.winX - 500;
      const desktopMaxX = mon ? mon.work_area.right - s.winW + rightInsetPhys : s.winX + 500;
      const minY = mon ? mon.work_area.top - topInsetPhys : s.winY - 500;

      // Validate if perched application window ledge still exists under Mika
      if (s.perchedLedge && cfg.window_perching_enabled) {
        const curCenterX = s.winX + s.winW / 2;
        const matched = ledgesRef.current.find(
          (l) =>
            Math.abs(l.top - s.perchedLedge!.top) <= 40 &&
            curCenterX >= l.left + 20 * sf &&
            curCenterX <= l.right - 20 * sf
        );
        if (matched) {
          s.perchedLedge = matched;
        } else {
          s.perchedLedge = null;
          s.grounded = false;
        }
      } else if (!cfg.window_perching_enabled && s.perchedLedge) {
        s.perchedLedge = null;
        s.grounded = false;
      }

      const activeFloorY = s.perchedLedge
        ? s.perchedLedge.top - s.winH + bottomInsetPhys
        : desktopFloorY;
      const activeMinX = s.perchedLedge
        ? Math.max(desktopMinX, s.perchedLedge.left - leftInsetPhys + Math.round(16 * sf))
        : desktopMinX;
      const activeMaxX = s.perchedLedge
        ? Math.min(desktopMaxX, s.perchedLedge.right - s.winW + rightInsetPhys - Math.round(16 * sf))
        : desktopMaxX;

      s.altitudePx = Math.max(0, (desktopFloorY - s.winY) / sf);

      // Ambient per-state particles
      s.particleTimerSec += dt;
      const footY = CANVAS_H - 14;
      const accentColor = inst.palette.accent || charDesc.accentColor;
      if (cfg.particles_enabled) {
        if (s.animState === "sleep" && s.particleTimerSec >= 0.85) {
          s.particleTimerSec = 0;
          particles.spawnBurst("zzz", CANVAS_W / 2 + 22, footY - 110, 1, "#B8E8FF", 10);
        } else if (s.animState === "dance" && s.particleTimerSec >= 0.55) {
          s.particleTimerSec = 0;
          particles.spawnBurst("note", CANVAS_W / 2, footY - 150, 1, accentColor, 28);
        } else if (s.animState === "run" && s.grounded && s.particleTimerSec >= 0.22) {
          s.particleTimerSec = 0;
          particles.spawnBurst("dust", CANVAS_W / 2, footY, 1, "rgba(220,235,255,0.45)", 22);
        }
      }

      // Autonomous calm chatter respects user-configured frequency
      const chatterRange = getChatterIntervalRangeSec(inst.chatter_frequency);
      if (chatterRange && !s.dragging && cfg.visible) {
        s.chatterInSec -= dt;
        if (s.chatterInSec <= 0) {
          s.chatterInSec =
            chatterRange[0] + Math.random() * (chatterRange[1] - chatterRange[0]);
          showBubble(pickDialogueLine(inst.mood, personality, "autonomous"), 4400);
        }
      }

      // Multi-companion peer proximity check (Feature #2)
      if (cfg.instances.length >= 2 && s.grounded && !s.dragging && nowMs - s.lastPeerGreetMs > 18000) {
        const myCx = s.winX + s.winW / 2;
        const myFootY = s.winY + s.winH;
        const nearbyPeer = peersRef.current.find(
          (p) =>
            p.id !== instanceId &&
            Math.abs(p.x - myCx) < 165 * sf &&
            Math.abs(p.y - myFootY) < 60 * sf
        );
        if (nearbyPeer) {
          s.lastPeerGreetMs = nowMs;
          s.facing = nearbyPeer.x >= myCx ? "right" : "left";
          s.animState = "interact";
          s.stateTimeSec = 0;
          s.nextActionInSec = 2.0;
          showBubble(pickDialogueLine(inst.mood, personality, "peerGreet", nearbyPeer.name), 4000);
          void tauriBridge.awardCompanionXp(instanceId, 6);
        }
      }

      if (!s.dragging) {
        const airborne =
          !s.grounded || s.winY < activeFloorY - 1 || Math.abs(s.vy) > 5 || Math.abs(s.vx) > 5;

        if (airborne) {
          s.grounded = false;
          const prevFootY = s.winY + s.winH - bottomInsetPhys;

          const step = stepAirbornePhysics(
            s.winX,
            s.winY,
            s.vx,
            s.vy,
            dt,
            sf,
            { minX: desktopMinX, maxX: desktopMaxX, minY, floorY: desktopFloorY },
            inst.bounce_enabled
          );

          // Check application window-edge landing while falling downward (Feature #3)
          let landedOnWindowLedge: RectDto | null = null;
          if (cfg.window_perching_enabled && s.vy >= 0) {
            const nextFootY = step.y + s.winH - bottomInsetPhys;
            const cx = step.x + s.winW / 2;
            for (const ledge of ledgesRef.current) {
              if (
                cx >= ledge.left + 26 * sf &&
                cx <= ledge.right - 26 * sf &&
                prevFootY <= ledge.top + 16 * sf &&
                nextFootY >= ledge.top - 4 * sf
              ) {
                landedOnWindowLedge = ledge;
                break;
              }
            }
          }

          if (landedOnWindowLedge) {
            s.perchedLedge = landedOnWindowLedge;
            s.winX = step.x;
            s.winY = landedOnWindowLedge.top - s.winH + bottomInsetPhys;
            s.vx = 0;
            s.vy = 0;
            s.grounded = true;
            s.squashX = 1.22;
            s.squashY = 0.8;
            s.animState = "sit";
            s.stateTimeSec = 0;
            s.nextActionInSec = 5.5;
            if (cfg.particles_enabled) {
              particles.spawnBurst("dust", CANVAS_W / 2, footY, 4, "rgba(255,235,205,0.65)", 40);
            }
            showBubble(pickDialogueLine(inst.mood, personality, "perch"), 3500);
            void tauriBridge.movePetWindow(instanceId, s.winX, s.winY, true);
            void tauriBridge.awardCompanionXp(instanceId, 8);
          } else {
            s.winX = step.x;
            s.winY = step.y;
            s.vx = step.vx;
            s.vy = step.vy;

            if (step.bouncedWall) {
              s.facing = s.vx >= 0 ? "right" : "left";
              s.squashX = 0.82;
              s.squashY = 1.18;
              s.animState = "surprised";
              s.stateTimeSec = 0;
              if (cfg.particles_enabled) {
                particles.spawnBurst("spark", CANVAS_W / 2, footY - 80, 4, accentColor, 55);
              }
            }

            if (step.bouncedCeiling) {
              s.squashX = 1.18;
              s.squashY = 0.82;
            }

            if (step.bouncedFloor) {
              s.squashX = 1.24;
              s.squashY = 0.78;
              s.animState = "jump";
              s.stateTimeSec = 0;
              if (cfg.particles_enabled) {
                particles.spawnBurst("dust", CANVAS_W / 2, footY, 5, "rgba(220,235,255,0.6)", 50);
              }
            } else if (step.landed) {
              s.grounded = true;
              s.squashX = 1.22;
              s.squashY = 0.8;
              s.animState = "land";
              s.stateTimeSec = 0;
              s.nextActionInSec = 0.25;
              if (cfg.particles_enabled) {
                particles.spawnBurst("dust", CANVAS_W / 2, footY, 4, "rgba(220,235,255,0.55)", 40);
              }
              void tauriBridge.movePetWindow(instanceId, s.winX, s.winY, true);
            } else {
              if (s.vy < -35 * sf) {
                if (s.animState !== "surprised") s.animState = "jump";
              } else if (s.animState !== "surprised" || s.stateTimeSec > 0.5) {
                s.animState = "fall";
              }
              if (!moveInFlight) {
                moveInFlight = true;
                tauriBridge
                  .movePetWindow(instanceId, s.winX, s.winY, false)
                  .then(([cx, cy]) => {
                    if (!s.dragging) {
                      s.winX = cx;
                      s.winY = cy;
                    }
                  })
                  .finally(() => {
                    moveInFlight = false;
                  });
              }
            }
          }
        } else {
          s.grounded = true;
          if (Math.abs(s.winY - activeFloorY) > 2) {
            s.winY = activeFloorY;
          }

          if (s.animState === "land") {
            if (s.stateTimeSec >= 0.24) {
              s.animState = "idle";
              s.stateTimeSec = 0;
              s.nextActionInSec = 1.4 + Math.random() * 2.0;
            }
          } else if (s.animState === "interact" || s.animState === "happy") {
            if (s.stateTimeSec >= 1.75) {
              s.animState = "idle";
              s.stateTimeSec = 0;
              s.nextActionInSec = 1.8 + Math.random() * 2.5;
            }
          } else if (inst.wandering_paused || menuOpenRef.current) {
            if (s.animState === "walk" || s.animState === "run") {
              s.animState = "idle";
              s.stateTimeSec = 0;
            }
          } else {
            const disabled = new Set(inst.disabled_behaviours);
            s.nextActionInSec -= dt;

            if (s.animState === "walk" || s.animState === "run") {
              const baseSpeed = s.animState === "run" ? BASE_RUN_SPEED_PX_SEC : BASE_WALK_SPEED_PX_SEC;
              const stepPx = baseSpeed * inst.speed_scale * sf * dt;
              s.winX += (s.facing === "right" ? 1 : -1) * stepPx;

              if (s.winX <= activeMinX) {
                s.winX = activeMinX;
                s.facing = "right";
              } else if (s.winX >= activeMaxX) {
                s.winX = activeMaxX;
                s.facing = "left";
              }

              persistAccumSec += dt;
              if (!moveInFlight) {
                const shouldPersist = persistAccumSec >= 1.5;
                if (shouldPersist) persistAccumSec = 0;
                moveInFlight = true;
                tauriBridge
                  .movePetWindow(instanceId, s.winX, s.winY, shouldPersist)
                  .then(([cx, cy]) => {
                    if (!s.dragging) {
                      s.winX = cx;
                      s.winY = cy;
                    }
                  })
                  .finally(() => {
                    moveInFlight = false;
                  });
              }

              if (s.nextActionInSec <= 0) {
                const pauseRoll = Math.random();
                if (pauseRoll < 0.35 && !disabled.has("sit")) {
                  s.animState = "sit";
                  s.nextActionInSec = 3.5 + Math.random() * 4.5;
                } else if (pauseRoll < 0.45 && !disabled.has("dance")) {
                  s.animState = "dance";
                  s.nextActionInSec = 2.6 + Math.random() * 1.4;
                } else {
                  s.animState = "idle";
                  s.nextActionInSec = 1.6 + Math.random() * 2.6;
                }
                s.stateTimeSec = 0;
                void tauriBridge.movePetWindow(instanceId, s.winX, s.winY, true);
              }
            } else if (s.nextActionInSec <= 0) {
              const energyRatio = personality.traits.energy / 100;
              const playRatio = personality.traits.playfulness / 100;
              const roll = Math.random();
              if (roll < 0.44) {
                s.animState = "walk";
                s.facing = Math.random() < 0.5 ? "left" : "right";
                s.nextActionInSec = 2.6 + Math.random() * 3.5;
              } else if (roll < 0.44 + 0.14 * energyRatio && !disabled.has("run")) {
                s.animState = "run";
                s.facing = Math.random() < 0.5 ? "left" : "right";
                s.nextActionInSec = 1.4 + Math.random() * 1.5;
              } else if (roll < 0.72 && !disabled.has("sit")) {
                s.animState = "sit";
                s.nextActionInSec = 4.0 + Math.random() * 4.0;
              } else if (roll < 0.8 && !disabled.has("sleep")) {
                s.animState = "sleep";
                s.nextActionInSec = 5.5 + Math.random() * 5.0;
              } else if (roll < 0.8 + 0.1 * playRatio && !disabled.has("jump")) {
                s.grounded = false;
                s.perchedLedge = null;
                s.vy = -510 * sf;
                s.vx = (s.facing === "right" ? 1 : -1) * 85 * sf;
                s.squashX = 0.86;
                s.squashY = 1.16;
                s.animState = "jump";
                s.nextActionInSec = 2.0;
              } else if (roll < 0.94 && !disabled.has("dance")) {
                s.animState = "dance";
                s.nextActionInSec = 2.8 + Math.random() * 1.4;
              } else {
                s.animState = "idle";
                s.nextActionInSec = 1.8 + Math.random() * 2.4;
              }
              s.stateTimeSec = 0;
            }
          }
        }
      }

      const canvas = canvasRef.current;
      if (canvas) {
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const targetW = Math.round(CANVAS_W * dpr);
        const targetH = Math.round(CANVAS_H * dpr);
        if (canvas.width !== targetW || canvas.height !== targetH) {
          canvas.width = targetW;
          canvas.height = targetH;
        }
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.clearRect(0, 0, CANVAS_W, CANVAS_H);
          charDesc.renderer.render({
            ctx,
            canvasWidth: CANVAS_W,
            canvasHeight: CANVAS_H,
            timeSec,
            state: s.animState,
            stateTimeSec: s.stateTimeSec,
            facing: s.facing,
            scale: 1.25, // Size L
            lookX: s.lookX,
            lookY: s.lookY,
            velocityX: s.vx,
            velocityY: s.vy,
            squashX: s.squashX,
            squashY: s.squashY,
            grounded: s.grounded,
            hovered: s.hovered,
            altitudePx: s.altitudePx,
            palette: inst.palette,
            accessory: inst.accessory,
            shadowsEnabled: cfg.shadows_enabled,
            mood: inst.mood,
            prop: inst.active_prop as PropId,
          });
          if (cfg.particles_enabled) {
            particles.render(ctx);
          }
        }
      }
    };

    wakeLoopRef.current = () => {
      if (sleeping) {
        sleeping = false;
        lastMs = performance.now();
        rafId = requestAnimationFrame(tick);
      }
    };

    rafId = requestAnimationFrame(tick);
    return () => {
      wakeLoopRef.current = null;
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [instanceId, showBubble]);

  const handleUpdateInstance = useCallback(
    async (patch: InstanceConfigPatch) => {
      const next = await tauriBridge.updateInstanceConfig(instanceId, patch);
      setAppState(next);
      appStateRef.current = next;
    },
    [instanceId]
  );

  const handleUpdateGlobal = useCallback(async (patch: GlobalSettingsPatch) => {
    const next = await tauriBridge.updateGlobalSettings(patch);
    setAppState(next);
    appStateRef.current = next;
  }, []);

  const handlePointerDown = useCallback(
    async (e: React.PointerEvent<HTMLCanvasElement>) => {
      if (e.button !== 0) return;
      setMenuOpen(false);
      e.currentTarget.setPointerCapture(e.pointerId);

      const s = simRef.current;
      s.dragging = true;
      s.dragMoved = false;
      s.perchedLedge = null;
      s.vx = 0;
      s.vy = 0;
      s.dragSpeed = 0;

      await tauriBridge.setDragLock(instanceId, true);
      const [cursor, snap] = await Promise.all([
        tauriBridge.getCursorPos(),
        tauriBridge.getWindowSnapshot(instanceId),
      ]);
      const cx = cursor ? cursor[0] : s.winX;
      const cy = cursor ? cursor[1] : s.winY;

      s.winX = snap.x;
      s.winY = snap.y;
      s.winW = snap.width;
      s.winH = snap.height;
      s.scaleFactor = snap.scale_factor;
      s.dragStartCursorX = cx;
      s.dragStartCursorY = cy;
      s.dragStartWinX = snap.x;
      s.dragStartWinY = snap.y;
      s.lastDragWinX = snap.x;
      s.lastDragTimeMs = performance.now();
      velocityTrackerRef.current.reset(snap.x, snap.y, s.lastDragTimeMs);
    },
    [instanceId]
  );

  const handlePointerMove = useCallback(
    async (e: React.PointerEvent<HTMLCanvasElement>) => {
      const s = simRef.current;
      if (!s.dragging) return;
      e.preventDefault();

      const cursor = await tauriBridge.getCursorPos();
      if (!cursor || !s.dragging) return;

      const dx = cursor[0] - s.dragStartCursorX;
      const dy = cursor[1] - s.dragStartCursorY;
      if (Math.hypot(dx, dy) > 5) {
        s.dragMoved = true;
      }

      const nextX = s.dragStartWinX + dx;
      const nextY = s.dragStartWinY + dy;

      const now = performance.now();
      velocityTrackerRef.current.push(nextX, nextY, now);
      const dtSec = Math.max(0.008, (now - s.lastDragTimeMs) / 1000);
      const instVx = (nextX - s.lastDragWinX) / dtSec;
      s.lastDragWinX = nextX;
      s.lastDragTimeMs = now;
      s.vx = instVx;
      s.dragSpeed = Math.abs(instVx);

      if (s.dragMoved) {
        s.grounded = false;
        if (Math.abs(instVx) > 85) {
          s.facing = instVx > 0 ? "right" : "left";
        }
        if (s.dragSpeed > 440) {
          if (s.animState !== "surprised") {
            const p = resolvePersonality(instRef.current.personality_id, appStateRef.current.custom_personalities);
            showBubble(pickDialogueLine("surprised", p, "fastDrag"), 3000);
          }
          s.animState = "surprised";
        } else if (s.animState !== "surprised") {
          s.animState = "fall";
        }
      }

      const [clampedX, clampedY] = await tauriBridge.movePetWindow(instanceId, nextX, nextY, false);
      s.winX = clampedX;
      s.winY = clampedY;
    },
    [instanceId, showBubble]
  );

  const handlePointerUp = useCallback(
    async (e: React.PointerEvent<HTMLCanvasElement>) => {
      const s = simRef.current;
      if (!s.dragging) return;
      s.dragging = false;
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
      await tauriBridge.setDragLock(instanceId, false);

      if (!s.dragMoved) {
        triggerAnimation("interact");
      } else {
        const vel = velocityTrackerRef.current.computeVelocity(s.scaleFactor);
        const speed = Math.hypot(vel.vx, vel.vy);
        if (speed > 210 * Math.max(1, s.scaleFactor)) {
          s.vx = vel.vx;
          s.vy = vel.vy;
          s.grounded = false;
          s.animState = speed > 620 ? "surprised" : vel.vy < -120 ? "jump" : "fall";
          s.stateTimeSec = 0;
          s.squashX = 0.88;
          s.squashY = 1.14;
        } else {
          s.vx = vel.vx * 0.25;
          s.vy = Math.max(0, vel.vy * 0.25);
          await tauriBridge.movePetWindow(instanceId, s.winX, s.winY, true);
        }
      }
    },
    [instanceId, triggerAnimation]
  );

  useEffect(() => {
    const remTimer = window.setInterval(async () => {
      try {
        const due = await tauriBridge.pollDueReminders();
        if (due.length > 0) {
          triggerAnimation("happy", true);
          showBubble(`Reminder: ${due[0].text}`, 7000);
        }
      } catch {
        // Ignore transient reminder poll errors
      }
    }, 25000);

    const mlTimer = window.setInterval(async () => {
      try {
        const habit = await tauriBridge.checkMlSuggestion();
        if (!habit) {
          setSuggestedHabit(null);
          return;
        }
        if (habit.auto_run) {
          const resp = await tauriBridge.respondMlSuggestion(instanceId, habit.id, true);
          if (resp) {
            showBubble(`Auto-ran habit: ${resp.reply}`, 5500);
          }
          setSuggestedHabit(null);
        } else {
          setSuggestedHabit(habit);
          if (instRef.current.chatter_frequency !== "quiet" && !menuOpenRef.current) {
            showBubble(
              `Habit tip (${Math.round(habit.confidence * 100)}%): ${habit.label} — right-click to Run!`,
              5500
            );
          }
        }
      } catch {
        // Ignore transient ML polling errors
      }
    }, 60000);

    return () => {
      window.clearInterval(remTimer);
      window.clearInterval(mlTimer);
    };
  }, [instanceId, showBubble, triggerAnimation]);

  const handleAskQuickPrompt = useCallback(
    async (prompt: string) => {
      try {
        const resp = await tauriBridge.askCompanionAi(instanceId, prompt);
        const brief = resp.reply.length > 155 ? `${resp.reply.slice(0, 152)}...` : resp.reply;
        showBubble(brief, 6500);
        if (resp.trigger_anim) {
          triggerAnimation(resp.trigger_anim as AnimationState, true);
        }
      } catch (err) {
        showBubble(`Couldn't complete: ${String(err)}`, 4500);
      }
    },
    [instanceId, showBubble, triggerAnimation]
  );

  const handleRespondHabit = useCallback(
    async (habitId: string, accept: boolean) => {
      const resp = await tauriBridge.respondMlSuggestion(instanceId, habitId, accept);
      setSuggestedHabit(null);
      if (resp) {
        const brief = resp.reply.length > 155 ? `${resp.reply.slice(0, 152)}...` : resp.reply;
        showBubble(brief, 6000);
      }
    },
    [instanceId, showBubble]
  );

  const handlePrepareWhatsapp = useCallback(
    async (contactName: string, message: string) => {
      const status = await tauriBridge.prepareWhatsappDraft(instanceId, contactName, message);
      showBubble(status, 6500);
      triggerAnimation("interact", true);
    },
    [instanceId, showBubble, triggerAnimation]
  );

  return (
    <div className="pet-stage">
      <SpeechBubble
        text={menuOpen ? null : bubbleText}
        mood={instanceConfig.mood}
        offsetX={bubbleOffsetX}
        onDismiss={() => setBubbleText(null)}
        onBoundsChange={handleBubbleBoundsChange}
      />

      <canvas
        ref={canvasRef}
        className={`pet-canvas ${simRef.current.hovered ? "is-interactive" : ""}`}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onDoubleClick={() => triggerAnimation("dance")}
        onContextMenu={(e) => {
          e.preventDefault();
          setBubbleText(null);
          setCurrentAnimUi(simRef.current.animState);
          setMenuOffsetX(computePopupOffsetX(124));
          setMenuOpen((prev) => !prev);
        }}
      />

      <QuickContextMenu
        open={menuOpen}
        appState={appState}
        instance={instanceConfig}
        currentAnim={currentAnimUi}
        offsetX={menuOffsetX}
        suggestedHabit={suggestedHabit}
        onClose={() => setMenuOpen(false)}
        onTriggerAnim={triggerAnimation}
        onAskQuickPrompt={handleAskQuickPrompt}
        onRespondHabit={handleRespondHabit}
        onUpdateInstance={handleUpdateInstance}
        onUpdateGlobal={handleUpdateGlobal}
        onOpenStudio={() => void tauriBridge.openControlStudio()}
        onPrepareWhatsapp={handlePrepareWhatsapp}
        onResetPosition={async () => {
          const [rx, ry] = await tauriBridge.resetPetPosition(instanceId);
          simRef.current.winX = rx;
          simRef.current.winY = ry;
          simRef.current.perchedLedge = null;
          simRef.current.vx = 0;
          simRef.current.vy = 0;
          simRef.current.grounded = true;
        }}
        onHideToTray={() => void tauriBridge.hideToTray()}
        onQuit={() => void tauriBridge.quitApp()}
        onBoundsChange={handleMenuBoundsChange}
      />
    </div>
  );
}

export default App;
