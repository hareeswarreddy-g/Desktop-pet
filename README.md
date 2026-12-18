<div align="center">

<img src="docs/images/hero-banner.jpg" alt="PROJECT:pet — Living Windows 11 Desktop Companion" width="100%" />

# PROJECT:pet

**An intelligent, transparent Windows 11 desktop companion with native physics, on-device ML habit learning, desktop command automation, and OLED Control Studio.**

[![Tauri 2](https://img.shields.io/badge/Tauri-2.0-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?style=for-the-badge&logo=react&logoColor=black)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6?style=for-the-badge&logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-11-0078D6?style=for-the-badge&logo=windows11&logoColor=white)](#)

</div>

---

## Overview

**PROJECT:pet** (`JiaJia`) is a native desktop companion application built specifically for **Windows 11** using **Tauri 2**, **Rust (`windows` 0.58 Win32 APIs)**, **React 19**, and **TypeScript**. Unlike browser widgets, the companion lives directly on your transparent Windows desktop with dynamic click-through hit-testing, physics-based dragging/tossing, multi-monitor awareness, taskbar edge detection (including right-side vertical taskbars), and a sleek OLED pure-black Control Studio.

<div align="center">
  <img src="docs/images/jiajia-poses.png" alt="JiaJia — Illustrated Sprite States & Props" width="100%" />
</div>

---

## Key Features

### 1. Native Windows 11 Desktop Overlay & Physics
- **True Transparent Overlay & Smart Click-Through**: Polls cursor coordinates via Win32 `GetCursorPos` and dynamically toggles cursor pass-through around JiaJia's body, speech bubble, and controls popup so normal desktop clicks never get blocked.
- **Smooth Illustrated Sprite Engine**: High-resolution **36-frame sprite set**, including a head-aligned **16-frame running cycle** (`run_00.png`–`run_15.png`), walk cycle, dance loop, sit, idle nap, jump, land, wave, and props (`coffee`, `laptop`, `book`, `camera`).
- **Interactive Physics & Window Perching**: Drag-and-drop tossing with momentum, gravity, screen boundary collision, multi-monitor support, taskbar edge perching (bottom, top, left, or **right-side taskbar**), and landing/sitting on visible application window titlebars.
- **Zero-Steal Focus Positioning**: Moves companion windows using `SetWindowPos(..., SWP_NOACTIVATE)` so active apps never lose keyboard focus.

### 2. Inline Controls Panel & Safe WhatsApp Drafting
Right-clicking JiaJia opens her compact OLED controls panel directly over the desktop:
- **Quick Ask Bar**: Run commands, math/unit calculations, app launches, or AI prompts right from the pet without leaving your current window.
- **Inline WhatsApp Message Tile**: Click **WhatsApp Message** directly inside the controls panel to enter:
  1. **1. Name** — Contact name to search inside WhatsApp Desktop
  2. **2. Message** — Draft text to type
- **Confirmation Gate & Stop-Before-Send Safety**: Always displays an explicit confirmation review card before acting. On confirmation, `prepare_whatsapp_draft` focuses WhatsApp Desktop, searches the contact, types the message using Win32 `KEYEVENTF_UNICODE` (with `\r`/`\n` stripped), verifies foreground window focus, and **stops without pressing Send**.

### 3. Desktop Assistant, On-Device ML Brain & AI Chat
- **Privacy-First Desktop Awareness**: Reads only opt-in foreground window metadata/category, system battery/CPU/RAM telemetry, time-of-day context, and idle duration—**zero keystroke logging, zero screenshot capture**.
- **On-Device Adaptive Habit Learner (`ml_engine.rs`)**: Uses a lightweight Multinomial Naive Bayes intent classifier + time/context habit mining (`check_ml_suggestion`) to notice repeated workflows and suggest one-click automations or taught shortcuts (`"when I say focus mode, open vscode and timer 25m"`).
- **Rich Natural Language Desktop Actions (`actions.rs`)**:
  - Opens Windows desktop apps via `Get-StartApps` / UWP AUMIDs, App Paths, and protocol handlers (`WhatsApp`, `Spotify`, `Chrome`, `Notepad`, `Calculator`, `VS Code`, etc.).
  - Supports chained browser/media actions (`"open youtube in chrome and play ..."`), Spotify direct search playback, and structured Notepad writing.
  - Built-in calculator & unit converter (`calculator.rs`) with percentages, math expressions, and unit conversions.
- **Optional LLM Provider (`llm.rs`)**: Works **100% offline** out of the box, with optional OpenAI-compatible or local Ollama endpoint support.

### 4. Personality, Fourth-Wall Chatter & Productivity
- **Mood & Personality System**: Happy, Cozy, Focused, Playful, Shy, Surprised, Sleepy, and more—plus custom user-created personalities, configurable chatter frequency, and playful **fourth-wall breaking dialogue lines**.
- **XP & Evolution Levels**: Unlock accessories, props, and companion badges with persistent state saved locally in JSON.
- **Control Studio (`DashboardApp`)**: Full OLED pure-black (or light theme) 7-tab management hub covering **Home**, **Character Studio**, **Personality**, **AI Chat & ML**, **Productivity** (Pomodoro timer, reminders, to-dos), **Appearance**, and **Settings** (including Windows startup autostart and system tray controls).

---

## Project Structure

```text
desktop-pet/
├── docs/
│   ├── images/
│   │   ├── hero-banner.jpg          # README hero artwork
│   │   └── jiajia-poses.png         # Sprite states & prop showcase
│   ├── ADVANCED_ARCHITECTURE.md     # Expansion design & architecture notes
│   └── ARCHITECTURE.md              # Initial system architecture blueprint
├── src/
│   ├── assets/mika/                 # 36 illustrated PNG sprite frames (16-frame run + states)
│   ├── characters/                  # Sprite renderer, rig helpers, pack loader, registry
│   ├── components/                  # Floating QuickContextMenu (with inline WhatsApp) & SpeechBubble
│   ├── dashboard/                   # OLED Control Studio (7 sections, preview, icons, CSS)
│   ├── engine/                      # Physics, particles, personality dialogue, XP/evolution
│   ├── services/                    # Typed Tauri IPC command/event bridge
│   ├── types/                       # Shared TypeScript DTOs & companion state contracts
│   ├── App.tsx                      # Companion overlay stage & animation/physics loop
│   ├── main.tsx                     # Root entry & ErrorBoundary routing (?mode=pet|dashboard)
│   └── styles.css                   # Transparent overlay & floating controls panel styling
├── src-tauri/
│   ├── capabilities/                # Tauri 2 window & plugin ACL permissions
│   ├── icons/                       # Application icons (.ico / .png)
│   ├── src/
│   │   ├── ai/                      # Action router, calculator, ML engine, LLM client, WhatsApp automation
│   │   ├── win32/                   # Monitors, taskbar, window ledges, awareness, hit-test, memory, DWM theme
│   │   ├── commands.rs              # Async & sync Tauri IPC command handlers
│   │   ├── lib.rs                   # Tauri 2 builder, plugins, and setup lifecycle
│   │   ├── state.rs                 # Persistent runtime state & config serialization
│   │   ├── tray.rs                  # Native Windows system tray menu & autostart
│   │   └── windows_mgr.rs           # Multi-window spawning & Control Studio lifecycle
│   ├── Cargo.toml
│   └── tauri.conf.json
├── index.html
├── package.json
├── tsconfig.json
└── vite.config.ts
```

---

## Getting Started

### Prerequisites (Windows 11)
- **Windows 11** (`x86_64`) + WebView2 Runtime (built into Windows 11)
- **Node.js** 20+ & **npm**
- **Rust Toolchain** (`rustup`, `rustc`, `cargo`) with **MSVC C++ Build Tools**

### Install & Run in Development

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run in live Tauri development mode
npm run tauri dev
```

### Type-Check, Test & Build Release Executable

```powershell
# TypeScript check
npx tsc --noEmit

# Rust unit tests (action routing, calculator, ML engine, WhatsApp newline sanitization)
cargo test --manifest-path src-tauri/Cargo.toml --lib

# Build standalone Windows release binary (no installer bundle)
npm run tauri build -- --no-bundle
```

The compiled executable outputs to:

```text
src-tauri/target/release/project-pet.exe
```

---

## Privacy & Safety Guarantees
- **100% Offline Core**: No account, cloud server, or API key is required for companion rendering, physics, commands, or on-device ML.
- **No Surveillance**: Desktop context awareness reads only high-level window process names/categories and idle timing—never keystrokes, clipboard passwords, or screenshots.
- **WhatsApp Draft Guardrails**: Messages are always held behind a user confirmation screen, `\r` / `\n` characters are stripped so Enter is never triggered accidentally, and Win32 typing aborts immediately if focus leaves WhatsApp Desktop.
