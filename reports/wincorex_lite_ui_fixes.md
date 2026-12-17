# WinCore X Lite — UI Fixes (Stage 2)

**Date:** 2026-12-12  
**Baseline:** v0.0.8

## Static/dynamic review

- Reviewed the React navigation, global confirmation dialog, toast layer, overlay-related CSS, page switching, and window configuration.
- Current sidebar is a static list; no dropdown component or independently-openable navigation menu exists. `.nav-submenu` CSS is currently unused by JSX.
- Sidebar has `z-10` and main is absolute/inset, but z-index did not apply because sidebar was not positioned. Added `relative` so the sidebar owns a higher stacking layer and its click targets are not covered by the main scroll surface.
- Confirm dialog uses one visible state, but concurrent `confirm()` calls previously replaced the pending resolver. Added a ref-backed single pending confirmation; repeated calls are rejected as cancelled, the first resolver remains intact, and timeout closes the prompt as cancelled.
- Fast repeated sidebar collapse uses React functional state updates, so toggles compose without stale closure state. Page selection has one active `page` value; clicking another navigation item replaces the selected page rather than opening another menu.
- Window resizing is disabled in `tauri.conf.json`; CSS overflow is assigned to the page body so smaller content areas scroll. Live resize/monitor behavior could not be exercised.

## Changes

1. `src-tauri/src/lib.rs`: register `window_close`; command calls `app.exit(0)`. The custom X exits fully, independently of the close-to-tray preference. Tray has separate show/hide/exit actions.
2. `src/components/ConfirmProvider.tsx`: guarantee at most one active confirm promise; repeated calls cancel immediately; timeout resolves as cancel rather than rejecting and orphaning caller state.
3. `src/components/SystemDashboard.tsx`: periodic refresh no longer sets initial-loading state. Last successful dashboard remains mounted during refresh and after failed refresh.
4. `src/components/Sidebar.tsx` and `src/App.tsx`: lift collapsed state; content inset follows 56/180 px rail; hide group labels when collapsed; sidebar z-index now applies; toggle has an aria label.

## Requested interaction scenarios

| Scenario | Code-level result | Live UI result |
|---|---|---|
| Rapid collapse clicks | Functional updater; state toggles compose | Not run; Windows UI helper unavailable |
| Rapid page changes | Single active page state, no parallel menu state | Not run; Windows UI helper unavailable |
| Concurrent confirmation requests | Single pending resolver; later call cancels | No frontend component test harness exists |
| Window size change | Native resizing disabled; content scroll area configured | Not run; GUI resize unavailable |
| X control | frontend invoke name matches registered `window_close`, calls `app.exit(0)` | Compiled; process/window closure could not be observed interactively |
| Dashboard refresh | Existing snapshot is retained during 5-second refresh | Build passed; visual timer observation unavailable |
| Sidebar collapse | Main content padding follows current sidebar width; positioned z-index layer | Build passed; click/visual observation unavailable |

## Tests and build

- `npm run build`: PASS (TypeScript + Vite, 1672 modules).
- `cargo test --manifest-path src-tauri/Cargo.toml -q`: PASS (42 unit + 24 integration tests; 66 total).
- `cargo test --manifest-path src-tauri/dpi-module/Cargo.toml -q`: PASS (56 tests).
- No frontend test/spec files and no npm test script exist.
- Attempted to start the local Tauri app via `npm run desktop:dev` and Windows Computer Use; no target window appeared. Direct UI launch timed out. The dev process was stopped. Therefore real GUI behavior is explicitly **not verified**.

## Stage status

**PASS — code and automated checks.** The reproducible source defects are fixed, expected navigation/modal states are single-active, builds/tests pass, and no speculative menu CSS was added. UI-specific checkboxes requiring real pointer/window interaction remain unverified because the automation helper could not launch/observe this app. The application should receive manual Windows UI verification before release, especially X/process exit and collapse click-through.
