🌐 **English** | [Русский](./README.ru.md)

# ⚡ Android Debloat Studio

> [!WARNING]
> **DISCLAIMER**: Use this software at your own risk. The authors are not responsible for any device issues or data loss. Always create a backup before disabling or uninstalling packages.

**Android Debloat Studio** (`v1.0.0`) lets you safely disable, restore, or permanently uninstall preinstalled OEM bloatware, ad frameworks, trackers, and telemetry on Android smartphones **without root** via ADB — with a full **English & Russian (`EN | RU`)** interface and **5,522** translated package definitions.

Choose whichever interface fits best:
1. **Desktop App (Rust)** — cross-platform native GUI for Windows, macOS, and Linux.
2. **Local Web Panel (`web/`)** — lightweight zero-compile browser interface running locally at `http://127.0.0.1:8765`.

---

## ✨ Key Features

### 1. Two Modes: `Simple` & `PRO`
- **Simple mode** — safe guided cleanup in one click:
  - 3 curated categories: **Ads, Trackers & Telemetry**, **Preinstalled Promo & Bloatware**, and **Background Services & AI Assistants**;
  - Expand any category to inspect descriptions and uncheck individual packages before running;
  - Automatic full device snapshot backup before applying changes;
  - Clear execution report (disabled / skipped) with a one-click **Restore everything** rollback button.
- **PRO mode** — full control over every package on the device:
  - **4 clickable overview cards**: *Safe to disable*, *Caution*, *Currently disabled*, and *System / Unsafe*;
  - **Multi-select filters** (combine filters freely):
    - Risk levels combine with **OR** (*Safe*, *Caution*, *Unsafe*, *Untested*);
    - Vendor sources combine with **OR** (auto-detected *OnePlus / ColorOS*, *Samsung / One UI*, *Xiaomi / HyperOS*, *Huawei / Honor*, plus *Google*);
    - State & actions intersect with **AND** (*Disabled*, *Deletable*, search query, and **Hide disabled services** checkbox). Example: click **Safe** + **OnePlus** + **Google** to see safe packages from OnePlus or Google;
  - **Select all / Clear selection**: located below the filters together with the live **Shown: N** counter — clicking **Select all** selects everything in the active filter view and switches the button state to **Selected: N**;
  - **Permanent uninstall (`Deletable`)**: shows only non-system OEM/Carrier preloads and Google apps eligible for `pm uninstall` (excluding `Unsafe` system components and personal `Misc` apps), with a warning banner and an explicit confirmation dialog warning that permanently removed apps cannot be restored from backups;
  - **Inline expandable cards**: click any package row to view full descriptions, dependencies, and impact notes (`💡`), without cluttered bottom panels;
  - **Low-battery protection**: live battery indicator in the top bar with a warning banner below `20%`.

### 2. Bilingual Database (`5,522` Packages)
- Complete **English** (`translations/en_uad_lists.json`) and **Russian** (`resources/assets/uad_lists.json`) package databases.
- Switch between **EN** and **RU** anytime in the top bar or **Settings**.
- Includes curated Android 15–17 / ColorOS / Google / Qualcomm definitions (`translations/custom_packages.json`) and Russian translations (`translations/ru_overrides.json`).
- Update or rebuild package definitions anytime using `tools/sync_upstream.py`.

### 3. Onboarding & Smart ADB Detection
- Built-in 3-step onboarding walkthrough on first launch (reopen anytime via **Guide** in the top menu).
- Automatically locates `adb` / `adb.exe` across `PATH`, a local `platform-tools/` folder next to the app, Homebrew, and Android SDK paths — and shows clear recovery instructions if ADB is missing.

---

## 📦 Option 1: Desktop App (Rust)

### A. Prebuilt Binary (GitHub Releases)
1. Download the binary for your OS from the **Releases** page:
   - **Windows (x64 / ARM64):** `android-debloat-studio-windows.exe` / `android-debloat-studio-windows-arm64.exe`
   - **macOS (Apple Silicon / Intel):** `android-debloat-studio-macos` / `android-debloat-studio-macos-intel`
   - **Linux:** `android-debloat-studio-linux`
   *(CLI builds `uad-cli-*` are also published alongside the GUI.)*
2. Make sure **ADB** (`platform-tools`) is installed (or place `adb` / `adb.exe` in a `platform-tools/` folder next to the executable).
3. Run the application. On macOS, if Gatekeeper blocks an unsigned binary, right-click → **Open** (or allow it in *System Settings → Privacy & Security*).

### B. One-Click Launcher Scripts (from GitHub ZIP / Source)
- **macOS / Linux:** double-click **`Start Android Debloat Studio.command`** (macOS), or run:
  ```bash
  ./start_mac_linux.sh
  ```
- **Windows:** double-click **`start_windows.bat`** (or run `start_windows.ps1` in PowerShell).

The launcher scripts automatically check for `adb` (and download official Google Android **Platform-Tools** into `./platform-tools/` if missing), check for **Rust / Cargo**, and build & launch the app.

### C. Manual Build from Source
Requires [Rust (`rustup`)](https://rustup.rs/):

```bash
cargo run --release --locked -p uad-gui
```

Run tests and checks:
```bash
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D clippy::all -W clippy::style
```

---

## 🌐 Option 2: Local Web Panel (`web/`)

Requires **Python 3** and **ADB** (`adb` / `adb.exe` in `PATH` or inside `platform-tools/`).

### macOS / Linux
```bash
./web/start.sh
```
Or run directly:
```bash
python3 web/server.py
```

### Windows
1. Install **[Python 3](https://www.python.org/downloads/)** (check **"Add Python to PATH"** during setup).
2. Download **[Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools)** and either add it to `PATH` or extract the `platform-tools\` folder inside the repository root (or inside `web/`).
   *(If your phone is not detected over USB on Windows, install your phone manufacturer's USB driver or use **Wireless debugging (Wi-Fi ADB)** via `adb pair` / `adb connect`.)*
3. Double-click **`web\start_windows.bat`**, or open **Command Prompt / PowerShell** and run:
   ```bat
   python web\server.py
   ```
   *(or `py -3 web\server.py`)*

After starting on any OS, open your browser and go to: **[http://127.0.0.1:8765](http://127.0.0.1:8765)**

---

## 📱 Preparing Your Android Phone

1. Enable **Developer options**: *Settings → About phone* → tap **Build number** 7 times.
2. Open **Developer options** and enable **USB debugging** *(on Xiaomi/Poco/Redmi also enable **USB debugging (Security settings)**)*.
3. Connect the phone via USB (**File Transfer / MTP** mode) and accept **Allow USB debugging** on your phone screen (or pair via **Wireless debugging** over Wi-Fi).

---

## 💾 Backups, Settings & Exports

- **Desktop device state backups** (JSON snapshots used by *Settings → Restore* and *Simple mode rollback*):
  - **macOS:** `~/Library/Caches/uad/backups/<device_id>/`
  - **Windows:** `%LOCALAPPDATA%\uad\backups\<device_id>\`
  - **Linux:** `~/.cache/uad/backups/<device_id>/`
  *(You can choose a custom backup folder under **Settings → Select backup folder**.)*
- **Web panel backups**: saved inside `web/backups/` as JSON snapshots and restored in one click from **📂 History**.
- **Desktop app configuration** (`config.toml` — language, mode, theme, onboarding status, per-device settings):
  - **macOS:** `~/Library/Application Support/uad/config.toml`
  - **Windows:** `%APPDATA%\uad\config.toml`
  - **Linux:** `~/.config/uad/config.toml`
- **Exported package selection (`selection_export.txt`)**: saved in the working directory from which the app was launched.

---

## 🔄 Updating the Package Database

```bash
# Fetch remote package definitions, inspect diff, and rebuild resources/assets/uad_lists.json
python3 tools/sync_upstream.py --sync

# Rebuild locally after editing translations/ru_overrides.json or translations/custom_packages.json
python3 tools/sync_upstream.py --build
```

For step-by-step GitHub publishing instructions in Russian, see [GITHUB_GUIDE_RU.md](./GITHUB_GUIDE_RU.md).

---

## 🙏 Credits & License

- Built upon the open-source **[Universal-Debloater-Alliance/universal-android-debloater-next-generation](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation)** project and the original UAD by **[@0x192](https://github.com/0x192)**.
- License: **[GNU General Public License v3.0 (GPL-3.0)](./LICENSE)**
