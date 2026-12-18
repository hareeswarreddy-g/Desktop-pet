export interface DragSample {
  x: number;
  y: number;
  timeMs: number;
}

export class VelocityTracker {
  private samples: DragSample[] = [];

  reset(x: number, y: number, timeMs: number): void {
    this.samples = [{ x, y, timeMs }];
  }

  push(x: number, y: number, timeMs: number): void {
    this.samples.push({ x, y, timeMs });
    const cutoff = timeMs - 115;
    while (this.samples.length > 2 && this.samples[0].timeMs < cutoff) {
      this.samples.shift();
    }
    if (this.samples.length > 14) {
      this.samples.shift();
    }
  }

  computeVelocity(scaleFactor: number): { vx: number; vy: number } {
    if (this.samples.length < 2) {
      return { vx: 0, vy: 0 };
    }
    const first = this.samples[0];
    const last = this.samples[this.samples.length - 1];
    const dtSec = (last.timeMs - first.timeMs) / 1000;
    if (dtSec < 0.012) {
      return { vx: 0, vy: 0 };
    }

    // Weighted blend toward recent movement while keeping smooth stability
    let vx = (last.x - first.x) / dtSec;
    let vy = (last.y - first.y) / dtSec;

    if (this.samples.length >= 4) {
      const mid = this.samples[Math.floor(this.samples.length / 2)];
      const recentDt = (last.timeMs - mid.timeMs) / 1000;
      if (recentDt >= 0.012) {
        const rvx = (last.x - mid.x) / recentDt;
        const rvy = (last.y - mid.y) / recentDt;
        vx = vx * 0.35 + rvx * 0.65;
        vy = vy * 0.35 + rvy * 0.65;
      }
    }

    const maxSpeed = 1650 * Math.max(1, scaleFactor);
    return {
      vx: Math.max(-maxSpeed, Math.min(maxSpeed, vx)),
      vy: Math.max(-maxSpeed, Math.min(maxSpeed, vy)),
    };
  }
}

export interface AirborneBounds {
  minX: number;
  maxX: number;
  minY: number;
  floorY: number;
}

export interface AirborneStepResult {
  x: number;
  y: number;
  vx: number;
  vy: number;
  bouncedFloor: boolean;
  bouncedWall: boolean;
  bouncedCeiling: boolean;
  landed: boolean;
  impactSpeed: number;
}

const GRAVITY_PX_SEC2 = 1880;

export function stepAirbornePhysics(
  x: number,
  y: number,
  vx: number,
  vy: number,
  dt: number,
  scaleFactor: number,
  bounds: AirborneBounds,
  bounceEnabled: boolean
): AirborneStepResult {
  const s = Math.max(1, scaleFactor);
  let nextVx = vx * Math.pow(0.84, dt);
  let nextVy = vy + GRAVITY_PX_SEC2 * s * dt;

  let nextX = x + nextVx * dt;
  let nextY = y + nextVy * dt;

  let bouncedWall = false;
  let bouncedCeiling = false;
  let bouncedFloor = false;
  let landed = false;
  let impactSpeed = 0;

  // Horizontal bounds (including right-side or left-side taskbar boundaries)
  if (nextX <= bounds.minX) {
    nextX = bounds.minX;
    if (Math.abs(nextVx) > 65 * s) {
      nextVx = Math.abs(nextVx) * (bounceEnabled ? 0.56 : 0.12);
      bouncedWall = true;
    } else {
      nextVx = 0;
    }
  } else if (nextX >= bounds.maxX) {
    nextX = bounds.maxX;
    if (Math.abs(nextVx) > 65 * s) {
      nextVx = -Math.abs(nextVx) * (bounceEnabled ? 0.56 : 0.12);
      bouncedWall = true;
    } else {
      nextVx = 0;
    }
  }

  // Ceiling bound
  if (nextY <= bounds.minY) {
    nextY = bounds.minY;
    if (nextVy < -80 * s) {
      nextVy = Math.abs(nextVy) * (bounceEnabled ? 0.44 : 0.1);
      bouncedCeiling = true;
    } else {
      nextVy = 0;
    }
  }

  // Floor / bottom-taskbar bound
  if (nextY >= bounds.floorY) {
    nextY = bounds.floorY;
    impactSpeed = nextVy / s;

    if (bounceEnabled && nextVy > 310 * s) {
      nextVy = -nextVy * 0.43;
      nextVx *= 0.76;
      bouncedFloor = true;
    } else {
      nextVy = 0;
      nextVx = 0;
      landed = true;
    }
  }

  return {
    x: nextX,
    y: nextY,
    vx: nextVx,
    vy: nextVy,
    bouncedFloor,
    bouncedWall,
    bouncedCeiling,
    landed,
    impactSpeed,
  };
}
