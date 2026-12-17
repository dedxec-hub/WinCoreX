# WinCore X Lite — Windows Integration Audit

**Date:** 2026-12-12  
**Scope:** Read-only source review of Windows integration and frontend-to-Rust execution paths. No tests, builds, registry reads/writes, or system changes were performed.

## Executive summary

The app is a Tauri 2 / Rust Windows desktop application. Static source supports Windows-native windowing, HKCU Run-key autostart, a custom Win32 notification-area icon/message loop, PowerShell-based administrative elevation, and Windows system/process APIs.

**Critical integration defect:** the visible frontend close button invokes the Tauri command `window_close`, but Rust registers no such command. The actual close-request handler therefore does not run for this button. The same API façade advertises minimize/maximize commands absent from Rust registration. The current shell has no minimize or maximize controls, and its non-resizable/non-maximizable config means maximize is intentionally unavailable.

**High-priority behavior issues:** registry autostart failure is logged and swallowed after the preference JSON has already been updated, leaving UI preference state inconsistent with actual startup behavior. Startup positioning combines primary-monitor Win32 physical-pixel coordinates with Tauri logical coordinates and uses primary-monitor metrics, so DPI and multi-monitor placement can be wrong. Minimize-to-tray preference is only consulted during `--autostart` startup; ordinary minimization has no custom interception.

The repository's available audit documents (`analysis_report.md`, `FINAL_SUMMARY.md`, `FIX_REPORT.md`) concern a cleanup confirmation freeze and code-level feature claims. They are not a completed UI/UX audit. Their explicit limitation—that real GUI positioning, tray, and autostart behavior was not manually verified—is retained as context. No separate completed UI/UX audit artifact was found.

## Findings

### WCI-01 — Visible close control invokes an unregistered native command

- **Severity:** High
- **Files/lines:** [src/components/TitleBar.tsx](../src/components/TitleBar.tsx#L23), [src/lib/api.ts](../src/lib/api.ts#L64), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L167)
- **Root cause:** The title bar's only window control calls `api.windowClose()`, which invokes `window_close`. Rust's invoke handler registers neither `window_close` nor `window_minimize`, `window_toggle_maximize`, or `window_set_always_on_top`; it registers only `window_show` and `window_hide` for window control.
- **Source evidence:** TitleBar lines 23–30 call the API; api.ts lines 64–68 name four native commands; lib.rs lines 167–182 enumerate registered commands and omit those four. tauri.conf.json lines 23–25 disables maximize but allows close. With decorations disabled (line 26), the app supplies a custom X rather than a native title-bar close control.
- **Frontend→Rust path:** TitleBar X → api.windowClose → Tauri invoke(`window_close`) → no registered command → rejected invoke. The `WindowEvent::CloseRequested` behavior in lib.rs lines 145–166 only applies when an actual native close request occurs, not this failed invoke.
- **User impact:** The visible X is expected to close or hide to tray, but instead likely reports an unhandled rejected promise and leaves the app running. This also makes the documented close-to-tray preference unreachable through the visible X.
- **Recommended fix:** Register and implement the window commands used by the frontend, or replace the frontend call with an implemented native close-request mechanism. Ensure close behavior is routed through one source of truth and handles invocation failures in the UI.
- **Potential side effects:** Wiring close correctly will make the close-to-tray setting effective and can keep background work alive when enabled. A true exit must also terminate the tray loop/icon and any child operations according to a deliberate shutdown policy.

### WCI-02 — Minimize and maximize API surface is disconnected from Rust

- **Severity:** Medium
- **Files/lines:** [src/lib/api.ts](../src/lib/api.ts#L64), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L167), [src-tauri/tauri.conf.json](../src-tauri/tauri.conf.json#L17)
- **Root cause:** Frontend API wrappers exist for minimize and toggle-maximize, but corresponding commands are absent from the invoke handler. Current TitleBar does not render either control. Tauri config sets `maximizable: false` and `resizable: false`.
- **Source evidence:** api.ts lines 64–66; lib.rs command list lines 167–182; config width/height and resize flags at lines 17–25; TitleBar lines 22–31 renders only X.
- **Frontend→Rust path:** Any caller of windowMinimize/windowToggleMaximize → invoke names absent from handler → command-not-found failure. No present UI caller was found for these two wrappers.
- **User impact:** Minimize/maximize functions are unusable if later exposed; maximize is also contradictory to the current fixed-size window configuration. Keyboard/taskbar minimization remains native default behavior.
- **Recommended fix:** Remove unused wrappers or register supported commands; decide product behavior consistently with the fixed-size window.
- **Potential side effects:** Enabling maximize/resizing changes layout assumptions in the fixed-size dashboard. Adding minimize interception may change expected taskbar behavior.

### WCI-03 — Autostart registry errors are hidden and settings can diverge

- **Severity:** High
- **Files/lines:** [src/pages/SettingsPage.tsx](../src/pages/SettingsPage.tsx#L36), [src/lib/app-context.tsx](../src/lib/app-context.tsx#L32), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L233), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L329)
- **Root cause:** Saving preferences writes the preference JSON and updates in-memory preferences before attempting the HKCU Run-key change. Registry errors are logged with `eprintln!` and discarded; save_preferences returns success anyway. The UI toggle calls patch without awaiting/catching its rejected promise.
- **Source evidence:** SettingsPage lines 36–39 fire-and-forget; app-context lines 32–38 await backend then update local state, but rethrow generic error; storage lines 329–345 update memory, persist JSON, then log autostart failure and return Ok; storage lines 348–364 write/delete HKCU Run value.
- **Frontend→Rust path:** Settings checkbox → patch(`autostart`) → updatePreferences → api.savePreferences → invoke(`save_preferences`) → Storage::save_preferences → apply_autostart → HKCU Run. Error is swallowed in Rust. If JSON persistence itself fails, frontend patch has a rejected promise with no local feedback handler.
- **User impact:** UI can claim autostart is on while Windows has no Run value, or off while an old value remains. HKCU policy/permissions, malformed profile paths, or registry errors are not surfaced.
- **Recommended fix:** Make registry operation failure part of command result and update persisted/in-memory/UI preference only after both operations succeed, or expose separate effective-state/error state. Await toggle saves and show errors. Reconcile stored preference against Run-key state at startup.
- **Potential side effects:** Returning registry errors may make settings saves fail in managed/restricted profiles. Startup reconciliation needs care not to overwrite policy-managed values or other product entries.

### WCI-04 — Startup placement mixes coordinate systems and ignores monitor selection

- **Severity:** High
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L41), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L60), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L74), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L80), [src-tauri/tauri.conf.json](../src-tauri/tauri.conf.json#L17)
- **Root cause:** `SystemParametersInfoW(SPI_GETWORKAREA)` returns primary-monitor work-area coordinates; fallback `GetSystemMetrics(SM_CXSCREEN/SM_CYSCREEN)` is also primary-display oriented. Those values are cast to f64 and combined with `inner_size()` pixels, then passed as `LogicalPosition`. Logical and physical units differ under DPI scaling.
- **Source evidence:** lib.rs lines 51–71 read Win32 coordinates/metrics; lines 74–85 subtract inner size then call set_position(LogicalPosition); setup calls this once at lines 118–123. Window is 456×664 configured at tauri.conf lines 17–20.
- **User impact:** At non-100% scaling, window can be offset, clipped, or placed with excessive margins. On multi-monitor desktops it targets the primary monitor, may compute invalid coordinates for secondary layouts, and never adapts after display/DPI changes. Fallback can place beneath taskbar because it uses full screen metrics.
- **Recommended fix:** Choose a monitor explicitly (typically current/primary work area), use Tauri monitor APIs and a single coordinate unit throughout, account for scale_factor, clamp to that monitor's work area, and recompute on relevant display/DPI changes.
- **Potential side effects:** Correct logical-coordinate calculations can change placement on existing 100%-scale installations. Monitor choice should avoid moving a user's intentionally positioned window unexpectedly if persistence is later added.

### WCI-05 — Minimize-to-tray preference does not intercept normal minimization

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L124), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L145), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L48), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L20)
- **Root cause:** `minimize_to_tray` is read only in startup handling when `--autostart` is present. No `WindowEvent::Resized`/minimized interception exists; the tray toggle only toggles visibility.
- **Source evidence:** lib.rs lines 124–127 hide on autostart plus minimize preference; CloseRequested is the only handled window event at lines 145–166; tray.rs lines 48–58 toggles hide/show, not minimize events.
- **Frontend→Rust path:** Settings toggle persists preference via WCI-03 path. On later `--autostart` launch, lib.rs reads it and hides window. On user minimizing the regular window, no preference-dependent behavior is implemented.
- **User impact:** Setting label implies standard minimization will go to tray, but manual minimize does not. It may also be inaccessible at startup if the tray failed to register (see WCI-06).
- **Recommended fix:** Implement and document the intended minimize behavior using supported Tauri/Windows state events; preserve restore/focus behavior and avoid treating hide and minimize as interchangeable.
- **Potential side effects:** Intercepting taskbar/minimize actions can surprise users who expect a taskbar button. Ensure an accessible restore/exit route.

### WCI-06 — Tray initialization and Win32 failures are ignored

- **Severity:** High
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L136), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L77), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L129)
- **Root cause:** Tray setup runs on a detached thread and its Result is discarded. `Shell_NotifyIconW(NIM_ADD)` result is ignored. No retry/recreation handling is present for Explorer restart/taskbar recreation; exit cleanup only occurs if the message loop exits normally.
- **Source evidence:** lib.rs lines 136–141 spawn and discard result; tray.rs lines 99–123 check class/window creation; lines 149–150 ignore NIM_ADD result; lines 151–172 message loop and NIM_DELETE.
- **User impact:** App can run hidden after close/autostart without a usable tray icon; transient shell failures are silent. Explorer restart may leave tray integration absent until app restart.
- **Recommended fix:** Propagate/log tray setup errors to UI/logging, check Shell_NotifyIconW return, handle TaskbarCreated and re-add icon, and make tray lifecycle tied to app shutdown.
- **Potential side effects:** Retrying/recreating may briefly duplicate icons unless existing icon state is tracked. Surfacing a tray failure requires a non-tray recovery path.

### WCI-07 — Tray message loop can outlive or fail independently of application lifecycle

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L136), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L151), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L172)
- **Root cause:** A detached thread owns a blocking GetMessageW loop. App exit is requested through app.exit(0), while the tray thread is not explicitly signaled with WM_QUIT; icon deletion is after loop termination. Conversely, GetMessageW error (-1) silently breaks and removes icon while app continues.
- **Source evidence:** lib.rs thread::spawn lines 139–141; tray.rs lines 153–160; cleanup NIM_DELETE lines 172–173; menu exit app.exit lines 244–245.
- **User impact:** Tray icon/thread cleanup depends on runtime/process teardown behavior rather than explicit lifecycle coordination; a loop error can silently remove tray access while app remains open.
- **Recommended fix:** Own and signal the tray worker during app exit, guarantee icon deletion, and report loop errors. Add explicit idempotent shutdown.
- **Potential side effects:** Shutdown signaling must not block UI exit or deadlock while menu callback is active.

### WCI-08 — App data falls back to shared temporary directory

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L251), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L261), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L268)
- **Root cause:** Normal storage uses Tauri app_data_dir; failure falls back to executable directory for portable mode, then a fixed `%TEMP%\WinCoreX-Data` path if directory creation fails. The temp fallback is shared per Windows user and not guaranteed to be persistent/private.
- **Source evidence:** storage.rs lines 254–275 select executable/app data and fallback; from_dir reads preferences/history/rollbacks in lines 278–298.
- **User impact:** Settings/history/backups can unexpectedly move to temporary storage and may be cleared by cleanup/reboot. Multiple installations under one profile can collide in the same temp directory.
- **Recommended fix:** Keep fallback under a user-scoped app-data location, fail visibly if unavailable, and report the effective storage location. Ensure ACL expectations match data sensitivity.
- **Potential side effects:** Failing startup on inaccessible app data reduces availability in locked-down profiles; migration may be needed for existing temp-fallback data.

### WCI-09 — File replacement is not atomic and can lose preferences on interrupted writes

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L647)
- **Root cause:** JSON writing uses a fixed `.tmp` sibling and removes the old destination before renaming the temporary file.
- **Source evidence:** storage.rs lines 652–661: write temp, remove existing target, rename temp.
- **User impact:** Crash/power loss between removal and rename can leave no valid preferences/history; concurrent writers can collide on the same temp path.
- **Recommended fix:** Write unique temp file, flush/sync as needed, then use platform-appropriate atomic replacement while preserving old file on failure.
- **Potential side effects:** Windows replacement semantics differ when destination is open; recovery/backup strategy may be needed.

### WCI-10 — UAC cancellation and process timeouts can leave temporary files or child processes

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/powershell.rs](../src-tauri/src/powershell.rs#L133), [src-tauri/src/powershell.rs](../src-tauri/src/powershell.rs#L165), [src-tauri/src/powershell.rs](../src-tauri/src/powershell.rs#L231)
- **Root cause:** Elevated launch writes scripts/output into a UUID temp folder and starts a nested PowerShell with `Start-Process -Verb RunAs -Wait`. Timeout handling is delegated to run_and_wait; explicit cleanup is visible on that error branch, but not on all spawn/IO failure paths. Parent timeout does not establish process-tree termination for the elevated child.
- **Source evidence:** powershell.rs lines 165–216 create/write temp files; lines 220–245 launch and wait; lines 235–240 cleanup on wait error, lines 243–263 read/delete normal result. UAC cancellation maps to a structured error only when status file is absent and outer output matches cancellation markers.
- **User impact:** UAC prompt cancellation can be reported inconsistently across Windows/PowerShell language versions; failures before the guarded wait/read path can leave per-operation temp directories. Timed-out nested operations may continue after UI reports timeout.
- **Recommended fix:** Use a robust elevation result channel, cleanup with RAII on every path, and manage child process trees/job objects or explicitly reconcile operation state after timeout.
- **Potential side effects:** Killing process trees can interrupt PowerShell cleanup or rollback operations; timeout policy must be operation-aware.

### WCI-11 — Windows version compatibility is implicit, not bounded or verified

- **Severity:** Medium
- **Files/lines:** [src-tauri/tauri.conf.json](../src-tauri/tauri.conf.json#L58), [src-tauri/Cargo.toml](../src-tauri/Cargo.toml#L20), [src-tauri/src/system.rs](../src-tauri/src/system.rs#L405)
- **Root cause:** Bundle config specifies NSIS and silent WebView2 bootstrapper, but no minimum Windows version, architecture, or WebView2 runtime fallback is documented in source. Runtime behavior also assumes Windows PowerShell, Win32 registry, Shell APIs, and WebView2.
- **Source evidence:** tauri.conf lines 58–61; Windows-specific winreg/windows-sys dependencies in Cargo.toml lines 30–40; system.rs uses Windows version registry at lines 405–447.
- **User impact:** Windows 10 vs 11, LTSC/server images, offline installs, restricted WebView2 installation, ARM64, and managed environments are not demonstrated to be supported from source alone.
- **Recommended fix:** State tested OS/build and architecture matrix, declare installer/runtime prerequisites, and provide a clear WebView2 prerequisite failure path.
- **Potential side effects:** Narrowing declared support can affect distribution reach; bundling a runtime increases installer size and servicing responsibilities.

### WCI-12 — Windows notifications are not implemented as OS notifications

- **Severity:** Low
- **Files/lines:** [src-tauri/Cargo.toml](../src-tauri/Cargo.toml#L20), [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L167)
- **Root cause:** No notification plugin/API or Windows toast integration is present in dependencies or registered commands. Existing frontend toast provider is in-app UI.
- **Source evidence:** Cargo dependency list has process and single-instance plugins but no notification plugin; command handler list does not expose notification commands. UI toast implementation is local React presentation.
- **User impact:** Notifications are not delivered when the window is hidden or app is backgrounded; users may interpret in-app toasts as system notifications.
- **Recommended fix:** If background OS notifications are a product requirement, implement Windows toast support and permission/activation handling; otherwise label current messages as in-app only.
- **Potential side effects:** OS toast activation, app identity/shortcut registration, Focus Assist, and per-user settings affect delivery.

### WCI-13 — No Windows service integration is evidenced

- **Severity:** Informational
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L88), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L76)
- **Root cause:** App is initialized as a GUI Tauri process and tray worker, not a Windows service. Service-related rollback data and PowerShell service cmdlets are generic cleanup/rollback pathways; they do not establish that this app installs or manages a service during startup.
- **Source evidence:** GUI Builder setup and message loop at lib.rs lines 88–143; custom UI tray thread; no service host entry point or SCM service dependency in Cargo/config. Storage rollback enum lines 156–165 records possible service rollback state.
- **User impact:** No service-backed operation is guaranteed to persist across user logoff; behavior depends on the interactive process.
- **Recommended fix:** Document service support as absent unless an explicit service feature is intended. Keep service lifecycle ownership separate from GUI lifetime if added.
- **Potential side effects:** A service would add installation, privilege, upgrade, and uninstall complexity.

### WCI-14 — Error handling is inconsistent across Windows integration boundaries

- **Severity:** Medium
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L118), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L339), [src-tauri/src/tray.rs](../src-tauri/src/tray.rs#L149)
- **Root cause:** Several platform errors are deliberately ignored: startup position failure, always-on-top reset failure, autostart registry failure, tray add failure, and tray thread result. Other paths return structured ApiError.
- **Source evidence:** lib.rs lines 118–123 and 139–141 use `let _`; storage.rs lines 339–344 log only; tray.rs line 149 ignores Shell_NotifyIconW return. Error type supports structured codes/details in error.rs lines 3–9.
- **User impact:** Degraded integration presents as success: wrong position, missing tray, stale autostart, or unapplied window state without actionable feedback.
- **Recommended fix:** Classify failures as fatal, recoverable-with-warning, or best-effort; log actionable Windows error codes and expose recoverable settings failures to UI.
- **Potential side effects:** More visible error reporting may surface transient shell conditions and increase support noise.

### WCI-15 — Compatibility across display and policy configurations is not established by code review

- **Severity:** Informational
- **Files/lines:** [src-tauri/src/lib.rs](../src-tauri/src/lib.rs#L41), [src-tauri/src/storage.rs](../src-tauri/src/storage.rs#L348), [src-tauri/tauri.conf.json](../src-tauri/tauri.conf.json#L58)
- **Root cause:** Static source cannot establish runtime behavior across DPI scale factors, monitor arrangements, policy-restricted registry writes, shell restarts, offline WebView2, or Windows 10/11 builds.
- **Source evidence:** Single-primary-work-area positioning implementation; HKCU Run write path; silent WebView2 bootstrapper; tray shell integration. Existing FINAL_SUMMARY.md lines 68–75 itself says actual GUI verification remains manual.
- **User impact:** Compatibility claims can exceed evidence; configurations with enterprise restrictions may fail without diagnostics.
- **Recommended fix:** Maintain a manual Windows matrix covering supported Windows 10/11 builds, WebView2 present/missing/offline, standard/admin account, policy-restricted HKCU, 100/125/150/200% DPI, mixed-DPI multi-monitor layouts, Explorer restart, and close/minimize/autostart lifecycle.
- **Potential side effects:** Matrix testing requires clean VM/snapshot infrastructure and can identify environment-specific differences that need conditional behavior.

## Topic coverage

| Topic | Source-based conclusion |
|---|---|
| Windows 10 and 11 | Windows APIs and registry-based version detection are used; no explicit tested OS matrix/minimum was found. |
| Startup/autostart | HKCU Run value `WinCore X`, quoted executable, `--autostart`; setting failure is suppressed. |
| Registry | HKCU Run autostart plus OS edition/build reads. No service registration or app-wide HKLM startup key shown. |
| Admin/UAC | PowerShell `Start-Process -Verb RunAs` on selected operations; UI app is not configured to always require admin. |
| Tray/lifecycle | Custom Win32 icon and message loop; setup results ignored; no Explorer restart recovery evident. |
| Window APIs | Win32 work-area metrics and Tauri window operations; DPI coordinate mismatch; single-instance callback restores/focuses main window. |
| Minimize/maximize/restore/close | Maximize disabled; frontend wrappers for minimize/maximize/close mismatch native registration; close-to-tray handler exists but custom X bypasses it. |
| Background/process termination | Detached tray thread; PowerShell subprocesses have timeout helper; child process-tree lifecycle not shown. |
| Notifications | In-app toasts only; no OS notification integration found. |
| Filesystem | app_data_dir with executable/temporary fallbacks; JSON/temp backup handling; fixed temp fallback and replacement-write risks. |
| DPI/multi-monitor | No DPI-awareness manifest/config found in examined source; primary monitor metrics used with logical-position API. |
| Services | No service host/startup integration established; service appears only in rollback/PowerShell operation vocabulary. |
| Windows errors | Structured API errors exist but platform failures often discarded. |
| Config compatibility | Installer uses NSIS and silent WebView2 bootstrapper; runtime/configuration coverage unverified. |

## Method and limitations

- Read source and existing Markdown audit artifacts only.
- Traced React settings and title bar calls through `src/lib/api.ts`, Tauri command registration, and Rust handlers.
- Did not run tests/builds or access/modify the live registry, user/system settings, or services.
- The separate completed UI/UX audit requested as context was not present; existing reports address cleanup UI freeze only.
- This is a code-level investigation; Windows 10/11 GUI behavior and installer behavior require supported-environment verification.
- Security investigation was not performed.

