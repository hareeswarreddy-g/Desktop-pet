import type { SpriteSheetPack } from "../types/companion";
import { mikaIllustratedRenderer } from "./mikaIllustrated";
import { createSpritePackRenderer } from "./spritePack";
import type { CharacterRenderer } from "./types";

export interface CharacterDescriptor {
  id: string;
  name: string;
  shortName: string;
  archetype: string;
  accentColor: string;
  defaultPrimary: string;
  defaultGlow: string;
  renderer: CharacterRenderer;
}

export const CHARACTER_CATALOG: CharacterDescriptor[] = [
  {
    id: "mika",
    name: "Mika",
    shortName: "Mika",
    archetype: "Illustrated Companion",
    accentColor: "#F5B864",
    defaultPrimary: "#EC7F62",
    defaultGlow: "#FFD166",
    renderer: mikaIllustratedRenderer,
  },
];

const packRendererCache = new Map<string, CharacterDescriptor>();

export function getCharacterById(
  id: string,
  customPacks: SpriteSheetPack[] = []
): CharacterDescriptor {
  if (id.startsWith("pack:")) {
    const packId = id.slice(5);
    const pack = customPacks.find((p) => p.id === packId);
    if (pack) {
      const cacheKey = `${pack.id}:${pack.image_data_url.length}:${pack.name}`;
      let cached = packRendererCache.get(cacheKey);
      if (!cached) {
        cached = {
          id,
          name: pack.name,
          shortName: pack.name.slice(0, 10),
          archetype: "Custom Sprite Pack",
          accentColor: "#F5B864",
          defaultPrimary: "#EC7F62",
          defaultGlow: "#FFD166",
          renderer: createSpritePackRenderer(pack),
        };
        packRendererCache.set(cacheKey, cached);
      }
      return cached;
    }
  }
  return CHARACTER_CATALOG.find((c) => c.id === id) ?? CHARACTER_CATALOG[0];
}
