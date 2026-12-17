# RunnerAuto integration plan

Baseline: RunnerAuto-JAXE-MiniXS.zip; preserve existing changes.

- KOVAK: create src/kovak_catalog.rs; update src/main.rs, src/integrations/kovak.rs for launch-only resolution and native persistence.
- SHADDER: create src/shadder_catalog.rs; update src/main.rs and src/integrations/shadder.rs as required by native persistence.
- Sherex AMD: create src/sherex_catalog.rs; update src/main.rs and the existing Sherex integration as required by native persistence.
- Shared: update src/native_catalog.rs and src/home_panels.rs for metadata and quick controls; regenerate consolidated CSV.
- Validate each engine with cargo check before committing; release build and runtime checks last.

## Blockers
- Baseline cargo check cannot run: cargo is not on PATH and ~/.cargo/bin/cargo does not exist. No baseline compiler diagnostics can be established. The requested per-engine passing-check gate therefore cannot be satisfied.
