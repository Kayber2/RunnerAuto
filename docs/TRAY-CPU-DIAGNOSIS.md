# Windows tray CPU investigation — RunnerAuto 1.0.0

## Evidence

- The user's screenshots show 8.8% CPU in the tray versus 0% in the ordinary minimized, docked and visible states. These are instantaneous readings, not a controlled benchmark.
- The source from `RunnerAuto-1.0.0-minimizacao-smart-game-mode.zip` sends `ViewportCommand::Visible(false)` in the close-to-tray branch, while launch-minimize sends `Minimized(true)`. Cargo.lock pins eframe 0.29.1.
- [egui #5229](https://github.com/emilk/egui/issues/5229) reproduces invisible-window event handling on 0.29.1. [#7776](https://github.com/emilk/egui/issues/7776) and [merged PR #7905](https://github.com/emilk/egui/pull/7905) document the busy event loop and the upstream correction in 0.34. The fix replaces inappropriate polling with waiting and throttles hidden-window repaints.
- The PR also references the open-source [Air Paste project](https://github.com/touchdawn/air-paste), whose commit 31b5882 changes eframe 0.29 close-to-tray to native minimization on Windows. Its author reports substantially lower CPU after the change. Those results belong to Air Paste, not RunnerAuto.

This is a strong source-level match. A Windows CPU trace or successful controlled A/B test is required to establish the precise source of the measured CPU in RunnerAuto itself.

## Localized correction

- Keep the existing eframe version and avoid `Visible(false)` for close-to-tray. Minimize the owned HWND with Win32, confirm with `IsIconic`, and use the official [ITaskbarList::DeleteTab](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-itaskbarlist-deletetab) to remove the taskbar entry only after the tray icon has registered. This taskbar handling is RunnerAuto-specific; it is not a copy of the Air Paste implementation.
- Restore via asynchronous native window activation and `ITaskbarList::AddTab` on the UI thread. If shell registration or tab removal fails, keep ordinary taskbar minimization. The original second-instance restore remains available. Do not move the iconic rectangle as though it were an off-screen docking position.
- Retain existing background work, repaint policy, docking controller, and Smart Game Mode. Avoid changing engine launchers and dependencies. Remove the old unconditional three-second process exit timer for tray Exit; route through normal application close handling. A blocked rollback cancels the exit request.
- New status messages use all three locale catalogs. Existing tray menu translation debt is outside the CPU fix.

## Windows validation (not run here)

Build with `build_windows.bat`. First run `cargo check --locked` and `cargo test --locked`. Compare the original and corrected build on the same Windows machine using an identical configuration and no active downloads. Test visible, taskbar-minimized, tray and docking states with and without Smart Game Mode, before and after a game session. Use at least 30 seconds per settled sample and repeat. Run:

```powershell
powershell -NoProfile -File .\scripts\diagnose_tray_cpu.ps1 -Scenario tray -Seconds 30
```

Repeat with `-Scenario visible`, `minimized`, `docked`, and `after-game`. This reports system-normalized process CPU, top thread CPU and memory, without altering settings. It cannot identify hot functions. If CPU persists, collect a CPU sampled trace with Windows Performance Recorder/Analyzer and inspect stacks for the highest-CPU thread. Verify that the icon restores the window, taskbar entry returns, Exit works, rollback close protection remains intact, second-instance restoration works, Explorer restart does not strand the window, and downloads continue. Test left/right docking independently and ensure normal minimize on launch continues to work. The custom shell/tab handling and all Windows runtime behavior remain unverified in this environment. Do not advertise measured CPU reduction until these tests pass.
