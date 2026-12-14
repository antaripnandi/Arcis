<div align="center">

<br />

<img src="assets/Arcis.png" alt="Arcis logo" width="140" />

<h1>Arcis</h1>

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/language-Rust-DEA584?style=flat-square)
![Stack](https://img.shields.io/badge/UI-Win32%20%C2%B7%20GDI%2B%20%C2%B7%20WPF-22202D?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-B59AF2?style=flat-square)

<br />

</div>

Arcis is a lightweight radial launcher for Windows 11, built around directional muscle memory. Press a shortcut, flick toward an app, open window, or system setting, and get straight back to what you were doing—without leaving the mouse or digging through the taskbar.

It runs as a single native Rust executable with no Electron, no WebView, and no background rendering when hidden.

<p align="center">
  <img src="assets/open-windows.png" alt="Arcis radial launcher with Open Windows fan expanded" width="44%" />
  &nbsp;&nbsp;&nbsp;
  <img src="assets/settings-fan.png" alt="Arcis radial launcher with Quick Settings fan expanded" width="44%" />
</p>

## Why it stays out of the way

- **Stable directional layout** — Keep 4 to 12 customizable segments in fixed positions so you can reach your daily apps by feel.
- **Expanding radial branches** — Hover a dotted segment to unfold up to 6 floating shortcuts along the same curve: **Open windows**, **Recent**, **Most used**, **Settings**, or your own **Custom groups**.
- **Real Windows icons** — Pulls native icons directly from installed apps, Start Menu shortcuts, and running windows.
- **Foreground-aware switching** — Restores minimized windows and brings Windows Settings pages (`Wi-Fi`, `Sound`, `Bluetooth`, `Display`, `Notifications`, `Personalize`) straight to the foreground.
- **Separate customization editor** — Configure slots, groups, accent colors, opacity, icon sizing, animation speed, and hotkeys in **Arcis Studio**, which exits completely when closed and uses zero memory in the background.

<p align="center">
  <img src="assets/studio.png" alt="Arcis Studio layout and appearance customization window" width="84%" />
</p>

## Resource footprint

Measured on Windows 11 x64 with the launcher running idle in the system tray:

| Metric | Measured value | Notes |
| --- | --- | --- |
| Idle private memory | ~8.1 MB | Single native Rust process (`Arcis.exe`) |
| Idle working set | ~27.6 MB | Drops icon handles for closed windows on hide |
| Idle CPU usage | 0% | Pure `GetMessageW` event loop; timers only run during active animations |
| Launcher binary | ~962 KB | Release build (`opt-level = "s"`, stripped) |
| Studio editor binary | ~42 KB | Runs on demand; 0 MB when closed |

*Actual memory varies slightly depending on monitor DPI scaling and the number of cached app icons.*

## Quick start

1. Download `Arcis.exe` and `Arcis Studio.exe` from this repository and keep them in the same folder.
2. Run `Arcis.exe`. It opens immediately and adds a small icon to the notification area.
3. Press **`Ctrl + Shift + Space`** anytime to open or dismiss the wheel.
4. Right-click the wheel or tray icon and choose **Customize Wheel…** (or press **`F4`**) to open the Studio editor.

Arcis does not modify the Windows Registry, does not add itself to startup, and leaves the Windows Start key untouched.

## Controls

| Input | Action |
| --- | --- |
| `Ctrl + Shift + Space` | Open or toggle the wheel (configurable in Studio) |
| Hold trigger key + move + release | Flick-select a segment or branch item; return to center to cancel |
| Click / tap | Click-mode selection (used automatically near screen edges) |
| Hover dotted segment | Unfold its curved branch (up to 6 items per page) |
| Mouse wheel / `Page Up` / `Page Down` | Cycle branch pages or switch main pages |
| Click center / `Tab` | Toggle the secondary controls ring |
| Type while open | Search installed apps and Start Menu shortcuts |
| Arrow keys + `Enter` | Full keyboard navigation |
| `F2` / Right-click | Context menu (pinning, history controls, Studio, quit) |
| `Esc` | Clear search, step back to Home, or dismiss |

## Building from source

### Launcher (`Arcis.exe`)

Requires Rust on Windows (`x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`):

```powershell
cargo test --release --locked
cargo build --release --locked
```

The compiled executable is written to `target\release\wheel.exe`.

### Customization editor (`Arcis Studio.exe`)

Uses the built-in .NET Framework 4.x C# compiler (`csc.exe`) included with Windows—no Visual Studio required:

```powershell
.\Build-Studio.ps1
```

## Project structure

```text
.
├── src/
│   ├── main.rs          # Win32 message loop, hotkeys, window switching, and Settings focus handoff
│   ├── draw.rs          # GDI+ layered-window renderer, animations, and native icon extraction
│   └── model.rs         # Layout persistence, radial hit-testing, and time-decayed usage ranking
├── Studio.cs            # Standalone WPF editor for slots, custom groups, and appearance
├── Build-Studio.ps1     # One-command build script for Arcis Studio.exe
├── design.md            # Visual geometry, motion rules, and UI design guidelines
├── assets/              # Live captures of the launcher and Studio editor
├── Arcis.exe            # Prebuilt Windows x64 launcher
└── Arcis Studio.exe     # Prebuilt Windows x64 customization editor
```

## Privacy & local storage

- All preferences, custom layouts, and usage history stay local in `%LOCALAPPDATA%\Wheel\` (`layout.tsv`, `state.tsv`, `catalog.tsv`).
- Recent and Most Used lists only count launches initiated from Arcis—it never logs general desktop activity or window titles.
- History tracking can be paused or cleared at any time from the right-click menu.
- No network requests, analytics, or telemetry.

## License
             
Licensed under the [MIT License](LICENSE).

After cargo build --release --locked, run .\Package-Launcher.ps1 to create target\release\Arcis.exe with its Windows icons. Run .\Build-Studio.ps1 and keep Arcis Studio.exe beside Arcis.exe.
