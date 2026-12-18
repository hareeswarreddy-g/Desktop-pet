import type { AccessoryId, PropId } from "../types/companion";

export interface UnlockableAccessory {
  id: AccessoryId;
  label: string;
  requiredLevel: number;
}

export interface UnlockableProp {
  id: PropId;
  label: string;
  requiredLevel: number;
}

export const UNLOCKABLE_ACCESSORIES: UnlockableAccessory[] = [
  { id: "none", label: "None", requiredLevel: 1 },
  { id: "bowtie", label: "Bowtie", requiredLevel: 1 },
  { id: "headphones", label: "Headphones", requiredLevel: 2 },
  { id: "glasses", label: "Cyber Shades", requiredLevel: 3 },
  { id: "halo", label: "Star Halo", requiredLevel: 4 },
  { id: "crown", label: "Mini Crown", requiredLevel: 5 },
];

export const UNLOCKABLE_PROPS: UnlockableProp[] = [
  { id: "none", label: "Hands Free", requiredLevel: 1 },
  { id: "coffee", label: "Coffee Mug", requiredLevel: 1 },
  { id: "book", label: "Study Book", requiredLevel: 1 },
  { id: "laptop", label: "Work Laptop", requiredLevel: 2 },
  { id: "camera", label: "Retro Camera", requiredLevel: 3 },
];

export function xpRequiredForLevel(level: number): number {
  if (level <= 1) return 0;
  return 40 * level * (level - 1);
}

export function getLevelProgress(xp: number, level: number): {
  currentInLevel: number;
  neededForNext: number;
  percent: number;
} {
  const floorXp = xpRequiredForLevel(level);
  const nextXp = xpRequiredForLevel(level + 1);
  const span = Math.max(40, nextXp - floorXp);
  const cur = Math.max(0, xp - floorXp);
  return {
    currentInLevel: cur,
    neededForNext: span,
    percent: Math.min(100, Math.round((cur / span) * 100)),
  };
}

export function getEvolutionTitle(level: number): string {
  if (level >= 8) return "Radiant Desk Partner";
  if (level >= 5) return "Trusted Co-Pilot";
  if (level >= 3) return "Cozy Desk Buddy";
  if (level >= 2) return "Rising Helper";
  return "Fresh Pixel Companion";
}
