//! Publish only after extraction, runtime preparation and integrity validation.
use super::*;

const MANIFEST: &str = "runnerauto-engine.json";

fn managed_versions(
    parent: &Path,
    new: &ExternalEngineInstallation,
) -> Result<Vec<ExternalEngineInstallation>> {
    let mut matches = Vec::new();
    for item in fs::read_dir(parent)? {
        let path = item?.path();
        let leaf = path.file_name().unwrap_or_default().to_string_lossy();
        if leaf.starts_with('.')
            || leaf.eq_ignore_ascii_case("SDK")
            || !is_plain_layout_directory(&path)
        {
            continue;
        }
        let manifest = path.join(MANIFEST);
        if !fs::symlink_metadata(&manifest).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Some(mut old) = fs::read(manifest)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ExternalEngineInstallation>(&bytes).ok())
        else {
            continue;
        };
        if old.linked
            || old.project != new.project
            || old.version.trim().is_empty()
            || old
                .gpu
                .is_some_and(|g| g != GpuVendor::Unknown && Some(g) != new.gpu)
            || fs::canonicalize(&old.path).ok() != Some(fs::canonicalize(&path)?)
            || !old.executable.starts_with(&old.path)
        {
            continue;
        }
        old.executable = path.join(old.executable.strip_prefix(&old.path)?);
        old.path = path;
        old.gpu = new.gpu;
        matches.push(old);
    }
    Ok(matches)
}

pub(super) fn history(
    current: &ExternalEngineInstallation,
) -> Result<Vec<ExternalEngineInstallation>> {
    if current.linked {
        return Ok(vec![]);
    }
    let gpu = external_engine_record_gpu(current).context("RA-ROLLBACK-GPU")?;
    let root = current
        .path
        .ancestors()
        .nth(4)
        .context("RA-ROLLBACK-PATH")?;
    let parent = external_engine_install_parent(root, current.project, gpu)?;
    anyhow::ensure!(
        current.path.parent() == Some(parent.as_path()) && is_plain_layout_directory(&parent),
        "RA-ROLLBACK-PATH"
    );
    let expected =
        external_engine_executable_name(current.project).context("RA-ROLLBACK-ENGINE")?;
    let mut filter = current.clone();
    filter.gpu = Some(gpu);
    let mut versions = managed_versions(&parent, &filter)?;
    versions.retain(|r| {
        let Some(name) = r.executable.file_name() else {
            return false;
        };
        if r.version == current.version
            || r.path == current.path
            || !(project_registry::runtime_matches(r.project,&name.to_string_lossy(),expected)
                || (r.project == HomeProjectCard::SherexAmd
                    && name.eq_ignore_ascii_case("JOGAR-sem-launcher.bat")))
        {
            return false;
        }
        let (Ok(exe), Ok(path)) = (fs::canonicalize(&r.executable), fs::canonicalize(&r.path))
        else {
            return false;
        };
        exe.is_file() && exe.starts_with(path)
    });
    versions.sort_by(|a, b| b.installed_at.cmp(&a.installed_at));
    let mut seen = std::collections::HashSet::new();
    versions.retain(|r| seen.insert(r.version.clone()));
    Ok(versions)
}

fn existing(
    parent: &Path,
    new: &ExternalEngineInstallation,
    previous: Option<&ExternalEngineInstallation>,
) -> Result<Option<ExternalEngineInstallation>> {
    let mut matches = Vec::new();
    for mut old in managed_versions(parent, new)?
        .into_iter()
        .filter(|r| r.version == new.version)
    {
        let path = &old.path;
        let selected = previous.is_some_and(|r| {
            !r.linked
                && r.project == new.project
                && r.version == new.version
                && fs::canonicalize(&r.path).ok() == fs::canonicalize(&path).ok()
        });
        if let Some(r) = previous.filter(|_| selected) {
            old.game_dir = r.game_dir.clone().or(old.game_dir);
            old.game_executable = r.game_executable.clone().or(old.game_executable);
        }
        matches.push((selected, old));
    }
    Ok(matches
        .into_iter()
        .max_by_key(|(selected, r)| (*selected, r.installed_at.clone()))
        .map(|(_, r)| r))
}

// Keep files added by the user and local profiles. Package binaries and integrity
// receipts always come from the freshly checked installation.
pub(super) fn preserve(old: &Path, stage: &Path) -> Result<()> {
    for entry in WalkDir::new(old).min_depth(1).follow_root_links(false) {
        let entry = entry?;
        let source = entry.path();
        let relative = source.strip_prefix(old)?;
        if relative == Path::new(MANIFEST) || relative == Path::new(INTEGRITY_RECEIPT_FILE) {
            continue;
        }
        let target = stage.join(relative);
        if entry.file_type().is_dir() && is_plain_layout_directory(source) {
            fs::create_dir_all(&target)?;
            if !is_plain_layout_directory(&target) {
                bail!("RA-ENGINE-INSTALL-001 {}", target.display());
            }
        } else if entry.file_type().is_file() {
            let user_data = relative.components().any(|c| {
                ["data", "storage", "saves", SAVE_PROFILE]
                    .iter()
                    .any(|s| c.as_os_str().eq_ignore_ascii_case(s))
            }) || source
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ini"));
            if !target.try_exists()? || user_data {
                fs::copy(source, target)?;
            }
        } else {
            bail!("RA-ENGINE-INSTALL-001 {}", source.display());
        }
    }
    Ok(())
}

#[cfg(test)]
fn publish(new: ExternalEngineInstallation, previous: Option<&ExternalEngineInstallation>) -> Result<ExternalEngineInstallation> {
    publish_with_recovery(new,previous,None)
}

pub(super) fn publish_with_recovery(
    mut new: ExternalEngineInstallation,
    previous: Option<&ExternalEngineInstallation>,
    tx: Option<&Sender<WorkerEvent>>,
) -> Result<ExternalEngineInstallation> {
    let stage = new.path.clone();
    let parent = stage.parent().context("RA-ENGINE-INSTALL-001")?;
    let old = existing(parent, &new, previous)?;
    let destination = if let Some(old) = &old {
        preserve(&old.path, &stage)?;
        new.game_dir = old.game_dir.clone();
        new.game_executable = old.game_executable.clone();
        old.path.clone()
    } else {
        let mut leaf = ops::safe_filename(&new.version);
        if leaf.starts_with('.') || leaf.eq_ignore_ascii_case("SDK") {
            leaf = format!("release-{leaf}");
        }
        let path = parent.join(leaf);
        if fs::symlink_metadata(&path).is_ok() {
            bail!("RA-ENGINE-INSTALL-001 {}", path.display());
        }
        path
    };
    let recovery = if let Some(tx) = tx.filter(|_|old.is_none() && !previous.is_some_and(|p|p.path.is_dir())) {
        let root = new.path.ancestors().nth(4).context("RA-ENGINE-INSTALL-001")?;
        recovery::prepare(&external_engine_as_installation(&new,root),tx)?
    } else { recovery::Transaction::default() };
    new.executable = destination.join(new.executable.strip_prefix(&stage)?);
    new.path = destination.clone();
    fs::write(stage.join(MANIFEST), serde_json::to_vec_pretty(&new)?)?;
    swap(&stage, &destination, old.is_some())?;
    recovery.commit();
    Ok(new)
}

pub(super) fn swap(stage: &Path, destination: &Path, replace: bool) -> Result<()> {
    let parent = destination.parent().context("RA-ENGINE-INSTALL-001")?;
    // Keep the previous tree outside the discovery depth while swapping directories.
    let recovery = tempfile::Builder::new()
        .prefix(".runnerauto-swap-")
        .tempdir_in(parent)?;
    let saved = recovery.path().join("previous");
    if replace {
        fs::rename(&destination, &saved)?;
    }
    if let Err(error) = fs::rename(&stage, &destination) {
        if replace && fs::rename(&saved, &destination).is_err() {
            let path = recovery.keep();
            bail!("RA-ENGINE-INSTALL-001 {error} {}", path.display());
        }
        return Err(error.into());
    }
    if let Err(error) = recovery.close() {
        eprintln!("RunnerAuto: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage(
        root: &Path,
        project: HomeProjectCard,
        gpu: GpuVendor,
        version: &str,
    ) -> ExternalEngineInstallation {
        let parent = external_engine_install_parent(root, project, gpu).unwrap();
        fs::create_dir_all(&parent).unwrap();
        let path = tempfile::Builder::new()
            .prefix(".runnerauto-stage-")
            .tempdir_in(&parent)
            .unwrap()
            .keep();
        let executable = path.join(external_engine_executable_name(project).unwrap());
        fs::write(&executable, b"MZnew").unwrap();
        ExternalEngineInstallation {
            project,
            gpu: Some(gpu),
            version: version.into(),
            path,
            executable,
            installed_at: "2026".into(),
            game_dir: None,
            game_executable: None,
            linked: false,
        }
    }
    #[test]
    fn every_adapter_replaces_only_its_own_release() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for port in project_registry::EXTERNAL_PROJECTS {
            for &gpu in port.supported_gpus {
                let mut old = publish(stage(root, port.project, gpu, "v0.8.0"), None).unwrap();
                old.game_dir = Some(root.join("game"));
                fs::write(&old.executable, b"MZold").unwrap();
                let data = old.path.join("data").join(SAVE_PROFILE).join("saves");
                fs::create_dir_all(&data).unwrap();
                fs::write(data.join("slot"), b"progress").unwrap();
                let other = publish(stage(root, port.project, gpu, "v0.9.0"), Some(&old)).unwrap();
                for _ in 0..3 {
                    let next =
                        publish(stage(root, port.project, gpu, "v0.8.0"), Some(&old)).unwrap();
                    assert_eq!(next.path, old.path);
                    assert_eq!(next.game_dir, old.game_dir);
                    assert_eq!(fs::read(&next.executable).unwrap(), b"MZnew");
                    assert_eq!(fs::read(data.join("slot")).unwrap(), b"progress");
                    assert!(other.executable.is_file());
                    let choices = history(&next).unwrap();
                    assert_eq!(choices.len(), 1);
                    assert_eq!(choices[0].path, other.path);
                    assert_eq!(
                        fs::read_dir(next.path.parent().unwrap()).unwrap().count(),
                        2
                    );
                    assert!(external_engine_manifest_matches(
                        &next,
                        &fs::canonicalize(&next.path).unwrap()
                    ));
                }
            }
        }
    }
    #[test]
    fn reuses_timestamped_kovak_and_ignores_unmanaged_collision() {
        let tmp = tempfile::tempdir().unwrap();
        let make = || {
            stage(
                tmp.path(),
                HomeProjectCard::ProjectKovak,
                GpuVendor::Amd,
                "v0.8.0",
            )
        };
        let mut old = make();
        let path = old.path.with_file_name("v0.8.0-20261218-013816-300");
        fs::rename(&old.path, &path).unwrap();
        old.executable = path.join(old.executable.file_name().unwrap());
        old.path = path.clone();
        fs::write(path.join(MANIFEST), serde_json::to_vec(&old).unwrap()).unwrap();
        let new = publish(make(), None).unwrap();
        assert_eq!(new.path, path);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        fs::remove_file(path.join(MANIFEST)).unwrap();
        let unrelated = path.with_file_name("v0.8.0");
        fs::create_dir(&unrelated).unwrap();
        fs::write(unrelated.join("mine"), b"untouched").unwrap();
        assert!(publish(make(), None).is_err());
        assert_eq!(fs::read(unrelated.join("mine")).unwrap(), b"untouched");
        assert!(new.executable.is_file());
    }
    #[test]
    fn local_package_reinstall_and_invalid_input() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let source = root.join("MiniXS.exe");
        let (tx, _rx) = mpsc::channel();
        let install = || {
            install_external_engine_package(
                HomeProjectCard::MiniXs,
                &source,
                root,
                GpuVendor::Amd,
                None,
                &tx,
            )
        };
        fs::write(&source, b"MZtest").unwrap();
        let old = publish(install().unwrap(), None).unwrap();
        let new = publish(install().unwrap(), Some(&old)).unwrap();
        assert_eq!(new.path, old.path);
        fs::write(&source, b"invalid").unwrap();
        assert!(install().is_err());
        assert_eq!(fs::read(&new.executable).unwrap(), b"MZtest");
        assert_eq!(fs::read_dir(new.path.parent().unwrap()).unwrap().count(), 1);
    }
    #[test]
    fn uninstall_preserves_profile_and_stops_if_backup_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let engine = publish(
            stage(root, HomeProjectCard::Jaxe, GpuVendor::Amd, "v1"),
            None,
        )
        .unwrap();
        let record = external_engine_as_installation(&engine, root);
        let saves = ops::profile_dir_readonly(&record).join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("slot"), b"progress").unwrap();
        fs::write(root.join("Backup"), b"blocked").unwrap();
        assert!(remove_library_port(
            &record,
            Some(&engine),
            root,
            removal::Options::inspect(&record, false)
        )
        .is_err());
        assert!(engine.executable.is_file());
        fs::remove_file(root.join("Backup")).unwrap();
        let backup = remove_library_port(
            &record,
            Some(&engine),
            root,
            removal::Options::inspect(&record, false),
        )
        .unwrap();
        assert_eq!(
            fs::read(Path::new(&backup).join(SAVE_PROFILE).join("saves/slot")).unwrap(),
            b"progress"
        );
        assert!(!engine.path.exists());
        assert!(saves.join("slot").is_file());
    }
    #[test]
    fn unlink_keeps_original_files() {
        let tmp = tempfile::tempdir().unwrap();
        let mut engine = stage(tmp.path(), HomeProjectCard::MiniXs, GpuVendor::Amd, "v1");
        engine.linked = true;
        let record = external_engine_as_installation(&engine, tmp.path());
        assert_eq!(
            remove_library_port(
                &record,
                Some(&engine),
                tmp.path(),
                removal::Options::default()
            )
            .unwrap(),
            ""
        );
        assert!(engine.executable.is_file());
    }

    #[test]
    fn failed_swap_restores_previous_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let destination = tmp.path().join("v1");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("slot"), b"progress").unwrap();
        assert!(swap(&tmp.path().join("missing"), &destination, true).is_err());
        assert_eq!(fs::read(destination.join("slot")).unwrap(), b"progress");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
    #[test]
    fn history_rejects_missing_executables_and_foreign_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let make = |v| stage(tmp.path(), HomeProjectCard::ProjectKovak, GpuVendor::Amd, v);
        let current = publish(make("v2"), None).unwrap();
        let old = publish(make("v1"), None).unwrap();
        assert_eq!(history(&current).unwrap().len(), 1);
        fs::remove_file(&old.executable).unwrap();
        assert!(history(&current).unwrap().is_empty());
        fs::write(&old.executable, b"MZtest").unwrap();
        let mut wrong = old.clone();
        wrong.gpu = Some(GpuVendor::Nvidia);
        fs::write(old.path.join(MANIFEST), serde_json::to_vec(&wrong).unwrap()).unwrap();
        assert!(history(&current).unwrap().is_empty());
    }
    #[test]
    fn cache_scan_includes_only_the_selected_managed_release() {
        let tmp = tempfile::tempdir().unwrap();
        for project in [
            HomeProjectCard::Jaxe,
            HomeProjectCard::MiniXs,
            HomeProjectCard::Vodka,
            HomeProjectCard::Shadder,
        ] {
            let r = stage(tmp.path(), project, GpuVendor::Amd, "v1");
            let active = storage_layout::engine_dir(tmp.path(), "cache", &r, GpuVendor::Amd);
            let other = active.with_file_name("v2");
            fs::create_dir_all(&active).unwrap();
            fs::create_dir_all(&other).unwrap();
            let scan = ops::scan_cache(&external_engine_as_installation(&r, tmp.path()));
            assert_eq!(scan.iter().filter(|e| e.path == active).count(), 1);
            assert!(!scan.iter().any(|e| e.path == other));
        }
    }
}
