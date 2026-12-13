# Working on Wheel

Read [design.md](design.md) and inspect [the running-build reference](Wheel-live.png) before changing the interface. Follow the user's current request and the parent project's Ponytail instructions. Preserve unrelated edits. If the request explicitly changes the visual direction, update the affected design rules and capture the result.

## Start with the smallest useful change

1. Read the relevant code and callers. Check whether a control or helper already exists. Reproduce the issue before changing behavior.
2. Prefer existing Rust code, the standard library and Windows APIs. Keep one native process. Explain a concrete need before introducing a dependency, service, runtime or abstraction.
3. Change the behavior at its source. Add a focused check for the failure. Preserve error handling, accessibility, privacy and native shortcuts.
4. Keep the answer short. Say what changed, what was verified and what is still uncertain. Use real screenshots when asked for pictures. Never present a mockup as evidence of a working build.

## Where things live

| Path | Responsibility |
| --- | --- |
| [src/model.rs](src/model.rs) | Geometry, direction selection, placement, shortcut catalog, pins and history |
| [src/main.rs](src/main.rs) | Win32 message loop, tray, global trigger, focus, search, window enumeration and action dispatch |
| [src/draw.rs](src/draw.rs) | GDI+ paths, icons, alpha compositing, typography, motion and rendering tests |
| [README.md](README.md) | User controls, local data and build instructions |
| [design.md](design.md) | Current visual and interaction decisions |

The project root is the folder containing Cargo.toml. Work in the user's active checkout. A previous chat's exported copy may be stale. Distinguish the build artifact from the project-root Wheel.exe the user actually launches.

## Behavior to preserve

- Open on stable pins. Keep Recent and Most used separate from Pinned. Open targets individual windows. Verify handle and process identity before switching. Do not launch a duplicate after a failed focus request.
- History records launch requests accepted by the shell from Wheel. It does not measure all desktop activity. Keep data local in `%LOCALAPPDATA%\Wheel\state.tsv`. Preserve pause and clear. Never log raw keyboard input or save window titles for ranking.
- Keep keyboard navigation, click mode, tray access, graceful quit and reduced motion. Stop timers when hidden or settled. Avoid disk access and shell icon lookups on every animation frame.
- Preserve the original taskbar and normal privilege level. Do not add startup registration, change registry settings or replace Explorer incidentally.

## Windows key proposal — pending validation

The shipped shortcut is **Ctrl+Shift+Space**. The tray icon also opens Wheel. No bare-Win trigger is installed. [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) reserves Windows-key combinations for the OS. Changing the virtual-key constant alone cannot establish reliable tap, hold and release behavior.

For a future opt-in trial, start with Left Win and keep Right Win native. A tap should open Wheel for browsing. Holding and pointing should select once on release. A late chord must cancel the wheel even after it appears. Avoid taking focus while the user could still be starting a native shortcut. Prefer native handling whenever the input state is ambiguous. Keep the existing trigger and a tray disable action available during the trial.

Prove these separately before enabling the feature by default.

1. **Native shortcuts.** Use inert test actions first. Verify Win+E, Win+L, Win+D, Win+R, Win+I, Win+Tab, Win+Space, Win+Shift+S and delayed chords. Test left and right modifiers, rapid taps, repeated presses and cancellation. A broken lock action, stuck modifier, duplicate Start menu or unintended launch fails the trial.
2. **Recovery.** Test focus loss, sleep, resume, elevated foreground apps, app exit and Explorer restart. A [low-level hook](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) can disappear after a timeout. Discard stale selections and keep the callback free of rendering, file I/O and blocking work.
3. **Foreground transfer.** Test a standalone release build outside a debugger. Windows may decline [SetForegroundWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow). Verify the exact foreground window after dismissal, including two documents from one app and minimized targets. Report refusals honestly.

## Verify before handing off

For Rust changes, run from the project root on Windows.

```powershell
cargo fmt --check
cargo test --locked --release
cargo build --locked --release
```

- Locate the built executable under `target\release` or the configured Cargo target directory. For a release update, confirm the path of the old instance, close only that instance gracefully and verify the replacement binary matches the tested build. Preserve user data.
- Test the actual project executable when asked to run it. Verify path, responsiveness and the visible result. A posted hotkey message checks dispatch only. Test the physical shortcut separately before claiming it works end to end.
- For UI changes, compare the app ring, controls ring and selected state against the design. Keep the reference current when the design intentionally changes. For documentation-only edits, check filenames, links and claims against the source. Leave the running app alone.
