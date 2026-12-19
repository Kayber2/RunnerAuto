# Smart Performance Profiles — architecture and validation

## Scope

The shared selector replaces the legacy global Normal/Sport/Quality launch-time profile. Both header and Home PROFILE column use `src/performance_profiles.rs`. The actual native settings file is the authority; legacy serialized fields are retained for backwards compatibility but no longer trigger writes at launch. The selected Home project and global PLAY action now resolve the same project; outside Home the selected/active installation remains the basis. The new settings do not modify launch adapters, SDKs, DLLs, dependencies, downloads, rollback or game files.

| Profile | Intent | Behavior |
| --- | --- | --- |
| Default | Engine defaults | Reset managed quality, window, upscaler, scale, FG provider, multiplier and FPS cap |
| Sport | Performance | Native Larp uses one texture level down, medium water, reflections, directional and local shadows and global illumination. The seven other managed quality settings stay low. Active FSR or DLSS uses balanced scaling. External adapters retain their own plans. |
| Normal | Balance | Documented middle texture/quality tiers; balanced scale if supported |
| Quality | Fidelity | Documented high texture/quality tiers; quality scale if supported |
| Custom | Manual state | Stored when leaving manual settings and restored on selection, using only managed keys |

The three quality tiers preserve window, cap, generator, multiplier and provider. Default clears those overrides. All profiles preserve Series S/X, output resolution and unrelated settings. The last manual configuration and the applied values live beside the native INI in `runnerauto-graphics-profile.json`. MiniXS window mode uses `menu_style.ini`. The files are staged before replacement and a failed replacement attempts rollback. Shared paths also share the saved custom profile.

## Tuning rationale and validation

| Tier | Active compatible upscale mode | Streamed texture levels dropped | Draw distance | Pedestrians | Vehicles |
| --- | --- | --- | --- | --- | --- |
| Sport | Performance | 2 | 50% | 25% | 25% |
| Normal | Balanced | 1 | 90% | 85% | 75% |
| Quality | Quality | 0 | 100% | 100% | 100% |

The last three columns apply only to Sherex, VODKA, KOVAK and SHADDER. Sport reduces CPU work from draw distance, pedestrian and traffic simulation. Sherex receives the requested scale in the child environment. These percentages are tuning choices, not benchmark results. MiniXS and JAXE adjust textures and compatible scaling only. Larp family tiers also use low/medium/high for the twelve managed quality keys. Some are experimental.

[AMD FSR integration guide](https://gpuopen.com/download/AMD_FidelityFX_Super_Resolution_3-Overview_and_Integration.pdf#page=59) describes the three scale modes. The [LARP environment reference](https://github.com/larpcity/larp/blob/main/docs/environment-variables.md) describes numeric FPS requests in the parent engine. The four previously capped forks expose 120 as experimental through the INI and a child-only variable. They may ignore or clamp it. Engine-specific limits follow the bundled catalogs. Sherex FSR 3x/4x uses motion-vector interpolation in the layer. The six external integrations have no verified 8x option. [NVIDIA DLSS 4.5](https://www.nvidia.com/pt-br/geforce/news/dlss-4-5-dynamic-multi-frame-gen-6x-2nd-gen-transformer-super-res/) describes 6x on compatible hardware, which does not add that option to older integrations.

For a runtime comparison use the same route, warmed shader cache, resolution and driver. Disable FG and compare three runs per tier with base FPS, 1% lows, frame time, GPU usage and VRAM. Check in-game settings after restart, then test FG separately. For a 120 cap test, compare with 60 in a scene capable of exceeding 60 real FPS, with VSync and external caps disabled. No GPU measurements are included.

## Adapter coverage

- LarpCity / LarpCity Neo / Larp AMD / Larp Zer0 AMD: the existing family settings path and catalog, a conservative allowlist of named quality levels and texture detail; no undocumented numeric quality ladder. Some quality keys are still described as untested by the source catalog; runtime effect depends on the release.
- MiniXS / JAXE: texture tiers and compatible active upscaler scale, as listed in their independent catalogs.
- VODKA / Sherex AMD / Project-Kovak / SHADDER: texture detail, draw scale, crowd/traffic density when present in the corresponding catalog, and compatible active upscaler scale.
- The shared plan checks each proposed value against the applicable catalog. Linked installations, unknown adapters, conflicting environment variables, ambiguous native sections, and unreadable configuration files are not silently edited. Native settings initialization is required for MiniXS and VODKA before selecting a profile, to avoid changing their existing launch-time fallback logic. Legacy data migration is left to the existing editor/launch path.
- Per-installation persistence follows native paths. Sherex uses LocalAppData and KOVAK may use shared LocalAppData or an environment-defined directory. Those are upstream contracts; distinct versions can share settings. The UI discloses this instead of promising isolation that is not implemented.

## Safe writes

The profile writes only managed INI fields. Existing contents are saved in a unique `settings.ini.profile-*.bak` file alongside the original. A same-directory tempfile is written and synced before publication. Existing contents are compared again before publication; creating a new file uses a no-clobber operation. This protects against typical interrupted writes, but is not a guarantee of full multi-process transactional locking. Backups are not automatically deleted. No old settings are migrated or reset automatically. Cached profile labels are invalidated on quick/advanced edits handled by these UI paths; otherwise refreshed on later UI frames after a short cache interval.

## Adding a project

1. Register the project and its launch adapter using the existing `port_manager` / `project_registry` integration.
2. Add its real settings path and documented field choices to the native settings adapter/catalog. If the native format is not INI, implement a dedicated settings adapter rather than fabricating INI keys.
3. Provide an eligible profile mapping for its real settings, or leave the quick profile unavailable. The common UI needs no per-project menu duplication.
4. Add registry and plan coverage tests and execute real runtime tests for supported GPU/OS/release combinations.
5. Update the three locale modules and feature inventories. The build and CI check semantic localization keys.

## Validation status

Added Rust regression tests for all nine registered project mappings, preserving unrelated settings, custom detection, file round-trip and previous-content backup, and guarding uninitialized legacy CLI engines. The toolchain is not available in this environment; these Rust tests have not been executed. Windows GUI/launch validation and actual SDK/runtime compatibility remain unverified. Python catalog and localization checks were executed. See `docs/smart-performance-profile-validation.txt` for results and source package comparison.


## GTAHub cross-check

- [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) advertises DLSS 2–6x, but the older INI table only lists up to 4x. Treat 5x/6x as experimental on RTX 50. FSR and Ditto remain 2x, MVFG up to 4x.
- [SHADDER](https://git.gtahub.st/github/shadder6--SHADDER) and [VODKA](https://git.gtahub.st/github/skuza-oss--vodka) describe optional or bundled MFG functionality for earlier RTX generations. Choose DLSS explicitly. The direct CLI may lack the launcher's additional runtime. No extra DLL is installed by the selector.
- [JAXE](https://git.gtahub.st/MrEikka/jaxe) mentions NVIDIA builds in its summary, while the README and [release notes](https://git.gtahub.st/MrEikka/jaxe/releases) focus on Radeon. Do not infer DLSS availability from the summary alone.
- [KOVAK](https://git.gtahub.st/github/wagnur--Project-Kovak) requires the matching graphics runtimes. The Sherex 2.5.28 upstream source could not be confirmed. Its FSR 3x/4x options follow the bundled 2.4.28 catalog.
