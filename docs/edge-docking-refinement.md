# Smart Edge Docking — compact controls and window-state handling

Base: RunnerAuto 1.0.0 shared core / Smart Edge Docking.

- New defaults for new/missing settings or explicit factory reset: feature off; right edge/current monitor; 2 logical px; opening 0 ms; hiding 150 ms; enter/exit 80 ms; indicator on; fullscreen blocking off. Explicit saved choices are retained. Pin remains session-only and manual.
- The compact preference card shows edge and monitor in two columns at sufficient width. Advanced settings are collapsed initially, with paired controls and responsive single-column fallback. Duplicate title removed. All controls remain available.
- Resize/move and edge changes rebuild geometry after a settling interval rather than setting the pin. Taskbar/focus and tray restoration do not automatically pin. Native failures remain fail-open with a cooldown.
- Maximized and recognized Snap windows use an empty Win32 window region to hide without moving or restoring their geometry. Revealing clears that region and raises without activation. This path intentionally does not slide. Normal windows retain horizontal transitions. A native probe detects actual window hit-testing and retains a fail-open watchdog. No desktop work-area reservation.
- A maximized window covers its monitor; automatic hiding occurs when the pointer actually leaves the window (e.g. taskbar, another display, or another overlapping app), not simply when it moves away from the edge while still inside the window. Changing to a different monitor while maximized may require restoring first. Unsafe shared edges remain blocked; Linux retains normal behavior.
- Native region handling, maximized/Snap, tray/focus, multi-monitor and DPI behavior require Windows runtime testing. A watchdog is a best-effort recovery, not a guarantee. No runtime validation or performance measurement was possible here. The Rust toolchain is not available in this environment.

## Validation

- Ran `python scripts/i18n_sync.py`, `python scripts/i18n_validate.py --strict`, `python scripts/audit_edge_docking_i18n.py`, `python scripts/audit_install_processing_i18n.py`, and `python scripts/audit_requested_localization.py --strict`. All passed. 1,334 keys per active locale, 24 docking keys per locale, zero structural errors. 
- Added/updated Rust regression tests for defaults, serialized settings and both-edge resized/full work-area geometry; these tests have not been executed.
- Compared source files against the input ZIP. No changes to engine integration modules, SDK/runtime scripts, dependencies, shared project manager, benchmarks or CHANGELOG.

## Windows acceptance tests before stable release

1. Compile and run `cargo test --locked` and `cargo check --locked`; build via `build_windows.bat`.
2. Enable docking on a clean configuration, confirm new defaults and compact controls, change settings and restart. Existing saved values should remain unchanged until reset or manually edited.
3. On both edges, resize/move repeatedly, maximize/restore and use Snap. Leave the window and return to the activation area. Confirm no automatic pin, normal-window slide and preservation of maximized bounds. Test taskbar and tray recovery, pin/unpin, disable/reset, and repeated monitor/edge changes.
4. Test mixed DPI, display removal, shared edges, native dialogs, game launch, background installation and offline use. Confirm the feature fails open if native positioning or region operations fail.
5. Review all three languages visually and compare idle CPU and memory with docking enabled and disabled.
