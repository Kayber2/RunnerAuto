# Preset descriptions localization — 2026-12-16

Base: `RunnerAuto-1.0.0-localizacao-areas-revisadas.zip`.

- All 127 missing description strings from the previous audit now have whole-sentence translations in 14 non-English base languages. Portuguese and Spanish regional variants inherit their base translations. English and UK English retain the upstream descriptions.
- 2,540 values (127 strings × 20 locales), including 2,286 non-English values, are installed in the embedded and modular catalogs. Existing unrelated strings and all Rust engine/configuration source files are preserved.
- The existing `translate_description()` route is used by both `settings_page.rs` and the native settings in `main.rs`; no runtime translation service or token-level sentence translation is used.
- Tests: `python scripts/localization/apply_preset_descriptions.py` (catalog equality, exact entries, technical identifiers, number preservation); `python scripts/i18n_validate.py --strict`; `python scripts/audit_requested_localization.py --strict-descriptions` (158 distinct descriptions, zero missing for every non-English locale); `python scripts/audit_install_processing_i18n.py`.
- Added the description regression checks to GitHub Actions. The phrase inventory is under `scripts/localization/` for review and reproducibility (`--write` reapplies it).
- Limitations: no Windows GUI rendering test, no native-speaker review of all 14 languages, no Rust build executed. Remaining short labels (including technical names), dynamic UI messages outside this scope and regional phrasing are not certified as complete. No claim of full application localization.
