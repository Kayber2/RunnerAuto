# Smart Performance Profiles — architecture and validation

## Scope

The shared selector replaces the legacy global Normal/Sport/Quality launch-time profile. Both header and Home PROFILE column use `src/performance_profiles.rs`. The actual native settings file is the authority; legacy serialized fields are retained for backwards compatibility but no longer trigger writes at launch. The selected Home port and global PLAY action now resolve the same project; outside Home the selected/active installation remains the basis. The new settings do not modify launch adapters, SDKs, DLLs, dependencies, downloads, rollback or game files.

| Profile | Intent | Behavior |
| --- | --- | --- |
| Default | Engine defaults | Clear only managed options, not the whole INI |
| Sport | Performance | Documented low texture/quality tiers; performance scale if an active compatible upscaler exists |
| Normal | Balance | Documented middle texture/quality tiers; balanced scale if supported |
| Quality | Fidelity | Documented high texture/quality tiers; quality scale if supported |
| Custom | Manual state | Automatically identified when managed settings do not match a known profile; no write action |

Display resolution, upscaler provider, window mode, frame generation, frame cap, console Series S/X, experimental switches and unknown settings are not part of the quick profile. A manual change to an unrelated setting does not change the inferred profile. These profiles are not benchmark results or guaranteed FPS improvements. No adaptive VRAM optimization is claimed because the detected GPU record does not expose verified VRAM capacity.

## Adapter coverage

- LarpCity / LarpCity Neo / Larp AMD: the existing family settings path and catalog, a conservative allowlist of named quality levels and texture detail; no undocumented numeric quality ladder. Some quality keys are still described as untested by the source catalog; runtime effect depends on the release.
- MiniXS / JAXE: texture tiers and compatible active upscaler scale, as listed in their independent catalogs.
- VODKA / Sherex AMD / Project-Kovak / SHADDER: texture detail, draw scale, crowd/traffic density when present in the corresponding catalog, and compatible active upscaler scale.
- The shared plan checks each proposed value against the applicable catalog. Linked installations, unknown adapters, conflicting environment variables, ambiguous native sections, and unreadable configuration files are not silently edited. Native settings initialization is required for MiniXS and VODKA before selecting a profile, to avoid changing their existing launch-time fallback logic. Legacy data migration is left to the existing editor/launch path.
- Per-installation persistence follows native paths. Sherex uses LocalAppData and KOVAK may use shared LocalAppData or an environment-defined directory. Those are upstream contracts; distinct versions can share settings. The UI discloses this instead of promising isolation that is not implemented.

## Safe writes

The profile writes only managed INI fields. Existing contents are saved in a unique `settings.ini.profile-*.bak` file alongside the original. A same-directory tempfile is written and synced before publication. Existing contents are compared again before publication; creating a new file uses a no-clobber operation. This protects against typical interrupted writes, but is not a guarantee of full multi-process transactional locking. Backups are not automatically deleted. No old settings are migrated or reset automatically. Cached profile labels are invalidated on quick/advanced edits handled by these UI paths; otherwise refreshed on later UI frames after a short cache interval.

## Adding a port

1. Register the port and its launch adapter using the existing `port_manager` / `project_registry` integration.
2. Add its real settings path and documented field choices to the native settings adapter/catalog. If the native format is not INI, implement a dedicated settings adapter rather than fabricating INI keys.
3. Provide an eligible profile mapping for its real settings, or leave the quick profile unavailable. The common UI needs no per-port menu duplication.
4. Add registry and plan coverage tests and execute real runtime tests for supported GPU/OS/release combinations.
5. Update the three locale modules and feature inventories. The build and CI check semantic localization keys.

## Validation status

Added Rust regression tests for all nine registered port mappings, preserving unrelated settings, custom detection, file round-trip and previous-content backup, and guarding uninitialized legacy CLI engines. The toolchain is not available in this environment; these Rust tests have not been executed. Windows GUI/launch validation and actual SDK/runtime compatibility remain unverified. Python catalog and localization checks were executed. See `docs/smart-performance-profile-validation.txt` for results and source package comparison.
