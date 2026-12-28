# WinCore X New ÔÇö AGENTS.md

## Project Overview
Fork of WinCore X v0.79.0, performance-focused for gaming and FPS. Separate copy from original WinCore X.

## Permanent Rules
- **Preservation**: Do not touch user data, preferences.json, history.json, rollbacks.json or backups. Preserve rollback and backup infrastructure, admin checks, consent checks, PowerShell template validation, path canonicalization, Recycle Bin confirmation and AppX protected-package rules.
- **Version sync**: Keep version synchronized across package.json, Cargo.toml, tauri.conf.json, vite.config.ts and Rust app_version.
- **No BAT files**: All scripts must use PowerShell.
- **WinCore X Lite separation**: Keep WinCore X Lite completely separate. Do not modify the original WinCore X project or WinCore X Lite.
- **Small sequential stages**: Use small, sequential development stages. Avoid unnecessary rereading of previously verified files. Never invent missing documentation or project history.
- **Do not invent history**: AGENTS.md and CHANGELOG.md must reference only actual changes. Do not invent earlier history or project details.
- **Turkish and English**: Keep Turkish and English languages available.
- **Dark and light themes**: Keep both themes supported.

## Fork Identity
- Identifier: `com.wincorex.new`
- Version: `0.79.14` (must sync across package.json, Cargo.toml, tauri.conf.json, vite.config.ts, Rust app_version)
- v0.79.11 ÔÇö Final delivery of the optional FPS Optimize startup/service steps enhancement with all fixes from 0.79.10 (deterministic sort, multi-line confirmation enumeration, running-service note, no raw backend error in load failure, two new startup_features unit tests, 147 total) issued as the single clean versionÔåÆbinary mapping (4,626,432 bytes, SHA-256 `C076F7C217F0B3CFB246739B10E576310E60593205A412B15046B1B66A53280E`); 0.79.10 delivered as `2F18CA8A...365CD3F`; version sync to 0.79.11; all existing 145 tests preserved and 2 new ones added without regression.
- App name: `WinCore X New`
- Desktop location: `C:\Users\DedXecs\Desktop\WinCore X New`

## Screen Structure
- Main screens: Dashboard, Optimization (merged Clean + Startup + Services + Memory), Power Mode, XecDPI (simplified), Settings.
- Hidden under Advanced only: Security (Firewall and Defender), History (rollback visibility).
- Removed from UI: Privacy and AI, Applications, Personalization, DNS as separate screen, Tools and Repair as separate screen.
- Backend modules for removed screens must not be deleted; first propose UI removal and safe cleanup sequencing.

## XecDPI (EMYDPI only)
- Works only with a user-installed official EMYDPI; WinCore X bundles no EMYDPI files and never creates or calls BAT files.
- Shows EMYDPI installed/not-installed status, one enable/disable control, service selection (Discord, Roblox, Wattpad), automatic method and clear status.
- Official Releases guidance is shown when EMYDPI is not installed; admin notice, port 443 warning and TR/EN consent modal are preserved.
- Service status, service name, install folder, configured services and port 443 owner live only behind a collapsed Advanced disclosure gated by `xecdi.advanced`.
- Configuration is read from and written to `%ProgramFiles%\EMYDPI\service.conf` (mode auto); previous config is backed up and recorded for rollback. Legacy rollback entries stay readable but report unsupported when executed.
- Startup animation: main window appears immediately with at most a 240 ms fade; no overlay, and no fade under `prefers-reduced-motion`.
- Startup sound: quiet three-note Web Audio API chime (392, 493.88, 587.33 Hz, peak gain 0.018, ~740 ms), controlled by the Startup sound toggle persisted in preferences.

## Power Mode
- One-click FPS Optimize is limited to the two verified rollback-backed steps (`set_game_mode` + `set_visual_effects`, both `RollbackAction::RegistryFiles`) and is gated by `power_mode.fpsOptimize` (Game + Advanced only). Startup items and service startup types now have rollback support (`RollbackAction::StartupItem`, `RollbackAction::ServiceStartup`), but they are still not auto-added to the one-click action; any future inclusion must be explicitly user-selected, non-critical and previewed. `control_service` (start/stop/restart) records no rollback because its inverse is ambiguous.
- Power plan selection with restore of previous scheme.
- Game mode and GPU-related registry tweaks only if a real supported key exists and is backed up.
- Safe startup and service actions with rollback.
- Any existing real performance tweak from tweaks.rs.
- Remove fake or unsupported items such as invented GPU priority selectors.
- Do not include unrelated network resets or privacy and personalization items.

- Heading, sidebar and section-card icons use the shared `src/components/icons/WinCoreIcons.tsx` family (`IconBadge`, teal active highlight, reduced-motion fallbacks); keep new headers and cards on this family rather than ad-hoc icon boxes.

## Build Pipeline
- Stage 1: Copy source, update versions and identifier, npm install, npm run build, cargo test.
- Stage 2: UI simplification, profile adjustments.
- Stage 3: UI simplification (sidebar/routing), startup animation/sound, replace-exe.ps1 fix, version bump, verification.
- Stage 4: Power Mode, XecDPI simplification, profile/route behavior, startup sound compatibility, version sync, build verification.
- Do not use `--force` git commands.

## History
- v0.79.0 ÔÇö Fork initialization (this file).
- v0.79.6 ÔÇö XecDPI replaced with EMYDPI-only UI/backend; legacy bundled artifacts and resource mapping removed; unified teal-accent icon system applied to sidebar, page headers and section cards; startup chime/fade corrected; version sync and Desktop EXE rebuild (4,612,096 bytes, SHA-256 `0422D03...92F3`).
- v0.79.7 ÔÇö XecDPI port 443 classification fix plus FPS Optimize refinement in one unified 0.79.7 build: backend classifies 443 listeners PID/path-based as free/own/foreign/own_stale; UI warns only from backend foreign conflicts (port443_busy_by informational), shows own_stale notice and bounded settle poll; FPS Optimize keeps only the two rollback-backed steps with clearer TR/EN 2-step confirmation, step-labeled partial failure, real post-action state refresh and Advanced-only History link; `cargo test` 140 passed, 0 failed; Desktop EXE 4,615,680 bytes, SHA-256 `9E1F2F52E81E3703C4C4FD688514AE23582981957F172550670D01FA309315EF` (backup `WinCore X New.exe.bak_20261227_094835`).
- v0.79.8 ÔÇö Test-count reconciliation (155 at fork init incl. 30 legacy GoodbyeDPI/Zapret `dpi.rs` tests ÔåÆ 131 at v0.79.6 EMYDPI-only rewrite ÔåÆ 138 after port-443 classifier tests ÔåÆ 140 after two `storage.rs` tests); real rollback for startup item Approved state (`RollbackAction::StartupItem { name, location, enabled }`) and service startup type (`RollbackAction::ServiceStartup { name, startup_type }`), with prior-state capture via `startup_features::items()`/`services()`, fail-closed missing-item/service handling, validated restore through existing `set_item`/`set_service_startup`, scope-based admin requirement, `latest_rollback` kinds `startup`/`service_startup`, and old `rollbacks.json` entries still readable; one-click FPS stays exactly the 2 verified rollback-backed steps with `power_mode.fpsOptimize` gating and TR/EN 2-step confirmation; fork hygiene removed untracked stale `.sig` files, empty `target/release/bundle/nsis`, and stale output logs; `cargo test` 145 passed, 0 failed; Desktop EXE 4,624,384 bytes, SHA-256 `306B0DD1BC1A3D00DB7AD4BD89E0D1873AC06F40736F9A84B24FE6EAC516F759` (backup `WinCore X New.exe.bak_20261227_095810`).
- v0.79.9 ÔÇö Single clean artifact for version mapping (0.79.8 had been built twice with different binaries, pre-rollback and rollback-enabled) with startup-item/service-startup rollback and fork hygiene already present; FPS Optimize unchanged at exactly 2 verified steps; version sync to 0.79.9 across package.json, package-lock.json, Cargo.toml and Cargo.lock; `cargo test` 145 passed, 0 failed; Desktop EXE 4,624,384 bytes, SHA-256 `225417A55BEDF1DAD43E795475833EB7B0DB2AA4B9912AC59EAA9353BAB41CE4` (backup `WinCore X New.exe.bak_20261227_135404`, previous 0.79.8 hash `306B0DD1...16F759`); no BAT/installer/portable/`.sig`/bundle leftovers.
- v0.79.10 ÔÇö FPS Optimize optional user-selected steps (Game/Advanced profiles via existing `power_mode.fpsOptimize`; Personal unchanged): core 2 steps stay unchanged and always run first; below them the FPS tab lazy-loads `api.startupItems()` and `api.services()` and offers only currently enabled startup items (target disabled; key `location|name`) and currently `Automatic`/`AutomaticDelayedStart` services (target Manual only, never Disabled; key `name`). Selections default empty, clear after run and reload; load failure shows inline retry and leaves core steps usable. Rows show currentÔåÆtarget, per-row attention risk, admin badge (machine startup scopes and all services) and rollback note; confirmation enumerates steps 1/2 plus each selected item/service, computes `requiresAdmin`, uses risk attention and backupSupported true. Execution remains sequential continue-on-error (core, startup, services) through existing `api.setStartupItem`/`api.setServiceStartup` only ÔÇö no new Rust commands, variants or `control_service` ÔÇö so each success records its own `StartupItem`/`ServiceStartup` rollback via existing backend; partial-failure toast reports X/Y plus failed labels. Stale comment fixed. TR/EN keys added; existing FPS texts now say 2 core steps plus N selected. Version sync 0.79.10 in package.json, package-lock.json, Cargo.toml, Cargo.lock; `cargo test` 145 passed, 0 failed; Desktop EXE 4,625,920 bytes, SHA-256 `2F18CA8A7A8A32A7DF3DCE14C938708E7E3F8FA3E9B7C33A7D48FC82F365CD3F` (modified 2026-12-27 14:03:43, ProductVersion 0.79.10; backup `WinCore X New.exe.bak_20261227_140346` is 0.79.9 hash `225417A5...41CE4`); original `WinCore X.exe` untouched; no BAT/installer/portable/`.sig`/bundle leftovers.
- v0.79.11 ÔÇö Verification fixes to the 0.79.10 optional FPS steps (explicit deterministic sort of selected startup items by location+name and services by name; multiline confirmation enumeration; running-service note in confirmation; no raw backend message in the optional-section load error) plus two new `startup_features` validation tests (147 total); issued as 0.79.11 so one version maps to one binary, since 0.79.10 was already delivered (`2F18CA8A...365CD3F`).
- v0.79.12 ÔÇö Stage 12A: quick selection bar (Standard/Minimal/Advanced/Clear buttons, pre-check only, never auto-apply) and Essential Tweaks section (6 verified registry-backed settings with real rollback: Telemetry Disable, Dark Mode System, Dark Mode Apps, Show File Extensions, Show Hidden Files, Enhance Pointer Precision, Sticky Keys). Core 2 FPS steps (Game Mode + Visual Effects Performance) always run first; optional selections empty by default; Apply requires confirmation; individual undoable History entries; Personal profile hides FPS tab; cargo test 147 passed, 0 failed; Desktop EXE rebuilt; version bump 0.79.11ÔåÆ0.79.12 in package.json, package-lock.json, Cargo.toml, Cargo.lock; tauri.conf.json and vite.config.ts remain derived and synced.
- v0.79.13 ÔÇö Stage 12B recovery: Advanced CAUTION collapsed section delivered in the Optimization gaming/FPS tab with 6 taskbar/explorer tweaks (taskbar_alignment, taskbar_autohide, taskbar_search, taskbar_widgets, explorer_open_this_pc, explorer_compact_view), Stage 12A quick-bar/Essential restored, i18n TR fixes for darkModeSystem/darkModeApps/stickyKeys, identifier synced to `com.wincorex.new`, lockfiles synced to 0.79.13; `cargo test` 155 passed, 0 failed; Desktop EXE 4,792,832 bytes, SHA-256 `6D68A2D9577EE718BF8501C502540149A3613B60F2BC4B68260822B8C0441C07` (differs from 0.79.12 `391B086B...635E72`); original `WinCore X.exe` untouched (4,768,768 bytes, `A23AB7B5...7500E5D`). Known gap from the revert: legacy DPI code/tests in `dpi.rs` remain (30 of the 155 tests) and were not deleted in this stage.
- v0.79.14 ÔÇö Recovery Stage A: simplified UI/profile gating restored ÔÇö Privacy, Applications, Personalization, DNS and Tools removed from sidebar, routing and all profiles; Memory merged into Optimization as its `memory` section; Security/History Advanced-only; Power Mode (`power_mode`, Game+Advanced) routes to the Optimization FPS/gaming tab; unknown/disallowed routes fall back to Dashboard; Stage 12A/12B FPS behavior unchanged; two stale profile-consistency tests in `apps.rs`/`privacy.rs` updated to assert the removed pages are unregistered (no tests deleted); version 0.79.14 synced across package.json, package-lock.json, Cargo.toml, Cargo.lock (tauri.conf.json/vite.config.ts derived); `cargo test` 155 passed, 0 failed; Desktop EXE 4,772,864 bytes, SHA-256 `BCB3AF3824E403B7D6217523CC446A501A274103D8971B22CBE6B38481062D86` (differs from 0.79.13 `6D68A2D9...441C07`); original `WinCore X.exe` untouched (4,768,768 bytes, `A23AB7B5...7500E5D`). XecDPI, startup animation/sound and icons untouched in this stage; legacy DPI terms pre-exist and were not newly introduced.

- v0.79.16 — Recovery Stage C: icon verification TR fix and dashboard quick action cleanup — fixed wrong Turkish translation startup_sound to BaÅŸlangıç Sesi, dashboard quickDns removed (dns removed from all profiles), dashboard quickHistory gate Advanced-only preserved, WinCoreIcons family verified consistent, .wc-page-title and .wc-section-title heading styles confirmed, Stage B startup behavior unchanged
- v0.79.15 — Recovery Stage B: startup experience overhaul — blocking boot overlay removed; window appears immediately with at most 250ms non-blocking fade; prefers-reduced-motion skips overlay entirely; soft startup chime via Web Audio API (2 notes: 392→523 Hz, smooth attack, exponential fade-out, gain 0.018, ~650ms total); startup_sound_enabled preference added default true in Rust AppPreferences (serde `#[serde(default = "default_true")]`) and frontend `defaultPreferences`; Settings page shows TR/EN toggle; turning off stops chime and persists in preferences.json. New Desktop EXE SHA-256 `513BA01511ACED7F4D58ECD16F40EF9108C287085664A31EEB979C67E57DC167`; `cargo test` 155 passed, 0 failed.

## Permanent Anti-Revert Protection (Step 0)
- The following git commands are **forbidden** in this fork unless the user explicitly asks for them in the current message: `git restore`, `git checkout -- .`, `git reset`, `git reset --hard`, `git reset --soft`, `git reset --mixed`, `git clean`, `git clean -fd`, `git clean -x`, `git stash`, `git stash drop`.
- Only read-only git commands are allowed by default: `git status`, `git diff`, `git log`, `git reflog`, `git show`, `git ls-files`, `git branch --list`.
- Every development stage must start and end with a local commit so uncommitted work is never lost.
- This fork has no git remote on purpose; local commits are the canonical history. Do not push and do not add a remote unless the user explicitly asks.

## Permanent Anti-Revert Protection (reaffirmed, Stage 12A recovery)
- Forbidden unless explicitly requested in the current user message: `git restore`, `git checkout -- .`, `git reset`, `git reset --hard`, `git reset --soft`, `git reset --mixed`, `git clean`, `git clean -fd`, `git clean -x`, `git stash`, `git stash drop`.
- Allowed by default (read-only): `git status`, `git diff`, `git log`, `git reflog`, `git show`, `git ls-files`, `git branch --list`.
- Every stage begins and ends with a local commit; no remote exists on purpose and local commits are canonical history.


