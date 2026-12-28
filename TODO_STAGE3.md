# Stage 3 — Todo List

## ✅ Completed
- [x] Stage 3 pre-flight: cargo tauri build passed, 155/155 tests pass, vite build pass, version sync verified, replace-exe.ps1 validated against NSIS output
- [x] Verified raw standalone exe: `src-tauri\target\release\WinCoreX.exe`

## Active Tasks

### T1. Fix scripts/replace-exe.ps1
- Change exe target from NSIS bundle path to `src-tauri\target\release\WinCoreX.exe`
- Update failure message to reference the raw exe path
- Never copy bundle\nsis setup.exe, never touch WinCore X.exe

### T2. Bump version to 0.79.1
- [ ] package.json: version `0.79.0` → `0.79.1`
- [ ] Cargo.toml: version `0.79.0` → `0.79.1`
- [ ] tauri.conf.json: dynamic `version: "../package.json"` stays synced
- [ ] vite.config.ts: `__APP_VERSION__` reads from package.json, stays synced

### T3. UI Simplification — Sidebar & routing
- [ ] Sidebar.tsx: Remove `privacy`, `apps`, `personalization`, `dns` from nav.group.system
- [ ] Sidebar.tsx: Remove `tools` from nav.group.maintain (keep history, profile-gated)
- [ ] profiles.ts: Update PROFILE_PAGES — security & history only in advanced; personal/game lose privacy/apps/personalization/dns/tools
- [ ] profiles.ts: Update PROFILE_SECTIONS to match new visibility
- [ ] App.tsx: Remove lazy-load imports for removed pages (privacy, dns, personalization, tools); add route fallback to dashboard
- [ ] Ensure route fallback sends unavailable/removed routes to Dashboard

### T4. Startup animation & sound
- [ ] App.tsx: Add 2-second minimal startup animation (dark overlay, fade, non-blocking)
- [ ] Add Web Audio API startup chime (low volume, short duration, synthesized)
- [ ] SettingsPage: Add startup sound mute/enable toggle, persisted in preferences
- [ ] Bilingual labels (TR/EN) for startup sound toggle
- [ ] Respect OS reduced-motion setting if feasible

### T5. Verification
- [ ] Run npm run build — must pass
- [ ] Run cargo test — expect 155/155 pass
- [ ] Verify replace-exe.ps1 points to raw exe `src-tauri\target\release\WinCoreX.exe`
- [ ] Confirm original WinCore X folder untouched

## Documentation
- [ ] Update CHANGELOG.md with v0.79.1 entry
- [ ] Update AGENTS.md with Stage 3 changes if needed (preservation rules)