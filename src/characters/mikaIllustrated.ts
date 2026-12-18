import idleSrc from "../assets/mika/idle.png";
import walk0Src from "../assets/mika/walk_0.png";
import walk1Src from "../assets/mika/walk_1.png";
import walk2Src from "../assets/mika/walk_2.png";
import walk3Src from "../assets/mika/walk_3.png";
import run00Src from "../assets/mika/run_00.png";
import run01Src from "../assets/mika/run_01.png";
import run02Src from "../assets/mika/run_02.png";
import run03Src from "../assets/mika/run_03.png";
import run04Src from "../assets/mika/run_04.png";
import run05Src from "../assets/mika/run_05.png";
import run06Src from "../assets/mika/run_06.png";
import run07Src from "../assets/mika/run_07.png";
import run08Src from "../assets/mika/run_08.png";
import run09Src from "../assets/mika/run_09.png";
import run10Src from "../assets/mika/run_10.png";
import run11Src from "../assets/mika/run_11.png";
import run12Src from "../assets/mika/run_12.png";
import run13Src from "../assets/mika/run_13.png";
import run14Src from "../assets/mika/run_14.png";
import run15Src from "../assets/mika/run_15.png";
import sitSrc from "../assets/mika/sit.png";
import sleepSrc from "../assets/mika/sleep.png";
import happySrc from "../assets/mika/happy.png";
import sadSrc from "../assets/mika/sad.png";
import surprisedSrc from "../assets/mika/surprised.png";
import waveSrc from "../assets/mika/wave.png";
import dance0Src from "../assets/mika/dance_0.png";
import dance1Src from "../assets/mika/dance_1.png";
import dance2Src from "../assets/mika/dance_2.png";
import dance3Src from "../assets/mika/dance_3.png";
import jumpSrc from "../assets/mika/jump.png";
import landSrc from "../assets/mika/land.png";
import coffeeSrc from "../assets/mika/coffee.png";
import laptopSrc from "../assets/mika/laptop.png";
import bookSrc from "../assets/mika/book.png";
import cameraSrc from "../assets/mika/camera.png";

import { clamp, drawGroundShadow } from "./rigHelpers";
import type { HitRegion, VisualInsets } from "../types/companion";
import type { CharacterRenderContext, CharacterRenderer } from "./types";

const SPRITE_SOURCES = {
  idle: idleSrc,
  walk0: walk0Src,
  walk1: walk1Src,
  walk2: walk2Src,
  walk3: walk3Src,
  run00: run00Src,
  run01: run01Src,
  run02: run02Src,
  run03: run03Src,
  run04: run04Src,
  run05: run05Src,
  run06: run06Src,
  run07: run07Src,
  run08: run08Src,
  run09: run09Src,
  run10: run10Src,
  run11: run11Src,
  run12: run12Src,
  run13: run13Src,
  run14: run14Src,
  run15: run15Src,
  sit: sitSrc,
  sleep: sleepSrc,
  happy: happySrc,
  sad: sadSrc,
  surprised: surprisedSrc,
  wave: waveSrc,
  dance0: dance0Src,
  dance1: dance1Src,
  dance2: dance2Src,
  dance3: dance3Src,
  jump: jumpSrc,
  land: landSrc,
  coffee: coffeeSrc,
  laptop: laptopSrc,
  book: bookSrc,
  camera: cameraSrc,
} as const;

type SpriteKey = keyof typeof SPRITE_SOURCES;

const WALK_CYCLE: readonly SpriteKey[] = ["walk0", "walk1", "walk2", "walk3"];
const RUN_CYCLE: readonly SpriteKey[] = [
  "run00",
  "run01",
  "run02",
  "run03",
  "run04",
  "run05",
  "run06",
  "run07",
  "run08",
  "run09",
  "run10",
  "run11",
  "run12",
  "run13",
  "run14",
  "run15",
];
const DANCE_CYCLE: readonly SpriteKey[] = ["dance0", "dance1", "dance2", "dance3"];

const imageCache = new Map<string, HTMLImageElement>();

function preloadSprite(src: string): HTMLImageElement {
  let img = imageCache.get(src);
  if (!img) {
    img = new Image();
    img.src = src;
    imageCache.set(src, img);
  }
  return img;
}

for (const src of Object.values(SPRITE_SOURCES)) {
  preloadSprite(src);
}

function getReadySprite(key: SpriteKey): HTMLImageElement | null {
  const img = preloadSprite(SPRITE_SOURCES[key]);
  return img.complete && img.naturalWidth > 0 ? img : null;
}

interface BlendTracker {
  lastTimeSec: number;
  currKey: SpriteKey;
  prevKey: SpriteKey;
  currLogicalState: string;
  blendAlpha: number;
  blendDuration: number;
  smoothOffsetY: number;
  smoothTilt: number;
}

const trackers = new WeakMap<CanvasRenderingContext2D, BlendTracker>();

function getTracker(ctx: CanvasRenderingContext2D, timeSec: number): BlendTracker {
  let t = trackers.get(ctx);
  if (!t) {
    t = {
      lastTimeSec: timeSec,
      currKey: "idle",
      prevKey: "idle",
      currLogicalState: "idle",
      blendAlpha: 1,
      blendDuration: 0.14,
      smoothOffsetY: 0,
      smoothTilt: 0,
    };
    trackers.set(ctx, t);
  }
  return t;
}

function computeDrawMetrics(canvasWidth: number, canvasHeight: number, scale: number) {
  const bottomPad = Math.max(8, Math.round(canvasHeight * 0.042));
  const clampedScale = clamp(scale || 1.25, 0.65, 1.5);
  const drawSize = Math.min(
    Math.max(72, canvasHeight - bottomPad - 10),
    Math.round(146 * clampedScale),
  );
  return {
    bottomPad,
    drawSize,
    centerX: canvasWidth / 2,
    footY: canvasHeight - bottomPad,
  };
}

function hexHueDegrees(hex: string): number | null {
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null;
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (d < 0.001) return 0;
  let h = 0;
  if (max === r) h = ((g - b) / d) % 6;
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return h * 60;
}

function resolveOptionalFilter(primary?: string | null): string {
  if (!primary) return "none";
  const norm = primary.trim().toLowerCase();
  if (norm === "#ec7f62" || norm === "#f5b864" || norm === "#ff9a5b") {
    return "none";
  }
  const baseHue = hexHueDegrees("#EC7F62") ?? 14;
  const targetHue = hexHueDegrees(primary);
  if (targetHue === null) return "none";
  const delta = Math.round(targetHue - baseHue);
  if (Math.abs(delta) < 6) return "none";
  return `hue-rotate(${delta}deg)`;
}

function drawSparkle(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, color: string) {
  ctx.save();
  ctx.translate(x, y);
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(0, -r);
  ctx.quadraticCurveTo(r * 0.22, -r * 0.22, r, 0);
  ctx.quadraticCurveTo(r * 0.22, r * 0.22, 0, r);
  ctx.quadraticCurveTo(-r * 0.22, r * 0.22, -r, 0);
  ctx.quadraticCurveTo(-r * 0.22, -r * 0.22, 0, -r);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

function drawIllustratedAccessory(
  ctx: CanvasRenderingContext2D,
  accessory: string | undefined,
  drawSize: number,
  timeSec: number,
  headTopY: number,
  accentColor: string,
) {
  if (!accessory || accessory === "none") return;

  const s = drawSize / 182;
  const ink = "#4F342C";

  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  if (accessory === "halo") {
    const bob = Math.sin(timeSec * 3.1) * 2.4 * s;
    ctx.translate(0, headTopY - 12 * s + bob);
    ctx.fillStyle = "rgba(255, 232, 130, 0.25)";
    ctx.beginPath();
    ctx.ellipse(0, 0, 26 * s, 9 * s, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = "#FFD166";
    ctx.lineWidth = 4.2 * s;
    ctx.beginPath();
    ctx.ellipse(0, 0, 21 * s, 6.2 * s, 0, 0, Math.PI * 2);
    ctx.stroke();
  } else if (accessory === "crown") {
    ctx.translate(0, headTopY - 6 * s);
    ctx.fillStyle = "#FFD166";
    ctx.strokeStyle = ink;
    ctx.lineWidth = 2.1 * s;
    ctx.beginPath();
    ctx.moveTo(-16 * s, 4 * s);
    ctx.lineTo(-19 * s, -11 * s);
    ctx.lineTo(-8 * s, -3 * s);
    ctx.lineTo(0, -14 * s);
    ctx.lineTo(8 * s, -3 * s);
    ctx.lineTo(19 * s, -11 * s);
    ctx.lineTo(16 * s, 4 * s);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = "#FF6B8A";
    ctx.beginPath();
    ctx.arc(0, -1 * s, 2.6 * s, 0, Math.PI * 2);
    ctx.fill();
  } else if (accessory === "headphones") {
    ctx.translate(0, headTopY + 34 * s);
    ctx.strokeStyle = "#3B4863";
    ctx.lineWidth = 5 * s;
    ctx.beginPath();
    ctx.arc(0, -6 * s, 40 * s, Math.PI * 1.12, Math.PI * 1.88);
    ctx.stroke();
    ctx.fillStyle = "#2E3A52";
    ctx.strokeStyle = ink;
    ctx.lineWidth = 2 * s;
    for (const side of [-1, 1]) {
      ctx.beginPath();
      ctx.roundRect(side * 37 * s - 5 * s, -4 * s, 10 * s, 18 * s, 4 * s);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = accentColor;
      ctx.fillRect(side * 37 * s - 2 * s, 0, 4 * s, 10 * s);
      ctx.fillStyle = "#2E3A52";
    }
  } else if (accessory === "glasses") {
    ctx.translate(2 * s, headTopY + 39 * s);
    ctx.strokeStyle = ink;
    ctx.lineWidth = 2.2 * s;
    ctx.fillStyle = "rgba(180, 225, 255, 0.24)";
    ctx.beginPath();
    ctx.arc(-11 * s, 0, 9.5 * s, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(13 * s, 0, 9.5 * s, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(-1.5 * s, 0);
    ctx.lineTo(3.5 * s, 0);
    ctx.stroke();
  } else if (accessory === "bowtie") {
    ctx.translate(2 * s, headTopY + 67 * s);
    ctx.fillStyle = "#FF6B6B";
    ctx.strokeStyle = ink;
    ctx.lineWidth = 1.9 * s;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(-10 * s, -5 * s);
    ctx.lineTo(-10 * s, 5 * s);
    ctx.closePath();
    ctx.moveTo(0, 0);
    ctx.lineTo(10 * s, -5 * s);
    ctx.lineTo(10 * s, 5 * s);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = accentColor;
    ctx.beginPath();
    ctx.arc(0, 0, 3 * s, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }

  ctx.restore();
}

/**
 * Seamless high-resolution multi-frame illustrated companion (4-frame Walk, 4-frame Run,
 * 4-frame Dance, expressive poses & cozy props) with zero joint seam artifacts and
 * 60 FPS crossfade state transitions + breathing/stride spring motion.
 */
export const mikaIllustratedRenderer: CharacterRenderer = {
  id: "mika",
  name: "Mika",
  archetype: "Illustrated Companion",
  kind: "spritesheet",

  getHitRegion(canvasWidth: number, canvasHeight: number, scale: number): HitRegion {
    const { bottomPad, drawSize } = computeDrawMetrics(canvasWidth, canvasHeight, scale);
    const w = Math.round(drawSize * 0.76);
    const h = Math.round(drawSize * 0.94);
    return {
      x: canvasWidth / 2 - w / 2,
      y: canvasHeight - bottomPad - h,
      width: w,
      height: h,
    };
  },

  getVisualInsets(canvasWidth: number, canvasHeight: number, scale: number): VisualInsets {
    const { bottomPad, drawSize } = computeDrawMetrics(canvasWidth, canvasHeight, scale);
    const halfW = drawSize * 0.34;
    const bodyH = drawSize * 0.92;
    return {
      left: Math.max(8, Math.round(canvasWidth / 2 - halfW)),
      right: Math.max(8, Math.round(canvasWidth / 2 - halfW)),
      top: Math.max(8, Math.round(canvasHeight - bottomPad - bodyH)),
      bottom: bottomPad,
    };
  },

  render(rc: CharacterRenderContext): void {
    const {
      ctx,
      canvasWidth,
      canvasHeight,
      timeSec,
      state,
      stateTimeSec,
      facing,
      scale,
      lookX,
      velocityY,
      squashX,
      squashY,
      grounded,
      hovered,
      altitudePx,
      palette,
      accessory,
      shadowsEnabled,
      mood,
      prop,
    } = rc;

    const { drawSize, centerX, footY } = computeDrawMetrics(canvasWidth, canvasHeight, scale);
    const accentColor = palette?.accent || "#F5B864";
    const glowColor = palette?.glow || "#FFD166";

    const tracker = getTracker(ctx, timeSec);
    const dt = clamp(timeSec - tracker.lastTimeSec, 0.001, 0.05);
    tracker.lastTimeSec = timeSec;

    if (shadowsEnabled !== false) {
      const wide = state === "sit" || state === "sleep" ? 1.18 : 1.04;
      drawGroundShadow(ctx, centerX, footY, Math.max(1.0, scale), altitudePx, wide, "46, 26, 20");
    }

    const activeProp = prop ?? "none";
    const canShowProp = activeProp !== "none" && grounded && (state === "idle" || state === "sit");
    const logicalState = canShowProp ? `prop:${activeProp}` : state;

    let spriteKey: SpriteKey = "idle";
    let targetOffsetY = 0;
    let targetTilt = 0;
    let breatheX = 1;
    let breatheY = 1;
    let headTopFrac = -0.84;

    if (canShowProp) {
      if (activeProp === "coffee") {
        spriteKey = "coffee";
        breatheY = 1 + Math.sin(timeSec * 2.1) * 0.014;
        targetOffsetY = Math.sin(timeSec * 1.6) * 1.2;
      } else if (activeProp === "laptop") {
        spriteKey = "laptop";
        breatheY = 1 + Math.sin(timeSec * 2.8) * 0.011;
        targetTilt = Math.sin(timeSec * 3.2) * 0.012;
        headTopFrac = -0.78;
      } else if (activeProp === "book") {
        spriteKey = "book";
        breatheY = 1 + Math.sin(timeSec * 2.0) * 0.012;
        targetTilt = Math.sin(timeSec * 1.5) * 0.016;
      } else if (activeProp === "camera") {
        spriteKey = "camera";
        breatheY = 1 + Math.sin(timeSec * 2.4) * 0.012;
        targetTilt = clamp(lookX * 0.03, -0.04, 0.04);
      }
    } else {
      switch (state) {
        case "walk": {
          // Smooth 4-frame alternating walk cycle at ~6.8 FPS + continuous step bounce
          const walkFreq = 6.8;
          const idx = Math.floor(timeSec * walkFreq) % WALK_CYCLE.length;
          spriteKey = WALK_CYCLE[idx];
          const phase = (timeSec * walkFreq * Math.PI) % (Math.PI * 2);
          targetOffsetY = -Math.abs(Math.sin(phase)) * 4.2;
          targetTilt = 0.025 + Math.sin(phase) * 0.022;
          breatheY = 1 + Math.sin(phase * 2) * 0.014;
          break;
        }
        case "run": {
          // 16-frame high-fluidity running cycle at 16 FPS with soft spring vertical arc
          const runFreq = 16.0;
          const idx = Math.floor(timeSec * runFreq) % RUN_CYCLE.length;
          spriteKey = RUN_CYCLE[idx];
          const phase = (timeSec * (runFreq / 4) * Math.PI) % (Math.PI * 2);
          targetOffsetY = -Math.abs(Math.sin(phase)) * 5.2;
          targetTilt = 0.04;
          breatheX = 1.015;
          break;
        }
        case "dance": {
          const danceFreq = 4.6;
          const idx = Math.floor(timeSec * danceFreq) % DANCE_CYCLE.length;
          spriteKey = DANCE_CYCLE[idx];
          const beat = timeSec * danceFreq * Math.PI;
          targetOffsetY = -Math.abs(Math.sin(beat)) * 6.0;
          targetTilt = Math.sin(beat * 0.5) * 0.045;
          break;
        }
        case "jump": {
          spriteKey = "jump";
          breatheX = 0.97;
          breatheY = 1.03;
          break;
        }
        case "fall": {
          spriteKey = velocityY > 280 ? "surprised" : "jump";
          targetTilt = clamp(velocityY / 1100, -0.07, 0.07);
          break;
        }
        case "land": {
          spriteKey = "land";
          breatheX = 1.05;
          breatheY = 0.95;
          headTopFrac = -0.78;
          break;
        }
        case "sit": {
          spriteKey = "sit";
          breatheY = 1 + Math.sin(timeSec * 2.0) * 0.013;
          targetTilt = clamp(lookX * 0.022, -0.03, 0.03);
          headTopFrac = -0.82;
          break;
        }
        case "sleep": {
          spriteKey = "sleep";
          breatheX = 1 + Math.sin(timeSec * 1.5) * 0.016;
          breatheY = 1 - Math.sin(timeSec * 1.5) * 0.018;
          headTopFrac = -0.72;
          break;
        }
        case "happy": {
          spriteKey = "happy";
          targetOffsetY = -Math.abs(Math.sin(timeSec * 6.8)) * 5.0;
          break;
        }
        case "sad": {
          spriteKey = "sad";
          breatheY = 0.99 + Math.sin(timeSec * 1.6) * 0.01;
          headTopFrac = -0.79;
          break;
        }
        case "surprised": {
          spriteKey = "surprised";
          targetOffsetY = -Math.exp(-stateTimeSec * 6.5) * 8;
          break;
        }
        case "interact": {
          spriteKey = "wave";
          targetTilt = Math.sin(stateTimeSec * 9.5) * 0.04;
          break;
        }
        case "idle":
        default: {
          if (mood === "sad") {
            spriteKey = "sad";
            headTopFrac = -0.79;
          } else if (mood === "surprised") {
            spriteKey = "surprised";
          } else {
            spriteKey = "idle";
          }
          breatheY = 1 + Math.sin(timeSec * 2.2) * 0.015;
          breatheX = 1 - Math.sin(timeSec * 2.2) * 0.007;
          targetTilt = clamp(lookX * 0.028, -0.04, 0.04);
          break;
        }
      }
    }

    // Track sprite frame transitions and blend cleanly across macro & walk/run/dance changes
    if (spriteKey !== tracker.currKey) {
      const isSameCycle = logicalState === tracker.currLogicalState;
      tracker.prevKey = tracker.currKey;
      tracker.currKey = spriteKey;
      tracker.currLogicalState = logicalState;
      tracker.blendAlpha = 0;
      tracker.blendDuration = isSameCycle ? 0.055 : 0.14;
    } else if (tracker.blendAlpha < 1) {
      tracker.blendAlpha = Math.min(1, tracker.blendAlpha + dt / tracker.blendDuration);
    }

    const motionLerp = 1 - Math.exp(-16 * dt);
    tracker.smoothOffsetY += (targetOffsetY - tracker.smoothOffsetY) * motionLerp;
    tracker.smoothTilt += (targetTilt - tracker.smoothTilt) * motionLerp;

    const currImg = getReadySprite(tracker.currKey) ?? getReadySprite("idle");
    if (!currImg) return;
    const prevImg = tracker.blendAlpha < 0.99 ? getReadySprite(tracker.prevKey) : null;

    const shoeAlignY = Math.round(drawSize * (10 / 256));

    ctx.save();
    ctx.translate(centerX, footY + shoeAlignY + tracker.smoothOffsetY);

    if (hovered) {
      const grad = ctx.createRadialGradient(0, -drawSize * 0.48, 8, 0, -drawSize * 0.48, drawSize * 0.52);
      grad.addColorStop(0, "rgba(255, 209, 102, 0.24)");
      grad.addColorStop(1, "rgba(255, 209, 102, 0)");
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(0, -drawSize * 0.48, drawSize * 0.52, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.rotate(tracker.smoothTilt);
    ctx.scale(
      (facing === "right" ? 1 : -1) * squashX * breatheX,
      squashY * breatheY,
    );

    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";

    const filter = resolveOptionalFilter(palette?.primary);
    if (filter !== "none") {
      ctx.filter = filter;
    }

    if (prevImg && tracker.blendAlpha < 0.99) {
      const prevAlpha = ctx.globalAlpha;
      // Smooth crossfade so transitions never pop abruptly
      ctx.globalAlpha = prevAlpha * (1 - tracker.blendAlpha * 0.85);
      ctx.drawImage(prevImg, -drawSize / 2, -drawSize, drawSize, drawSize);
      ctx.globalAlpha = prevAlpha * Math.min(1, 0.2 + tracker.blendAlpha * 0.8);
      ctx.drawImage(currImg, -drawSize / 2, -drawSize, drawSize, drawSize);
      ctx.globalAlpha = prevAlpha;
    } else {
      ctx.drawImage(currImg, -drawSize / 2, -drawSize, drawSize, drawSize);
    }
    ctx.filter = "none";

    drawIllustratedAccessory(ctx, accessory, drawSize, timeSec, drawSize * headTopFrac, accentColor);

    if (canShowProp && activeProp === "coffee") {
      // Soft rising warm steam centered right over coffee.png's illustrated mug top
      for (let i = 0; i < 3; i++) {
        const phase = (timeSec * 0.85 + i * 0.33) % 1;
        const sx = -2 + Math.sin(timeSec * 3.2 + i * 1.7) * 3.5;
        const sy = -drawSize * (0.50 + phase * 0.14);
        ctx.fillStyle = `rgba(255, 250, 240, ${(1 - phase) * 0.52})`;
        ctx.beginPath();
        ctx.arc(sx, sy, (2.2 + phase * 2.6) * (drawSize / 182), 0, Math.PI * 2);
        ctx.fill();
      }
    }

    if (state === "happy" || state === "dance") {
      const pulse = 0.75 + Math.sin(timeSec * 8) * 0.25;
      drawSparkle(ctx, drawSize * 0.34, -drawSize * 0.78, 6.5 * pulse, glowColor);
      drawSparkle(ctx, -drawSize * 0.32, -drawSize * 0.68, 4.5 * pulse, accentColor);
    }

    if (state === "sleep" || (state === "idle" && mood === "sleepy")) {
      const zPhase = (timeSec * 0.55) % 1;
      const zx = drawSize * (0.24 + zPhase * 0.12);
      const zy = -drawSize * (0.72 + zPhase * 0.18);
      ctx.save();
      ctx.scale(facing === "right" ? 1 : -1, 1);
      ctx.fillStyle = `rgba(255, 232, 168, ${(1 - zPhase) * 0.85})`;
      ctx.font = `700 ${Math.round(drawSize * 0.085)}px "Segoe UI", sans-serif`;
      ctx.fillText("z", facing === "right" ? zx : -zx, zy);
      ctx.restore();
    }

    ctx.restore();
  },
};
