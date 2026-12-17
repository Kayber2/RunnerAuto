# Release catalog and repository links — 2026-12-16

## Changes

- GitHub REST pagination follows the `Link` next-page indication; configured Forgejo APIs are queried by page until empty. A 50-page safety limit and repeated-page detection prevent unbounded requests. Earlier pages are kept if a later request fails; diagnostics are written to stderr. The existing Atom/HTML fallback remains limited, and network errors or unavailable repositories can leave history incomplete.
- Merge configured source catalogs by exact tag, retaining an entire release from one source rather than combining potentially inconsistent assets. Prefer an entry with an eligible runtime over an ineligible duplicate. Existing repository identities are retained; unrelated forks are not substituted.
- External engine history separates viewing from installation. Unsupported packages or GPU combinations are marked view-only, with install checks in both the UI and worker. The SHADDER adapter still requires its known v10.0 runtime package; older releases are not asserted to be compatible. JAXE remains AMD-only in RunnerAuto. The Larp-family platform/GPU asset-selection rules remain active.
- Open repository and release links using the existing `webbrowser` dependency rather than invoking a shell command. Reject malformed/non-web URLs and report browser failures in the UI. Log folders still use the file manager. Expose configured alternate release links for MiniXS and Project-Kovak.
- New UI messages and the About project count are localized in pt-BR, en-US and es-ES. The catalog is synchronized.
- Full feature documentation is provided in Portuguese, English and Spanish, with navigation links between the three versions.

## Validation and limitations

- Added Rust regression tests covering duplicate-tag merging and blocked historical releases. Rust/Cargo and a Windows GUI are not available in the editing environment; compilation, Rust tests, browser click tests and live integration tests remain pending.
- Python catalog validation, requested-localization audit and installation-processing localization audit passed. All three feature documents have 13 numbered sections and valid relative file links.
- The update cannot restore an upstream repository that no longer responds. It does not guarantee full remote history or the installability of every historical package. Use the original project references and verify permissions and package compatibility.
- No new repository sources, executables, dependencies or original game files were added. No change to the release version or CHANGELOG.
