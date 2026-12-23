> Historical build reference preserved from the previous README. See [current features](../FEATURES_EN.md) for the current feature set.

## Windows prerequisites

Run **`instalar_dependencias.bat`** from the repository root. It checks/installs Rust/Cargo (MSVC target), Visual Studio C++ Build Tools/Windows SDK and Python for audit scripts, then runs `cargo fetch --locked`. Internet and Windows Package Manager (`winget`) are required; administrator approval may be needed. Use `instalar_dependencias.bat -WithPackager` to install the optional `cargo-packager` for NSIS/MSI. Logs: `install_dependencies.log`. Build with `build_windows.bat`. Restart Windows and rerun setup if requested. This does not install games, projects or GPU drivers.

# RunnerAuto 1.3.0

**Original author:** Kayber  
**License for original RunnerAuto code:** MIT  
**Primary platform:** Windows 10/11 x64 · the UI can also be built for Linux, with support varying by project.

**Official repository:** [github.com/Kayber2/RunnerAuto](https://github.com/Kayber2/RunnerAuto) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues)

RunnerAuto is an open-source desktop application for discovering, installing and organizing game compatibility projects and runtimes. Built with **Rust** and **egui/eframe**, it brings release catalogs, downloads, installation, updates, settings, save management, cache tools and diagnostics into one interface.

RunnerAuto does not include or provide original game files. Independent developers maintain the projects. RunnerAuto downloads their packages on demand from the official repositories. Their authors, trademarks, notices and licenses remain separate.

> **Attribution:** RunnerAuto was originally created by **Kayber**. Forks and modified versions should retain the original author credit, preserve the `LICENSE` file and clearly describe their changes. See [Open source, credits and forks](OPEN-SOURCE-AND-CREDITS.md).

## Install the released application

1. Open the repository's **Releases** tab.
2. Download the portable archive or installer for the desired release.
3. Extract the full archive when using the portable package.
4. Run `RunnerAuto.exe`.
5. Allow internet access so the app can query official release metadata and download project packages.

The portable build does not require a traditional installation. The default managed-project directory is `C:\Games\RunnerAuto` and can be changed under **Preferences → Installation**.

You must own a legitimate copy of the game. RunnerAuto does not download, install, modify or distribute original game files.

## Visual identity

The header, About page and Windows icons share the same emerald RA monogram. The `RunnerAuto` wordmark currently uses Poppins Bold Italic, included in the project under the SIL Open Font License 1.1. Exo 2 was approved as the intended future brand typeface, but it was not present in the supplied project archive and has not been bundled in this update. See [open-source credits and typography](OPEN-SOURCE-E-CREDITOS.md).

## Language picker flags

The language picker includes compact local SVG flags named with ISO 3166-1 alpha-2 codes. **Reference and credit:** [hampusborgos/country-flags](https://github.com/hampusborgos/country-flags/tree/main/svg), by Hampus Borgos. The upstream README states that flag representations are public domain and notes that local restrictions may apply to national symbols. The SVGs distributed in this project are simplified local redraws, not copied upstream files. See [`assets/icons/flags/README.md`](../assets/icons/flags/README.md).

## Build from source

Requirements: stable Rust, Cargo, and the Visual Studio C++ Build Tools/MSVC toolchain on Windows. Install Rust from <https://www.rust-lang.org/tools/install>.

```powershell
cargo check --locked
cargo test --locked
cargo build --release --locked --bin runnerauto
```

Windows scripts:

- `build_windows.bat` builds the Release executable and copies it to `dist\`.
- `build_installers_windows.bat` builds the installers configured in `packager.json`.
- `cargo check-SHA-256.bat` runs `cargo check`, 10 integrity tests and 2 SHA-256 preference persistence tests. Its report is written to `check_sha256.log`.

For Linux x86_64, use [the Linux build guide](BUILD-LINUX.md) and `bash build_linux.sh` (or `build_linux.bat` with WSL2 from Windows). Some integrations are Windows-only in this version.

## Basic usage

1. Open RunnerAuto and wait for the release catalog.
2. Check the detected operating system and GPU.
3. Select a project, choose a compatible release and click **Install**.
4. Follow the progress overlay. A missing official checksum produces a warning and no verification badge; a mismatched published hash blocks installation.
5. Open **Installed** to manage the project. Configure **Game Directory** when the integration requires it.
6. Configure supported presets and use **PLAY** when the project's launch integration is available.
7. Use **Uninstall** to remove a project; preserve saves when the option is offered.

Upscaling and Frame Generation choices in the Profile column are the same on every GPU (2x, 3x, 4x, 5x, 6x, 8x); the project decides what it runs: see [DLSS and Frame Generation](DLSS-E-FRAME-GENERATION.md) (Portuguese).

## Automatic SHA-256 validation

The switch is located at **Preferences → Behavior → Automatic SHA-256 Validation** and is enabled by default, including for existing settings files.

When enabled, RunnerAuto checks the official release API digest or a checksum/manifest attached to the same release, calculates the downloaded file hash in 1 MiB chunks, and compares both values before extraction. A mismatch aborts installation. If the upstream does not publish a usable SHA-256, the app displays a warning during installation, records a notification and continues without writing an integrity receipt or badge.

Manual imports also look for adjacent `.sha256` files and common checksum manifests. A missing checksum warns and continues without a badge; a mismatch blocks installation while validation is enabled. Turning the switch off skips the comparison and leaves the installation unverified.

`runnerauto-integrity.json` records that the source package passed verification at install time. It is not continuous monitoring of files after extraction.

## Integrated projects

| Project | Integration notes |
|---|---|
| LarpCity | Official releases filtered by GPU and platform. |
| LarpCity Neo | Experimental edition; keep separate from main LarpCity. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA |
| LARP AMD | AMD Radeon-focused upstream. |
| MiniXS | Windows x64, AMD and NVIDIA; RunnerAuto downloads the official `MiniXS.exe` asset automatically. MiniXS-Launcher is a complementary link, not the runtime. |
| VODKA | Windows x64, NVIDIA or experimental AMD Radeon RDNA2+, AVX2 required. AMD catalog shows stable releases v0.7.0+ only; start with FSR, Frame Generation off and NVIDIA features disabled on Radeon. The same `vodka-win64.zip` is used for both GPU vendors. Releases are queried from the official GitHub project first, with the Forgejo mirror at `git.gtahub.st/github/skuza-oss--vodka` as fallback. RunnerAuto launches the runtime directly and applies GPU-specific settings in `settings.ini`. See [VODKA integration](VODKA-INTEGRATION.md). |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 |
| Sherex AMD | Windows x64, AMD Radeon. |
| JAXE | Windows, AMD Radeon RX 6000 or newer; official Forgejo release. |


Always check the selected upstream release notes and compatibility requirements before installing experimental builds.

## Troubleshooting

- If the catalog does not load, check the network and whether the upstream repository is public.
- A missing SHA-256 warning means the upstream did not publish a usable checksum. The package will be installed without an integrity badge; proceed only with an official download.
- A SHA-256 mismatch means the file does not match the published digest. Do not force installation; download again from the official release.
- If the game is not found, set **Game Directory** to the folder containing `game_scarlett_master.exe`.
- Verify GPU, OS, architecture and project requirements (VODKA requires AVX2; Radeon RDNA2+ support is experimental and requires a stable v0.7.0 or newer release).

The in-app Help/Diagnostics area contains error details and diagnostic export. See [Troubleshooting](SOLUCAO-DE-PROBLEMAS.md).

## Open source, license and credits

Original RunnerAuto code is distributed under the **MIT License**. The original author is **Kayber**. Forks and modifications should retain the visible attribution “RunnerAuto — originally created by Kayber”, preserve the original `LICENSE`, and identify changes and later contributors separately.

The MIT license applies only to original RunnerAuto code. It does not grant rights to game files, trademarks or independent third-party projects. Preserve upstream notices, licenses and credits. See `LICENSES/` and [Open-source credits](OPEN-SOURCE-E-CREDITOS.md).

RunnerAuto is not affiliated with, endorsed by or authorized by Rockstar Games or Take-Two Interactive. Users must provide their own legally obtained game files.

## Support

Voluntary support helps maintain the project and its infrastructure: [Ko-fi](https://ko-fi.com/runnerauto). Contributions do not unlock paid projects, game files or exclusive features.


## Documentation languages

Project documentation is maintained in Brazilian Portuguese and English. Spanish is available in the application UI.

## Application languages

RunnerAuto supports Brazilian Portuguese (`pt-BR`), US English (`en-US`) and Spanish from Spain (`es-ES`), plus automatic system display-language detection. Other languages fall back to US English; Portuguese and Spanish variants map to their supported base languages. Localization works offline. Legacy preferences migrate without resetting unrelated settings.

Catalogs are validated at Rust build time. Run `python scripts/i18n_validate.py --strict` and `python scripts/audit_requested_localization.py --strict`. See `AGENTS.md` and `docs/ARCHITECTURE.md`.
