import { drawGroundShadow, standardHitRegion, standardVisualInsets } from "./rigHelpers";
import type { CharacterRenderContext, CharacterRenderer } from "./types";
import type { SpriteSheetPack } from "../types/companion";

const imageCache = new Map<string, HTMLImageElement>();

function getOrLoadImage(dataUrl: string): HTMLImageElement | null {
  let img = imageCache.get(dataUrl);
  if (!img) {
    img = new Image();
    img.src = dataUrl;
    imageCache.set(dataUrl, img);
  }
  return img.complete && img.naturalWidth > 0 ? img : null;
}

export function createSpritePackRenderer(pack: SpriteSheetPack): CharacterRenderer {
  return {
    id: `pack:${pack.id}`,
    name: pack.name,
    archetype: "Custom Sprite Pack",
    kind: "spritesheet",
    getHitRegion: standardHitRegion,
    getVisualInsets: standardVisualInsets,

    render(rc: CharacterRenderContext): void {
      const { ctx, canvasWidth, canvasHeight, scale, squashX, squashY, facing, state, timeSec, altitudePx, shadowsEnabled } = rc;
      const footY = canvasHeight - 14 * scale;
      const centerX = canvasWidth / 2;

      if (shadowsEnabled !== false) {
        drawGroundShadow(ctx, centerX, footY, scale, altitudePx, 1);
      }

      const img = getOrLoadImage(pack.image_data_url);
      if (!img) {
        return;
      }

      const stateDef = pack.states[state] ?? pack.states.idle ?? Object.values(pack.states)[0] ?? {
        row: 0,
        frames: 1,
        fps: 6,
      };

      const frameCount = Math.max(1, stateDef.frames || 1);
      const fps = Math.max(1, stateDef.fps || 6);
      const frameIdx = Math.floor(timeSec * fps) % frameCount;

      const fw = Math.max(8, pack.frame_width || 64);
      const fh = Math.max(8, pack.frame_height || 64);
      const sx = frameIdx * fw;
      const sy = (stateDef.row || 0) * fh;

      const targetH = 128;
      const targetW = (fw / fh) * targetH;

      ctx.save();
      ctx.translate(centerX, footY);
      ctx.scale(scale * squashX, scale * squashY);
      ctx.scale(facing === "right" ? 1 : -1, 1);
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(img, sx, sy, fw, fh, -targetW / 2, -targetH, targetW, targetH);
      ctx.restore();
    },
  };
}
