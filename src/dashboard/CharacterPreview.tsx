import React, { useEffect, useRef } from "react";
import { getCharacterById } from "../characters/registry";
import type { AnimationState, CompanionPalette, PropId, SpriteSheetPack } from "../types/companion";

interface CharacterPreviewProps {
  characterId: string;
  customPacks?: SpriteSheetPack[];
  palette?: CompanionPalette;
  accessory?: string;
  mood?: string;
  prop?: PropId;
  state?: AnimationState;
  width?: number;
  height?: number;
  scale?: number;
  animated?: boolean;
}

export const CharacterPreview: React.FC<CharacterPreviewProps> = ({
  characterId,
  customPacks = [],
  palette,
  accessory = "none",
  mood = "happy",
  prop = "none",
  state = "idle",
  width = 160,
  height = 176,
  scale = 1.25,
  animated = true,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const desc = getCharacterById(characterId, customPacks);
    let rafId = 0;

    const drawFrame = (nowMs: number) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const targetW = Math.round(width * dpr);
      const targetH = Math.round(height * dpr);
      if (canvas.width !== targetW || canvas.height !== targetH) {
        canvas.width = targetW;
        canvas.height = targetH;
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);
      desc.renderer.render({
        ctx,
        canvasWidth: width,
        canvasHeight: height,
        timeSec: nowMs / 1000,
        state,
        stateTimeSec: (nowMs / 1000) % 4,
        facing: "right",
        scale,
        lookX: 0.15,
        lookY: -0.05,
        velocityX: 0,
        velocityY: 0,
        squashX: 1,
        squashY: 1,
        grounded: true,
        hovered: false,
        altitudePx: 0,
        palette,
        accessory,
        shadowsEnabled: true,
        mood,
        prop,
      });

      if (animated) {
        rafId = requestAnimationFrame(drawFrame);
      }
    };

    if (animated) {
      rafId = requestAnimationFrame(drawFrame);
    } else {
      drawFrame(performance.now());
    }

    return () => {
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [characterId, customPacks, palette, accessory, mood, prop, state, width, height, scale, animated]);

  return <canvas ref={canvasRef} style={{ width, height, display: "block" }} />;
};
