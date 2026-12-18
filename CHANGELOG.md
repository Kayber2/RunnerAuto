# Changelog

All notable changes to RunnerAuto are documented here, starting with the public 1.0.0 release.

## [1.0.1] - 2026-12-18

### Added

- Restore save data across releases with snapshot selection by date and time.
- Allow users to reuse the previous cache or start with a clean cache when
  switching releases, while preserving existing backups. Apply this workflow
  to all nine projects.

- Show the Home carousel artwork and wordmark beside each installed project.

- Search installed projects by name with the magnifying glass or Ctrl+F.
  Keep selections across searches and select visible matches in bulk.
- Collapse portable preset actions into the Local Library toolbar and
  align the game path beside the folder button.

- Verify save snapshots before launch, every five minutes during play and at
  session end. Skip unchanged data and record the result in save-backup.log.

- Restore the last custom graphics profile from the header or Profile panel.
- Check for stable RunnerAuto releases at startup and open the updater from the notification.
- Add a frame generator selector to the Larp Profile panel.
- Record the requested frame generator and multiplier in launch logs.
- Offer an experimental 120 FPS limit for VODKA, Sherex AMD, KOVAK and SHADDER.

### Changed

- Sort projects by storage usage and organize storage reporting into Cache,
  Game Cache, Data, Project, Logs, Download and Backup, with separate Save
  and Preset backup categories.

- Reduce Sport draw distance to 50% and pedestrian and traffic density to 25%
  on projects with these controls. Pass the selected render scale to Sherex AMD.
- Blend carousel edges into the background using curved gradients and full
  coverage at the clipping boundary.

- Group automatic save and preset backups under `Backup/Save` and `Backup/Preset`
  by GPU, project and release. Migrate previous backup folders without merging
  conflicting snapshots. Update storage reporting and updater backup paths.

- Offer 2x, 3x and 4x in the Profile panel across all projects after an explicit
  generator selection. Returning to Automatic clears the manual multiplier.
  Engines may ignore or cap unsupported requests.
- Refine Sport, Normal and Quality settings and adjust carousel edge fading
  with and without a custom background.
- Refine RTX detection and graphics option filtering.

### Fixed

- Reset managed graphics settings, including the upscaler and frame generator,
  when applying the Default preset.
- Pass Sherex AMD frame generation overrides separately from upscaling.
- Preserve the selected generator when changing multipliers.

## [1.0.0] - 2026-12-16
