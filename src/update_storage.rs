//! Update-owned files only. Never recursively delete user data or follow junctions.
use super::*;
use std::sync::OnceLock;

pub(super) fn local() -> Option<PathBuf> {
    Some(
        directories::BaseDirs::new()?
            .data_local_dir()
            .join("RunnerAuto"),
    )
}
fn legacy() -> Option<PathBuf> {
    Some(
        ProjectDirs::from("br", "RunnerAuto", "RunnerAuto")?
            .config_dir()
            .to_owned(),
    )
}
fn plain(p: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(p) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    m.is_file() && !m.is_symlink()
}
fn folder(p: &Path) -> bool {
    p.ancestors()
        .filter(|a| !a.as_os_str().is_empty() && a.parent().is_some())
        .all(is_plain_layout_directory)
}
fn dirs(p: &Path) -> Vec<PathBuf> {
    if !folder(p) {
        return vec![];
    }
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect()
}
fn valid(p: &Path) -> bool {
    plain(p)
        && fs::read(p)
            .ok()
            .is_some_and(|b| serde_json::from_slice::<UserConfig>(&b).is_ok())
}
fn publish(source: &Path, dest: &Path) -> Result<()> {
    let parent = dest.parent().context("Missing directory")?;
    fs::create_dir_all(parent)?;
    if !folder(parent) || !plain(source) {
        bail!("Unsafe file or folder");
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    io::copy(&mut File::open(source)?, &mut temp)?;
    temp.as_file().sync_all()?;
    if sha256_file(source)? != sha256_file(temp.path())? {
        bail!("SHA-256 mismatch");
    }
    temp.persist_noclobber(dest)?;
    if sha256_file(source)? != sha256_file(dest)? {
        bail!("Copy verification failed");
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn migrate(old: &Path, new: &Path) -> Result<()> {
    let src = old.join("settings.json");
    let dst = new.join("settings.json");
    if dst.try_exists()? {
        return Ok(());
    }
    // A crash between the two settings renames must not resurrect a pre-migration profile.
    let mut recent = dirs(new)
        .into_iter()
        .filter(|p| bundle(p) && valid(p))
        .collect::<Vec<_>>();
    recent.sort();
    if let Some(last) = recent.last() {
        return publish(last, &dst);
    }
    if !old.try_exists()? {
        return Ok(());
    }
    if !folder(old) {
        bail!("Unsafe legacy config path");
    }
    let mut backups = dirs(old)
        .into_iter()
        .filter(|p| bundle(p) && valid(p))
        .collect::<Vec<_>>();
    backups.sort();
    let source = if valid(&src) {
        &src
    } else if let Some(last) = backups.last() {
        last
    } else if src.try_exists()? {
        bail!("Invalid legacy settings");
    } else {
        return Ok(());
    };
    publish(source, &dst)?;
    if !valid(&dst) {
        bail!("Invalid migrated settings");
    }
    // The original remains available to older installers. No save tree is moved.
    Ok(())
}
fn bundle(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("settings.json.bundle-"))
        .and_then(|n| n.strip_suffix(".bak"))
        .is_some_and(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y%m%d-%H%M%S-%3f").is_ok() || chrono::NaiveDateTime::parse_from_str(s,"%Y%m%d-%H%M%S-%6f").is_ok())
}
pub(super) fn prune_config(parent: &Path) {
    let mut files = dirs(parent)
        .into_iter()
        .filter(|p| bundle(p) && valid(p))
        .collect::<Vec<_>>();
    files.sort();
    for p in files.into_iter().rev().skip(1) {
        let _ = fs::remove_file(p);
    }
}
static CONFIG: OnceLock<Option<PathBuf>> = OnceLock::new();
pub(super) fn config_path() -> Option<PathBuf> {
    CONFIG
        .get_or_init(|| {
            let old = legacy()?;
            #[cfg(windows)]
            {
                let new = directories::BaseDirs::new()?
                    .config_dir()
                    .join("RunnerAuto/Config");
                match migrate(&old, &new) {
                    Ok(()) => return Some(new.join("settings.json")),
                    Err(e) => eprintln!("RunnerAuto migration: {e:#}"),
                }
            }
            Some(old.join("settings.json"))
        })
        .clone()
}
fn transaction(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("runnerauto-update-"))
        .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        && folder(p)
}
fn stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    target: String,
    config_hash: String,
    installer_hash: String,
    created: u64,
}
fn receipt(dir: &Path) -> Option<Receipt> {
    let path = dir.join("receipt.json");
    if !transaction(dir) || !plain(&path) {
        return None;
    }
    let r: Receipt = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let p = dir.join("settings.json");
    (valid(&p)
        && sha256_file(&p).ok()? == r.config_hash
        && app_update::version(&r.target).is_some())
    .then_some(r)
}
pub(super) fn snapshot(base: &Path, stage: &Path, cfg: &Path, tag: &str, hash: &str) -> Result<()> {
    if !transaction(stage) || !valid(cfg) {
        bail!("Invalid update settings");
    }
    let dir = base
        .join("Recovery")
        .join(stage.file_name().context("Invalid update ID")?);
    fs::create_dir_all(base.join("Recovery"))?;
    fs::create_dir(&dir)?;
    publish(cfg, &dir.join("settings.json"))?;
    let r = Receipt {
        target: tag.into(),
        config_hash: sha256_file(cfg)?,
        installer_hash: hash.into(),
        created: stamp(),
    };
    let mut f = File::create_new(dir.join("receipt.json"))?;
    serde_json::to_writer(&mut f, &r)?;
    f.sync_all()?;
    receipt(&dir).context("Recovery verification failed")?;
    Ok(())
}
fn owned_log(p: &Path) -> bool {
    let mut buf = [0u8; 11];
    plain(p)
        && File::open(p)
            .and_then(|mut f| f.read_exact(&mut buf))
            .is_ok()
        && &buf == b"RunnerAuto "
}
fn log(base: &Path, id: &str, message: &str) {
    let logs = base.join("Logs");
    if fs::create_dir_all(&logs).is_err() || !folder(&logs) {
        return;
    }
    let dest = logs.join(format!("{id}.log"));
    if fs::symlink_metadata(&dest).is_ok() && (!plain(&dest) || !owned_log(&dest)) {
        return;
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(dest) {
        let _ = writeln!(f, "RunnerAuto {} {message}", Local::now().to_rfc3339());
    }
}
pub(super) fn failure(stage: &Path, message: &str) {
    if let (Some(base), Some(id)) = (local(), stage.file_name().and_then(|s| s.to_str())) {
        log(&base, id, message);
    }
}
fn confirmed(dir: &Path) -> Option<u64> {
    let p = dir.join("confirmed");
    if !plain(&p) {
        return None;
    }
    fs::read_to_string(p).ok()?.parse().ok()
}
fn recover(base: &Path, cfg: &Path) -> Result<bool> {
    if valid(cfg) {
        return Ok(false);
    }
    let mut options: Vec<_> = dirs(&base.join("Recovery"))
        .into_iter()
        .filter_map(|d| {
            let r = receipt(&d)?;
            if confirmed(&d).is_some() || d.join("review-required").exists() {
                return None;
            }
            Some((r.created, d))
        })
        .collect();
    options.sort();
    let Some((_, dir)) = options.pop() else {
        return Ok(false);
    };
    if cfg.try_exists()? {
        if !plain(cfg) {
            bail!("Unsafe settings file");
        }
        let saved = dir.join(format!("invalid-{}.json", stamp()));
        publish(cfg, &saved)?;
        if sha256_file(cfg)? != sha256_file(&saved)? {
            bail!("Changed during recovery");
        }
        let parent = cfg.parent().context("Missing settings directory")?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        let src = dir.join("settings.json");
        io::copy(&mut File::open(&src)?, &mut temp)?;
        temp.as_file().sync_all()?;
        if !valid(temp.path()) || sha256_file(temp.path())? != sha256_file(&src)? {
            bail!("Recovery mismatch");
        }
        temp.persist(cfg)?;
    } else {
        publish(&dir.join("settings.json"), cfg)?;
    }
    let id = dir.file_name().unwrap().to_string_lossy();
    log(base, &id, "RECOVERED SETTINGS · CHECK REQUIRED");
    File::create_new(dir.join("review-required")).ok();
    Ok(true)
}
static CLEAN_ALLOWED: OnceLock<bool> = OnceLock::new();
pub(super) fn prepare() {
    if let (Some(cfg), Some(base)) = (config_path(), local()) {
        let ok = valid(&cfg);
        if let Some(old) = legacy() {
            let cache = old.join("app-update-cache.json");
            let dest = base.join("Cache/app-update-cache.json");
            if folder(&old)
                && plain(&cache)
                && !dest.exists()
                && cache.metadata().is_ok_and(|m| m.len() < 512 * 1024)
                && fs::read(&cache)
                    .ok()
                    .is_some_and(|b| serde_json::from_slice::<serde_json::Value>(&b).is_ok())
            {
                let _ = publish(&cache, &dest);
            }
        }
        if !ok {
            if let Err(e) = recover(&base, &cfg) {
                eprintln!("RunnerAuto recovery: {e:#}");
            }
        }
        let _ = CLEAN_ALLOWED.set(ok);
    }
}
fn proof(dir: &Path, current: &str) -> Option<(String, String)> {
    let path = dir.join("install.log");
    if !plain(&path) || path.metadata().ok()?.len() > 1024 * 1024 {
        return None;
    }
    let data = String::from_utf8_lossy(&fs::read(path).ok()?).replace('\0', "");
    let first = data.lines().next()?;
    if !first.contains(" RunnerAuto v") {
        return None;
    }
    let (tag, hash) = first.split_once(" -> ")?.1.split_once(" | SHA-256 ")?;
    if app_update::version(tag)? > app_update::version(current)?
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let status = data
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Installer exit code: "))
        .last()?;
    if status != "0" {
        return None;
    }
    Some((tag.into(), hash.to_ascii_lowercase()))
}
fn installer(p: &Path) -> bool {
    let Some(n) = p
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
    else {
        return false;
    };
    matches!(
        n.as_str(),
        "runnerauto-setup-x64.exe" | "runnerauto-setup-x64.msi"
    ) || (n.starts_with("runnerauto_")
        && n.contains("x64")
        && (n.ends_with("-setup.exe") || n.ends_with(".msi")))
}
fn record_success(base: &Path, dir: &Path, legacy: bool, tag: &str, hash: &str) -> Result<()> {
    let id = dir
        .file_name()
        .context("Missing operation ID")?
        .to_string_lossy();
    let recovery = base.join("Recovery").join(id.as_ref());
    if !legacy {
        let r = receipt(&recovery).context("Invalid recovery")?;
        if r.target != tag || r.installer_hash != hash || recovery.join("review-required").exists()
        {
            bail!("Unconfirmed operation");
        }
        if confirmed(&recovery).is_none() {
            let mut f = File::create_new(recovery.join("confirmed"))?;
            write!(f, "{}", stamp())?;
            f.sync_all()?;
        }
    }
    log(base, &id, &format!("CONFIRMED {tag} SHA-256 {hash}"));
    Ok(())
}
#[derive(Default)]
pub(super) struct Usage {
    pub installers: u64,
    pub recovery: u64,
    pub other: u64,
    pub eligible: u64,
    pub retained: usize,
    pub history: Vec<String>,
}
fn inspect(base: &Path, old: &Path, current: &str, clean: bool, allowed: bool) -> Usage {
    let mut info = Usage::default();
    for (root, legacy) in [(base.join("Updates"), false), (old.join("updates"), true)] {
        for dir in dirs(&root).into_iter().filter(|p| transaction(p)) {
            let evidence = proof(&dir, current);
            let recovery = base.join("Recovery").join(dir.file_name().unwrap());
            let verified = evidence.as_ref().is_some_and(|(tag, hash)| {
                legacy
                    || app_update::version(tag) == app_update::version(current)
                        && receipt(&recovery).is_some_and(|r| {
                            &r.target == tag
                                && &r.installer_hash == hash
                                && !recovery.join("review-required").exists()
                        })
            });
            let mut successful = false;
            let mut has_installer = false;
            let mut matches_hash = false;
            for p in dirs(&dir).into_iter().filter(|p| plain(p) && installer(p)) {
                has_installer = true;
                if !allowed || !verified {
                    continue;
                }
                let (tag, hash) = evidence.as_ref().unwrap();
                if sha256_file(&p).ok().as_ref() != Some(hash) {
                    continue;
                }
                matches_hash = true;
                info.eligible += p.metadata().map_or(0, |m| m.len());
                if clean && record_success(base, &dir, legacy, tag, hash).is_ok() {
                    successful = fs::remove_file(&p).is_ok();
                    if !successful {
                        failure(&dir, "CLEANUP DEFERRED");
                    }
                }
            }
            if successful {
                let script = dir.join("install-update.ps1");
                if plain(&script)
                    && fs::read(&script).ok().as_deref()
                        == Some(include_bytes!("../scripts/install-update.ps1"))
                {
                    let _ = fs::remove_file(script);
                }
                if !legacy {
                    for n in ["install.log", "installer.log"] {
                        let p = dir.join(n);
                        if plain(&p) {
                            let _ = fs::remove_file(p);
                        }
                    }
                    let _ = fs::remove_dir(&dir);
                }
            } else if has_installer && (!matches_hash || clean) {
                info.retained += 1;
                if clean {
                    let id = dir.file_name().unwrap().to_string_lossy();
                    if !base.join("Logs").join(format!("{id}.log")).exists() {
                        log(base, &id, "UNCONFIRMED · CHECK VERSION, LOG AND SETTINGS");
                    }
                }
            }
        }
    }
    let mut logs = dirs(&base.join("Logs"))
        .into_iter()
        .filter(|p| {
            owned_log(p)
                && p.file_name().and_then(|v| v.to_str()).is_some_and(|s| {
                    s.strip_prefix("runnerauto-update-")
                        .and_then(|n| n.strip_suffix(".log"))
                        .is_some_and(|id| {
                            id.len() == 6 && id.bytes().all(|b| b.is_ascii_alphanumeric())
                        })
                })
        })
        .collect::<Vec<_>>();
    logs.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    for (i, p) in logs.into_iter().rev().enumerate() {
        if i >= 10 && clean && allowed {
            let _ = fs::remove_file(&p);
            continue;
        }
        if let Ok(s) = fs::read_to_string(&p) {
            info.history
                .push(s.lines().last().unwrap_or("").to_string());
        }
    }
    if clean && allowed {
        for d in dirs(&base.join("Recovery")) {
            if receipt(&d).is_none()
                || d.join("review-required").exists()
                || base.join("Updates").join(d.file_name().unwrap()).exists()
            {
                continue;
            }
            if confirmed(&d).is_some_and(|t| stamp().saturating_sub(t) >= 7 * 86400) {
                for n in ["settings.json", "receipt.json", "confirmed"] {
                    let _ = fs::remove_file(d.join(n));
                }
                let _ = fs::remove_dir(d);
            }
        }
    }
    if !clean {
        for root in [
            base.join("Updates"),
            old.join("updates"),
            base.join("Recovery"),
            base.join("Logs"),
        ] {
            if !folder(&root) {
                continue;
            }
            for e in WalkDir::new(&root)
                .into_iter()
                .filter_entry(|e| !e.file_type().is_dir() || is_plain_layout_directory(e.path()))
                .flatten()
            {
                let p = e.path();
                if !plain(p) {
                    continue;
                }
                let size = p.metadata().map_or(0, |m| m.len());
                if p.starts_with(base.join("Recovery"))
                    || p.strip_prefix(&root).ok().is_some_and(|r| {
                        r.components()
                            .nth(1)
                            .is_some_and(|c| c.as_os_str() == "backup")
                    })
                {
                    info.recovery += size;
                } else if installer(p) {
                    info.installers += size;
                } else {
                    info.other += size;
                }
            }
        }
    }
    info
}
pub(super) fn run(clean: bool) -> Usage {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (Some(base), Some(old), Some(cfg)) = (local(), legacy(), config_path()) else {
        return Usage::default();
    };
    let ok = CLEAN_ALLOWED.get() == Some(&true) && valid(&cfg);
    inspect(&base, &old, env!("CARGO_PKG_VERSION"), clean, ok)
}

// Managed snapshots live apart from exports. Hashes cover the exact bytes and
// the profile payload separately so fresh export timestamps do not create duplicates.
pub(super) fn preset(folder_path: &Path, bytes: &[u8], json: bool) -> Result<PathBuf> {
    let dir = folder_path.join("RunnerAuto-Auto");
    fs::create_dir_all(&dir)?;
    if !folder(&dir) {
        bail!("Invalid preset backup path");
    }
    let ext = if json { "json" } else { "ini" };
    let identity = |b: &[u8]| -> Result<String> {
        if !json {
            return Ok(hex::encode(Sha256::digest(b)));
        }
        let doc = preset_exchange::PresetDocument::decode(b)?;
        Ok(hex::encode(Sha256::digest(serde_json::to_vec(&(
            doc.port,
            doc.payload,
        ))?)))
    };
    let key = identity(bytes)?;
    let mut known = vec![];
    for p in dirs(&dir) {
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(hash) = name
            .strip_prefix("auto-")
            .and_then(|s| s.strip_suffix(&format!(".{ext}")))
        else {
            continue;
        };
        if !plain(&p) || hash.len() != 64 || sha256_file(&p).ok().as_deref() != Some(hash) {
            continue;
        }
        let Ok(k) = identity(&fs::read(&p)?) else {
            continue;
        };
        known.push((p.metadata()?.modified()?, p, k));
    }
    known.sort();
    let target = if let Some((_, p, _)) = known.iter().find(|(_, _, k)| k == &key) {
        File::options()
            .write(true)
            .open(p)?
            .set_modified(std::time::SystemTime::now())?;
        p.clone()
    } else {
        let hash = hex::encode(Sha256::digest(bytes));
        let p = dir.join(format!("auto-{hash}.{ext}"));
        let mut f = File::create_new(&p)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if sha256_file(&p)? != hash {
            bail!("Preset SHA-256 mismatch");
        }
        p
    };
    for (_, p, _) in known
        .into_iter()
        .rev()
        .filter(|(_, p, _)| p != &target)
        .skip(2)
    {
        if plain(&p)
            && sha256_file(&p).ok().is_some_and(|h| {
                p.file_name() == Some(std::ffi::OsStr::new(&format!("auto-{h}.{ext}")))
            })
        {
            let _ = fs::remove_file(p);
        }
    }
    Ok(target)
}
pub(super) fn legacy_updates() -> Option<PathBuf> {
    Some(legacy()?.join("updates"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config(folder: &Path) -> PathBuf {
        fs::create_dir_all(folder).unwrap();
        let p = folder.join("settings.json");
        fs::write(&p, serde_json::to_vec(&UserConfig::default()).unwrap()).unwrap();
        p
    }
    fn stage(root: &Path, id: &str) -> (PathBuf, PathBuf, String) {
        let d = root.join(format!("runnerauto-update-{id}"));
        fs::create_dir_all(&d).unwrap();
        let installer = d.join("RunnerAuto-setup-x64.exe");
        fs::write(&installer, b"MZ synthetic test only").unwrap();
        let hash = sha256_file(&installer).unwrap();
        fs::write(
            d.join("install.log"),
            format!(
                "2026 RunnerAuto v1.3.0 -> v1.3.1 | SHA-256 {hash}\r\nInstaller exit code: 0\r\n"
            ),
        )
        .unwrap();
        (d, installer, hash)
    }
    #[test]
    fn migration_is_idempotent_and_interruption_keeps_newest_config() -> Result<()> {
        let t = tempfile::tempdir()?;
        let old = t.path().join("old");
        let new = t.path().join("new");
        let source = config(&old);
        let dest = new.join("settings.json");
        fs::write(old.join("saves"), "unique")?;
        migrate(&old, &new)?;
        assert_eq!(fs::read(&dest)?, fs::read(&source)?);
        assert!(!new.join("saves").exists());
        let mut c = UserConfig::default();
        c.welcome_seen = true;
        let b = serde_json::to_vec(&c)?;
        fs::write(&dest, &b)?;
        migrate(&old, &new)?;
        assert_eq!(fs::read(&dest)?, b);
        fs::rename(
            &dest,
            new.join("settings.json.bundle-20261219-000001-001.bak"),
        )?;
        migrate(&old, &new)?;
        assert_eq!(fs::read(&dest)?, b);
        assert_eq!(fs::read(old.join("saves"))?, b"unique");
        Ok(())
    }
    #[test]
    fn invalid_source_never_overwrites_or_publishes() -> Result<()> {
        let t = tempfile::tempdir()?;
        let old = t.path().join("old");
        let new = t.path().join("new");
        fs::write(config(&old), b"broken")?;
        assert!(migrate(&old, &new).is_err());
        assert!(!new.join("settings.json").exists());
        Ok(())
    }
    #[test]
    fn legacy_cleanup_requires_success_version_and_unchanged_hash() -> Result<()> {
        let t = tempfile::tempdir()?;
        let old = t.path().join("old");
        let base = t.path().join("new");
        let root = old.join("updates");
        let (d, p, _) = stage(&root, "abCD12");
        fs::create_dir_all(d.join("backup/saves"))?;
        fs::write(d.join("backup/saves/slot"), "save")?;
        let (e, q, _) = stage(&root, "abcd13");
        fs::remove_file(e.join("install.log"))?;
        let (_, r, _) = stage(&root, "abcd14");
        fs::write(&r, b"modified")?;
        let (f, s, _) = stage(&root, "abcd15");
        let mut log = OpenOptions::new()
            .append(true)
            .open(f.join("install.log"))?;
        writeln!(log, "Installer exit code: 1602")?;
        inspect(&base, &old, "1.3.0", true, true);
        assert!(p.exists());
        inspect(&base, &old, "1.3.1", true, false);
        assert!(p.exists());
        assert_eq!(
            inspect(&base, &old, "1.3.1", false, true).eligible,
            p.metadata()?.len()
        );
        inspect(&base, &old, "1.3.1", true, true);
        assert!(!p.exists() && q.exists() && r.exists() && s.exists());
        assert!(d.join("backup/saves/slot").exists());
        Ok(())
    }
    #[test]
    fn confirmed_snapshot_expires_only_after_seven_days() -> Result<()> {
        let t = tempfile::tempdir()?;
        let b = t.path();
        let cfg = config(&b.join("config"));
        let (d, p, h) = stage(&b.join("Updates"), "ABC123");
        snapshot(b, &d, &cfg, "v1.3.1", &h)?;
        let r = b.join("Recovery/runnerauto-update-ABC123");
        inspect(b, &b.join("legacy"), "1.3.0", true, true);
        assert!(p.exists());
        inspect(b, &b.join("legacy"), "1.3.1", true, true);
        assert!(!p.exists() && confirmed(&r).is_some() && receipt(&r).is_some());
        fs::write(r.join("confirmed"), "1")?;
        fs::write(r.join("manual.zip"), "manual")?;
        inspect(b, &b.join("legacy"), "1.3.1", true, true);
        assert!(!r.join("settings.json").exists() && r.join("manual.zip").exists());
        Ok(())
    }
    #[test]
    fn damaged_settings_recover_without_discarding_evidence() -> Result<()> {
        let t = tempfile::tempdir()?;
        let b = t.path();
        let cfg = config(&b.join("config"));
        let (d, p, h) = stage(&b.join("Updates"), "ABC123");
        snapshot(b, &d, &cfg, "v1.3.1", &h)?;
        fs::write(&cfg, "broken")?;
        assert!(recover(b, &cfg)? && valid(&cfg));
        inspect(b, &b.join("legacy"), "1.3.1", true, true);
        assert!(p.exists());
        assert!(dirs(&b.join("Recovery/runnerauto-update-ABC123"))
            .iter()
            .any(|f| fs::read(f).unwrap() == b"broken"));
        Ok(())
    }
    #[test]
    fn managed_presets_and_logs_respect_limits() -> Result<()> {
        let t = tempfile::tempdir()?;
        let b = t.path();
        fs::write(b.join("manual.ini"), "manual")?;
        for i in 0..12 {
            preset(b, &[i], false)?;
            log(b, &format!("runnerauto-update-{i:06}"), "ok");
        }
        preset(b, &[11], false)?;
        assert_eq!(dirs(&b.join("RunnerAuto-Auto")).len(), 3);
        inspect(b, &b.join("legacy"), "1.3.1", true, true);
        assert_eq!(dirs(&b.join("Logs")).len(), 10);
        assert!(b.join("manual.ini").exists());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn linked_update_directory_is_never_cleaned() -> Result<()> {
        let t = tempfile::tempdir()?;
        let b = t.path();
        let old = b.join("old");
        let (d, p, _) = stage(&b.join("outside"), "ABC123");
        fs::create_dir_all(old.join("updates"))?;
        std::os::unix::fs::symlink(&d, old.join("updates/runnerauto-update-ABC123"))?;
        inspect(b, &old, "1.3.1", true, true);
        assert!(p.exists());
        Ok(())
    }
}
