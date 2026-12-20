use super::*;
use fs2::FileExt;

/// Keeps the one-time FPS cleanup receipt in LocalAppData, never in Monitor/FPS.
/// A marker left by the first 1.3.4 build is adopted and removed from Monitor.
fn ensure_state_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            anyhow::ensure!(
                meta.is_dir() && !meta.file_type().is_symlink(),
                "refusing linked or non-directory FPS state path: {}",
                path.display()
            );
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = path.parent().context("FPS state directory parent")?;
            ensure_state_directory(parent)?;
            fs::create_dir(path)
                .with_context(|| format!("create FPS state directory {}", path.display()))?;
            ensure_state_directory(path)
        }
        Err(error) => Err(error).with_context(|| path.display().to_string()),
    }
}

fn cleanup_marker() -> Result<PathBuf> {
    let base = directories::BaseDirs::new().context("LocalAppData unavailable")?;
    let state = base.data_local_dir().join("RunnerAuto").join("State");
    ensure_state_directory(&state)?;
    Ok(state.join("fps-storage-reset-1.3.4.done"))
}

fn validate_marker(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            anyhow::ensure!(
                meta.is_file() && !meta.file_type().is_symlink(),
                "FPS cleanup marker is not a regular file: {}",
                path.display()
            );
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| path.display().to_string()),
    }
}

fn write_marker(path: &Path) -> Result<()> {
    let mut completed = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("create FPS cleanup marker {}", path.display()))?;
    completed.write_all(b"RunnerAuto 1.3.4: FPS store cleared once\n")?;
    completed.sync_all()?;
    Ok(())
}

/// Removes the contents of the FPS store once for this application update.
/// The receipt is stored in %LOCALAPPDATA%\\RunnerAuto\\State, outside Monitor.
pub(super) fn clear_once(root: &Path) -> Result<bool> {
    clear_once_with_marker(root, &cleanup_marker()?)
}

fn clear_once_with_marker(root: &Path, marker: &Path) -> Result<bool> {
    let parent = root.parent().context("FPS store parent")?;
    match fs::symlink_metadata(parent) {
        Ok(meta) => anyhow::ensure!(
            meta.is_dir() && !meta.file_type().is_symlink(),
            "refusing to clean FPS through a linked monitor directory: {}",
            parent.display()
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(parent)
                .with_context(|| format!("create monitor directory {}", parent.display()))?;
        }
        Err(error) => return Err(error).with_context(|| parent.display().to_string()),
    }

    let marker_parent = marker.parent().context("FPS marker parent")?;
    ensure_state_directory(marker_parent)?;

    let root_exists = match fs::symlink_metadata(root) {
        Ok(meta) => {
            anyhow::ensure!(
                meta.is_dir() && !meta.file_type().is_symlink(),
                "refusing to clean a non-directory or linked FPS store: {}",
                root.display()
            );
            true
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error).with_context(|| root.display().to_string()),
    };

    let legacy_marker = parent.join(".fps-storage-reset-1.3.4.done");
    let current_done = validate_marker(marker)?;
    let legacy_done = validate_marker(&legacy_marker)?;

    if current_done {
        // Remove the visible receipt left by the first cleanup implementation.
        if legacy_done {
            fs::remove_file(&legacy_marker)
                .with_context(|| format!("remove legacy FPS marker {}", legacy_marker.display()))?;
        }
        return Ok(false);
    }

    if legacy_done {
        // Adopt the previous receipt instead of clearing data captured since then.
        write_marker(marker)?;
        fs::remove_file(&legacy_marker)
            .with_context(|| format!("remove legacy FPS marker {}", legacy_marker.display()))?;
        return Ok(false);
    }

    if root_exists {
        for item in fs::read_dir(root)? {
            let path = item?.path();
            let meta = fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                // Remove the link itself, never traverse its target.
                #[cfg(windows)]
                {
                    if path.is_dir() {
                        fs::remove_dir(&path)?;
                    } else {
                        fs::remove_file(&path)?;
                    }
                }
                #[cfg(not(windows))]
                fs::remove_file(&path)?;
            } else if meta.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
    } else {
        fs::create_dir_all(root)?;
    }

    write_marker(marker)?;
    Ok(true)
}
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
    fn fps_store_is_cleared_only_once_and_only_inside_target() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let monitor = temp.path().join("Monitor");
        let root = monitor.join("FPS");
        fs::create_dir_all(root.join("AMD")).expect("create AMD history");
        fs::create_dir_all(root.join("NVIDIA").join("nested")).expect("create nested history");
        fs::write(root.join("AMD").join("vodka.json"), b"old session").expect("write old session");
        fs::write(root.join("NVIDIA").join("nested").join("old.json"), b"old session").expect("write nested session");
        fs::write(monitor.join("keep-me.txt"), b"outside FPS must remain").expect("write sibling file");

        let marker = temp.path().join("LocalAppData/RunnerAuto/State/fps-storage-reset-1.3.4.done");
        assert!(clear_once_with_marker(&root, &marker).expect("clear FPS store"));
        assert!(fs::read_dir(&root).expect("read empty FPS root").next().is_none());
        assert_eq!(fs::read(monitor.join("keep-me.txt")).expect("read sibling file"), b"outside FPS must remain");
        assert!(marker.is_file());
        assert!(!monitor.join(".fps-storage-reset-1.3.4.done").exists());

        fs::create_dir_all(root.join("AMD")).expect("create new history");
        fs::write(root.join("AMD").join("new.json"), b"new session").expect("write new session");
        assert!(!clear_once_with_marker(&root, &marker).expect("skip repeated cleanup"));
        assert_eq!(fs::read(root.join("AMD").join("new.json")).expect("read new session"), b"new session");
    }

    #[test]
    fn adopts_legacy_visible_marker_and_removes_it_without_clearing_new_sessions() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let monitor = temp.path().join("Monitor");
        let root = monitor.join("FPS");
        fs::create_dir_all(root.join("AMD")).expect("create FPS directory");
        fs::write(root.join("AMD/new.json"), b"new session").expect("write new session");
        let legacy = monitor.join(".fps-storage-reset-1.3.4.done");
        fs::write(&legacy, b"RunnerAuto 1.3.4: FPS store cleared once\n").expect("write old marker");
        let marker = temp.path().join("LocalAppData/RunnerAuto/State/fps-storage-reset-1.3.4.done");

        assert!(!clear_once_with_marker(&root, &marker).expect("adopt old marker"));
        assert!(!legacy.exists(), "visible legacy marker must be removed");
        assert!(marker.is_file(), "receipt must be stored outside Monitor");
        assert_eq!(fs::read(root.join("AMD/new.json")).expect("new session survives"), b"new session");
    }

    #[cfg(unix)]
    #[test]
    fn fps_store_cleanup_refuses_a_linked_root() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let outside = temp.path().join("outside");
        fs::create_dir_all(&outside).expect("create outside directory");
        fs::write(outside.join("keep.json"), b"keep").expect("write outside file");
        let monitor = temp.path().join("Monitor");
        fs::create_dir_all(&monitor).expect("create monitor directory");
        let root = monitor.join("FPS");
        std::os::unix::fs::symlink(&outside, &root).expect("create linked FPS root");
        let marker = temp.path().join("LocalAppData/RunnerAuto/State/fps-storage-reset-1.3.4.done");
        assert!(clear_once_with_marker(&root, &marker).is_err());
        assert_eq!(fs::read(outside.join("keep.json")).expect("read outside file"), b"keep");
    }

    #[test]
    fn legacy_session_files_without_system_totals_still_load() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let file = path(temp.path(), "AMD", "vodka");
        let history = History {
            schema_version: 1,
            project_id: "vodka".into(),
            project_name: "VODKA".into(),
            gpu_vendor: "AMD".into(),
            sessions: vec![row(1)],
        };
        let mut legacy = serde_json::to_value(history).expect("serialize legacy fixture");
        if let Some(metrics) = legacy
            .get_mut("sessions")
            .and_then(serde_json::Value::as_array_mut)
            .and_then(|sessions| sessions.first_mut())
            .and_then(|session| session.get_mut("metrics"))
            .and_then(serde_json::Value::as_object_mut)
        {
            metrics.remove("ram_total_mb");
            metrics.remove("vram_total_mb");
        }
        atomic(&file, &serde_json::to_vec(&legacy).expect("serialize fixture")).expect("write legacy fixture");

        let loaded = load(&file).expect("load legacy session file");
        assert_eq!(loaded.len(), 1);
        assert!(loaded[0].metrics.ram_total_mb.is_none());
        assert!(loaded[0].metrics.vram_total_mb.is_none());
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
        assert_eq!(paths.len(), HomeProjectCard::ALL.len() * 3);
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
