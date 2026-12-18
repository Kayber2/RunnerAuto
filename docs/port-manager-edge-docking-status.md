# Project manager and Smart Edge Docking — implementation status

Base: RunnerAuto 1.0.0 releases-links-features-trilingue.

## Shared core

- `src/port_manager.rs` provides the shared catalog lookup for nine projects, release queries, existing installation lookup and a common installation preflight and worker dispatcher.
- Native Larp and external adapters still have their own installation, execution and configuration contracts. No storage format migration is performed. Full unification of update publication, rollback, UI cards and save handling remains outstanding.
- The six external integrations, SDK/runtime preparation scripts, data files, Cargo manifest/lockfile, registry and rollback implementation are byte-identical to the previous distribution (22 protected files compared). No new dependencies.

## Smart Edge Docking (experimental)

- `src/edge_docking.rs`: Windows native window positioning, state machine, low-frequency cursor probe (80 ms only while active), configurable timing and edge sensitivity, monitor geometry checks, fullscreen/game suppression, temporary pinning, optional indicator, fail-open recovery, and reduced-motion handling.
- `src/main.rs`: settings with serde defaults, integration with existing behavior page, tray actions, rendering and worker processing. Disabled by default, including old configurations without the new field.
- `src/style/icons.rs`, `src/style/widgets.rs`, `src/app_update.rs`: pin icon, selector interaction tracking and modal visibility check.
- Linux: unsupported control disabled and normal window behavior preserved. Shared monitor edges and oversized/snapped/maximized windows suspend docking rather than risking an inaccessible window. Fullscreen prevention is conservative and also blocks automatic reveal when the launcher detects a running game.
- This is an experimental implementation, not a validated Windows feature. OS window movement, focus, monitor/DPI changes, animation, file picker, tray and game interactions require runtime tests. The requested open/hide delay is subject to cursor probe and UI scheduling latency.

## Localization and documentation

- 23 new semantic keys in each of pt-BR, en-US, es-ES (69 entries). Embedded catalog, modular files, manifest and build checks synchronized.
- FEATURES.md, FEATURES_EN.md, FEATURES_ES.md updated, explicitly marking docking experimental.
- Existing localization quality report still flags 11 dynamic notification candidates and two English-equivalent entries in each non-English locale. These are not new docking keys.

## Validation actually run

- `python scripts/i18n_validate.py --strict`: 1,333 entries per locale, zero missing, zero structural errors.
- `python scripts/audit_edge_docking_i18n.py`: 23 keys for each of three languages; no missing/inconsistent entries.
- `python scripts/audit_install_processing_i18n.py`: 22 messages per locale, passed.
- `python scripts/audit_requested_localization.py --strict`: 158 descriptions and 136 labels, zero unresolved; catalog errors zero.
- Translation quality and UI coverage audit reports regenerated.
- Compared protected files against original ZIP; all 22 identical.
- Added Rust regression tests for defaults and old settings, roundtrip, geometry, animation math and project registry; added Windows cargo check/test workflow. Rust toolchain and Windows runtime are unavailable in this environment; neither cargo check nor cargo test was executed here. No claim of successful compilation, all-project runtime compatibility, or measured performance.

## Required before stable release

Run `cargo check --locked` and `cargo test --locked` on Windows. Then compile via `build_windows.bat`. Test both edges, different resolutions and mixed DPI, monitor removal, Snap/maximize, fullscreen games, native dialogs, tray restoration, disable/re-enable, persistence/default reset, offline access, and continued installs while hidden. Compare CPU and memory with docking off/on. Exercise actual packages and execution for all nine projects on their supported GPU/OS combinations with their runtime dependencies. Validate three languages visually. Complete the remaining shared update/rollback/UI architecture separately; do not advertise universal rollback yet.
