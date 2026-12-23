# RunnerAuto — Features and capabilities

[Português (Brasil)](FEATURES.md) · **English (United States)** · [Español (España)](FEATURES_ES.md)

**Version 1.3.7 · Open-source desktop application · Rust · MIT**

Home now includes an infinite carousel. The catalog adds StivenLVDK by Stiven Melo. Select a project with the arrows, wheel, drag gesture or segments. With the card focused, Home and End jump to the ends and Space toggles autoplay. Choose the simple gallery or change the interval in Preferences. Autoplay defaults to off with a 2.8 s interval.

**[StivenLVDK](https://github.com/Stiven0101/StivenLVDK)** · Windows x64 · NVIDIA RTX / AMD experimental. Use the full release package. The integration uses bundled SDKs and the editor writes only documented options in `data/7952987A/settings.ini`.

RunnerAuto brings together the discovery, installation, updating, configuration and launching of game projects. Its goal is to simplify tasks that would otherwise require manual downloads, editing configuration files and using multiple standalone launchers.

> RunnerAuto manages third-party projects. It does not include original game files, host projects or replace the requirement to legally own the content being used.

## Overview

| Area | What RunnerAuto offers |
| --- | --- |
| Catalog | Fourteen integrated projects, release selection and hardware filters |
| Installation | Downloads, extraction, integrity validation and file organization |
| Local library | Installation management, launching, presets, saves and cache |
| Graphics settings | Quick profiles and engine-specific editors |
| Updates | Updates for projects and RunnerAuto itself; experimental Larp-family rollback |
| Storage | Space inventory, folders, data and maintenance tools |
| Personalization | Themes, background image, overlay and motion options |
| Localization | Brazilian Portuguese, US English and Spanish (Spain) |
| Diagnostics | Notifications, logs, error classification and built-in help |


## Management and recovery

- Restore saves across releases by date and time; independently choose to reuse the previous cache or start clean across all fourteen projects. Existing backups are retained; cross-release compatibility depends on the game.
- Check save snapshots before launch, every five minutes during play and at session end; skip unchanged data and record results in `save-backup.log`.
- Separate backups into `Backup/Save` and `Backup/Preset` by GPU, project and release; migrate without merging conflicting snapshots.
- Sort projects by storage usage and report Cache, Game Cache, Data, Project, Logs, Download and Backup separately.
- Local Library artwork and wordmarks, name search (Ctrl+F), selections retained across searches, bulk selection of visible matches, portable preset toolbar actions and game path aligned with the folder button.
- Restore the last custom profile from the header or Profile panel; refine Sport, Normal and Quality. Sport sets draw distance to 50% and pedestrian and traffic density to 25% where supported. Pass the selected render scale to Sherex AMD.
- Larp frame generator selector; 2x, 3x and 4x after explicit generator selection. Automatic clears the manual multiplier; changing multipliers preserves the generator. Engines may ignore or cap unsupported requests. Log the requested generator and multiplier.
- Experimental 120 FPS limit for VODKA, Sherex AMD, KOVAK and SHADDER; Default resets managed graphics settings including upscaler and frame generator. Pass Sherex AMD frame generation overrides separately from upscaling.
- Check stable releases at startup and open the updater from the notification; refine RTX detection, graphics filtering and carousel fading with or without a custom background, using curved gradients through the clipping boundary.


## 1. First launch and setup

- Two-step welcome wizard with automatic detection of the system display language.
- Assisted game-folder discovery and manual selection when needed.
- Centralized configuration of the game root folder for projects using this workflow.
- Default installation directory `C:\Games\RunnerAuto`, customizable in Preferences.
- Startup designed to avoid prematurely creating managed directories before the wizard is completed.
- Preservation of existing preferences and migration of compatible legacy settings.

## 2. Project catalog

- Horizontal project gallery with individual visual identities.
- Release lookup from each project's configured sources, including paginated API catalogs and known alternative sources.
- Version selection, package information and identification of main or experimental versions.
- Update checks at startup and on user request, without unnecessary periodic release requests.
- GPU detection and operating-system selection to filter available installation packages.
- Smart VRAM, RAM, PC profile and documented hardware requirement filters.
- Indication of existing installations and available versions.
- Access to project references, repositories and configured alternative release pages.

### Integrated projects

| Project | Compatibility covered by the code | Integration |
| --- | --- | --- |
| LarpCity | AMD / NVIDIA; platform variants according to releases | Larp-family installation, configuration and execution |
| LarpCity Neo | AMD / NVIDIA, depending on published packages | Independent, experimental integration |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero · Series S/X · FSR · XeSS · DLSS |
| Larp AMD | AMD Radeon | Larp-family installation, configuration and execution |
| MiniXS | Windows x64 · AMD / NVIDIA | Direct `MiniXS.exe` engine |
| VODKA | Windows x64 · NVIDIA; experimental AMD RDNA2+; Intel Arc path present in code | Direct `vodka.exe` engine; requires AVX2 |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 | VGLALALA · `vodka-rdna-win64.zip` · FSR · Agility SDK 1.620.2 |
| Sherex AMD | Windows x64 · AMD Radeon | Custom profile and launcher-free execution script |
| JAXE | Windows · AMD Radeon, with RDNA2+ referenced | Direct `jaxe.exe` engine |
| Project-Kovak | Windows x64 · NVIDIA / AMD; experimental Radeon | Direct `kovak.exe` engine |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon | 0.6.0 · Sherex AMD 2.4.28 · FSR / XeSS |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc | 1.10.0 · Series S/X · Direct3D 12 |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental | Stiven Melo · v3.9+ · GPL-3.0 |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML | PengVIn team · GPL-3.0-or-later |
| SHADDER | Windows x64 · AMD / NVIDIA | Direct `shadder-v10-engine.exe` engine in the v10.0 integration |

> Actual package availability and compatibility depend on the release, hardware and drivers. The VODKA catalog has additional installation filters: AMD from v0.7.0 and Intel Arc from v0.7.6, for stable releases. This describes the implemented filter, not certification of Intel Arc compatibility. Linux supports building the application and selecting a platform, but the external integrations listed above target Windows. Refer to the individual project notes. Unsupported external-engine releases can be viewed, but cannot be installed through the incompatible adapter. Remote histories may be incomplete if sources are unavailable.

## 3. Downloads, installation and integrity

- Package downloads from configured release sources, with progress tracking.
- Processing modal covering download, verification, extraction and finalization stages.
- Automatic SHA-256 validation is mandatory when a usable official checksum exists.
- Blocking of packages whose hash does not match the expected checksum; a warning and no verification badge when no official hash exists.
- Installation integrity record when SHA-256 comparison succeeds.
- ZIP extraction safeguards against invalid paths, symbolic links, overwriting and excessive expansion.
- Installation organization by GPU vendor and project under `Ports/`.
- Discovery of recognizable installations and migration of legacy structures, with protection against overwriting existing destinations.
- Engine dependency preparation where provided by the adapter, including Direct3D 12-related routines.
- Support for different package formats and names according to each project.

The SHA-256 badge confirms comparison with the published package hash at installation time; it is not a security audit of the content or continuous monitoring of installed files.

## 4. Local library and launching

- View installed projects, versions, paths, GPU, platform and installation date.
- Select the active installation and independently manage external engines.
- Launch and stop buttons, process tracking and UI state recovery when a session ends.
- Game-folder configuration and shortcuts to managed directories.
- Direct execution of compatible engines without relying on their external graphical interfaces.
- Access to settings editors, presets and project-specific features.
- Save import and export for projects with a data-management adapter.
- Assisted cleanup of recognized caches.
- Uninstallation with identity and directory checks; option to preserve saves where applicable.
- Local access to existing installations and settings while offline; new downloads and remote queries require internet access.

## 5. Graphics profiles and preset editors

- On native Larp projects, Sport uses medium shadows, reflections, water and global illumination, one level lower textures and balanced scaling with active FSR or DLSS. It preserves draw distance.
- **Smart Performance Profiles** — Default resets window, upscaling, generator, multiplier, FPS cap and managed quality. Resolution and Series S/X stay unchanged. Custom saves the last manual settings when you switch profiles. Sport, Normal and Quality adjust detail and the scale of an active compatible upscaler.
- Sherex AMD with FSR allows 3x/4x according to the catalog. Experimental 120 FPS limit for Sherex AMD, VODKA, KOVAK and SHADDER.
- Profiles are identified from the native INI, not a global preference; no automatic application at launch. Unique backups before editing existing files, synchronized temporary writes, conflict checks and blocking during operations or advanced editing.
- MiniXS and VODKA require native INI initialization first to preserve legacy launch behavior. Linked installations and conflicting settings are blocked; Sherex and KOVAK may share native paths across versions. Coverage of the nine adapters is structural, not certification of all releases. Rust and Windows tests remain pending.
- Series S/X console profile selection for projects offering that option.
- Quick controls for window mode, upscaling, frame generation and FPS limit, depending on engine capabilities.
- Detailed Larp-family settings editor, with display, controls, HUD, memory, upscaling, frames, quality, shadows, textures and other cataloged categories.
- Native editors and engine-specific preset adapters for external engines.
- Search within editors, restore defaults and save changes in supported formats.
- Preservation of technical parameters and identification of unavailable options.
- Independent settings according to project and adapter.

RunnerAuto configures engine parameters; it does not implement the game's graphics technologies. FSR, DLSS, Frame Generation, HDR and other options depend on the project, release and GPU. Some settings remain exclusively in the native game menu, such as SHADDER's advanced presets (F10).

[Smart performance profiles — technical notes](docs/SMART-PERFORMANCE-PROFILES.md)

## 6. Portable presets, saves and backups

- On uninstall, save backup is available when progress files exist in `saves` or `storage`. Cache and SDK removal are separate options, both off by default. The reusable VODKA SDK is kept in `Cache/SDK/<GPU>/VODKA`.
- Uninstall copies are kept in `Backup/Save` and `Cache/Preserved`. When reinstalling the same project, pick a save by date and time and separately choose to reuse the cache or start fresh. Copies remain available. Compatibility across versions depends on the game. Start with a clean cache after changing GPUs or drivers. RunnerAuto leaves driver caches and shared data in use untouched.
- In Preferences → Behavior, automatic save backups are enabled by default for all projects with a minimum interval of 20 minutes. Choose 5 to 60 minutes in 5-minute steps or 120 minutes. The first change is checked after 5 quiet seconds. RunnerAuto also checks at launch and exit. Turning backups off retains your interval, existing copies and manual export.
- In Storage, the SAVES menu combines export and import. Automatic backups shows size and count per project and GPU in each installation root. Cleanup requires confirmation and covers all versions in the selected group. Live saves, manual copies and modified backups are preserved. Cleanup supports automatic v1 and v2 copies with valid manifests.
- Rotation keeps up to three verified automatic backups per GPU, project and version, including the starting state when available. Only manifest-identified `auto-v2-*` folders qualify. Legacy, manual, import and modified copies remain outside rotation and may use additional space.
- Individual JSON preset import and export for compatible adapters.
- Select multiple projects in the Local Library to generate a preset bundle.
- Validation of project and release identity; multi-project bundles also consider the GPU.
- Import preview and confirmation before modifying files.
- Backup of existing settings before applicable imports, with attempted recovery on failure.
- Management of recognized engine saves, including profiles using `data/7952987A/`, `saves` or `storage`, depending on the adapter.
- Protection of existing saves before importing and the ability to export an independent copy.

Preset JSON files do not include executables, games, saves, credentials or local paths. Project-Kovak and SHADDER do not have preset exchange implemented by the current registry; a bundle may record their identity without inventing engine settings.

## 7. Updates and version history

### Project updates

- Check for new releases and select compatible packages.
- Full and incremental Larp-family updates with preparation separate from the active installation.
- Preservation of previous versions for restoration when the workflow produces a valid snapshot.

### Rollback (experimental)

The **VERSIONS** history shows the current release and local alternatives for the same project and GPU. Select a version and confirm to switch.

- MiniXS, VODKA, Sherex AMD, JAXE, Project-Kovak and SHADDER can switch between managed folders with matching manifests and executables. The previous folder and version-specific data are preserved. Reinstalling the same release reuses its folder. Older duplicates are never automatically deleted.
- LarpCity, LarpCity Neo, Larp AMD and Larp Zer0 AMD use local snapshots with SHA-256 manifests. Restoration verifies files and preserves recognized user data.
- Switching is blocked during gameplay or another operation. Keep independent backups. Save compatibility across versions is not guaranteed.

### Updating RunnerAuto itself

- Stable release checks against the official repository on startup (in the background) and manually through About; clickable new-version notice in the notification center, without automatic installation.
- Selection of eligible Windows x64 installers (EXE/MSI) with a SHA-256 digest.
- HTTPS download and size, format and integrity validation before execution.
- Backup of recognized local data before starting the official interactive installer.
- Application updates remain separate from project version management, without forced uninstallation by the updater.

The installer remains responsible for its own execution; automatic application rollback after installer failure is not guaranteed.

## 8. Hardware, monitoring and storage

- Hardware detection and GPU information, with refresh in Preferences.
- VRAM/RAM filters and documented hardware profiles, without treating missing data as proof of incompatibility.
- Windows x64 performance monitor with live FPS and local session history. Both controls default to on in new settings; saved choices are preserved.
- In Installed, the PRESET menu groups OPEN PRESET, JSON export and import.
- In **Hardware**, expand **Storage** to see the selected project’s total and its categories sorted by size, largest first. The scan includes local versions and available backups.
- Storage page with inventory by category, including projects and SDKs, downloads, data, caches, logs and backups.
- Expandable details by folder, project and GPU where available.
- Shortcuts to open directories, refresh the inventory, manage saves and maintain supported caches and dependencies.
- On-demand background storage scanning.

**Important:** measurements depend on ETW access and process identification. Storage totals are logical sizes and may differ from physically allocated space.

## 9. Interface, personalization and languages

- Rust desktop interface using egui/eframe and the Glow renderer.
- Top navigation between Home, Installed and Preferences, with access to help and notifications.
- Dark and light themes, emerald visual identity and a card gallery.
- Default Aurora background or custom image in accepted formats.
- Configurable overlay with hexadecimal color, opacity and enable/disable controls.
- Option to enable or disable the cards' Glow Hover effect.
- Reduced-motion and animation controls.
- Layout adapted to window size and modals for specific operations.

### Active languages

| Language | Code |
| --- | --- |
| Portuguese (Brazil) | `pt-BR` |
| English (United States) | `en-US` |
| Spanish (Spain) | `es-ES` |

Automatic mode detects the system display language. Unsupported languages use US English. Catalogs are embedded in the executable and localization works offline. Manual selection is persisted; legacy preferences are migrated to the active languages.

## 10. Preferences and behavior

- Configurable installation and game directories.
- Language selection and appearance customization.
- Configurable completion sounds.
- **Project CMD windows disabled by default**, with optional manual activation; logs remain available.
- Minimize on game launch and option to keep the application in the Windows system tray.
- Automatic SHA-256 validation details.
- Smart filter and visual effect controls.
- Restore default settings.
- Local preference persistence, with backup mechanisms and handling of write failures.

### Smart Edge Docking (experimental)

- Toggle under **Preferences → Behavior**, disabled by default, with persistent preferences and restoration of defaults.
- Left or right docking, monitor selection, activation area, configurable delays and animation durations; cursor-triggered hiding and revealing with reversible transitions.
- Compact panel with collapsible advanced settings. Turquoise indicator enabled by default; fullscreen reveal blocking and manual pin disabled by default. 2 px activation area, 0 ms opening delay, 150 ms hiding delay and 80 ms animations.
- The window does not reserve desktop work area; hiding preserves UI state and worker processing. Monitoring stops when the feature is disabled.
- Win32 implementation with cursor monitoring, shared-monitor-edge protection and positioning recovery. Resizing recalculates geometry without enabling the pin. Maximized and snapped windows use native hiding without slide animation, preserving their layout; changing displays may require restoring the window first. Linux retains normal window behavior.
- Experimental feature: compilation and interactive Windows validation, including mixed DPI, tray, games, recovery and resource usage, are still pending.

### Smart Game Mode (experimental)

- Excess redraw protection while hidden in the tray, minimized or hidden by Smart Edge Docking, even with Smart Game Mode disabled. Docking reveal and hide animations are not rate-limited.

- Also releases unused Home card textures after five seconds away from Home during a game, clears reconstructible header/About icon textures while hidden, and defers unsolicited connectivity probes while unfocused during play.

- Toggle under **Preferences → Behavior → Performance**, enabled by default for new settings and factory reset; explicit saved choices are preserved.
- Game-start minimization also checks the native Windows window state, preserving the hidden idle policy after the engine exits. Windows CPU validation is still pending.
- Close-to-tray uses native Windows minimization instead of making the egui window invisible, with controlled removal of the taskbar button and ordinary minimization as a fallback. Addresses the documented eframe 0.29 CPU issue; runtime validation is pending. See [tray diagnosis](docs/DIAGNOSTICOS.md).
- During a running session, reduces effects when unfocused; after 5 seconds continuously hidden, releases recreatable card and background textures. Reloads when visible, preserving settings and page state.
- Reuses session monitoring and existing power policy; does not terminate CMD/PowerShell or modify SDKs, saves, presets or game priorities.
- Actual savings depend on the renderer and engine. See [Smart Game Mode](docs/SMART-GAME-MODE.md) for tests and benchmarking.

## 11. Notifications, help and diagnostics

- Notification center for events, completions, warnings and errors.
- Discreet status messages and connectivity alerts.
- Built-in help for setup, installation, updating, caches and profiles.
- Classification of known launch, runtime and graphics-device errors.
- Technical details with exit codes and log excerpts where available.
- Retry option after recognized execution failures.
- Operation logs and diagnostic export support.
- About page with version, credits, licenses and the full legal notice.
- Optional voluntary project support through Ko-fi, without paid-exclusive features.

Diagnostics use observable application data and do not promise automatic identification of every driver or game failure's root cause.

## 12. Source architecture and maintenance

- `port_manager.rs`: common source and adapter registry for all fourteen projects, release queries, installation detection and shared installation worker; retains existing record formats and SDK/runtime preparation. Full update and rollback lifecycle unification remains incremental.
- Rust code with modular integrations, a central project registry and engine adapters.
- Downloads, installation and other heavy tasks run on worker threads in implemented workflows.
- JSON localization catalogs loaded on demand by language, validated in `build.rs`.
- Translation synchronization and audit scripts, AI agent instructions (`AGENTS.md`) and GitHub Actions checks.
- Bounded image caching and on-demand card resource loading.
- UI refresh frequency adjusted according to window state and game execution.
- Optimized Release builds with LTO and symbol stripping.
- Scripts for dependency preparation, Windows/Linux builds and Windows packaging.
- Portable executable and Windows NSIS/MSI installer generation according to configured build tools.
- Rust tests and technical documentation covering security, integrity, persistence and integrations.

There is no guaranteed maximum RAM or CPU consumption. Performance must be measured in each environment, and optimizations are not a substitute for functional tests.

## 13. Documentation and contributions

| Document | Contents |
| --- | --- |
| [README.md](README.md) / [English README](README_EN.md) | Overview, usage and build instructions |
| [User guide](docs/GUIA-DE-USO.md) | Operations and preferences |
| [Projects and compatibility](docs/PORTS-E-COMPATIBILIDADE.md) | Requirements and integrations |
| [Portable presets](docs/PRESETS-PORTAVEIS.md) | Format and import/export |
| [Project bundles](docs/PACOTES-PORTS-JSON.md) | Multi-project preset exchange |
| [Diagnostics](docs/DIAGNOSTICOS.md) | Error codes and investigation |
| [Performance](docs/DESEMPENHO.md) | Resource behavior and limits |
| [Localization](docs/ARCHITECTURE.md) | Maintaining the three languages |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Code contributions |
| [SECURITY.md](SECURITY.md) | Reporting security issues |
| [Legal notice](AVISO-LEGAL.md) | Responsibilities and third-party content |
| [Licenses and credits](LICENSES/README.md) | Third-party notices |

## Scope and release status

This inventory combines the 1.0.0 static review with the 1.0.0 changelog; the new changes were not revalidated against source in this update. Action availability depends on the project, version, hardware and installation state. Experimental features and limitations are identified separately. The review used to produce this document was static; it does not certify compatibility, complete localization, security or Windows functionality.

---

**RunnerAuto — originally created by Kayber.**  
[Repository](https://github.com/Kayber2/RunnerAuto) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues) · [MIT License](LICENSE)
