<div align="center">

<img src="app-icon.svg" alt="WinCore X Logo" width="120" height="120" />

# WinCore X

**Windows 10/11 System Optimization, Management & Maintenance Tool**

[![Latest Release](https://img.shields.io/github/v/release/dedxec-hub/WinCoreX?style=for-the-badge&color=00C853)](https://github.com/dedxec-hub/WinCoreX/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=for-the-badge&logo=windows)](https://github.com/dedxec-hub/WinCoreX/releases)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-FFC131?style=for-the-badge&logo=tauri&logoColor=black)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-Backend-000000?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Download Latest Release](https://github.com/dedxec-hub/WinCoreX/releases/latest) · [Report a Bug](https://github.com/dedxec-hub/WinCoreX/issues) · [Türkçe](#türkçe)

</div>

---

> **Current development version: v0.79.29** (not yet published as a GitHub release).
> The latest published release is listed above. v0.79.29 adds the EMYDPI
> not-installed guard, a direct EMYDPI ZIP download link, safe Windows-logs
> cleanup, and Stage A–D identity/license cleanup. Release assets for this
> version will appear on the [Releases page](https://github.com/dedxec-hub/WinCoreX/releases) once published.

## ✨ Features

- **Dashboard & Monitoring:** System overview, memory/CPU snapshots, tray quick actions, and configurable **Auto-RAM** cleaning thresholds with cooldown scheduling.
- **Cleanup with preview & rollback:** 11 dry-run-previewed categories (user/system temp, prefetch, browser caches, thumbnail cache, DNS cache, Delivery Optimization, Windows Update cache, Recycle Bin, game-client caches, Windows logs older than 7 days). Files are quarantined before removal and can be restored from Operation History; the Recycle Bin stays behind an explicit irreversible confirmation.
- **FPS Optimize (Optimization → Gaming):** One-click Game Mode + Visual Effects steps with rollback, Essential Tweaks, presets that never auto-apply, an Advanced CAUTION disclosure, optional enabled-startup/Automatic-service steps, and real power-plan listing/switching (Ultimate creation requires elevation + explicit consent).
- **Security (Advanced profile):** Windows Firewall profile/rule management and Microsoft Defender status/control, with per-user/global scope rules and protected-package safeguards.
- **DNS, network & tools:** DNS profile switching with backup, network diagnostics, and system tools.
- **Applications:** AppX/UWP inventory with identifier validation and protected-package rules.
- **Personalization:** Taskbar/Explorer appearance tweaks with backup and restore.
- **History & rollback:** Every mutating operation is recorded; reversible changes can be undone from Operation History. Legacy rollback records from older versions remain readable.
- **Profiles:** Personal, Game, and Advanced profiles gate screens and risky actions (Security/History are Advanced-only; Power Mode routes to FPS Optimize).
- **Bilingual UI:** Full Turkish and English interface; dark and light themes.
- **Lightweight & fast:** Rust backend with Tauri 2; React + TypeScript + Vite frontend.
- **Built-in updater:** Signed Tauri updater checks (installer builds only; see [Updates](#updates--güncellemeler)).

## 🌐 XecDPI / EMYDPI Integration

WinCore X includes an **XecDPI** page that works with a **user-installed official EMYDPI** — EMYDPI is *not* bundled with WinCore X, and no DPI engine files ship inside the app.

**What it does:**
- Shows EMYDPI installed/not-installed status, service state, and port-443 ownership classification (`free` / `own` / `foreign` / `own_stale`) with conflict warnings.
- One enable/disable control plus restart, all behind TR/EN consent confirmation and admin checks.
- Per-service switches for **Discord, Roblox, Wattpad** with an explicit **Apply** button — the validated selection is forwarded to the installed EMYDPI script as `-Action install -Services Discord,Roblox,Wattpad`. Toggling a switch alone never applies anything silently.
- Connectivity test for general/Discord/Roblox/Wattpad targets.

**Requirements & honest limitations:**
- EMYDPI must be installed separately first (see download below). Without it, the page shows a "not installed" warning, disables all mutating controls, and hides port-443/advanced details — it never shows a misleading "Running" state.
- Detection is fail-closed: installed requires the `EMYDPIProxy` service with a matching executable path plus both `emy-service.exe` and `emydpi.ps1` on disk.
- EMYDPI is an independent open-source project (MIT). Its license text is available from the official project; see [NOTICE.md](NOTICE.md). WinCore X does not copy EMYDPI source code or binaries into this repository.

**Verified EMYDPI resources:**
- Project & releases: [github.com/yigitislamoglu/EMYDPI](https://github.com/yigitislamoglu/EMYDPI)
- Direct ZIP download (used by the in-app button): [EMYDPI.zip v2.9.0](https://github.com/yigitislamoglu/EMYDPI/releases/download/v2.9.0/EMYDPI.zip)

## 📥 Download & Installation

1. Go to the [Releases](https://github.com/dedxec-hub/WinCoreX/releases/latest) page.
2. Choose one distribution:
   - **NSIS installer** (`WinCore X_<version>_x64-setup.exe`) — per-machine install, Turkish/English language selection, signed updater support.
   - **Portable ZIP** (`WinCoreX-<version>-portable.zip`) — unzip anywhere and run `WinCoreX.exe` directly; settings/history/backups are stored in `WinCoreX-Data` next to the executable.
3. Windows 10/11 (64-bit) and the Microsoft Edge WebView2 Runtime are required (the installer bootstraps WebView2 if missing).
4. Full functionality (cleanup of system locations, DNS, firewall, Defender, services) requires administrator privileges; WinCore X requests elevation only for individual operations.

**Verification:** Installer builds are distributed with a signed Tauri v2 updater manifest (`latest.json` + minisign `.sig`). You can also verify any downloaded file yourself, e.g. in PowerShell:

```powershell
Get-FileHash .\WinCoreX.exe -Algorithm SHA256
```

## 🔄 Updates · Güncellemeler

- **Installer builds** check the signed updater manifest at `https://github.com/dedxec-hub/WinCoreX/releases/latest/download/latest.json` (minisign public key pinned in the app) and offer in-app upgrades.
- **Portable builds** have no automatic updater — download the new portable ZIP from the [Releases page](https://github.com/dedxec-hub/WinCoreX/releases/latest), replace `WinCoreX.exe`, and keep your existing `WinCoreX-Data` folder.

## 🛡️ Security Notes

- Mutations (cleanup, tweaks, firewall, services, EMYDPI actions) run through fixed, validated PowerShell templates — no arbitrary shell input is accepted.
- Cleanup moves files to a quarantine backup first; rollback restores them from Operation History. The Recycle Bin is the deliberate exception and always requires explicit acknowledgement.
- AppX protected packages cannot be removed; startup/service changes are scoped and admin-gated.
- Report vulnerabilities privately through GitHub Security Advisories on this repository (do not open a public issue with exploit details).

## 🛠️ Tech Stack

| Layer | Technology |
|---|---|
| Desktop Framework | Tauri 2 |
| Backend | Rust |
| Frontend | React, TypeScript, Vite |
| Distribution | GitHub Releases (CI via `workflow_dispatch`) |

## 💻 Development

```bash
# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Build for production (installer)
npm run desktop:build

# Build without bundling (local EXE only)
npm run build:release

# Rust tests
cargo test   # run inside src-tauri/
```

Portable package: `npm run package:portable` · Updater archive: `npm run package:updater` · Manifest verify: `npm run verify:manifest`

## 🤝 Contributing

Issues and pull requests are welcome on [GitHub](https://github.com/dedxec-hub/WinCoreX/issues). Please keep changes small and sequential, preserve rollback/admin/consent safeguards, keep TR/EN strings in sync, and run `npm run build` + `cargo test` (in `src-tauri/`) before submitting. See [AGENTS.md](AGENTS.md) for project rules.

## 📄 License

WinCore X is distributed under the **MIT License** — see [LICENSE](LICENSE) (Copyright © 2027 DedXec Hub). Third-party components keep their own licenses; see [NOTICE.md](NOTICE.md).

---

## Türkçe

**WinCore X**, Windows 10/11 için sistem izleme, temizlik, FPS optimizasyonu, güvenlik yönetimi ve tanılama araçları içeren bir masaüstü uygulamasıdır.

### Öne çıkanlar

- **Panel ve izleme:** Sistem özeti, bellek/CPU anlık görüntüleri, tepsi hızlı eylemleri ve bekleme süreli **Otomatik RAM** eşikleri.
- **Önizleme ve geri alma ile temizlik:** 11 dry-run kategorisi (kullanıcı/Windows geçici dosyaları, prefetch, tarayıcı önbellekleri, küçük resim önbelleği, DNS önbelleği, Teslim İyileştirme, Windows Update önbelleği, Geri Dönüşüm Kutusu, oyun istemcisi önbellekleri, 7 günden eski Windows günlükleri). Dosyalar önce karantinaya taşınır ve İşlem Geçmişi'nden geri yüklenebilir; Geri Dönüşüm Kutusu her zaman açık onay ister.
- **FPS Optimize:** Geri alınabilir Oyun Modu + Görsel Efektler adımları, önayarlar (kendiliğinden uygulanmaz), Gelişmiş Dikkat bölümü, isteğe bağlı başlangıç/servis adımları ve gerçek güç planı listeleme/değiştirme.
- **Güvenlik (Gelişmiş profil):** Güvenlik duvarı profil/kural yönetimi ve Microsoft Defender durumu.
- **XecDPI / EMYDPI:** Karışıklık ve port 443 sahipliği sınıflandırması (free/own/foreign/own_stale), Discord/Roblox/Wattpad hizmet seçimleri ve bağlantı testi. EMYDPI **pakete dahil değildir**; kullanıcı tarafından resmi kaynaktan kurulur. Kurulu değilken tüm değiştirici kontroller devre dışı bırakılır ve "Çalışıyor" durumu asla yanıltıcı şekilde gösterilmez.
- **Güncellemeler:** Kurulu sürümler imzalı Tauri updater ile güncellenir; taşınabilir (portable) sürümler manuel güncellenir (`WinCoreX-Data` klasörünüzü koruyun).
- **Kurulum:** NSIS kurulum sihirbazı (TR/EN dil seçimiyle) veya taşınabilir ZIP (`WinCoreX.exe` + `portable.marker` + `README.txt`).

### EMYDPI indirme

Uygulama içindeki düğme, resmi ZIP dosyasını doğrudan indirir: [EMYDPI.zip v2.9.0](https://github.com/yigitislamoglu/EMYDPI/releases/download/v2.9.0/EMYDPI.zip) · Proje: [github.com/yigitislamoglu/EMYDPI](https://github.com/yigitislamoglu/EMYDPI)

### Lisans

MIT — bkz. [LICENSE](LICENSE) ve [NOTICE.md](NOTICE.md). © 2027 DedXec Hub.
