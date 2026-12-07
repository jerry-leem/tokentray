# TokenTray - Software Design Specification

## 1. Project Overview
- **App Name**: TokenTray
- **Repository / Package Name**: `tokentray`
- **Bundle Identifier**: `com.tokentray.app`
- **Purpose**: A lightweight, cross-platform system tray desktop application that parses local OpenCode usage logs/database and visualizes **used models**, **token usage**, and **KV cache hit rate** by date.
- **Target Platforms**: Windows 11 (x64), macOS (Apple Silicon arm64 & Intel x64), Linux (x64 - AppImage, deb).
- **Disclaimer**: Unofficial community analytics tool for OpenCode.

---

## 2. Tech Stack & Design System
- **Framework**: Tauri v2
- **Backend**: Rust
  - `rusqlite` (with `bundled` feature for zero external SQLite dependency)
  - `serde`, `serde_json` for JSON parsing
  - `chrono` for timezone-aware daily aggregation
  - `tauri-plugin-updater`, `tauri-plugin-process`, `tauri-plugin-autostart` (optional)
- **Frontend**: TypeScript + React + Vite + Tailwind CSS
  - **Charts**: Apache ECharts (`echarts`) or Recharts (`recharts`)
  - **i18n**: `i18next` + `react-i18next` + `i18next-browser-languagedetector`
  - **Icons (STRICT REQUIREMENT)**: **Google Material Symbols** only.
    - Bundle locally via the `material-symbols` npm package (`import 'material-symbols/rounded.css'`) so icons work 100% offline with zero external CDN requests.
    - Create a reusable `<Icon name="..." />` wrapper component rendering `<span className="material-symbols-rounded">`.
    - **App & System Tray Icons**: Base the app icon and tray icon on the official Google Material Symbols SVG (`token` or `monitoring`). Generate all OS icon formats (`.ico`, `.icns`, `.png`) using `npx tauri icon`. Provide a monochrome template icon for the macOS menu bar (`iconAsTemplate: true`).
- **CI/CD & Distribution**: GitHub Actions (`tauri-apps/tauri-action`) -> GitHub Releases

---

## 3. Data Source & Parsing Rules (Local OpenCode Data)

### 3.1. Data Path Resolution Order
Automatically detect OpenCode's local data location in the following priority order, while allowing manual override in Settings:
1. User-configured custom path (persisted in local app config).
2. Environment variables: `OPENCODE_DB` (direct DB file path) or `OPENCODE_DATA` (data directory).
3. OS Default Paths:
   - **Linux**: `${XDG_DATA_HOME:-$HOME/.local/share}/opencode/opencode.db`
   - **macOS**: `~/.local/share/opencode/opencode.db` (fallback: `~/Library/Application Support/opencode/opencode.db`)
   - **Windows 11**: `%APPDATA%\opencode\opencode.db` (fallbacks: `%LOCALAPPDATA%\opencode\opencode.db`, `%USERPROFILE%\.local\share\opencode\opencode.db`)
4. **Legacy JSON Fallback**: If `opencode.db` does not exist, scan `<data_dir>/storage/message/` for JSON message files.

### 3.2. Safe SQLite Reading
- OpenCode actively writes to `opencode.db` in WAL mode (`-wal`, `-shm`).
- **CRITICAL**: Always open SQLite in **read-only mode** (`OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX`). Never mutate, lock, or write to OpenCode's database.
- Schema resilience: Inspect table columns via `PRAGMA table_info(...)` before querying so minor OpenCode schema changes do not break parsing.

### 3.3. Metrics & KV Cache Hit Rate Calculation
- Parse assistant message records from the `message` table (JSON payload in `data` column) or legacy JSON files.
- Extract per message:
  - `timestamp` (convert to local date `YYYY-MM-DD`)
  - `providerID` & `modelID`
  - `tokens.input`, `tokens.output`, `tokens.reasoning`, `tokens.cache.read`, `tokens.cache.write`
  - `cost` (optional secondary metric if present)
- **KV Cache Hit Rate Formula**:
  - Guard against double-counting depending on provider reporting (whether `input` includes `cache.read` or represents uncached input only).
  - Formula:
    $$\text{KV Cache Hit Rate (\%)} = \frac{\text{cache\_read}}{\text{total\_prompt\_tokens}} \times 100$$
  - Guard against division by zero (`total_prompt_tokens == 0` -> `0%`) and clamp to `0%–100%`.

---

## 4. Functional Requirements

### 4.1. System Tray & Window Behavior
- Launch minimized to the system tray (or show main window on first launch, then hide to tray on close).
- **Left-click tray icon**: Toggle the TokenTray dashboard window and immediately refresh local OpenCode analytics data.
- **Right-click tray icon (Context Menu)**:
  - Open TokenTray
  - Refresh Data
  - Language (submenu or open settings)
  - Check for Updates
  - Quit
- Closing the window (`X` button) hides the window to the tray instead of exiting the process.

### 4.2. Dashboard & Visualization Charts
All UI icons must use Google Material Symbols (`material-symbols-rounded`):
- **Header Controls**:
  - Date Range Filter (`calendar_today`): 7 Days, 30 Days, 90 Days, All Time, Custom.
  - Model Filter (`filter_list`): All Models or specific `provider/model`.
  - Manual Refresh (`refresh`), Language Switcher (`translate`), Settings (`settings`).
- **KPI Summary Cards**:
  - Total Tokens (`token`) — Input / Output / Reasoning breakdown
  - Overall KV Cache Hit Rate (`bolt`) — Percentage
  - Cached Tokens Saved (`database`) — Total `cache.read`
  - Top Used Model (`memory`) — Most active model in selected range
- **Visualizations**:
  1. **Daily Token Usage (Stacked Bar Chart)**: X-axis = Date, Y-axis = Tokens, stacked by Uncached Input, Cache Read, Cache Write, Output, Reasoning.
  2. **Daily KV Cache Hit Rate (Line / Area Chart)**: X-axis = Date, Y-axis = Hit Rate (0%–100%), with tooltip showing exact `cache.read / total_prompt_tokens`.
  3. **Model Usage Breakdown (Donut / Horizontal Bar Chart + Table)**: Token share, request count, and average KV cache hit rate per model.

### 4.3. Internationalization (i18n)
- Supported locales (5 languages):
  - `ko` (한국어 - Korean)
  - `en` (English)
  - `ja` (日本語 - Japanese)
  - `zh-CN` (简体中文 - Simplified Chinese)
  - `vi` (Tiếng Việt - Vietnamese)
- Auto-detect OS locale on first run; fallback to `en`.
- Persist user's manual language choice locally.
- Apply i18n to **both** the React UI and the **Rust System Tray context menu** (dynamically rebuild tray menu labels when language changes).

### 4.4. GitHub Releases & Auto-Update
- Use `tauri-plugin-updater` pointing to GitHub Releases:
  - Endpoint: `https://github.com/<OWNER>/tokentray/releases/latest/download/latest.json`
- Configure Tauri updater signing keys (`TAURI_SIGNING_PRIVATE_KEY` in GitHub Secrets, public key in `tauri.conf.json`).
- **Update Flow**:
  - Check for updates silently on startup and manually via Tray Menu / Settings (`upgrade` icon).
  - Show a localized update banner with release notes and an "Update & Restart" button.
  - Download, verify signature, install, and relaunch automatically.

---

## 5. CI/CD Workflow (GitHub Actions)
- Create `.github/workflows/release.yml` triggered on version tags (`v*.*.*`).
- Matrix build targets:
  - `windows-latest` -> `.msi`, `.exe` (NSIS)
  - `macos-latest` -> `.dmg` (aarch64 & x86_64)
  - `ubuntu-22.04` -> `.AppImage`, `.deb`
- Use `tauri-apps/tauri-action` to build, sign binaries, generate `latest.json`, and publish installers to GitHub Releases.

---

## 6. Proposed Directory Structure
```text
tokentray/
├── .github/
│   └── workflows/
│       └── release.yml          # Multi-OS build & GitHub Release + latest.json
├── src-tauri/
│   ├── icons/                   # Generated from Google Material Symbols SVG
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs               # Tauri setup, tray & updater registration
│   │   ├── tray.rs              # System tray icon & localized menu
│   │   ├── parser/
│   │   │   ├── mod.rs           # Path resolver & unified entry point
│   │   │   ├── sqlite.rs        # Read-only opencode.db parser
│   │   │   └── legacy_json.rs   # Fallback JSON storage parser
│   │   └── models.rs            # Aggregation structs (DailyStats, ModelStats)
│   ├── Cargo.toml
│   └── tauri.conf.json          # App name "TokenTray", updater endpoints & pubkey
├── src/
│   ├── main.tsx
│   ├── App.tsx
│   ├── i18n/
│   │   ├── index.ts
│   │   └── locales/
│   │       ├── ko.json
│   │       ├── en.json
│   │       ├── ja.json
│   │       ├── zh-CN.json
│   │       └── vi.json
│   ├── components/
│   │   ├── Icon.tsx             # Google Material Symbols wrapper
│   │   ├── KpiCards.tsx
│   │   ├── TokenUsageChart.tsx
│   │   ├── CacheHitRateChart.tsx
│   │   ├── ModelBreakdown.tsx
│   │   ├── UpdateBanner.tsx
│   │   └── SettingsModal.tsx
│   └── types/
│       └── analytics.ts
├── package.json
└── SPEC.md
```

---

## 7. Implementation Milestones (For AI Agent Execution)
Execute in order, verifying compilation and tests after each phase:
1. **Phase 1 - Scaffold, Icons & Tray**: Initialize Tauri v2 (`TokenTray`) + React + TypeScript + Tailwind + `material-symbols`. Add `<Icon />` component, generate app/tray icons from Material Symbols SVG (`token`), and implement system tray + hide-on-close.
2. **Phase 2 - Local Data Parser**: Implement Rust read-only SQLite parser (`opencode.db`) + legacy JSON fallback + OS path detection + unit tests with mock fixtures.
3. **Phase 3 - Analytics UI & Charts**: Wire Tauri IPC commands to React. Build KPI cards, daily stacked token chart, daily KV cache hit rate chart, and model breakdown table using Material Symbols icons throughout.
4. **Phase 4 - i18n**: Integrate `react-i18next` with all 5 locales (`ko`, `en`, `ja`, `zh-CN`, `vi`) and sync language changes to the Rust system tray menu.
5. **Phase 5 - Updater & Release Pipeline**: Configure `tauri-plugin-updater`, build the update banner UI, and create `.github/workflows/release.yml` for Windows 11, macOS, and Linux releases.