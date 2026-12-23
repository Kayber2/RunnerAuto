<p align="center"><img src="assets/icons/runnerauto.png" width="120" alt="RunnerAuto"></p>
<h1 align="center">RunnerAuto</h1>
<p align="center">Open-source manager for game projects and compatibility runtimes</p>
<p align="center"><img src="https://img.shields.io/github/v/release/Kayber2/RunnerAuto?color=13A984" alt="Latest release"> <img src="https://img.shields.io/badge/Rust-orange" alt="Rust"> <img src="https://img.shields.io/badge/egui%2Feframe-purple" alt="egui/eframe"> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a></p>
<p align="center"><a href="README.md">Português</a> · <a href="README_EN.md">English</a> · <a href="README_ES.md">Español</a></p>
<p align="center"><a href="https://github.com/Kayber2/RunnerAuto/releases"><img src="https://img.shields.io/badge/RunnerAuto-Download-13F9C0?style=for-the-badge&amp;logo=github&amp;logoColor=black" alt="Download RunnerAuto"></a></p>
<p align="center">Windows 10/11 x64 · Linux x86_64 (experimental)</p>
<p align="center"><a href="#player">Player / End user</a> · <a href="#developer">Developer / Dev</a></p>

**RunnerAuto** is a desktop application built with **Rust** and **egui/eframe**. It brings together release catalogs, downloads, installation, updates, configuration, save management, cache tools and diagnostics for independent game compatibility projects.

> [!NOTE]
> **Original attribution**
>
> RunnerAuto was originally created by **Kayber**. See the license and credits section for information about forks.

## RunnerAuto 1.3.9

RunnerAuto 1.3.9 starts Larp More Better and Victory Bogdy directly from the command line. Set the game folder in Installed and use the Profile gear to edit presets. Linux support through GE-Proton is experimental.

Home now includes an infinite carousel. The catalog adds [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) by Stiven Melo.

> [!WARNING]
> **The Linux version is experimental and has not yet been tested in real-world use or in-game.**

**[PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) 0.3.0** · PengVIn team · [GPL-3.0-or-later](LICENSES/PengVIn.txt) · [Presets](docs/PENGVIN.md)

On Linux x86_64, download `RunnerAuto-1.3.9-Linux-r25-x86_64.run` into Downloads. Open a terminal in that folder (use **Open in Terminal** in your file manager) and run:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Do not use `sudo` or `chmod`. The installer adds RunnerAuto to the Applications menu and, when a desktop folder is configured, creates a desktop shortcut with the app icon. Launch it from the menu or shortcut. Select PengVIn on Home and confirm the destination. The wizard prepares Radicle and links the executable after the build. Use Profile → Preset editor and click Apply before playing.

Open **Benchmarks** beside **Installed** to view **Performance history** and the **Leaderboard**. Select a project at the top of the page. Monitoring stays in **Hardware**.

The updater respects Windows policy. SHA-256 verification is mandatory when a hash is available. The build guide describes installer checks.

[Privacy](PRIVACY.md#english) · [Security](SECURITY.md) · [Linux build guide](docs/BUILD-LINUX.md)


On Windows x64, **Monitor performance** and **Show live FPS** are enabled in new settings. Saved choices are preserved. The gear opens the offline PresentMon repair and ETW test, live FPS, RAM and VRAM sampling, recovery and retention settings. After exit, check the last session and per-project history under `Monitor\FPS`. Hardware shows local performance measurements only. [Measurement notes in Portuguese](docs/MONITOR-1.3.4.md).

## RunnerAuto 1.3.3

Close the game and select **Repair dependencies** under **Installed** for the affected project. All three folder shortcuts remain available while playing. [Tested packages and XeSS-FG support (Portuguese)](docs/SDK-1.3.3.md).

## About the project

RunnerAuto automates repetitive project management tasks. It queries each project’s configured sources and downloads packages on demand. **It does not include or supply original game files.** Use only legitimately obtained content whose use is permitted by applicable licenses and law.

- Project and release catalog with operating system and GPU filters.
- Installation and updates from configured package sources.
- Directory, preset and engine-specific settings management.
- Save management, backups, cache and diagnostic tools.
- Portuguese, English and Spanish UI, light/dark themes and notifications.

<a id="player"></a>

## Player / End user

### 1. Download RunnerAuto

**No Rust, Cargo or compilation is required to play.** Open [RunnerAuto Releases](https://github.com/Kayber2/RunnerAuto/releases), then the **Assets** section for the latest stable release.

| File / platform | Type | Which one? |
| --- | --- | --- |
| `RunnerAuto-setup-x64.exe` | Installer | **Recommended** for most players. |
| `RunnerAuto-1.3.9-Linux-r25-x86_64.run` | Per-user Linux installer | **Recommended** for Linux x86_64; adds an applications-menu entry and desktop shortcut. |
| `RunnerAuto-linux-x86_64-Experimental` | Native Linux executable | Manual/experimental alternative; glibc 2.39 or newer. |

Download just **one** option. Asset names may change between releases. Distribution of the portable executable is temporarily paused while an antivirus alert is under review. Do not download the automatic **Source code** archive if you only want to play.

#### Linux x86_64 — how to run

Download `RunnerAuto-1.3.9-Linux-r25-x86_64.run` from **Assets**. Open a terminal in Downloads and run:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Run as your desktop user, without sudo or chmod. The installer places the app in `~/.local/share/runnerauto-app`, adds an Applications-menu entry and creates `RunnerAuto.desktop` in the desktop folder configured by the system. Existing user-created shortcuts are preserved. Add `--verify` to check the embedded payload before installation or `--uninstall` to remove the app files. User settings and saves are preserved.

Expected compatibility (not runtime-tested): Ubuntu 24.04/26.04, Mint 22.x, Debian 13, recent Fedora, updated Bazzite, Arch and CachyOS. Requires a graphical X11/Wayland session and compatible libraries/drivers. Ubuntu 22.04 and Debian 12 do not meet this build’s glibc minimum. SteamOS depends on its version. See the Linux guide. [Linux guide](docs/BUILD-LINUX.md).

### 2. Install and complete the Wizard

1. On Windows, run the installer. On Linux, run the `.run` file with `bash` as shown above.
2. Open RunnerAuto. On first launch, the two-step welcome wizard helps set up the application and detects the system language.
3. Select the **original game's root folder**. Use assisted discovery or manually select the folder containing `game_scarlett_master.exe` when required by the integration. Do not select only the executable.
4. Confirm the wizard options and finish. The default managed directory is `C:\Games\RunnerAuto` (Windows) or `~/Games/RunnerAuto` (Linux), configurable under **Preferences → Installation**. It is separate from the original game folder.

### 3. Choose a project and play

1. On **Home**, check the detected/selected GPU and OS.
2. Choose a compatible project and release. Read its requirements and release notes.
3. Click **Install**. RunnerAuto downloads the configured package, checks SHA-256 when available and prepares the installation. Wait for completion.
4. Select the installation under **Installed** or in the catalog. Review **Game Directory** and graphics presets if needed.
5. Click **PLAY**. To end a managed session, use **STOP** when available or close the game normally.

You're ready! You do not need to install all fourteen projects. RunnerAuto does not supply original game files.

### RunnerAuto demos

Real recordings of the Portuguese interface, edited for demonstration.

**Application overview**

Explore the catalog, local library and preferences.

<p align="center"><img src="assets/demo.gif" width="100%" alt="Application overview"></p>

<details>
<summary><strong>Import a save</strong></summary>

Open Installed, choose Save → Import save, select the folder and confirm. Back up your saves first.

<p align="center"><img src="assets/import-save.gif" width="100%" alt="Import a save"></p>

</details>

<details>
<summary><strong>Smart presets</strong></summary>

Explore performance profiles and graphics settings available for the selected engine.

<p align="center"><img src="assets/smart-presets.gif" width="100%" alt="Smart presets"></p>

</details>


### Requirements and compatibility

- **Windows 10/11 x64** is the primary platform; the listed installers are for Windows.
- **Linux** support is partial. LarpCity has a dedicated path, subject to release and dependencies. Full project, tray and installer parity is not guaranteed.
- Internet is required for remote catalogs, downloads and update checks. Installed projects and local settings remain accessible offline where supported.
- A legitimate copy of the game, disk space and a GPU/CPU compatible with the selected project.

### Features

| Feature | What it offers players |
| --- | --- |
| Fourteen-project catalog | GPU/OS filtering, main and experimental releases. |
| Smart Filters | VRAM, RAM, PC profile and hardware requirement filters. |
| Smart Performance Profiles | Default, Sport, Normal and Quality; Custom is inferred from managed settings. Preserves resolution, upscaler provider, Frame Generation, frame cap and window mode. |
| Smart Game Mode | Enabled by default; designed to reduce launcher workload during games, without a guaranteed FPS gain or fixed RAM saving. |
| Smart Edge Docking | Experimental Windows edge docking, off by default; reveals the window from the screen edge. |
| Window behavior | Minimize on launch or close; tray uses native Windows minimization, tray restoration and a taskbar fallback. The user reported 0% CPU in the tested scenario; not a universal guarantee. |
| Local library | Installations, updates, presets, saves, backups, cache and storage. |
| SHA-256 integrity | Automatic package verification when a usable upstream hash exists. |
| Offline mode | Access local installations and settings without blocking the interface when offline. |
| UI | Portuguese, English and Spanish, light/dark themes, notifications and diagnostics. |
| Rollback (experimental) | Version history restores local snapshots for the Larp family and activates compatible local versions for the six external projects. |
| Portable presets | Individual or bundled JSON import and export for compatible adapters. |
| RunnerAuto updates | Check launcher releases and prepare eligible Windows installers with integrity verification. |
| Performance monitor | Live FPS, session results and sampled memory on Windows x64. |

Smart modes depend on the engine and platform. Recent changes reflect documentation and implementation history, not certified performance or exhaustive testing.



### Management and recovery

- Restore saves across releases by date and time; independently choose to reuse the previous cache or start clean across all fourteen projects. Existing backups are retained; cross-release compatibility depends on the game.
- Check save snapshots before launch, every five minutes during play and at session end; skip unchanged data and record results in `save-backup.log`.
- Separate backups into `Backup/Save` and `Backup/Preset` by GPU, project and release; migrate without merging conflicting snapshots.
- Sort projects by storage usage and report Cache, Game Cache, Data, Project, Logs, Download and Backup separately.
- Local Library artwork and wordmarks, name search (Ctrl+F), selections retained across searches, bulk selection of visible matches, portable preset toolbar actions and game path aligned with the folder button.
- Restore the last custom profile from the header or Profile panel; refine Sport, Normal and Quality. Sport sets draw distance to 50% and pedestrian and traffic density to 25% where supported. Pass the selected render scale to Sherex AMD.
- Larp frame generator selector; 2x, 3x and 4x after explicit generator selection. Automatic clears the manual multiplier; changing multipliers preserves the generator. Engines may ignore or cap unsupported requests. Log the requested generator and multiplier.
- Experimental 120 FPS limit for VODKA, Sherex AMD, KOVAK and SHADDER; Default resets managed graphics settings including upscaler and frame generator. Pass Sherex AMD frame generation overrides separately from upscaling.
- Check stable releases at startup and open the updater from the notification; refine RTX detection, graphics filtering and carousel fading with or without a custom background, using curved gradients through the clipping boundary.

### Available projects

| Project | Indicative compatibility |
| --- | --- |
| [LarpCity](https://git.larpcity.xyz/larpcity/larp) | AMD / NVIDIA; platforms depend on releases. |
| [LarpCity Neo](https://git.larpcity.xyz/larpcity/larpcity-neo) | AMD / NVIDIA depending on package; experimental. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA |
| [Larp AMD](https://git.gtahub.st/github/iceboerg00--larp-amd) | AMD Radeon. |
| [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) | Windows x64 · AMD / NVIDIA. |
| [VODKA](https://github.com/skuza-oss/vodka) | Windows x64 · NVIDIA RTX and AVX2 CPU; other paths experimental/unconfirmed. |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 |
| [Sherex AMD](https://github.com/lyrio4148-code/Sherex-AMD) | Windows x64 · AMD Radeon. |
| [JAXE](https://git.gtahub.st/MrEikka/jaxe) | Windows · AMD Radeon, RDNA2+ per requirements. |
| [Project-Kovak](https://git.gtahub.st/github/wagnur--Project-Kovak) | Windows x64 · NVIDIA / AMD; experimental Radeon. |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML |
| [SHADDER](https://github.com/shadder6/SHADDER) | Windows x64 · AMD / NVIDIA, depending on release. |

Package availability, upscaling and graphics features depend on the engine release, GPU and drivers. See [Projects and compatibility](docs/PORTS-E-COMPATIBILIDADE.md).

### Quick help

- **Catalog unavailable:** check the network or upstream; use your local library offline.
- **Game not found:** review **Game Directory** and select the correct root folder.
- **Unsupported GPU:** choose a compatible project or release; do not force installation.
- **SHA-256 mismatch:** do not bypass the error; stop installation and check the source and published hash before trying again. Missing upstream hashes produce a warning and no verification badge.
- **Launch issues:** use Help/Diagnostics and logs, or open an [Issue](https://github.com/Kayber2/RunnerAuto/issues) without personal data.

[Usage guide](docs/GUIA-DE-USO.md) · [Installation](docs/INSTALACAO-E-PRIMEIROS-PASSOS.md) · [Troubleshooting](docs/SOLUCAO-DE-PROBLEMAS.md)

---

<a id="developer"></a>

## Developer / Dev

### System architecture and engineering

The shared core coordinates project registration, release discovery, installation detection, destination preflight and installation worker dispatch. Downloads, integrity and extraction use common services. Adapters retain engine-specific SDKs, runtimes, configuration and launch. All fourteen projects share the Versions panel and the installed projects list.

![RunnerAuto system architecture](assets/SystemArchitectureEngineering-v1.0.webp)

![Restoring a local version](assets/workflow-v1.0.webp)

These figures are conceptual views of the 1.0.0 architecture; Larp-family rollback and Windows edge docking are experimental.

### Build from source

Install stable Rust, Cargo and Visual Studio C++ Build Tools/MSVC on Windows. Clone or download the source and run from its root:

```bash
cargo check --locked
cargo test --locked
cargo build --release --locked --bin runnerauto
```

| Script | Purpose |
| --- | --- |
| `build_windows.bat` | Prepare a Release executable. |
| `build_installers_windows.bat` | Build installers using `packager.json`. |
| `cargo check-SHA-256.bat` | Run compilation, integrity and SHA-256 preference migration checks. |

For Linux x86_64, run `bash build_linux.sh --install-deps` (Ubuntu/Debian) and `bash build_linux.sh`. On Windows 10/11 with WSL2, use `build_linux.bat --install-deps` and `build_linux.bat` with WSL2 and Rust installed inside Linux. The native executable and `.run` installer are written to `dist/linux/`. See the [Linux build guide](docs/BUILD-LINUX.md). Linux support remains experimental, without guaranteed Windows parity.

### Organization and integrity

- Windows installations: `C:\Games\RunnerAuto\Ports\AMD` and `C:\Games\RunnerAuto\Ports\NVIDIA` where applicable; presets, saves, cache and logs follow engine-specific integrations.
- SHA-256 validation is mandatory whenever available. It compares the published digest before extraction when available. A mismatch blocks installation; a missing hash produces a warning and no badge.
- A successful comparison creates `runnerauto-integrity.json`. It records validation at installation time, not subsequent file changes. Turning off the preference skips the comparison.
- Shared core and engine adapters retain upstream SDKs, dependencies and launch requirements. Presets and capabilities are not necessarily equivalent across engines.
- Smart Game Mode reduces background work and releases rebuildable graphics resources after five seconds of continuous hiding during a session. The tray fix avoids the eframe 0.29.1 invisible-window path through native minimization. A test by the author reported 0% CPU in the tray; no controlled benchmark or universal RAM/CPU guarantee is available.

### Documentation, testing and contribution

[FEATURES — English](FEATURES_EN.md) · [Português](FEATURES.md) · [Español](FEATURES_ES.md) · [Contributing](CONTRIBUTING.md) · [SHA-256](docs/INTEGRIDADE-SHA256-E-APOIO.md) · [Project credits](LICENSES/PORTS-AUTORES.md)

#### Additional documentation

**Features and performance** — [Smart Performance Profiles](docs/SMART-PERFORMANCE-PROFILES.md) · [Smart Game Mode](docs/SMART-GAME-MODE.md) · [Smart Edge Docking](docs/SMART-GAME-MODE.md) · [Experimental rollback](docs/GUIA-DE-USO.md) · [Portable presets](docs/PRESETS-PORTAVEIS.md) · [Performance monitor](docs/MONITOR-1.3.4.md) · [Performance](docs/DESEMPENHO.md) · [Tray diagnosis](docs/DIAGNOSTICOS.md)

**Development and publishing** — [Documentation index](docs/README.md) · [Architecture and integration](docs/ARCHITECTURE.md) · [Localization](docs/ARCHITECTURE.md) · [Agent instructions](AGENTS.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [Third-party licenses](LICENSES/README.md) · [Full legal notice](LEGAL.md) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues)

Fork the repository, create a branch, run tests, describe changes and open a pull request. Update all three locales and relevant documentation when changing strings. Preserve existing installations and test GPU filtering, offline mode, downloads, integrity, presets, saves and window lifecycle. Do not include original game files, secrets or unauthorized third-party binaries.

### Open source, author and credits

- [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) — **PengVIn team** · [GPL-3.0-or-later](LICENSES/PengVIn.txt)
- [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) — **Stiven Melo** ([Stiven0101](https://github.com/Stiven0101)) · [GPL-3.0](LICENSES/StivenLVDK.txt) · [Releases](https://github.com/Stiven0101/StivenLVDK/releases)

Original RunnerAuto code is distributed under the **MIT License**. The original author is **Kayber**.

<a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-13A984" height="80" alt="MIT License"></a>

> [!NOTE]
> **Attribution for forks and modifications**
>
> As a voluntary acknowledgment, modified versions are encouraged to retain the statement **“RunnerAuto — originally created by Kayber”**, identify new contributors and describe their changes. This request adds no conditions to the MIT License. The license requires retaining the copyright and permission notices in copies or substantial portions of the software. See `LICENSE`.

The RunnerAuto MIT License applies to its own code released under that license. Third-party components, dependencies, projects, games, trademarks and other materials remain subject to their respective rights, licenses and terms. Catalog inclusion does not imply redistribution permission, approval or partnership. Retain applicable third-party notices.

### ☕ Support the project

RunnerAuto is an independent open-source project. Voluntary contributions help maintain its code and infrastructure.

<p align="center"><a href="https://ko-fi.com/runnerauto"><img src="https://img.shields.io/badge/Ko--fi-Support%20via%20Ko--fi-FF5E5B?style=for-the-badge&amp;logo=ko-fi&amp;logoColor=white" height="42" alt="Support via Ko-fi"></a></p>
<p align="center"><sub>Support does not purchase games, projects, exclusive access or guarantees of support, updates or services.</sub></p>

**Legal notice and limitations:** RunnerAuto is an independent project, not affiliated with, sponsored or endorsed by Rockstar Games or Take-Two Interactive. Third-party names and trademarks belong to their respective owners. The software is provided as is under the applicable license, without additional warranties and subject to mandatory statutory rights. Compatibility, availability and performance vary with projects and environments. Check applicable licenses and terms before downloading or running third-party content. SHA-256 comparison does not establish absence of malware, independent authenticity or legal authorization of a package. Substantiated third-party rights concerns may be sent through the repository contact channel without publicly sharing personal information or protected material.


[Build and reference guide](docs/BUILD-REFERENCE-EN.md)
