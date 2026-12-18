import type { HitRegion, VisualInsets } from "../types/companion";
import type { CharacterRenderContext } from "./types";

export interface PoseKinematics {
  dir: 1 | -1;
  bounceY: number;
  dropY: number;
  tiltRad: number;
  headTiltRad: number;
  stride: number;
  backArmAngle: number;
  frontArmAngle: number;
  isWalking: boolean;
  isRunning: boolean;
  isSitting: boolean;
  isSleeping: boolean;
  isJumping: boolean;
  isFalling: boolean;
  isLanding: boolean;
  isHappy: boolean;
  isSad: boolean;
  isSurprised: boolean;
  isInteract: boolean;
  isDancing: boolean;
  isBlinking: boolean;
  adjLookX: number;
  adjLookY: number;
}

export function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

export function drawRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
): void {
  const radius = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.arcTo(x + w, y, x + w, y + h, radius);
  ctx.arcTo(x + w, y + h, x, y + h, radius);
  ctx.arcTo(x, y + h, x, y, radius);
  ctx.arcTo(x, y, x + w, y, radius);
  ctx.closePath();
}

export function standardHitRegion(
  canvasWidth: number,
  canvasHeight: number,
  scale: number
): HitRegion {
  const w = 112 * scale;
  const h = 152 * scale;
  const bottomPad = 14 * scale;
  return {
    x: canvasWidth / 2 - w / 2,
    y: canvasHeight - bottomPad - h,
    width: w,
    height: h,
  };
}

export function standardVisualInsets(
  canvasWidth: number,
  canvasHeight: number,
  scale: number
): VisualInsets {
  const halfW = 50 * scale;
  const bodyH = 146 * scale;
  const bottomPad = 14 * scale;
  return {
    left: Math.max(8, canvasWidth / 2 - halfW),
    right: Math.max(8, canvasWidth / 2 - halfW),
    top: Math.max(8, canvasHeight - bottomPad - bodyH),
    bottom: bottomPad,
  };
}

export function drawGroundShadow(
  ctx: CanvasRenderingContext2D,
  centerX: number,
  footY: number,
  scale: number,
  altitudePx: number,
  wideFactor = 1,
  tintRgb = "6, 14, 24"
): void {
  const shadowFade = clamp(1 - altitudePx / 260, 0.14, 1);
  const shadowScale = clamp(1 - altitudePx / 340, 0.42, 1) * wideFactor;

  ctx.save();
  ctx.translate(centerX, footY + 2 * scale);
  ctx.scale(shadowScale, 1);
  const grad = ctx.createRadialGradient(0, 0, 2 * scale, 0, 0, 36 * scale);
  grad.addColorStop(0, `rgba(${tintRgb}, ${0.36 * shadowFade})`);
  grad.addColorStop(0.65, `rgba(${tintRgb}, ${0.13 * shadowFade})`);
  grad.addColorStop(1, `rgba(${tintRgb}, 0)`);
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.ellipse(0, 0, 36 * scale, 8 * scale, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

export function computePoseKinematics(rc: CharacterRenderContext): PoseKinematics {
  const { timeSec, state, stateTimeSec, facing, lookX, lookY, velocityX, grounded } = rc;
  const dir: 1 | -1 = facing === "right" ? 1 : -1;

  const isWalking = state === "walk";
  const isRunning = state === "run";
  const isSitting = state === "sit";
  const isSleeping = state === "sleep";
  const isJumping = state === "jump";
  const isFalling = state === "fall";
  const isLanding = state === "land";
  const isHappy = state === "happy";
  const isSad = state === "sad";
  const isSurprised = state === "surprised";
  const isInteract = state === "interact";
  const isDancing = state === "dance";

  const moving = isWalking || isRunning;
  const walkFreq = isRunning ? 12.4 : 7.4;
  const stride = moving
    ? Math.sin(timeSec * walkFreq)
    : isDancing
    ? Math.sin(timeSec * 8.4) * 0.45
    : 0;

  let bounceY = 0;
  if (isRunning) {
    bounceY = Math.abs(Math.sin(timeSec * walkFreq)) * 6.8;
  } else if (isWalking) {
    bounceY = Math.abs(Math.sin(timeSec * walkFreq)) * 4.4;
  } else if (isDancing) {
    bounceY = Math.abs(Math.sin(timeSec * 8.4)) * 7.5;
  } else if (isHappy) {
    bounceY = Math.abs(Math.sin(stateTimeSec * 9.2)) * 9.5;
  } else if (isInteract) {
    bounceY = Math.abs(Math.sin(stateTimeSec * 7.5)) * 4.0;
  } else if (isSitting) {
    bounceY = Math.sin(timeSec * 2.0) * 1.1;
  } else if (isSleeping) {
    bounceY = Math.sin(timeSec * 1.4) * 1.2;
  } else if (isSad) {
    bounceY = Math.sin(timeSec * 1.6) * 0.9;
  } else if (state === "idle") {
    bounceY = Math.sin(timeSec * 2.4) * 2.1;
  }

  let dropY = 0;
  if (isSitting) dropY = 22;
  else if (isSleeping) dropY = 25;
  else if (isLanding) dropY = 6 * (1 - clamp(stateTimeSec / 0.24, 0, 1));
  else if (isSad) dropY = 5;

  let tiltRad = 0;
  if (isSurprised || (!grounded && Math.abs(velocityX) > 40)) {
    tiltRad = clamp(velocityX * 0.00048, -0.26, 0.26) + (isSurprised ? Math.sin(timeSec * 18) * 0.035 : 0);
  } else if (isRunning) {
    tiltRad = dir * 0.12;
  } else if (isWalking) {
    tiltRad = dir * 0.055;
  } else if (isDancing) {
    tiltRad = Math.sin(timeSec * 4.2) * 0.12;
  } else if (isSitting) {
    tiltRad = -dir * 0.04;
  } else if (isSleeping) {
    tiltRad = dir * 0.08;
  } else if (isSad) {
    tiltRad = dir * 0.09;
  }

  let headTiltRad = lookY * 0.06;
  if (isInteract) headTiltRad = Math.sin(stateTimeSec * 8) * 0.1;
  else if (isHappy) headTiltRad = Math.sin(stateTimeSec * 9.2) * 0.11;
  else if (isDancing) headTiltRad = Math.sin(timeSec * 4.2 + 0.6) * 0.16;
  else if (isSleeping) headTiltRad = 0.24;
  else if (isSad) headTiltRad = 0.18;
  else if (isSurprised) headTiltRad = -0.09;

  let backArmAngle = -0.18 + Math.sin(timeSec * 2.4) * 0.06;
  let frontArmAngle = 0.18 - Math.sin(timeSec * 2.4) * 0.06;

  if (moving) {
    backArmAngle = stride * (isRunning ? 0.72 : 0.48);
    frontArmAngle = -stride * (isRunning ? 0.72 : 0.5);
  } else if (isInteract) {
    backArmAngle = -0.24;
    frontArmAngle = -2.18 + Math.sin(stateTimeSec * 13) * 0.44;
  } else if (isHappy) {
    const cheer = Math.sin(stateTimeSec * 11) * 0.22;
    backArmAngle = -2.35 - cheer;
    frontArmAngle = -2.35 + cheer;
  } else if (isDancing) {
    const beat = Math.sin(timeSec * 8.4);
    backArmAngle = -1.1 + beat * 0.85;
    frontArmAngle = -1.1 - beat * 0.85;
  } else if (isJumping) {
    backArmAngle = -1.95;
    frontArmAngle = -1.75;
  } else if (isFalling || isSurprised) {
    const flail = Math.sin(timeSec * 17) * 0.25;
    backArmAngle = -2.3 + flail;
    frontArmAngle = -2.3 - flail;
  } else if (isSitting) {
    backArmAngle = -0.22 + Math.sin(timeSec * 2.0) * 0.03;
    frontArmAngle = -0.34 + Math.sin(timeSec * 2.0) * 0.04;
  } else if (isSleeping) {
    backArmAngle = -0.45;
    frontArmAngle = -0.5;
  } else if (isSad) {
    backArmAngle = 0.35;
    frontArmAngle = 0.38;
  }

  const blinkCycle = timeSec % 4.3;
  const isBlinking = blinkCycle > 4.14;

  return {
    dir,
    bounceY,
    dropY,
    tiltRad,
    headTiltRad,
    stride,
    backArmAngle,
    frontArmAngle,
    isWalking,
    isRunning,
    isSitting,
    isSleeping,
    isJumping,
    isFalling,
    isLanding,
    isHappy,
    isSad,
    isSurprised,
    isInteract,
    isDancing,
    isBlinking,
    adjLookX: clamp(lookX * dir, -1, 1),
    adjLookY: clamp(lookY, -1, 1),
  };
}

export function drawSeatedLeg(
  ctx: CanvasRenderingContext2D,
  hipX: number,
  hipY: number,
  shinColor: string,
  jointColor: string,
  soleAccent: string,
  footTapRad: number
): void {
  ctx.save();
  ctx.translate(hipX, hipY);
  drawRoundedRect(ctx, -4, -5, 19, 10, 5);
  ctx.fillStyle = jointColor;
  ctx.fill();

  ctx.save();
  ctx.translate(16, 1);
  ctx.rotate(footTapRad);
  drawRoundedRect(ctx, -5, -6, 14, 12, 5.5);
  ctx.fillStyle = shinColor;
  ctx.fill();
  ctx.lineWidth = 1.25;
  ctx.strokeStyle = "rgba(25, 34, 52, 0.35)";
  ctx.stroke();

  ctx.fillStyle = soleAccent;
  drawRoundedRect(ctx, -3, 3.6, 10, 2.4, 1.2);
  ctx.fill();
  ctx.restore();

  ctx.restore();
}

export function drawStandingLeg(
  ctx: CanvasRenderingContext2D,
  shinColor: string,
  jointColor: string,
  soleAccent: string
): void {
  drawRoundedRect(ctx, -6, 0, 12, 16, 5);
  ctx.fillStyle = jointColor;
  ctx.fill();

  drawRoundedRect(ctx, -7, 10, 16, 12, 5.5);
  ctx.fillStyle = shinColor;
  ctx.fill();
  ctx.lineWidth = 1.25;
  ctx.strokeStyle = "rgba(25, 34, 52, 0.35)";
  ctx.stroke();

  ctx.fillStyle = soleAccent;
  drawRoundedRect(ctx, -5, 19.5, 12, 2.6, 1.3);
  ctx.fill();
}

export function drawExpressiveOrganicEyes(
  ctx: CanvasRenderingContext2D,
  k: PoseKinematics,
  timeSec: number,
  irisColor: string,
  highlightTint = "#FFFFFF",
  eyeSpread = 10.5
): void {
  const lx = k.adjLookX * 2.6;
  const ly = k.adjLookY * 2.0;

  ctx.save();

  if (k.isSleeping) {
    ctx.strokeStyle = "#3A3652";
    ctx.lineWidth = 2.4;
    ctx.lineCap = "round";
    for (const ex of [-eyeSpread, eyeSpread]) {
      ctx.beginPath();
      ctx.arc(ex, 0, 5.2, 0.15 * Math.PI, 0.85 * Math.PI);
      ctx.stroke();
    }
    ctx.restore();
    return;
  }

  if (k.isInteract || k.isHappy || k.isDancing) {
    ctx.strokeStyle = "#2E2945";
    ctx.lineWidth = 2.8;
    ctx.lineCap = "round";
    for (const ex of [-eyeSpread, eyeSpread]) {
      ctx.beginPath();
      ctx.arc(ex, 2, 5.6, Math.PI * 1.15, Math.PI * 1.85);
      ctx.stroke();
    }
    ctx.lineWidth = 2.0;
    ctx.beginPath();
    ctx.arc(1.5, 7, 4.2, 0.15 * Math.PI, 0.85 * Math.PI);
    ctx.stroke();
    ctx.restore();
    return;
  }

  if (k.isSad) {
    ctx.strokeStyle = "#393654";
    ctx.lineWidth = 2.3;
    ctx.lineCap = "round";
    for (const ex of [-eyeSpread, eyeSpread]) {
      ctx.beginPath();
      ctx.moveTo(ex - 4.5, 1);
      ctx.quadraticCurveTo(ex, -2.5, ex + 4.5, 2);
      ctx.stroke();
    }
    // Sad inverted mouth
    ctx.lineWidth = 1.9;
    ctx.beginPath();
    ctx.arc(1.5, 11.5, 3.8, Math.PI * 1.18, Math.PI * 1.82);
    ctx.stroke();
    ctx.restore();
    return;
  }

  if (k.isSurprised) {
    for (const ex of [-eyeSpread, eyeSpread]) {
      ctx.fillStyle = "#FFFFFF";
      ctx.beginPath();
      ctx.arc(ex, -0.5, 6.4, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = irisColor;
      ctx.beginPath();
      ctx.arc(ex + lx * 0.4, -0.5 + ly * 0.4, 2.8 + Math.sin(timeSec * 20) * 0.3, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.strokeStyle = "#2E2945";
    ctx.lineWidth = 2.1;
    ctx.beginPath();
    ctx.ellipse(1.5, 9, 2.6, 3.4, 0, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
    return;
  }

  if (k.isBlinking) {
    ctx.strokeStyle = "#2E2945";
    ctx.lineWidth = 2.5;
    ctx.lineCap = "round";
    for (const ex of [-eyeSpread, eyeSpread]) {
      ctx.beginPath();
      ctx.moveTo(ex - 5, 0);
      ctx.lineTo(ex + 5, 0);
      ctx.stroke();
    }
    ctx.restore();
    return;
  }

  // Normal or seated glossy expressive eyes
  const eyeH = k.isSitting ? 4.4 : 6.2;
  for (const ex of [-eyeSpread, eyeSpread]) {
    ctx.fillStyle = "#FFFFFF";
    ctx.beginPath();
    ctx.ellipse(ex, 0, 5.5, eyeH, 0, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = irisColor;
    ctx.beginPath();
    ctx.ellipse(ex + lx, ly, 4.0, eyeH * 0.8, 0, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = "#141628";
    ctx.beginPath();
    ctx.arc(ex + lx, ly + 0.5, 2.0, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = highlightTint;
    ctx.beginPath();
    ctx.arc(ex + lx - 1.5, ly - 1.9, 1.55, 0, Math.PI * 2);
    ctx.fill();
  }

  ctx.strokeStyle = "#2E2945";
  ctx.lineWidth = 1.9;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.arc(1.5, 7.2, 3.2, 0.15 * Math.PI, 0.85 * Math.PI);
  ctx.stroke();

  ctx.restore();
}
