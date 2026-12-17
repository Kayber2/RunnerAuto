# Three-language localization

The active catalogs are `pt-BR`, `en-US`, `es-ES`. The 17 disabled language packs are in a separate backup. Existing `tr()` triples are preserved for context-sensitive phrases; modular JSON files are the canonical resource for metadata and dynamic strings. `scripts/i18n_sync.py` regenerates `catalog.json`; `build.rs` checks the catalog, manifest and exact module parity, then generates one compact embedded JSON per language. The runtime loads each language only on first use, without `Box::leak` or external stale overrides. Switching languages may retain already-used maps until process exit. No new runtime dependency or network access is required. Migration to Fluent is intentionally not included in this incremental change.

Legacy `AppLanguage` enum strings deserialize through serde aliases: Portuguese variants → Brazilian Portuguese; Spanish variants → Spain Spanish; English UK and all unsupported languages → US English. Auto remains Auto and resolves at startup. Fonts for external Unicode project names and paths are retained. The build cannot prove linguistic quality or detect every literal; UI testing is still required.

Benchmarks: the supplied attachment had invalid bare `93%` and `95%` tokens, normalized to numeric 93 and 95 in Project-Kovak. Other supplied fields and values are unchanged. Optional `playability` and `version` are parsed; no HUD layout change was made. These are manually maintained references, not measured or independently verified data.

The 104 formerly unresolved technical labels were localized as full labels; four shared technical names remain intentionally identical. The strict requested-screen audit accepts only these explicit exceptions.
