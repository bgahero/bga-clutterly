<div align="center">

<img src="assets/icon.png" alt="BGA-Clutterly Logo" width="140" />

# BGA-Clutterly

**Native Rust Windows 10/11 PC Cleaner & Optimizer**

*Zero bloat. Single portable `.exe`. Scan-first safety. Built to keep your PC clean automatically.*

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white)](#build-from-source)
[![UI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe-22D3EE?style=for-the-badge)](#features)
[![License: MIT](https://img.shields.io/badge/License-MIT-3B82F6?style=for-the-badge)](LICENSE)
[![Build & Release](https://img.shields.io/github/actions/workflow/status/bgahero/bga-clutterly/build.yml?style=for-the-badge&label=Windows%20CI)](.github/workflows/build.yml)

[1-Click Install](#-1-click-install-windows) • [Features](#-features) • [Cleanup Categories](#-cleanup-categories) • [Safety Model](#-safety-model) • [CLI Reference](#-cli-reference) • [Build from Source](#-build-from-source) • [Architecture](#-architecture)

</div>

---

## ⚡ 1-Click Install (Windows)

No Rust toolchain required—choose whichever option is easiest.

### Option 1 — Direct 1-Click `.exe` Download

[![Download bga-clutterly.exe](https://img.shields.io/badge/Download-bga--clutterly.exe-22C55E?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/bgahero/bga-clutterly/releases/latest/download/bga-clutterly.exe)

Download the portable **[`bga-clutterly.exe`](https://github.com/bgahero/bga-clutterly/releases/latest/download/bga-clutterly.exe)** and double-click it to launch. It is a single portable executable—no installer and no Rust required.

Browse all builds on the [latest release page](https://github.com/bgahero/bga-clutterly/releases/latest).

### Option 2 — 1-Line PowerShell Installer

Open PowerShell and run:

```powershell
irm https://raw.githubusercontent.com/bgahero/bga-clutterly/main/install.ps1 | iex
```

This downloads the latest release to `%LOCALAPPDATA%\Programs\bga-clutterly\` and creates **Desktop** and **Start Menu** shortcuts named **BGA-Clutterly**—no administrator rights required. Re-run the same command anytime to update to the newest release.

---

## ✨ Overview

**BGA-Clutterly** is a fast, native desktop utility written in pure Rust with a dark frosted-slate `egui` interface styled around the BGA-Clutterly palette. Unlike bloated Electron cleaners or mystery "registry boosters," BGA-Clutterly compiles to a **single portable Windows executable** with zero external runtimes, always scans before deleting, and keeps your machine tidy in the background.

> [!TIP]
> Double-click `bga-clutterly.exe` for the full native GUI, or pass CLI flags (`--scan`, `--clean`, `--auto`) for headless automation and Task Scheduler runs.

---

## 🚀 Features

| Area | What It Does |
| :--- | :--- |
| **Live Dashboard** | Real-time CPU, RAM, and disk usage progress bars alongside lifetime space reclaimed and one-click **Scan** / **Clean**. |
| **Scan → Review → Clean** | Always calculates per-category byte totals and file counts before touching a single file. |
| **Startup Manager** | Inspect and reversibly toggle `HKCU`/`HKLM` Run keys and Windows Startup folder entries without losing your originals. |
| **Bloatware Inspector** | Safely remove common optional preinstalled Appx packages using a strict allowlist while hard-blocking core Windows components. |
| **Keep PC Clean** | Background auto-clean by schedule (daily/weekly/interval) or temp-size threshold, system tray integration, and Windows Task Scheduler management—all off the UI thread. |
| **Diagnostics & History** | Persists settings, cleaning history, and panic stack traces in `%APPDATA%\BGA-Clutterly`. |

---

## 🧹 Cleanup Categories

### Safe Defaults

| Category | Target | Elevation |
| :--- | :--- | :---: |
| **User Temp** | `%TEMP%` temporary files | User |
| **Recycle Bin** | Empties Windows Recycle Bin | User |
| **Thumbnail & Icon Cache** | Explorer thumbnail and icon caches | User |
| **WER & Crash Dumps** | Windows Error Reporting & local crash dumps | User |
| **Browser Caches** | Chrome, Edge, Brave, Firefox, and Opera (`Cache`, `Code Cache`, `GPUCache` **only**) | User |
| **Windows Temp** | `C:\Windows\Temp` | Admin |
| **Windows Update & DO Cache** | `SoftwareDistribution\Download` & Delivery Optimization | Admin |
| **Old Windows Logs** | Stale system log files | Admin |

### Optional Developer & App Caches

Toggleable per run for power users: **Discord cache**, **Steam & GPU shader caches**, **npm**, **pip**, and **Cargo** caches.

> [!NOTE]
> Locked or in-use files are cleanly skipped and counted in the report—never treated as a crash or failure. User-level cleanup works without administrator rights, and admin-only categories are clearly badged in the UI.

---

## 🛡️ Safety Model

Cleanup is **strictly allowlist-based**. BGA-Clutterly enforces hard path guards that refuse to delete:

- **User data folders**: `Documents`, `Desktop`, `Pictures`, `Videos`, `Music`, `Downloads`, and `OneDrive`
- **Core OS directories**: `System32`, `SysWOW64`, `WinSxS`, `Boot`, and `Fonts`
- **Browser personal data**: Cookies, saved passwords/logins, bookmarks, history, and preferences
- **Root cache folders themselves**: Only inner contents are removed
- **Symlink / junction escapes**: Any link pointing outside an allowlisted root is skipped
- **Essential Windows packages**: Microsoft Store, Start menu, and core runtime Appx packages are hard-blocked

---

## 💻 CLI Reference

`--clean` always scans first and prints a summary before acting. Pass `--dry-run` to preview or `--yes` to execute.

```powershell
# Scan default categories (human-readable or JSON)
bga-clutterly.exe --scan
bga-clutterly.exe --scan --json

# Preview or execute cleanup
bga-clutterly.exe --clean --dry-run
bga-clutterly.exe --clean --yes

# Filter to specific categories
bga-clutterly.exe --scan --categories user_temp,browser_cache,recycle_bin

# Run threshold/schedule-aware auto-clean
bga-clutterly.exe --auto

# Manage Windows Task Scheduler integration
bga-clutterly.exe --install-task
bga-clutterly.exe --remove-task
```

---

## 🛠️ Build from Source

### Windows (Native)

Requires [Rust 1.85+](https://rustup.rs/).

```powershell
git clone https://github.com/bgahero/bga-clutterly.git
cd bga-clutterly
cargo build --release
```

The standalone executable (with `assets/icon.ico` embedded) is built at:

```text
target\release\bga-clutterly.exe
```

### Linux Cross-Compile (Windows x64)

```bash
sudo apt-get install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

### Run Tests

```bash
cargo test
```

Tests run against isolated temporary directory trees to verify scanning, size accounting, safe deletion, symlink/path safety guards, configuration persistence, and history logging.

---

## 🧭 Architecture

```mermaid
flowchart LR
    UI["egui Native GUI / CLI"] --> Engine["Scanner & Cleaner Engine"]
    UI --> Startup["Startup & Appx Bloat Manager"]
    UI --> KeepClean["Keep-Clean Worker & Tray"]
    Engine --> Safety["Allowlist & Path Safety Guards"]
    KeepClean --> Scheduler["Windows Task Scheduler (Hidden)"]
    KeepClean --> Store["%APPDATA%\\BGA-Clutterly"]
```

<details>
<summary><strong>📂 Project Layout</strong></summary>

```text
bga-clutterly/
├── .github/workflows/build.yml   # Windows CI test, release build & tag publishing
├── assets/
│   ├── app.rc                    # Win32 icon resource script
│   ├── icon.ico                  # Multi-resolution Windows icon (16–256 px)
│   └── icon.png                  # Embedded window, tray & header badge
├── src/
│   ├── scanner.rs                # Category walker & byte/file accounting
│   ├── cleaner.rs                # Safe deletion with locked-file skip handling
│   ├── safety.rs                 # Hard allowlist & symlink escape guards
│   ├── startup.rs                # Reversible HKCU/HKLM Run & Startup manager
│   ├── bloat.rs                  # Allowlisted Appx inspector & remover
│   ├── scheduler.rs              # Background Task Scheduler integration
│   ├── config.rs / history.rs    # Persistent settings & reclaimed-space log
│   ├── diagnostics.rs            # Panic hook & error.log writer
│   ├── cli.rs                    # Headless CLI entrypoint
│   └── ui/                       # Frosted-slate egui dashboard, theme & tray
├── tests/                        # Mock-tree integration tests
├── install.ps1                   # 1-line PowerShell installer (per-user, no admin)
├── build.rs                      # Windows resource embedding
└── Cargo.toml
```

</details>

---

## 📄 License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for details.
