//! Verified snapshots of the active port's saves, independent of preset rollback.
use super::*;
use std::collections::BTreeMap;

type Files = BTreeMap<PathBuf, String>;

pub(super) fn digest(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut chunk = [0_u8; 32768];
    loop {
        let count = file.read(&mut chunk)?;
        if count == 0 {
            break;
        }
        hasher.update(&chunk[..count]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub(crate) fn inventory(profile: &Path) -> Result<Files> {
    let mut files = Files::new();
    if !profile.try_exists()? {
        return Ok(files);
    }
    if !is_plain_layout_directory(profile) {
        bail!("RA-BACKUP-001 {}", profile.display());
    }
    for name in ["saves", "storage"] {
        let dir = profile.join(name);
        if !dir.try_exists()? {
            continue;
        }
        if !is_plain_layout_directory(&dir) {
            bail!("RA-BACKUP-001 {}", dir.display());
        }
        for entry in WalkDir::new(&dir)
            .follow_links(false)
            .follow_root_links(false)
        {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type().is_dir() && is_plain_layout_directory(path) {
                continue;
            }
            if !entry.file_type().is_file() {
                bail!("RA-BACKUP-001 {}", path.display());
            }
            files.insert(path.strip_prefix(profile)?.to_owned(), digest(path)?);
        }
    }
    Ok(files)
}

const FORMAT: &str = "RunnerAuto-save-rotating-v2";
const PIN: &str = ".session-start";
const STAMP_FORMAT: &str = "%Y%m%d-%H%M%S-%6f";

fn parse_snapshot_name(name: &str, legacy: bool) -> Option<(chrono::NaiveDateTime, &str)> {
    let stamp = name.strip_prefix(if legacy { "auto-" } else { "auto-v2-" })?;
    let (date, phase) = stamp.rsplit_once('-')?;
    if !matches!(phase, "before" | "during" | "after") {
        return None;
    }
    Some((
        chrono::NaiveDateTime::parse_from_str(date, STAMP_FORMAT).ok()?,
        phase,
    ))
}

// Folder names are the persistent ordering used for deduplication and rotation.
// Allocate a strictly increasing microsecond while holding the destination lock.
// The manifest's created field still records the actual wall clock.
fn next_stamp(now: chrono::NaiveDateTime, latest: Option<&Path>) -> Result<chrono::NaiveDateTime> {
    let Some(path) = latest else {
        return Ok(now);
    };
    let (last, _) = path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|name| parse_snapshot_name(name, false))
        .context("RA-BACKUP-003")?;
    let floor = last
        .checked_add_signed(chrono::Duration::microseconds(1))
        .context("RA-BACKUP-003")?;
    let stamp = now.max(floor);
    // Do not publish a folder outside the sortable four-digit year format.
    anyhow::ensure!(chrono::Datelike::year(&stamp) <= 9999, "RA-BACKUP-003");
    Ok(stamp)
}

fn managed(path: &Path) -> Option<Files> {
    read_manifest(path, false)
}

fn read_manifest(path: &Path, legacy: bool) -> Option<Files> {
    let name = path.file_name()?.to_str()?;
    let (_, phase) = parse_snapshot_name(name, legacy)?;
    if !is_plain_layout_directory(path) {
        return None;
    }
    let manifest = path.join("manifest.json");
    if !fs::symlink_metadata(&manifest).ok()?.is_file() {
        return None;
    }
    let meta: serde_json::Value = serde_json::from_reader(File::open(manifest).ok()?).ok()?;
    let format = if legacy { "RunnerAuto-save-v1" } else { FORMAT };
    if meta["format"] != format || meta["phase"] != phase || (!legacy && meta["folder"] != name) {
        return None;
    }
    let files: Files = serde_json::from_value(meta["sha256"].clone()).ok()?;
    if files.is_empty() {
        return None;
    }
    Some(files)
}

fn tracked_only(path: &Path, files: &Files) -> bool {
    let profile = path.join(SAVE_PROFILE);
    // Refuse to remove a folder with untracked files, links or personal additions.
    WalkDir::new(&path)
        .follow_root_links(false)
        .into_iter()
        .all(|e| {
            let Ok(entry) = e else { return false };
            let item = entry.path();
            if entry.file_type().is_dir() {
                return is_plain_layout_directory(item)
                    && (item == path
                        || item == profile
                        || item
                            .strip_prefix(&profile)
                            .is_ok_and(|rel| files.keys().any(|file| file.starts_with(rel))));
            }
            entry.file_type().is_file()
                && (item == path.join("manifest.json")
                    || item
                        .strip_prefix(&profile)
                        .is_ok_and(|rel| files.contains_key(rel)))
        })
}

mod cleanup;
pub(super) use cleanup::{groups, Group};

fn rotate(dest: &Path, current: &Path, phase: &str, mut older: Vec<PathBuf>) -> Result<()> {
    let marker = dest.join(PIN);
    if phase == "before" || !marker.try_exists()? {
        let mut tmp = tempfile::NamedTempFile::new_in(dest)?;
        tmp.write_all(
            current
                .file_name()
                .context("RA-BACKUP-001")?
                .as_encoded_bytes(),
        )?;
        tmp.as_file().sync_all()?;
        tmp.persist(&marker)?;
    }
    let pinned = fs::read_to_string(marker)?;
    older.retain(|p| p != current);
    older.sort();
    let mut keep = vec![current.to_owned()];
    if let Some(pin) = older
        .iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some(pinned.as_str()))
    {
        keep.push(pin.clone());
    }
    for path in older.into_iter().rev() {
        if keep.contains(&path) {
            continue;
        }
        let Some(files) = managed(&path) else {
            continue;
        };
        let profile = path.join(SAVE_PROFILE);
        if !inventory(&profile).is_ok_and(|actual| actual == files) {
            continue;
        }
        if keep.len() < 3 {
            keep.push(path);
            continue;
        }
        if tracked_only(&path, &files) {
            fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

fn snapshot(profile: &Path, dest: &Path, phase: &str) -> Result<String> {
    snapshot_with_clock(profile, dest, phase, || chrono::Utc::now().naive_utc())
}

fn snapshot_with_clock(
    profile: &Path,
    dest: &Path,
    phase: &str,
    now: impl FnOnce() -> chrono::NaiveDateTime,
) -> Result<String> {
    let files = inventory(profile)?;
    if files.is_empty() {
        return Ok("no-save".into());
    }
    fs::create_dir_all(dest)?;
    if !is_plain_layout_directory(dest) {
        bail!("RA-BACKUP-001 {}", dest.display());
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dest.join(".snapshot.lock"))?;
    // Bound contention even if another instance has a slow or stalled drive.
    fs2::FileExt::try_lock_exclusive(&lock)?;
    let mut older: Vec<_> = fs::read_dir(dest)?
        .collect::<io::Result<Vec<_>>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|p| managed(p).is_some())
        .collect();
    older.sort();
    if let Some(last) = older.last().cloned() {
        if managed(&last).as_ref() == Some(&files)
            && inventory(&last.join(SAVE_PROFILE)).is_ok_and(|prev| prev == files)
        {
            if phase == "before" || older.len() > 3 {
                rotate(dest, &last, phase, older)?;
            }
            return Ok(format!("unchanged {}", last.display()));
        }
    }
    if fs::canonicalize(dest)?.starts_with(fs::canonicalize(profile)?) {
        bail!("RA-BACKUP-004");
    }
    // The watcher already waited for quiet. For launch and exit, verify stability
    // independently. Every copy is checked against the source again before publish.
    if phase != "during" {
        #[cfg(not(test))]
        thread::sleep(Duration::from_secs(2));
        if inventory(profile)? != files {
            bail!("RA-BACKUP-002");
        }
    }
    let temp = tempfile::Builder::new()
        .prefix(".pending-")
        .tempdir_in(dest)?;
    let copy = temp.path().join(SAVE_PROFILE);
    for relative in files.keys() {
        let target = copy.join(relative);
        fs::create_dir_all(target.parent().context("RA-BACKUP-001")?)?;
        let mut out = File::create_new(&target)?;
        io::copy(&mut File::open(profile.join(relative))?, &mut out)?;
        out.sync_all()?;
    }
    if inventory(&copy)? != files || inventory(profile)? != files {
        bail!("RA-BACKUP-002");
    }
    let name = format!(
        "auto-v2-{}-{}",
        next_stamp(now(), older.last().map(PathBuf::as_path))?.format(STAMP_FORMAT),
        phase
    );
    let mut manifest = File::create_new(temp.path().join("manifest.json"))?;
    serde_json::to_writer_pretty(
        &mut manifest,
        &serde_json::json!({
            "format": FORMAT, "folder": name, "phase": phase,
            "created": Local::now().to_rfc3339(), "sha256": files
        }),
    )?;
    manifest.sync_all()?;
    drop(manifest);
    let target = dest.join(name);
    if target.try_exists()? {
        bail!("RA-BACKUP-003");
    }
    fs::rename(temp.path(), &target)?;
    rotate(dest, &target, phase, older)?;
    Ok(format!("verified {}", target.display()))
}

pub(super) fn run(record: &Installation, phase: &str, tx: &Sender<WorkerEvent>) -> bool {
    let profile = ops::profile_dir_readonly(record);
    let port = ops::save_project(record);
    let dest = storage_layout::release_dir(
        &record.install_root,
        storage_layout::SAVE_BACKUPS,
        record.gpu,
        port,
        &record.version,
    );
    let log_dir = storage_layout::release_dir(
        &record.install_root,
        "logs",
        record.gpu,
        port,
        &record.version,
    );
    let attempt = || -> Result<String> {
        let mut check = record.install_root.clone();
        for component in dest.strip_prefix(&record.install_root)?.components() {
            check.push(component);
            if fs::symlink_metadata(&check).is_ok() && !is_plain_layout_directory(&check) {
                bail!("RA-BACKUP-001 {}", check.display());
            }
        }
        snapshot(&profile, &dest, phase)
    };
    let mut result = attempt();
    for delay in [500, 1500, 3000] {
        if result.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(delay));
        result = attempt();
    }
    let outcome = result.unwrap_or_else(|error| {
        let detail = format!("{} | {error:#}", dest.display());
        let _ = tx.send(WorkerEvent::SaveBackupWarning(detail.clone()));
        format!("failed {detail}")
    });
    if phase == "during" && (outcome.starts_with("unchanged") || outcome == "no-save") {
        return false;
    }
    if let Ok(mut log) = fs::create_dir_all(&log_dir).and_then(|_| {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_dir.join("save-backup.log"))
    }) {
        let _ = writeln!(
            log,
            "{} {phase} {} -> {outcome}",
            Local::now().to_rfc3339(),
            profile.display()
        );
    }
    if phase == "after" {
        let _ = tx.send(WorkerEvent::SaveInventoryChanged);
    }
    outcome.starts_with("verified")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_deduplicates_and_replaces_no_existing_copy() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("profile");
        let root = dir.as_path();
        let dest = temp.path().join("backup");
        assert_eq!(snapshot(root, &dest, "before").unwrap(), "no-save");
        fs::create_dir_all(root.join("storage/sub")).unwrap();
        fs::write(root.join("storage/sub/slot"), b"one").unwrap();
        let first = snapshot(root, &dest, "during").unwrap();
        let saved = Path::new(first.strip_prefix("verified ").unwrap())
            .join(SAVE_PROFILE)
            .join("storage/sub/slot");
        assert_eq!(fs::read(&saved).unwrap(), b"one");
        assert!(snapshot(root, &dest, "during")
            .unwrap()
            .starts_with("unchanged"));
        fs::write(root.join("storage/sub/slot"), b"two").unwrap();
        assert!(snapshot(root, &dest, "after")
            .unwrap()
            .starts_with("verified"));
        assert_eq!(fs::read(saved).unwrap(), b"one");
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(dest.join(".snapshot.lock"))
            .unwrap();
        fs2::FileExt::lock_exclusive(&lock).unwrap();
        assert!(snapshot(root, &dest, "during").is_err());
    }

    #[test]
    fn rotation_pins_start_and_keeps_latest_two_across_sessions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("profile");
        let dest = tmp.path().join("backup");
        fs::create_dir_all(root.join("saves")).unwrap();
        for name in ["auto-legacy-during", "manual", "imports", "auto-v2-invalid"] {
            fs::create_dir_all(dest.join(name)).unwrap();
            fs::write(dest.join(name).join("slot"), b"safe").unwrap();
        }
        let versions = || {
            let mut values: Vec<_> = fs::read_dir(&dest)
                .unwrap()
                .flatten()
                .filter(|e| managed(&e.path()).is_some())
                .map(|e| fs::read(e.path().join(SAVE_PROFILE).join("saves/slot")).unwrap()[0])
                .collect();
            values.sort();
            values
        };
        for i in 0..10u8 {
            fs::write(root.join("saves/slot"), [i]).unwrap();
            snapshot(
                &root,
                &dest,
                if i == 0 {
                    "before"
                } else if i == 9 {
                    "after"
                } else {
                    "during"
                },
            )
            .unwrap();
            assert!(versions().len() <= 3);
        }
        assert_eq!(versions(), vec![0, 8, 9]);
        assert!(snapshot(&root, &dest, "before")
            .unwrap()
            .starts_with("unchanged"));
        for i in 10..14u8 {
            fs::write(root.join("saves/slot"), [i]).unwrap();
            snapshot(&root, &dest, "during").unwrap();
        }
        assert_eq!(versions(), vec![9, 12, 13]);
        for name in ["auto-legacy-during", "manual", "imports", "auto-v2-invalid"] {
            assert_eq!(fs::read(dest.join(name).join("slot")).unwrap(), b"safe");
        }
    }
    #[test]
    fn equal_timestamps_reuse_last_save_at_next_session_start() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("profile");
        let dest = tmp.path().join("backup");
        fs::create_dir_all(root.join("saves"))?;
        let fixed = chrono::NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_micro_opt(23, 59, 59, 999_999)
            .unwrap();
        let take = |phase| snapshot_with_clock(&root, &dest, phase, || fixed);
        fs::write(root.join("saves/slot"), b"one")?;
        take("during")?;
        fs::write(root.join("saves/slot"), b"two")?;
        let latest = take("after")?;
        let path = Path::new(latest.strip_prefix("verified ").unwrap());
        assert!(take("before")?.starts_with("unchanged"));
        assert_eq!(
            fs::read_to_string(dest.join(PIN))?,
            path.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(
            fs::read_dir(&dest)?
                .flatten()
                .filter(|e| managed(&e.path()).is_some())
                .count(),
            2
        );
        Ok(())
    }

    #[test]
    fn clock_rollback_and_repeated_ticks_keep_start_and_latest_two() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("profile");
        let dest = tmp.path().join("backup");
        fs::create_dir_all(root.join("saves"))?;
        let start = chrono::NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        for (i, offset) in [0, -5, -5, -10, -20, -21].into_iter().enumerate() {
            fs::write(root.join("saves/slot"), [i as u8])?;
            let phase = if i == 0 { "before" } else { "during" };
            snapshot_with_clock(&root, &dest, phase, || {
                start + chrono::Duration::seconds(offset)
            })?;
        }
        let mut paths: Vec<_> = fs::read_dir(&dest)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| managed(p).is_some())
            .collect();
        paths.sort();
        let kept: Vec<_> = paths
            .iter()
            .map(|p| fs::read(p.join(SAVE_PROFILE).join("saves/slot")).unwrap()[0])
            .collect();
        assert_eq!(kept, [0, 4, 5]);
        Ok(())
    }

    #[test]
    fn rotation_skips_user_additions_and_corrupt_copies() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("profile");
        let dest = tmp.path().join("backup");
        fs::create_dir_all(root.join("saves")).unwrap();
        let mut paths = vec![];
        for i in 0..7u8 {
            fs::write(root.join("saves/slot"), [i]).unwrap();
            let outcome = snapshot(&root, &dest, "during").unwrap();
            let path = PathBuf::from(outcome.strip_prefix("verified ").unwrap());
            if i == 1 {
                fs::write(path.join("personal"), b"safe").unwrap();
            }
            if i == 2 {
                fs::write(path.join(SAVE_PROFILE).join("saves/slot"), b"changed").unwrap();
            }
            paths.push(path);
        }
        assert!(paths[1].join("personal").exists());
        assert!(paths[2].exists());
        assert!(!paths[3].exists());
    }
}
