use super::*;

#[derive(Clone, Copy, Default)]
pub(super) struct Options {
    pub has_save: bool,
    pub preserve: bool,
    pub sdk: sdk_cache::Availability,
    pub remove_sdk: bool,
    pub clear_cache: bool,
}

impl Options {
    pub(super) fn inspect(record: &Installation, linked: bool) -> Self {
        Self {
            has_save: ops::has_saves(record),
            preserve: true,
            sdk: sdk_cache::availability(record, linked),
            ..Self::default()
        }
    }
}

pub(super) fn prepare_cache(record: &Installation, delete: bool) -> Result<()> {
    if !delete { return recovery::archive_cache(record); }
    for (_, path, system) in ops::cache_targets(record) {
        if system || !path.try_exists()? {
            continue;
        }
        if path.starts_with(&record.install_root) {
            sdk_cache::plain_chain(&record.install_root, &path)?;
        } else {
            // Sherex uses a shared AppData cache. Keep it while other versions exist.
            if !record.id.starts_with("cli-sherex-amd-") || !sdk_cache::last_version(&record.path)?
            {
                continue;
            }
            let Some(base) = directories::BaseDirs::new() else {
                continue;
            };
            sdk_cache::plain_chain(base.data_local_dir(), &path)?;
        }
        fs::remove_dir_all(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vodka(root: &Path) -> (Installation, ExternalEngineInstallation) {
        let path = root.join("Ports/AMD/VODKA/v1");
        fs::create_dir_all(&path).unwrap();
        let engine = ExternalEngineInstallation {
            project: HomeProjectCard::Vodka,
            gpu: Some(GpuVendor::Amd),
            version: "v1".into(),
            executable: path.join("vodka.exe"),
            path,
            installed_at: "test".into(),
            game_executable: None,
            game_dir: None,
            linked: false,
        };
        fs::write(&engine.executable, b"MZtest").unwrap();
        (external_engine_as_installation(&engine, root), engine)
    }
    fn file(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"test").unwrap();
    }

    #[test]
    fn sdk_and_cache_are_independent_and_default_off() {
        for delete in [false, true] {
            for sdk in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let root = tmp.path();
                let (record, engine) = vodka(root);
                let project = record.path.parent().unwrap();
                file(&project.join("SDK/.runnerauto-sdk.lock"));
                file(&project.join("SDK/D3D12/core.dll"));
                let local = record.path.join("shader_cache/file");
                let shared = root.join("Cache/AMD/VODKA/v1/file");
                let other = root.join("Cache/AMD/VODKA/v2/file");
                for path in [&local, &shared, &other] {
                    file(path);
                }
                let mut options = Options::inspect(&record, false);
                assert!(!options.has_save && !options.remove_sdk && !options.clear_cache);
                assert_eq!(options.sdk, sdk_cache::Availability::Removable);
                options.remove_sdk = sdk;
                options.clear_cache = delete;
                let backup = remove_library_port(&record, Some(&engine), root, options).unwrap();
                assert!(backup.is_empty());
                assert!(!project.exists());
                assert_eq!(
                    sdk_cache::location(root, GpuVendor::Amd, HomeProjectCard::Vodka)
                        .unwrap()
                        .join("D3D12/core.dll")
                        .exists(),
                    !sdk
                );
                assert_eq!(shared.exists(), !delete);
                assert!(other.exists());
                let _ = vodka(root);
                assert!(!local.exists(), "restoration requires a choice");
                assert_eq!(root.join("Cache/Preserved/AMD/VODKA/v1").exists(), !delete);
            }
        }
    }
    #[test]
    fn preserve_other_versions_and_shared_sdk() {
        let tmp = tempfile::tempdir().unwrap();
        let (record, engine) = vodka(tmp.path());
        let project = record.path.parent().unwrap();
        let other = project.join("v2/vodka.exe");
        let sdk = project.join("SDK/SDL3.dll");
        file(&sdk);
        file(&other);
        let mut options = Options::inspect(&record, false);
        assert_eq!(options.sdk, sdk_cache::Availability::Shared);
        options.remove_sdk = true;
        remove_library_port(&record, Some(&engine), tmp.path(), options).unwrap();
        assert!(!record.path.exists() && other.exists() && sdk.exists());
    }
    #[test]
    fn recover_marked_sdk_only_leftover() {
        let tmp = tempfile::tempdir().unwrap();
        let project = tmp.path().join("Ports/AMD/VODKA");
        file(&project.join("SDK/.runnerauto-sdk.lock"));
        file(&project.join("SDK/SDL3.dll"));
        sdk_cache::recover_orphan(tmp.path());
        assert!(!project.exists());
        assert!(tmp.path().join("Cache/SDK/AMD/VODKA/SDL3.dll").exists());
    }
    #[test]
    fn only_live_nonempty_save_files_enable_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let (record, _) = vodka(tmp.path());
        let profile = ops::profile_dir_readonly(&record);
        file(&profile.join("settings.ini"));
        file(&profile.join("storage/desktop.ini"));
        file(&profile.join("saves/slot.tmp"));
        fs::create_dir_all(profile.join("saves/empty")).unwrap();
        fs::write(profile.join("saves/empty/zero"), b"").unwrap();
        assert!(!Options::inspect(&record, false).has_save);
        assert!(backup_before_removal(&record, true).unwrap().is_empty());
        assert!(!tmp.path().join("Backup").exists());
        file(&profile.join("saves/user/slot"));
        let options = Options::inspect(&record, false);
        assert!(options.has_save && options.preserve);
        assert!(!backup_before_removal(&record, true).unwrap().is_empty());
    }
}
