use super::*;

#[derive(Clone)]
pub(crate) struct Group {
    pub project: PathBuf,
    pub bytes: u64,
    entries: Vec<(PathBuf, Files)>,
}

fn identified(path: &Path) -> Option<Files> {
    managed(path).or_else(|| read_manifest(path, true))
}

// The storage worker already measured these directories. Keep only the manifest
// of each recognized copy so confirmation cannot include newly created backups.
pub(crate) fn groups(base: &Path, sizes: &BTreeMap<PathBuf, u64>) -> Vec<Group> {
    let mut result = BTreeMap::new();
    if !base.parent().is_some_and(is_plain_layout_directory) || !is_plain_layout_directory(base) {
        return Vec::new();
    }
    for (rel, bytes) in sizes {
        if rel.components().count() != 4
            || !rel
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            continue;
        }
        let path = base.join(rel);
        let Some(project) = path.parent().and_then(Path::parent) else {
            continue;
        };
        let Some(files) = identified(&path) else {
            continue;
        };
        let group = result.entry(project.to_owned()).or_insert_with(|| Group {
            project: project.to_owned(),
            bytes: 0,
            entries: vec![],
        });
        group.bytes = group.bytes.saturating_add(*bytes);
        group.entries.push((path, files));
    }
    result.into_values().collect()
}

impl Group {
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(self) -> (usize, usize) {
        let count = self.count();
        let removed = self
            .entries
            .iter()
            .filter(|(path, files)| remove(&self.project, path, files).is_ok())
            .count();
        (removed, count - removed)
    }
}

fn remove(project: &Path, path: &Path, expected: &Files) -> Result<()> {
    let dest = path.parent().context("RA-BACKUP-001")?;
    anyhow::ensure!(
        dest.parent() == Some(project) && path.ancestors().take(6).all(is_plain_layout_directory),
        "RA-BACKUP-001"
    );
    let lock_path = dest.join(".snapshot.lock");
    if let Ok(m) = fs::symlink_metadata(&lock_path) {
        anyhow::ensure!(m.is_file(), "RA-BACKUP-001");
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    fs2::FileExt::try_lock_exclusive(&lock)?;
    anyhow::ensure!(
        identified(path).as_ref() == Some(expected)
            && tracked_only(path, expected)
            && inventory(&path.join(SAVE_PROFILE))? == *expected,
        "RA-BACKUP-002"
    );
    fs::remove_dir_all(path)?;
    let pin = dest.join(PIN);
    if fs::symlink_metadata(&pin).is_ok_and(|m| m.is_file())
        && fs::read_to_string(&pin).ok().as_deref() == path.file_name().and_then(|n| n.to_str())
    {
        let _ = fs::remove_file(pin);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(base: &Path, rel: &str) -> PathBuf {
        let profile = base.parent().unwrap().join("active");
        fs::create_dir_all(profile.join("saves")).unwrap();
        fs::write(profile.join("saves/slot"), b"progress").unwrap();
        let message = snapshot(&profile, &base.join(rel), "during").unwrap();
        PathBuf::from(message.strip_prefix("verified ").unwrap())
    }

    fn scan(base: &Path) -> Vec<Group> {
        let mut sizes = BTreeMap::new();
        for item in WalkDir::new(base).min_depth(4).max_depth(4) {
            sizes.insert(
                item.unwrap().path().strip_prefix(base).unwrap().to_owned(),
                123,
            );
        }
        groups(base, &sizes)
    }

    #[test]
    fn clear_scopes_versions_to_gpu_project_and_preserves_new_manual_and_live_data() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("Backup/Save");
        let first = create(&base, "AMD/JAXE/v1");
        let second = create(&base, "AMD/JAXE/v2");
        let old = second.with_file_name(
            second
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .replace("auto-v2-", "auto-"),
        );
        fs::rename(second, &old).unwrap();
        let file = old.join("manifest.json");
        let mut data: serde_json::Value =
            serde_json::from_reader(File::open(&file).unwrap()).unwrap();
        data["format"] = "RunnerAuto-save-v1".into();
        data.as_object_mut().unwrap().remove("folder");
        fs::write(file, serde_json::to_vec(&data).unwrap()).unwrap();
        let other = create(&base, "AMD/VODKA/v1");
        let gpu = create(&base, "NVIDIA/JAXE/v1");
        let manual = base.join("AMD/JAXE/v1/export");
        fs::create_dir_all(&manual).unwrap();
        fs::write(manual.join("slot"), b"manual").unwrap();
        let mut list = scan(&base);
        assert_eq!(list.len(), 3);
        let chosen = list.remove(0);
        assert_eq!(chosen.bytes, 246);
        let newer = create(&base, "AMD/JAXE/v3");
        assert_eq!(chosen.clear(), (2, 0));
        assert!(!first.exists() && !old.exists());
        for p in [
            other,
            gpu,
            newer,
            manual,
            base.parent().unwrap().join("active/saves/slot"),
        ] {
            assert!(p.exists());
        }
    }

    #[test]
    fn edits_extra_files_and_busy_versions_are_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("Backup/Save");
        let first = create(&base, "AMD/JAXE/v1");
        let second = create(&base, "AMD/JAXE/v2");
        let third = create(&base, "AMD/JAXE/v3");
        let group = scan(&base).pop().unwrap();
        fs::write(first.join(SAVE_PROFILE).join("saves/slot"), b"modified").unwrap();
        fs::write(second.join("notes.txt"), b"extra").unwrap();
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(third.parent().unwrap().join(".snapshot.lock"))
            .unwrap();
        fs2::FileExt::try_lock_exclusive(&lock).unwrap();
        assert_eq!(group.clear(), (0, 3));
        assert!(first.exists() && second.exists() && third.exists());
    }
}
