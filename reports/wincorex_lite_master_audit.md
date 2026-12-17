# WinCore X Lite — Master Audit

**Date:** 2026-12-12  
**Baseline:** package.json and Cargo.toml both report v0.0.8.  
**Scope:** Stage 1 source audit per Master Development Roadmap. No source files changed during this audit. Runtime/Windows GUI assertions are marked unverified. Security investigation is deferred per the prior instruction and roadmap ordering.

## Summary

The repository is a Tauri 2 + Rust + React/TypeScript Windows desktop app. It includes Windows system telemetry, cleanup, memory operations, a custom Win32 tray, Registry Run-key autostart, and a Zapret2 process module. Several roadmap deliverables are incomplete or disconnected in source. Existing analysis_report.md / FIX_REPORT.md / FINAL_SUMMARY.md describe cleanup UI work and claimed build results; they do not establish live Windows behavior. The prior Windows integration report remains the detailed source for window, tray, DPI, autostart, and lifecycle findings.

## Findings

### MA-01 — X close command does not exist in backend registration
**Severity: High.** `src/components/TitleBar.tsx:23-30` calls `api.windowClose()`; `src/lib/api.ts:66` invokes `window_close`; `src-tauri/src/lib.rs:167-182` does not register that command. The `CloseRequested` handler is therefore bypassed by the custom X. Impact: X does not close or hide as configured. Fix: implement/register one close path and define explicit exit-vs-hide semantics. Side effect: close-to-tray can retain a background process.

### MA-02 — Dashboard polling creates a visible blink every five seconds
**Severity: High.** `src/components/SystemDashboard.tsx:69-79` sets `isLoading(true)` on every call; lines 81-85 call it initially and every 5 seconds; lines 87-89 return null while loading. Impact: dashboard unmounts/disappears during every refresh. Fix: reserve initial loading state for first load and preserve last snapshot during refresh. Side effect: stale data remains visible if refresh fails unless age/error is surfaced.

### MA-03 — Autostart UI can diverge from actual registry state
**Severity: High.** `src/pages/SettingsPage.tsx:36-39,124-127`; `src/lib/app-context.tsx:32-38`; `src-tauri/src/storage.rs:329-364`. Storage updates preference JSON then logs and suppresses Run-key write failure. UI toggle is fire-and-forget. Impact: false “enabled” state, no actionable error. Fix: propagate registry failure, persist state transactionally, await toggle and present errors. Side effect: restricted profiles may reject settings save.

### MA-04 — Startup placement mixes physical and logical coordinates
**Severity: High.** `src-tauri/src/lib.rs:41-85,118-123`. Primary work-area/screen pixel metrics and pixel inner size are passed to `LogicalPosition`; secondary monitors and scale changes are not accounted for. Impact: offset, clipped, or wrong-monitor placement. Fix: use one Tauri monitor coordinate system, scale factor, work area, and clamp. Side effect: placement changes at non-100% DPI.

### MA-05 — Minimize-to-tray preference only affects autostart launch
**Severity: Medium.** `src-tauri/src/lib.rs:124-127,145-166`; `src-tauri/src/tray.rs:48-58`. No minimize event handling is present. Impact: normal minimize does not follow setting. Fix: implement behavior for supported window state events and preserve a restore/exit route. Side effect: differs from taskbar minimize expectations.

### MA-06 — Tray setup and icon registration errors are discarded
**Severity: High.** `src-tauri/src/lib.rs:136-141`; `src-tauri/src/tray.rs:99-123,149-172`. Detached worker result and `Shell_NotifyIconW(NIM_ADD)` return are ignored; no Explorer restart recovery was found. Impact: hidden app can become inaccessible. Fix: check/log results, handle taskbar recreation, coordinate shutdown. Side effect: retries must avoid duplicate icons.

### MA-07 — GoodbyeDPI is declared but no implementation is wired
**Severity: High.** `src-tauri/dpi-module/src/lib.rs` exports only `Zapret2Motor`; `dpi.rs` includes `MotorTipi::GoodbyeDPI` as a type, and `config.rs` defines paths/parameters, but no GoodbyeDPI motor implementation or frontend UI path was found. `src-tauri/src/lib.rs:275-279` explicitly rejects every type except Zapret2. Impact: roadmap's GoodbyeDPI feature is unsupported despite shared enum/config suggesting otherwise. Fix: either clearly mark unsupported/remove exposed promise, or implement with lifecycle, privilege, and error semantics. Side effect: adding a process integration adds support/cleanup burden.

### MA-08 — Zapret2 driver validation reports a generic error
**Severity: Medium.** `src-tauri/dpi-module/src/zapret2.rs:287-296` discards the detailed driver validation error and replaces it with `SurucuYuklemeGerekli`; driver installation/loading is not evidenced by that path. Impact: user receives generic “driver required” instead of root cause; a validated driver is not proof of loaded state. Fix: preserve exact validation/OS status and distinguish present, loaded, load-required, and failed. Side effect: OS driver status probing varies by Windows policy/build.

### MA-09 — Portable packaging command references absent script
**Severity: High.** `package.json:15` points to `scripts/package-portable.ps1`; root listing contains no `scripts/` directory or script. Impact: advertised portable packaging command cannot execute from this checkout. Fix: restore/add script or remove command and document artifact workflow. Side effect: portable data layout and marker conventions must match storage behavior.

### MA-10 — Updater API wrappers have no registered implementation
**Severity: Medium.** `src/lib/api.ts:61-62` invokes `get_updater_config` and `open_external_url`; `src-tauri/src/lib.rs:167-182` registers neither. `tauri.conf.json:39-41` disables updater artifacts. Impact: callers cannot use these wrappers; release update flow is absent. Fix: implement intended commands and updater mechanism or remove dead façade/types. Side effect: update signing and endpoint operations require release configuration.

### MA-11 — Dashboard omits roadmap metrics
**Severity: Medium.** Backend snapshot includes CPU and uptime (`src-tauri/src/system.rs:28-35,141-151`) but `SystemDashboard.tsx:98-136` displays RAM, fixed disks, and health only. Impact: CPU and uptime requested by roadmap are not visible. Fix: add compact cards/values without exceeding fixed window constraints. Side effect: horizontal crowding and localization may require layout adjustment.

### MA-12 — Settings and context have persistence/error lifecycle gaps
**Severity: Medium.** `src/lib/app-context.tsx:41-46` does not catch initial `getPreferences()` failure or reset readiness; `SettingsPage.tsx:36-39` does not await field saves. Theme is applied in frontend effect, but native always-on-top is only applied by backend `save_preferences` (`lib.rs:233-242`) and errors from the checkbox are not shown. Impact: indefinite loading or stale UI and silent native setting failure. Fix: explicit loading/error state, serialize settings writes, surface command failures. Side effect: controls may need temporary disabled state during save.

### MA-13 — Window-control façade and configured window behavior conflict
**Severity: Medium.** `src/lib/api.ts:64-68` exposes minimize/maximize/close/always-on-top commands absent from Rust registration; `tauri.conf.json:17-25` disables maximize/resizing and current `TitleBar.tsx` only exposes X. Impact: future controls would fail; maximize cannot comply with fixed-size configuration. Fix: remove dead wrappers or register only intended supported actions. Side effect: resizable layout changes if roadmap later enables resizing.

### MA-14 — Windows compatibility and installer behavior are not validated
**Severity: Medium.** `src-tauri/tauri.conf.json:58-69` configures silent WebView bootstrapper and per-machine NSIS install; no supported build/architecture matrix was found. Windows-specific registry/Win32 and PowerShell assumptions span `Cargo.toml`, `system.rs`, and `powershell.rs`. Impact: offline, managed, LTSC, ARM64, and constrained installations remain unverified. Fix: state minimum OS/runtime prerequisites and maintain Windows 10/11 matrix. Side effect: declared support may narrow.

### MA-15 — Service integration is not an app lifecycle feature
**Severity: Informational.** Service terms/types exist in rollback and PowerShell cleanup paths, but app entry point is a GUI Tauri builder (`src-tauri/src/main.rs:3-5`) and no SCM service host was found. Impact: no service-backed guarantee across logoff. Fix: document as absent unless explicitly implemented. Side effect: adding service support changes install, privilege, and uninstall requirements.

### MA-16 — Custom tray lifecycle uses an unowned blocking thread
**Severity: Medium.** `src-tauri/src/lib.rs:136-141` detaches thread; `src-tauri/src/tray.rs:151-173` blocks on GetMessage and only deletes icon after loop. Impact: shutdown and Explorer restart lifecycle depend on process teardown. Fix: own worker handle, signal shutdown, guarantee icon removal, surface loop errors. Side effect: shutdown synchronization must avoid deadlocks.

### MA-17 — Dashboard error handling hides failures
**Severity: Low.** `SystemDashboard.tsx:69-78` swallows snapshot errors and then removes dashboard because snapshot can be null/loading. Impact: a blank dashboard is indistinguishable from transient backend failure. Fix: retain last good data and display concise stale/error status. Side effect: stale metrics must be clearly identified.

### MA-18 — Menu collision report is not reproduced by current source structure
**Severity: Informational.** `Sidebar.tsx:33-90` has only static navigation and a collapse toggle; no dropdown/menu overlay implementation was found. `App.tsx:34-62` renders one page from a switch. Impact: source review cannot locate an overlapping menu lifecycle defect as described in roadmap; issue needs visual/runtime reproduction before targeted changes. Fix: capture affected route/state and reproduce on UI before changing z-index/overflow. Side effect: speculative CSS changes may regress layout.

## Feature inventory

- **Window/tray:** custom Win32 tray plus Tauri window; see prior `wincorex_lite_windows_integration_audit.md` for detailed coordinates, close/autostart, notifications, UAC, permissions, and process lifecycle findings.
- **System telemetry:** backend gathers CPU/RAM/disk/uptime; dashboard renders subset, polls every 5s and currently hides while polling.
- **Cleanup/memory:** React commands route through Tauri `invoke`; Rust cleanup scripts use PowerShell. Existing reports describe earlier cleanup freeze fixes, but no runtime verification was performed for this audit.
- **DPI modules:** Zapret2 implementation exists. GoodbyeDPI has enum/config constants but no engine or command support. Driver check failure detail is collapsed.
- **Installer:** NSIS per-machine with silent WebView bootstrapper; uninstall hook removes HKCU Run value and supports retaining settings/history. Portable script absent.
- **Updater:** UI API/types exist without backend registered commands; updater artifacts disabled.
- **Logging:** DPI logger exists; several platform integration paths discard errors. The general audit did not execute code or inspect live logs.
- **Dependencies:** pinned lockfiles are present; no dependency changes were made.

## Stage 1 status

**PASS (source inspection), with runtime validation outstanding.** Full source inventory and roadmap feature paths were reviewed at code level. No tests/builds were run in this stage. Detailed security investigation remains deferred, as previously requested. Findings prioritize Stage 2 interface fixes: X-close wiring, dashboard blinking, and settings feedback. Menu overlap remains unverified and needs reproduction.
