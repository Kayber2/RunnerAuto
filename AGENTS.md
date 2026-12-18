# RunnerAuto contributor rules

- Only `pt-BR`, `en-US`, `es-ES` are supported. Auto is a selection mode, not a locale.
- Every new UI text must be localized in all three languages. Existing `tr(locale, pt, en, es)` calls require three contextual strings; never omit a language or use raw user-facing literals. For metadata and dynamic messages, add full sentences to each matching module under `assets/i18n/locales/`. Preserve technical identifiers and named placeholders.
- Run `python scripts/i18n_sync.py` after editing modules. Do not edit generated `catalog.json` independently. Run `python scripts/i18n_validate.py --strict`, `python scripts/audit_install_processing_i18n.py`, `python scripts/audit_requested_localization.py --strict`, and `python scripts/localization/apply_preset_descriptions.py` before finishing. Run `cargo test` and `cargo check` when toolchain is available.
- Do not delete languages or copy English merely to satisfy checks. Keep wizard auto-detection, existing settings migration, offline support, UI design, projects and rollback intact.
- Report runtime tests not executed and known translation gaps honestly.

- Performance profiles: use `src/performance_profiles.rs` and the existing project registry/catalogs. New adapters must declare supported fields and native settings paths; do not force resolution, FPS, Frame Generation, providers, SDKs or runtime changes. Add profile localization keys to all three locale modules and run `python scripts/audit_performance_profiles_i18n.py`. Keep the header and Home selector on the same implementation.

- Smart Game Mode: reuse `src/smart_game_mode.rs` and the existing session lifecycle. Preserve engine scripts, process ownership, logs, SDKs and runtimes. Do not terminate auxiliary processes for memory savings or force working-set trimming. Validate new keys with `python scripts/audit_smart_game_mode_i18n.py`; use `scripts/benchmark_windows.ps1` for Windows comparison and document any untested behavior.
