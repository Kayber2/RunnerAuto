//! Only the six application-owned root entries. Never rename runtime internals.
use super::*;
const NAMES: [&str; 6] = ["Ports", "Logs", "Data", "Cache", "Download", "Backup"];

pub(crate) fn capitalize(root: &Path) -> Result<()> {
    if !root.try_exists()? {
        return Ok(());
    }
    anyhow::ensure!(
        is_plain_layout_directory(root),
        "RA-FOLDER-ROOT {}",
        root.display()
    );
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    for item in fs::read_dir(root)? {
        let item = item?;
        let name = item.file_name();
        let Some(&expected) = NAMES.iter().find(|n| name.eq_ignore_ascii_case(n)) else {
            continue;
        };
        #[cfg(target_os="linux")]
        if name=="logs" && root.join("Logs").is_dir() && item.path().join("PengVIn").is_dir(){continue}
        anyhow::ensure!(
            seen.insert(expected) && is_plain_layout_directory(&item.path()),
            "RA-FOLDER-CONFLICT {}",
            item.path().display()
        );
        if name != expected {
            pending.push((item.path(), root.join(expected)));
        }
    }
    for (from, to) in pending {
        // A case-only rename on NTFS may address the exact same entry.
        // Use an empty private directory and never recursively remove its payload.
        let tmp = tempfile::Builder::new()
            .prefix(".ra-case-")
            .tempdir_in(root)?
            .keep();
        let staged = tmp.join("original");
        if let Err(err) = fs::rename(&from, &staged) {
            let _ = fs::remove_dir(&tmp);
            return Err(err.into());
        }
        let finish = (|| -> Result<()> {
            anyhow::ensure!(!to.try_exists()?, "RA-FOLDER-CONFLICT {}", to.display());
            fs::rename(&staged, &to)?;
            Ok(())
        })();
        if let Err(err) = finish {
            fs::rename(&staged, &from)
                .with_context(|| format!("RA-FOLDER-RESTORE {}", staged.display()))?;
            let _ = fs::remove_dir(&tmp);
            return Err(err);
        }
        fs::remove_dir(tmp)?;
    }
    Ok(())
}
pub(crate) fn remap(root: &Path, path: &Path) -> PathBuf {
    if let Ok(rel) = path.strip_prefix(root) {
        let mut parts = rel.components();
        if let Some(std::path::Component::Normal(first)) = parts.next() {
            if first.eq_ignore_ascii_case("Ports")
                && first != "Ports"
                && root.join("Ports").is_dir()
            {
                return root.join("Ports").join(parts.as_path());
            }
        }
    }
    path.into()
}
pub(crate) fn migrate_roots(config: &mut UserConfig) -> Result<()> {
    let mut roots = HashSet::from([config.install_root.clone()]);
    roots.extend(config.installations.iter().map(|r| r.install_root.clone()));
    roots.extend(config.recovery_roots.iter().cloned());
    roots.extend(
        config
            .external_engine_installations
            .iter()
            .filter(|r| !r.linked)
            .map(|r| engine_root(&config.install_root, r).to_owned()),
    );
    let mut failure = None;
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        if let Err(err) = capitalize(&root) {
            failure = Some(err);
            continue;
        }
        for r in &mut config.installations {
            r.path = remap(&root, &r.path);
        }
        #[cfg(target_os="linux")]
        if let Err(e)=migrate_linux(&root,&mut config.installations){failure=Some(e);}
        for r in &mut config.external_engine_installations {
            r.path = remap(&root, &r.path);
            r.executable = remap(&root, &r.executable);
        }
        if let Some(active) = &mut config.active_engine_path {
            *active = remap(&root, active);
        }
    }
    failure.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrates_root_only_and_keeps_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for name in NAMES {
            fs::create_dir_all(root.join(name.to_lowercase())).unwrap();
        }
        let path = root.join("ports/AMD/VODKA/v1");
        fs::create_dir_all(path.join("cache")).unwrap();
        fs::write(path.join("cache/slot"), b"cache").unwrap();
        let mut cfg = UserConfig {
            install_root: root.into(),
            active_engine_path: Some(path),
            ..Default::default()
        };
        migrate_roots(&mut cfg).unwrap();
        ensure_runnerauto_layout(root).unwrap();
        migrate_roots(&mut cfg).unwrap();
        let names: HashSet<_> = fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, NAMES.map(str::to_string).into_iter().collect());
        assert_eq!(
            cfg.active_engine_path.unwrap(),
            root.join("Ports/AMD/VODKA/v1")
        );
        assert_eq!(
            fs::read(root.join("Ports/AMD/VODKA/v1/cache/slot")).unwrap(),
            b"cache"
        );
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn case_collision_does_not_merge_or_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["ports", "Ports", "cache"] {
            let dir = tmp.path().join(name);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("slot"), name).unwrap();
        }
        assert!(ensure_runnerauto_layout(tmp.path()).is_err());
        for name in ["ports", "Ports", "cache"] {
            assert_eq!(
                fs::read_to_string(tmp.path().join(name).join("slot")).unwrap(),
                name
            );
        }
    }
}
