use super::*;
use fs2::FileExt;
pub(super) fn lock(root: &Path) -> Result<File> {
    fs::create_dir_all(root)?;
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("capture.lock"))?;
    f.try_lock_exclusive()?;
    Ok(f)
}
pub(super) fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("path")?;
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
pub(super) fn path(root: &Path, vendor: &str, id: &str) -> PathBuf {
    root.join(vendor).join(format!("{id}.json"))
}
#[derive(Serialize, Deserialize)]
struct History {
    schema_version: u32,
    project_id: String,
    project_name: String,
    gpu_vendor: String,
    sessions: Vec<Session>,
}
pub(super) fn load(file: &Path) -> Result<Vec<Session>> {
    match fs::read(file) {
        Ok(bytes) => {
            let h: History = serde_json::from_slice(&bytes)?;
            anyhow::ensure!(
                h.schema_version == 1
                    && file.file_stem() == Some(std::ffi::OsStr::new(&h.project_id))
                    && file.parent().and_then(Path::file_name)
                        == Some(std::ffi::OsStr::new(&h.gpu_vendor))
                    && h.sessions
                        .iter()
                        .all(|s| s.project_id == h.project_id && s.gpu_vendor == h.gpu_vendor),
                "schema"
            );
            Ok(h.sessions)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}
pub(super) fn commit(root: &Path, s: &Session, limit: usize) -> Result<()> {
    anyhow::ensure!(
        HomeProjectCard::ALL
            .iter()
            .any(|c| c.memory_filter_id() == s.project_id)
            && matches!(
                s.gpu_vendor.as_str(),
                "AMD" | "NVIDIA" | "INTEL" | "UNKNOWN"
            ),
        "scope"
    );
    let file = path(root, &s.gpu_vendor, &s.project_id);
    let mut sessions = load(&file)?;
    if !sessions.iter().any(|r| r.session_id == s.session_id) {
        sessions.push(s.clone());
        sessions.sort_by_key(|x| x.timestamp);
        if limit != 0 && sessions.len() > limit {
            sessions.drain(..sessions.len() - limit);
        }
        let h = History {
            schema_version: 1,
            project_id: s.project_id.clone(),
            project_name: s.project_name.clone(),
            gpu_vendor: s.gpu_vendor.clone(),
            sessions,
        };
        atomic(&file, &serde_json::to_vec_pretty(&h)?)?;
    }
    Ok(())
}
#[cfg(any(windows, test))]
pub(super) fn checkpoint(root: &Path, s: &Session) -> Result<()> {
    atomic(
        &root.join(format!("{}.pending", s.timestamp.timestamp_micros())),
        &serde_json::to_vec(s)?,
    )
}
pub(super) fn recover(root: &Path, limit: usize) -> Result<()> {
    let mut result = Ok(());
    for item in fs::read_dir(root)? {
        let path = item?.path();
        if path.extension().and_then(|x| x.to_str()) != Some("pending")
            || !path
                .file_stem()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.parse::<i64>().is_ok())
        {
            continue;
        }
        let restore = || -> Result<()> {
            let mut s: Session = serde_json::from_slice(&fs::read(&path)?)?;
            s.capture_status = "recovered".into();
            commit(root, &s, limit)?;
            fs::remove_file(&path)?;
            Ok(())
        };
        if let Err(e) = restore() {
            result = Err(e.context(path.display().to_string()));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: i64) -> Session {
        Session {
            session_id: id.to_string(),
            timestamp: chrono::DateTime::from_timestamp(id, 0).unwrap(),
            project_id: "vodka".into(),
            project_name: "VODKA".into(),
            project_version: format!("v{id}"),
            gpu_vendor: "AMD".into(),
            gpu: None,
            runnerauto_version: "test".into(),
            capture_status: "completed".into(),
            driver_version: None,
            profile: serde_json::Value::Null,
            metrics: Default::default(),
            process_id: 1,
            duration_seconds: 1,
            capture_source: "test".into(),
        }
    }
    #[test]
    fn recovery_is_idempotent_and_preserves_completed() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let guard = lock(root).unwrap();
        assert!(lock(root).is_err());
        commit(root, &row(1), 100).unwrap();
        checkpoint(root, &row(1)).unwrap();
        checkpoint(root, &row(2)).unwrap();
        recover(root, 100).unwrap();
        recover(root, 100).unwrap();
        let rows = load(&path(root, "AMD", "vodka")).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].capture_status, "completed");
        assert_eq!(rows[1].capture_status, "recovered");
        drop(guard);
        assert!(lock(root).is_ok());
    }
    #[test]
    fn bad_checkpoint_does_not_block_others() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        atomic(&root.join("1.pending"), b"broken").unwrap();
        checkpoint(root, &row(2)).unwrap();
        assert!(recover(root, 100).is_err());
        assert!(root.join("1.pending").is_file());
        assert_eq!(load(&path(root, "AMD", "vodka")).unwrap().len(), 1);
    }
    #[test]
    fn invalid_history_is_untouched() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let file = path(root, "AMD", "vodka");
        atomic(&file, b"{broken").unwrap();
        assert!(commit(root, &row(1), 100).is_err());
        assert_eq!(fs::read(file).unwrap(), b"{broken");
        let mut s = row(1);
        s.project_id = "../other".into();
        assert!(commit(root, &s, 100).is_err());
    }
    #[test]
    fn project_vendor_and_retention() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let mut paths = HashSet::new();
        for card in HomeProjectCard::ALL {
            for v in ["AMD", "NVIDIA", "INTEL"] {
                let mut s = row(1);
                s.project_id = card.memory_filter_id().into();
                s.gpu_vendor = v.into();
                commit(root, &s, 100).unwrap();
                assert!(paths.insert(path(root, v, &s.project_id)));
            }
        }
        assert_eq!(paths.len(), 39);
        for i in 2..=32 {
            commit(root, &row(i), 30).unwrap();
        }
        let file = path(root, "AMD", "vodka");
        assert_eq!(load(&file).unwrap()[0].session_id, "3");
        commit(root, &row(33), 0).unwrap();
        assert_eq!(load(&file).unwrap().len(), 31);
        assert_eq!(load(&path(root, "INTEL", "vodka")).unwrap().len(), 1);
    }
    #[test]
    fn monitor_defaults_on_preserve_explicit_choices_and_nulls() {
        let mut cfg = serde_json::to_value(UserConfig::default()).unwrap();
        cfg.as_object_mut().unwrap().remove("monitor");
        let c: UserConfig = serde_json::from_value(cfg).unwrap();
        assert!(c.monitor.enabled);
        assert!(c.monitor.live);
        let defaults = Preferences::default();
        assert!(defaults.enabled && defaults.live);
        let partial: Preferences = serde_json::from_str(r#"{"enabled":false}"#).unwrap();
        assert!(!partial.enabled && partial.live);
        let off: Preferences = serde_json::from_str(r#"{"enabled":false,"live":false}"#).unwrap();
        assert!(!off.enabled && !off.live);
        let restored: Preferences = serde_json::from_value(serde_json::to_value(off).unwrap()).unwrap();
        assert_eq!(restored, off);
        assert_eq!(c.monitor.limit, 100);
        let s = serde_json::to_value(row(1)).unwrap();
        assert!(s["metrics"]["vram_peak_mb"].is_null());
    }
    #[test]
    fn presentmon_hash() {
        assert_eq!(
            hex::encode(Sha256::digest(include_bytes!(
                "../../tools/PresentMon-2.3.1-x64.exe"
            ))),
            "364e5d98d4d134bd54dd25c22ed2ca2f4883f8bc3ed6502bee0c151e3436d30c"
        );
    }
}
