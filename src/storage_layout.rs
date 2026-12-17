//! Canonical GPU/project/release paths for managed storage.
use super::*;

pub(super) fn group(gpu: GpuVendor) -> &'static str {
    project_registry::gpu_group(gpu).unwrap_or("Unknown")
}
pub(super) fn release_dir(root: &Path, category: &str, gpu: GpuVendor, project: &str, version: &str) -> PathBuf {
    root.join(category).join(group(gpu)).join(project).join(ops::safe_filename(version.trim()))
}
// Managed ports use their own installation root, including secondary drives.
pub(super) fn engine_root<'a>(fallback: &'a Path, record: &'a ExternalEngineInstallation) -> &'a Path {
    if !record.linked {
        if let Some(ports) = record.path.ancestors().nth(3) {
            if ports.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ports")) {
                if let Some(root) = ports.parent() { return root; }
            }
        }
    }
    fallback
}
pub(super) fn engine_dir(root: &Path, category: &str, record: &ExternalEngineInstallation, fallback: GpuVendor) -> PathBuf {
    release_dir(engine_root(root, record), category, external_engine_record_gpu(record).unwrap_or(fallback), record.project.engine_slug().unwrap_or("external-port"), &record.version)
}
// Copy legacy data only when the destination does not exist; never delete the original.
pub(super) fn seed(source: &Path, target: &Path) -> Result<()> {
    if !target.exists() && source.is_dir() { ops::copy_tree_merge(source, target)?; }
    Ok(())
}

pub(super) fn engine_data(root: &Path, record: &ExternalEngineInstallation, fallback: GpuVendor) -> PathBuf {
    let target = engine_dir(root, "data", record, fallback);
    // Existing legacy data is read in place if copying fails, so the editor and launcher agree.
    let legacy = engine_root(root, record).join("data").join(record.project.engine_slug().unwrap_or("external-port"));
    if let Err(error) = seed(&legacy, &target) { eprintln!("RunnerAuto: {error:#}"); return legacy; }
    target
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_gpu_and_release() {
        let root = Path::new("root");
        let amd = release_dir(root, "data", GpuVendor::Amd, "VODKA", "v0.7.6");
        assert_eq!(amd, root.join("data").join("AMD").join("VODKA").join("v0.7.6"));
        assert_ne!(amd, release_dir(root, "data", GpuVendor::Nvidia, "VODKA", "v0.7.6"));
        assert_ne!(amd, release_dir(root, "data", GpuVendor::Amd, "VODKA", "v0.7.5"));
    }
}
