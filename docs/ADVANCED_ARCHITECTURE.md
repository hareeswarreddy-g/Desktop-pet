# PROJECT:pet — Advanced Modular Architecture & Reference Synthesis

## 1. Synthesis of Reference Architectures

| Reference Project | Key Architectural & UX Concepts Studied | Original Adaptation in `PROJECT:pet` |
|---|---|---|
| **TypePet** | Transparent desktop overlay, window-to-window movement, floating speech/command bar, STT/TTS pipeline. | Non-intrusive Win32 `SetWindowPos(SWP_NOACTIVATE)` motion, edge-aware floating speech bubble + optional command input bar, modular `VoiceAdapter` boundary (TTS/STT decoupled from core). |
| **PixelPaw AI** | Warm pixel-art ergonomics, cursor peek reactions, Pomodoro focus mode, reminders, activity-driven animations. | Cozy retro pixel-art character (**Mika**) with work/coffee/study/camera activity poses, cursor look-at via `GetCursorPos`, focus-friendly interaction frequency, and zero-keylog idle checks. |
| **VS Code Pets** | Lightweight FSM behavior loop, crisp pixel sprite sheets (`imageSmoothingEnabled = false`), multi-pet interactions & props. | Clean 2D pixel-grid/sprite renderer, shared `CompanionFSM` state machine, peer spatial discovery so multiple companions greet/face/interact, and prop-bearing states. |
| **DeskPet** | Tauri 2 transparent windows, click-through toggling only on boundary transitions, negative multi-monitor coords. | Compact per-companion windows (`noRedirectionBitmap`, `shadow: false`) rather than giant multi-4K overlays, boundary-diffed `set_ignore_cursor_events` via `GetCursorPos`, keeping total RAM **~210–415 MB (< 1 GB)**. |

---

## 2. Modular Architecture for the 10 Advanced Features

Every advanced capability lives behind a typed contract and lazy-loaded boundary so unused modules consume **0 MB** RAM and **0% CPU** at idle.

```text
+-----------------------------------------------------------------------------+
|                         Rust Native Core (src-tauri)                        |
|-----------------------------------------------------------------------------|
|  win32/monitors.rs     -> Multi-monitor rcWork + Per-Monitor DPI            |
|  win32/app_windows.rs  -> Privacy-safe DWMWA_EXTENDED_FRAME_BOUNDS rects    |
|  win32/cursor_hit.rs   -> Boundary-diffed GetCursorPos click-through         |
|  win32/input_sense.rs  -> GetLastInputInfo idle duration (opt-in pulse)     |
|  win32/memory.rs       -> Live process-tree WorkingSet & Private Commit MB  |
|  peer_bus.rs           -> Spatial registry & peer-to-peer interaction bus   |
|  pack_store.rs         -> Local pack & marketplace manifest verification    |
+--------------------------------------+--------------------------------------+
                                       | Typed Tauri IPC + Event Bus
+--------------------------------------v--------------------------------------+
|                      TypeScript Companion Runtime (src)                     |
|-----------------------------------------------------------------------------|
|  characters/mikaPixel.ts -> Crisp 32x36 pixel-art rig (Size L 1.25x)       |
|  characters/spritePack.ts -> Custom JSON + PNG sprite-sheet pack loader     |
|  engine/physics.ts       -> Throw momentum, gravity, edge/window-top land   |
|  engine/personality.ts   -> 10 moods, chatter frequency, custom traits      |
|  engine/evolution.ts     -> Experience XP, levels, unlockable items/emotes  |
|  engine/voice.ts         -> VoiceAdapter interface (Web Speech / Piper TTS) |
|  engine/context.ts       -> Explicit-consent context reaction adapter       |
|  marketplace/catalog.ts  -> MarketplaceProvider interface (local/remote)    |
+-----------------------------------------------------------------------------+
```

### Feature Blueprint (1 – 10)

1. **Character Evolution & Experience Levels (`engine/evolution.ts`)**
   - Persisted `xp`, `level`, `streak_days`, and `unlocked_ids` per companion profile.
   - Interactions (waves, focus sessions, task completions, peer greetings) award bounded XP; leveling up unlocks new visual props, outfits, and emotes without bloat.
   - *Implemented in Phase 4 (real XP + Level progression + unlocks).*

2. **Multiple Companions Interacting (`peer_bus` in Rust + `App.tsx`)**
   - Each running `pet-*` window publishes `(id, name, character_id, x, y, facing, mood, state)` into a lightweight Rust spatial table (~10 Hz when 2+ companions exist).
   - When two companions enter proximity (`<= 170 DIPs` horizontally on the same floor/ledge), they turn toward each other, pause, wave/react, and exchange ambient greeting lines.
   - *Spatial greeting implemented in Phase 4; full scripted dialogue turns in Phase 5.*

3. **Characters Sitting on Application Window Edges (`win32/app_windows.rs`)**
   - Rust queries visible, un-cloaked (`DWMWA_CLOAKED == 0`), non-minimized top-level windows using `EnumWindows` + `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)`.
   - Reads **only geometric `RECT` coordinates** (zero titles/screenshots), returning valid top titlebar ledges inside `work_area`.
   - When dragged over or jumping onto a window's top edge, the companion lands and sits/walks along that window ledge, falling gracefully back down if the window moves or minimizes.
   - *Implemented in Phase 4.*

4. **Character-to-Character Conversations (`engine/peerDialog.ts` — Phase 5)**
   - Built atop the Phase 4 `peer_bus`: turn-taking coordinator assigns a `conversation_id`, dispatches alternating short bubble turns (offline script bank or AI-generated duo lines) with lip/emote cues, capped with cooldowns so companions never chatter endlessly.

5. **Voice Interaction with Configurable Voices (`engine/voice.ts` — Phase 5/6)**
   - Modular `VoiceEngine` interface (`SpeakOptions { voiceId, rate, pitch, volume }`):
     - Built-in lightweight OS backend (`speechSynthesis` / Windows SAPI5 via Rust `windows` or WebView2 Web Speech).
     - Optional offline neural backend (local Piper TTS / Whisper.cpp HTTP sidecar launched only when enabled, keeping idle RAM < 1 GB when off).

6. **Importable Character & Animation Packs (`characters/spritePack.ts` + `pack_store.rs`)**
   - Manifest schema v2 (`id`, `name`, `author`, `version`, `frameWidth`, `frameHeight`, `pixelArt: boolean`, `states: Record<AnimationState | ActivityState, SpriteStateDef>`, `unlocks`).
   - Verified size limits & local `AppData` caching.

7. **Unlockable Outfits, Accessories & Emotes (`engine/evolution.ts` + `characters/accessories.ts`)**
   - Declarative `UnlockableItem { id, kind: "accessory" | "emote" | "prop", label, requiredLevel }`.
   - Visual items unlock deterministically by companion level/XP (starting with unlocked essentials + level-gated rewards like `Star Halo`, `Mini Crown`, `Coffee Mug`, `Study Book`).

8. **Custom User-Created Personalities (`engine/personality.ts`)**
   - Structured `PersonalityProfile`: `id`, `name`, `traits` (`playfulness`, `chattiness`, `curiosity`, `energy`), `moodBias`, `customLines: Record<MoodId, string[]>`, `frequency: "quiet" | "balanced" | "lively"`.
   - Editable directly in the Studio **Personality** tab and persisted locally.
   - *Implemented in Phase 4.*

9. **Context-Aware Behaviour with Explicit User Permission (`engine/context.ts` — Phase 6)**
   - Off by default with explicit per-capability opt-in toggles:
     - *Idle Sense* (`GetLastInputInfo` — no keystrokes).
     - *Focus Timer Integration* (Pomodoro work/break poses: laptop work vs coffee break).
     - *Optional Foreground App Category* (only if user explicitly grants permission and selects safe app categories like "Code Editor" or "Browser" — never logs titles, URLs, or keystrokes).

10. **Character Marketplace Architecture (`marketplace/catalog.ts` — Phase 7)**
    - Clean `MarketplaceProvider` interface separating catalog discovery (`listPacks`, `getPackDetails`, `verifyChecksum`) from `pack_store.rs` installation (`installVerifiedPack`, sandboxed schema validation, SHA-256 integrity check).
    - Ships offline-ready with a local curated pack registry slot; remote endpoint stays optional and pluggable.

---

## 3. Memory & Performance Invariants (< 2 GB Target)

- **Hard RAM ceiling:** Keep total working set (`project-pet.exe` + all `msedgewebview2.exe` processes) **< 2048 MB (2 GB)** (baseline observed in Phase 3 release: `414.7 MB` working set / `213.2 MB` private commit).
- **Code-splitting & Lazy UI:** Studio UI, AI Chat, Voice, and Marketplace views load only inside the on-demand `dashboard` window and unload when closed.
- **On-Demand Win32 Queries:** Window-edge enumeration (`EnumWindows`) runs only while at least one companion is airborne, walking on a ledge, or actively checking perches (~150 ms cadence while perched, 0 Hz when paused/hidden).
- **Locked Size L (`1.25x`) Pixel Canvas:** Crisp `32×36` pixel-art grid rendered on a compact `340×340` transparent window with `imageSmoothingEnabled = false` — zero giant textures or 4K swap chains.
