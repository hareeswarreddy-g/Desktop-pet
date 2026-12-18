import type {
  AccessoryId,
  AnimationState,
  CompanionPalette,
  FacingDirection,
  HitRegion,
  VisualInsets,
} from "../types/companion";

export type RendererKind = "procedural" | "spritesheet" | "skeletal" | "live2d";

export interface CharacterRenderContext {
  ctx: CanvasRenderingContext2D;
  canvasWidth: number;
  canvasHeight: number;
  timeSec: number;
  state: AnimationState;
  stateTimeSec: number;
  facing: FacingDirection;
  scale: number;
  lookX: number; // -1..1
  lookY: number; // -1..1
  velocityX: number;
  velocityY: number;
  squashX: number;
  squashY: number;
  grounded: boolean;
  hovered: boolean;
  altitudePx: number;
  palette?: CompanionPalette;
  accessory?: AccessoryId | string;
  shadowsEnabled?: boolean;
  mood?: string;
  prop?: "none" | "coffee" | "laptop" | "book" | "camera";
}

export interface CharacterRenderer {
  readonly id: string;
  readonly name: string;
  readonly archetype: string;
  readonly kind: RendererKind;
  render(rc: CharacterRenderContext): void;
  getHitRegion(canvasWidth: number, canvasHeight: number, scale: number): HitRegion;
  getVisualInsets(canvasWidth: number, canvasHeight: number, scale: number): VisualInsets;
}
