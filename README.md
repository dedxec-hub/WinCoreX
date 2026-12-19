<div align="center">

<img src="app-icon.svg" alt="WinCore X Logo" width="120" height="120" />

# WinCore X

**Windows 10/11 System Optimization, Management & Maintenance Tool**

[![Latest Release](https://img.shields.io/github/v/release/dedxec-hub/WinCoreX?style=for-the-badge&color=00C853)](https://github.com/dedxec-hub/WinCoreX/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=for-the-badge&logo=windows)](https://github.com/dedxec-hub/WinCoreX/releases)
[![Tauri](https://img.shields.io/badge/Tauri-2.0-FFC131?style=for-the-badge&logo=tauri&logoColor=black)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-Backend-000000?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)

[Download Latest Release](https://github.com/dedxec-hub/WinCoreX/releases/latest) · [Report a Bug](https://github.com/dedxec-hub/WinCoreX/issues)

</div>

---

## ✨ Features

- **Memory Management:** One-click RAM cleaning, tray quick clean, and configurable **Auto-RAM** thresholds with cooldown scheduling.
- **System Optimization:** Streamlined Windows 10/11 maintenance, cleanup, and performance tuning tools.
- **Lightweight & Fast:** Built with **Rust** and **Tauri 2** for minimal resource footprint and instant responsiveness.
- **Modern Interface:** Clean UI powered by **React**, **TypeScript**, and **Vite**.
- **Built-in Updater:** Automatic update checks and seamless upgrades right from the app.
- **Portable & Installer Options:** Available as both a setup installer and a portable executable.

## 📥 Download & Installation

1. Go to the [Releases](https://github.com/dedxec-hub/WinCoreX/releases/latest) page.
2. Download the latest **WinCore X** installer or portable build for Windows 10/11 (64-bit).
3. Run the installer (or launch the portable `.exe` directly).

## 🛡️ Güvenlik · Security

| Ölçüm | Sonuç |
|---|---|
| **VirusTotal** | 0 tespit / 0 detections ![VirusTotal](https://img.shields.io/badge/VirusTotal-0%20tespit%20%2F%200%20detections-lightgrey?logo=virustotal) |
| **SHA-256** | <kbd>Get-FileHash .\WinCore.X_0.78.48_x64-setup.exe -Algorithm SHA256</kbd> (eğer yerel dosya yoksa: `<SHA-256_FROM_RELEASE>`) |

**Güvenlik doğrulaması:** Bu biner, imzalı Tauri v2 updater manifestı (`latest.json`) ile dağıtılır. İmza, minisign `.sig` dosyasının içeriğinden elde edilir — SHA-256 toplamı tek bir doğrulama yöntemi olarak kullanılmaz.

---

## 📥 Download & Installation

1. Go to the [Releases](https://github.com/dedxec-hub/WinCoreX/releases/latest) page.
2. Download the latest **WinCore X** installer or portable build for Windows 10/11 (64-bit).
3. Run the installer (or launch the portable `.exe` directly).

## 🛠️ Tech Stack

| Layer | Technology |
|---|---|
| **Desktop Framework** | Tauri 2 |
| **Backend** | Rust |
| **Frontend** | React, TypeScript, Vite |
| **Distribution** | GitHub Releases (Manual CI/CD via `workflow_dispatch`) |

## 💻 Development

```bash
# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Build for production
npm run tauri build
