# PROJECT:pet — System Architecture & Development Plan

## 1. Environment Audit (Verified)

**Target Workspace:** `c:\Users\HP\Desktop\desktop-pet` (greenfield)

### Present on System
- **OS:** Windows 11 `26H2` (`Microsoft Windows NT 10.0.26300.0`)
- **Node.js:** `v24.18.0` / **npm:** `12.0.2`
- **WebView2 Runtime:** `159.0.4402.55`
- **Windows 11 SDK:** `10.0.26100.0`
- **Git:** `2.52.0.windows.1`
- **Python:** `3.13`
- **Package Manager:** `winget v1.30.320`

### Missing Build Prerequisites (Required for Tauri 2 on Windows)
1. **Rust Toolchain (`rustup`, `rustc`, `cargo`)** — Not installed.
2. **Microsoft Visual Studio C++ Build Tools (`cl.exe`, `link.exe`, `VCTools` workload)** — Not installed (required by Rust's `x86_64-pc-windows-msvc` target used by Tauri 2).

---

## 2. High-Level System Architecture

`PROJECT:pet` uses a **multi-window Tauri 2 architecture** separating the always-available desktop companion overlay(s) from the on-demand Windows 11 management dashboard, backed by a lightweight Rust Win32 integration core.

```text
+-------------------------------------------------------------------+
|                     Rust Core (src-tauri)                         |
|-------------------------------------------------------------------|
|  win32/                                                           |
|   ├── cursor_hit.rs   (GetCursorPos global hit-test poller)       |
|   ├── monitors.rs     (EnumDisplayMonitors + rcWork + DPI)        |
|   ├── taskbar.rs      (SHAppBarMessage taskbar bounds/edge)       |
|   ├── input_sense.rs  (GetLastInputInfo privacy-safe idle check)  |
|   └── window_fx.rs    (no_redirection_bitmap, WS_EX_TOOLWINDOW)   |
|  physics/                                                         |
|   └── sim.rs          (Gravity, throw momentum, bounce, clamp)    |
|  tray.rs              (Tauri 2 TrayIconBuilder native menu)       |
|  storage.rs           (Store + SQLite + optional OS keyring)      |
|  ai_proxy.rs          (Optional local/OpenAI-compatible client)   |
+---------------------------------+---------------------------------+
                                  | Tauri IPC (Commands + Events)
          +-----------------------+-----------------------+
          v                                               v
+-------------------------------+       +---------------------------+
| Companion Window(s) (pet-*)   |       | Management Window         |
|-------------------------------|       | (dashboard, on-demand)    |
| - Transparent, borderless     |       | - Win11 Mica/Glass UI     |
| - Compact per-pet bounds      |       | - 7 Navigation Sections   |
| - Always-on-top, skip taskbar |       | - Hide to tray on close   |
| - Canvas 2D / Sprite Engine   |       | - Character Studio        |
| - Speech bubble & micro-HUD   |       | - AI Chat & Productivity  |
+-------------------------------+       +---------------------------+
```

### Key Architectural Decisions

1. **Compact Per-Companion Windows vs. Giant Full-Desktop Overlay**
   - Each companion runs in a compact transparent window (`~320×340` logical DIPs, dynamically scaled with character size + speech bubble margin) rather than a single giant WebView2 window spanning all monitors.
   - **Benefits:**
     - Tiny GPU swap-chain / RAM footprint (~10–25 MB vs. hundreds of MB for multi-4K layered surfaces).
     - Native **Per-Monitor V2 DPI scaling** on Windows 11 mixed-DPI setups (e.g., 150% laptop + 100% external display).
     - Clean multi-companion instantiation (`pet-0`, `pet-1`, ...), each with independent physics and monitor placement.
     - Zero interference with fullscreen games or Aero Snap outside the companion bounds.

2. **Dual-Layer Click-Through (`WS_EX_TRANSPARENT` + `GetCursorPos`)**
   - On Windows, setting `set_ignore_cursor_events(true)` disables WebView2 mouse message routing (`WM_MOUSEMOVE` stops firing).
   - **Solution:** The frontend reports the companion's active local hitbox / alpha mask bounds, and a low-overhead Rust poller (`GetCursorPos`, ~30 Hz when nearby, throttled when idle/far) toggles `set_ignore_cursor_events(false)` the moment the cursor enters opaque character or speech-bubble bounds, and `true` everywhere else.
   - During drag (`pointerdown` → `pointerup`), click-through is locked `false`; when the user activates "Click-Through Lock" in the system tray, click-through stays locked `true`.

3. **Physics & Movement Pipeline**
   - Velocity ring buffer during drag computes natural throw momentum on release.
   - Fixed-timestep simulation applies gravity, terminal velocity, air damping, floor/wall/taskbar collision with restitution bounce, and squash-and-stretch impulse callbacks.
   - Coordinates always clamp to valid monitor `rcWork` polygons (with hot-plug recovery via `EnumDisplayMonitors`).

4. **Extensible Character & Animation Abstraction**
   - Standardized 13-state machine: `idle`, `walk`, `run`, `jump`, `fall`, `land`, `sit`, `sleep`, `happy`, `sad`, `surprised`, `interact`, `dance`.
   - `CharacterRenderer` interface supports:
     - **Procedural Vector/Canvas Rig** (built-in 6 original companions with smooth interpolation, eye-tracking, dynamic palettes, and modular accessories).
     - **Sprite-Sheet Pack Loader** (custom user packs via JSON manifest + PNG sheets).
     - **Future Adapter Slots** for skeletal animation (Spine/DragonBones) or Live2D Cubism Web SDK.

5. **Privacy-First Desktop Awareness**
   - Strictly uses `GetLastInputInfo` (idle duration & non-identifying activity pulse) and `GetCursorPos` (cursor proximity/look-at).
   - Zero keyboard hooks (`WH_KEYBOARD_LL` never used), zero screenshot/screen capture, zero window-title tracking.
   - All AI capabilities are strictly optional and offline-capable by default.

---

## 3. Identified Windows 11 Technical Limitations & Mitigations

| Limitation | Cause on Windows 11 / Tauri 2 | Planned Mitigation |
|---|---|---|
| **DOM `mousemove` stops when click-through is active** | `set_ignore_cursor_events(true)` sets `HTTRANSPARENT` / `WS_EX_TRANSPARENT`, stopping OS mouse delivery to WebView2. | Rust `GetCursorPos` proximity poller re-enables cursor capture when hovering character bounds. |
| **1px faint border or white flash on transparent WebView2** | DWM shadow / redirection bitmap defaults on borderless windows. | Set `transparent: true`, `decorations: false`, `shadow: false`, `no_redirection_bitmap(true)` in Rust builder + transparent `html, body` CSS + 1–2px inner safe margin. |
| **Mixed-DPI coordinate mismatch across monitors** | Different monitors may use 100%, 125%, 150% scaling. | Keep companion windows compact per monitor; convert physical screen pixels (`GetCursorPos`, `rcWork`) using per-monitor DPI scale factors (`GetDpiForMonitor` / Tauri scale). |
| **Taskbar auto-hide / docked edges** | Taskbar can be hidden or moved; `SHAppBarMessage` returns raw taskbar rect while `rcWork` reflects available space. | Combine `GetMonitorInfoW().rcWork` for primary walking surface with `SHAppBarMessage(ABM_GETTASKBARPOS)` for taskbar perch detection and auto-hide fallback. |
| **Windows 11 Tray Overflow (`^`)** | Windows 11 hides new tray icons into the overflow flyout by default. | Use clear tooltip, hide-to-tray lifecycle, and allow opening Settings directly via companion double-click or right-click menu. |
| **Missing native build tools on current host** | `rustc`/`cargo` and MSVC `cl.exe`/`link.exe` are not installed yet. | Install `Rustlang.Rustup` and `Microsoft.VisualStudio.2022.BuildTools` (`VCTools` workload) before compiling Phase 1. |

---

## 4. Seven-Phase Development Plan

### Phase 1 — Desktop Overlay Foundation & Core Interaction
- Initialize Tauri 2 + Vite + React + TypeScript project structure (`src-tauri`, `src`).
- Configure transparent, borderless, always-on-top, skip-taskbar companion window (`no_redirection_bitmap(true)`, `shadow: false`).
- Implement Rust Win32 layer: `monitors.rs` (`EnumDisplayMonitors`, work areas), `cursor_hit.rs` (`GetCursorPos` dual-layer click-through), and position persistence.
- Build original Phase 1 companion renderer (e.g., **NEXO-07 "Byte"**) with smooth Canvas 2D rendering, left/right facing flip, autonomous idle/walk/wave states, and drag-and-drop across screens with screen-edge clamping.
- **Verification Gate:** Compile and launch on Windows 11; verify transparency (no rectangular border), click-through on empty pixels, interactive dragging, boundary clamping, and position restore on restart.

### Phase 2 — Physics, Full 13-State Animation Engine & Multi-Character Roster
- Add throw momentum calculation, gravity fall, bounce physics, taskbar/floor landing & sitting, and squash-and-stretch interpolation.
- Implement full 13-state animation suite (`idle`, `walk`, `run`, `jump`, `fall`, `land`, `sit`, `sleep`, `happy`, `sad`, `surprised`, `interact`, `dance`).
- Build all 6 original characters (Futuristic Robot, Anime Digital Spirit, Cute Humanoid, Fantasy Mage Sprite, Alien Mascot, Holographic AI) + autonomous behaviour scheduler.

### Phase 3 — Windows 11 Management UI, System Tray & Customization
- Build System Tray (`TrayIconBuilder`) with full menu (Show/Hide, Pause/Resume, Change Character, Open Settings, Toggle Click-Through, Toggle AI, Quit).
- Build Windows 11 themed Management Dashboard (`Home`, `Character Studio`, `Personality`, `AI Chat`, `Productivity`, `Appearance`, `Settings`) with soft dark/light theme & glassmorphism.
- Implement character customization (name, color palettes, outfits/accessories, size, speed, multiple companion instances, custom sprite-pack import).

### Phase 4 — Personality, Moods, Expressions & Speech Bubbles
- Implement 10-mood state machine (`Happy`, `Sad`, `Excited`, `Sleepy`, `Angry`, `Curious`, `Confused`, `Shy`, `Focused`, `Surprised`).
- Add dynamic edge-aware speech bubbles, configurable interaction frequency, and character-specific dialogue banks.

### Phase 5 — Optional AI Companion Mode & Memory
- Implement modular `AIProvider` architecture (OpenAI-compatible endpoint, local Ollama/LM Studio, offline fallback).
- Build AI Chat interface in dashboard + quick companion chat popover with mood/animation tags and SQLite conversation memory (`tauri-plugin-sql`), keeping API keys local/secure and never hardcoded.

### Phase 6 — Productivity Suite & Privacy-Safe Desktop Reactions
- Implement Pomodoro timer, daily task list, reminders, and Windows toast notifications (`tauri-plugin-notification`) with celebration reactions.
- Add optional privacy-safe desktop behaviours: follow cursor, look towards mouse, nearby-click/activity pulse via `GetLastInputInfo`, and idle-sleep detection.

### Phase 7 — Multi-Monitor Polish, Startup Integration & Packaging
- Handle dynamic monitor connect/disconnect (`WM_DISPLAYCHANGE`), mixed-DPI scaling verification, idle CPU/RAM profiling (animation pause when hidden), Windows startup (`tauri-plugin-autostart`), error recovery, and MSI/NSIS Windows installer build testing.
