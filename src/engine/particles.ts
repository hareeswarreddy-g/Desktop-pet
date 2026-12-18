export type ParticleKind = "dust" | "spark" | "zzz" | "note" | "heart" | "drop";

interface Particle {
  kind: ParticleKind;
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  maxLife: number;
  size: number;
  color: string;
}

export class ParticleSystem {
  private particles: Particle[] = [];

  spawnBurst(
    kind: ParticleKind,
    x: number,
    y: number,
    count: number,
    color: string,
    spread = 65
  ): void {
    for (let i = 0; i < count; i++) {
      if (this.particles.length >= 32) {
        this.particles.shift();
      }
      const angle = (Math.PI * 2 * i) / Math.max(1, count) + (Math.random() - 0.5) * 0.5;
      const speed = spread * (0.45 + Math.random() * 0.75);
      this.particles.push({
        kind,
        x: x + (Math.random() - 0.5) * 14,
        y: y + (Math.random() - 0.5) * 8,
        vx: Math.cos(angle) * speed,
        vy:
          kind === "zzz" || kind === "note" || kind === "heart"
            ? -26 - Math.random() * 24
            : kind === "dust"
            ? -12 - Math.random() * 22
            : Math.sin(angle) * speed - 20,
        life: 0,
        maxLife: kind === "zzz" ? 1.55 : kind === "note" ? 1.2 : 0.65 + Math.random() * 0.35,
        size: kind === "dust" ? 4 + Math.random() * 3.5 : 5 + Math.random() * 3,
        color,
      });
    }
  }

  update(dt: number): void {
    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.life += dt;
      if (p.life >= p.maxLife) {
        this.particles.splice(i, 1);
        continue;
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      if (p.kind === "spark") {
        p.vy += 120 * dt;
      } else if (p.kind === "zzz" || p.kind === "note") {
        p.vx += Math.sin(p.life * 6) * 12 * dt;
      }
    }
  }

  render(ctx: CanvasRenderingContext2D): void {
    for (const p of this.particles) {
      const t = p.life / p.maxLife;
      const alpha = t < 0.2 ? t / 0.2 : Math.max(0, 1 - (t - 0.2) / 0.8);

      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.translate(p.x, p.y);

      if (p.kind === "dust") {
        ctx.fillStyle = p.color;
        ctx.beginPath();
        ctx.arc(0, 0, p.size * (0.7 + t * 0.9), 0, Math.PI * 2);
        ctx.fill();
      } else if (p.kind === "spark") {
        ctx.fillStyle = p.color;
        const r = p.size * (1 - t * 0.4);
        ctx.beginPath();
        for (let k = 0; k < 4; k++) {
          const a = (k * Math.PI) / 2;
          ctx.lineTo(Math.cos(a) * r, Math.sin(a) * r);
          ctx.lineTo(Math.cos(a + Math.PI / 4) * (r * 0.35), Math.sin(a + Math.PI / 4) * (r * 0.35));
        }
        ctx.closePath();
        ctx.fill();
      } else if (p.kind === "zzz") {
        ctx.fillStyle = p.color;
        ctx.font = `700 ${Math.round(9 + t * 6)}px "Segoe UI", sans-serif`;
        ctx.textAlign = "center";
        ctx.fillText("Z", 0, 0);
      } else if (p.kind === "note") {
        ctx.fillStyle = p.color;
        ctx.font = `700 ${Math.round(11 + t * 3)}px "Segoe UI", sans-serif`;
        ctx.textAlign = "center";
        ctx.fillText("♪", 0, 0);
      } else if (p.kind === "heart") {
        ctx.fillStyle = p.color;
        const s = p.size * 0.7;
        ctx.beginPath();
        ctx.moveTo(0, s * 0.6);
        ctx.bezierCurveTo(-s * 1.4, -s * 0.4, -s * 0.7, -s * 1.4, 0, -s * 0.4);
        ctx.bezierCurveTo(s * 0.7, -s * 1.4, s * 1.4, -s * 0.4, 0, s * 0.6);
        ctx.fill();
      } else if (p.kind === "drop") {
        ctx.fillStyle = p.color;
        ctx.beginPath();
        ctx.moveTo(0, -p.size);
        ctx.quadraticCurveTo(p.size * 0.8, 0, 0, p.size * 0.7);
        ctx.quadraticCurveTo(-p.size * 0.8, 0, 0, -p.size);
        ctx.fill();
      }

      ctx.restore();
    }
  }
}
