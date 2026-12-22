use super::*;
use anyhow::ensure;

const TITLE: &str = "00000000-0000-0000-0000-00007952987a";
const LABEL: &str = "runnerauto-save-project.txt";
const INVALID: &str = "RA-SAVE-002";
const LIMIT: u64 = 256 * 1024 * 1024;

fn account(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()) && s != "0000000000000000"
}

fn name(p: &Path) -> Result<&str> {
    p.file_name().and_then(|s| s.to_str()).context(INVALID)
}

fn directory(p: &Path) -> Result<()> {
    ensure!(is_plain_layout_directory(p), "{INVALID} {}", p.display());
    Ok(())
}

fn regular(p: &Path, limit: u64) -> Result<u64> {
    let m = fs::symlink_metadata(p)?;
    ensure!(
        m.is_file() && (1..=limit).contains(&m.len()),
        "{INVALID} {}",
        p.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(m.file_attributes() & 0x400 == 0, "{INVALID}");
    }
    Ok(m.len())
}

pub(super) fn label(record: &Installation, profile: &Path) -> Result<()> {
    fs::write(profile.join(LABEL), save_project(record))?;
    Ok(())
}

// Resolve only known levels. Never search arbitrary descendants for a matching name.
fn locate(record: &Installation, source: &Path) -> Result<(PathBuf, PathBuf)> {
    directory(source)?;
    let leaf = name(source)?;
    let saves = if leaf.eq_ignore_ascii_case(TITLE) {
        source
            .parent()
            .and_then(Path::parent)
            .context(INVALID)?
            .to_owned()
    } else if account(leaf) {
        source.parent().context(INVALID)?.to_owned()
    } else if leaf.eq_ignore_ascii_case("saves") && !source.join(SAVE_PROFILE).is_dir() {
        source.to_owned()
    } else if leaf.eq_ignore_ascii_case(SAVE_PROFILE) {
        source.join("saves")
    } else if source.join(SAVE_PROFILE).try_exists()? {
        source.join(SAVE_PROFILE).join("saves")
    } else {
        source.join("data").join(SAVE_PROFILE).join("saves")
    };
    ensure!(name(&saves)?.eq_ignore_ascii_case("saves"), "{INVALID}");
    if leaf.eq_ignore_ascii_case(TITLE) {
        let parent = source.parent().context(INVALID)?;
        directory(parent)?;
        ensure!(account(name(parent)?), "{INVALID}");
    }
    let profile = saves.parent().context(INVALID)?;
    if let Ok(id) = name(profile) {
        ensure!(
            id.len() != 8
                || !id.bytes().all(|b| b.is_ascii_hexdigit())
                || id.eq_ignore_ascii_case(SAVE_PROFILE),
            "{INVALID}"
        );
    }
    for dir in saves.ancestors().take(3) {
        if !dir.as_os_str().is_empty() {
            directory(dir)?;
        }
    }
    let marker = profile.join(LABEL);
    if fs::symlink_metadata(&marker).is_ok() || marker.try_exists()? {
        regular(&marker, 256)?;
        ensure!(
            fs::read_to_string(marker)? == save_project(record),
            "RA-SAVE-003"
        );
    }
    let target = profile_dir_readonly(record);
    for component in target.ancestors().take(3) {
        if fs::symlink_metadata(component).is_ok() {
            directory(component)?;
        }
    }
    let active = target.ancestors().find(|p| p.exists()).context(INVALID)?;
    let active_path = fs::canonicalize(active)?.join(target.strip_prefix(active)?);
    for path in [source, &saves] {
        let path = fs::canonicalize(path)?;
        ensure!(
            !path.starts_with(&active_path) && !active_path.starts_with(&path),
            "RA-SAVE-004"
        );
    }
    let prefix = source
        .strip_prefix(&saves)
        .unwrap_or(Path::new(""))
        .to_owned();
    Ok((saves, prefix))
}

// Signed-byte Jenkins checksum used by the ASAV companion header.
// Read incrementally so validation does not allocate a save-sized buffer.
fn checksum(mut input: impl Read, mut state: u32) -> Result<u32> {
    let mut buffer = [0u8; 32768];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        for &byte in &buffer[..n] {
            state = state
                .wrapping_add_signed(i32::from(byte as i8))
                .wrapping_mul(1025);
            state ^= state >> 6;
        }
    }
    state = state.wrapping_mul(9);
    Ok((state ^ (state >> 11)).wrapping_mul(32769))
}

// Validate the actual payload, companion header and length-prefixed container manifest.
fn check_version(path: &Path, slot: &str) -> Result<()> {
    directory(path)?;
    let version = name(path)?.strip_prefix('v').context(INVALID)?;
    ensure!(
        !version.is_empty()
            && version.bytes().all(|c| c.is_ascii_digit())
            && version.parse::<u64>().is_ok(),
        "{INVALID}"
    );
    ensure!(fs::read_dir(path)?.take(4).count() == 3, "{INVALID}");
    let data = path.join("0");
    let size = regular(&data, LIMIT)?;
    ensure!(
        size > 0x170 && regular(&path.join("1"), 296)? == 296,
        "{INVALID}"
    );
    let mut bytes = [0; 0x170];
    File::open(&data)?.read_exact(&mut bytes)?;
    ensure!(
        &bytes[..4] == b"ASAV" && &bytes[0x128..0x130] == slot.as_bytes(),
        "{INVALID}"
    );
    let mut header = [0; 296];
    File::open(path.join("1"))?.read_exact(&mut header)?;
    ensure!(
        header[..4] == 6u32.to_le_bytes() && header[4..8] == (size as u32).to_le_bytes(),
        "{INVALID}"
    );
    ensure!(
        bytes[0x168..0x16c] == (size as u32).to_le_bytes()
            && bytes[0x15c..0x160] == slot[4..].parse::<u32>()?.to_le_bytes()
            && bytes[0x20..0x28] == header[16..24],
        "{INVALID}"
    );
    let mut sum = 0;
    for field in [16..24, 36..292, 24..28, 28..32, 32..36, 8..12] {
        sum = checksum(&header[field], sum)?;
    }
    ensure!(
        header[12..16] == sum.to_le_bytes()
            && header[8..12] == checksum(File::open(data)?.take(size), 0)?.to_le_bytes(),
        "RA-SAVE-006"
    );
    let manifest = path.join("manifest");
    regular(&manifest, 4096)?;
    let mut file = File::open(manifest)?;
    for expected in [
        Some(slot),
        None,
        Some("Save Game Data"),
        Some("Save Game Header"),
    ] {
        let mut len = [0; 4];
        file.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len) as usize;
        ensure!(len <= 1024, "{INVALID}");
        let mut value = vec![0; len];
        file.read_exact(&mut value)?;
        if let Some(s) = expected {
            ensure!(value == s.as_bytes(), "{INVALID}");
        }
    }
    ensure!(file.read(&mut [0])? == 0, "{INVALID}");
    Ok(())
}

struct Plan {
    root: PathBuf,
    slots: Vec<PathBuf>,
    versions: Vec<PathBuf>,
}

fn inspect(record: &Installation, source: &Path) -> Result<Plan> {
    ensure!(
        record.path.is_dir() || (record.id.starts_with("pengvin-") && !record.path.try_exists()?),
        "{INVALID}"
    );
    let (root, prefix) = locate(record, source)?;
    let mut slots = Vec::new();
    let mut versions = Vec::new();
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for item in WalkDir::new(root.join(&prefix))
        .min_depth(0)
        .follow_root_links(false)
        .max_depth(3 - prefix.components().count())
    {
        let item = item?;
        let path = item.path();
        directory(path)?;
        let relative = path.strip_prefix(&root)?;
        let leaf = name(path)?;
        match relative.components().count() {
            0 => continue,
            1 => ensure!(account(leaf), "{INVALID}"),
            2 => ensure!(leaf.eq_ignore_ascii_case(TITLE), "{INVALID}"),
            3 => {
                // Other containers (e.g. preferences) never enter the copy plan.
                if !leaf.starts_with("SARC") {
                    continue;
                }
                let (slot, hash) = leaf.split_once('~').unwrap_or((leaf, ""));
                ensure!(
                    slot.len() == 8
                        && slot[4..].bytes().all(|b| b.is_ascii_digit())
                        && slot[4..].parse::<u32>()? <= 15,
                    "{INVALID}"
                );
                if leaf != slot {
                    let expected = slot.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                    });
                    ensure!(hash == format!("{expected:016x}"), "{INVALID}");
                }
                ensure!(
                    seen.insert((
                        relative
                            .parent()
                            .context(INVALID)?
                            .to_string_lossy()
                            .to_ascii_lowercase(),
                        slot.to_owned()
                    )),
                    "{INVALID}"
                );
                let before = versions.len();
                for entry in fs::read_dir(path)? {
                    let dir = entry?.path();
                    ensure!(versions.len() < 1024, "{INVALID}");
                    directory(&dir)?;
                    total += regular(&dir.join("0"), LIMIT)?;
                    ensure!(total <= 2 * 1024 * 1024 * 1024, "{INVALID}");
                    check_version(&dir, slot)?;
                    versions.push(dir.strip_prefix(&root)?.to_owned());
                }
                ensure!(versions.len() > before, "{INVALID}");
                slots.push(relative.to_owned());
            }
            _ => bail!("{INVALID}"),
        }
    }
    ensure!(!versions.is_empty(), "{INVALID}");
    Ok(Plan {
        root,
        slots,
        versions,
    })
}

fn is_linux_larp(record: &Installation) -> bool {
    record.platform == TargetOs::Linux
        && record.project == ProjectKind::LarpCity
        && !record.id.starts_with("pengvin-")
        && !record.id.starts_with("cli-")
}
fn larp_storage(record: &Installation, source: &Path) -> Result<Option<PathBuf>> {
    if !is_linux_larp(record) {
        return Ok(None);
    }
    let (root, _) = locate(record, source)?;
    let profile = root.parent().context(INVALID)?;
    if !name(profile)?.eq_ignore_ascii_case(SAVE_PROFILE) {
        return Ok(None);
    }
    let storage = profile.join("storage");
    match fs::symlink_metadata(&storage) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        result => {
            result?;
        }
    }
    directory(&storage)?;
    Ok(fs::read_dir(&storage)?.next().transpose()?.map(|_| storage))
}

// Copy only regular data into a private tree. Never inherit executable permissions from NTFS.
fn merge_storage(source: &Path, stage: &Path) -> Result<()> {
    let mut total = 0u64;
    for (n, entry) in WalkDir::new(source)
        .follow_root_links(false)
        .into_iter()
        .enumerate()
    {
        let entry = entry?;
        ensure!(n < 16384 && entry.depth() <= 32, "{INVALID}");
        let path = entry.path();
        let to = stage.join(path.strip_prefix(source)?);
        if entry.file_type().is_dir() {
            directory(path)?;
            fs::create_dir_all(&to)?;
            continue;
        }
        ensure!(entry.file_type().is_file(), "{INVALID} {}", path.display());
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        ensure!(
            !matches!(
                ext.as_str(),
                "exe" | "dll" | "cmd" | "bat" | "desktop" | "sh" | "so" | "ps1" | "lnk"
            ),
            "{INVALID} {}",
            path.display()
        );
        let len = entry.metadata()?.len();
        total = total.checked_add(len).context(INVALID)?;
        ensure!(total <= 1024 * 1024 * 1024, "{INVALID}");
        if to.try_exists()? {
            fs::remove_file(&to)?;
        }
        let mut out = File::create_new(&to)?;
        ensure!(
            std::io::copy(&mut File::open(path)?.take(len), &mut out)? == len,
            "{INVALID}"
        );
        out.sync_all()?;
        ensure!(
            crate::session_backup::digest(path)? == crate::session_backup::digest(&to)?,
            "RA-SAVE-VERIFY {}",
            path.display()
        );
    }
    Ok(())
}

fn slot_target(stage: &Path, slot: &Path, linux: bool) -> Result<PathBuf> {
    if !linux {
        return Ok(stage.join(slot));
    }
    let parent = slot.parent().context(INVALID)?;
    let mut dir = stage.to_owned();
    for part in parent.iter() {
        let key = part.to_str().context(INVALID)?;
        let mut found = None;
        if dir.is_dir() {
            for entry in fs::read_dir(&dir)? {
                let e = entry?;
                if e.file_name().eq_ignore_ascii_case(part) {
                    ensure!(found.is_none(), "{INVALID}");
                    found = Some(e.path());
                }
            }
        }
        dir = found.unwrap_or_else(|| {
            dir.join(if key.eq_ignore_ascii_case(TITLE) {
                TITLE
            } else {
                key
            })
        });
    }
    let leaf = name(slot)?;
    let id = &leaf[..8];
    let hash = id.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    for alt in [id.to_owned(), format!("{id}~{hash:016x}")] {
        let old = dir.join(alt);
        if old.is_dir() {
            fs::remove_dir_all(old)?;
        }
    }
    Ok(dir.join(leaf))
}

pub(crate) fn validate_save_import(record: &Installation, source: &Path) -> Result<Option<bool>> {
    inspect(record, source)?;
    Ok(is_linux_larp(record).then_some(larp_storage(record, source)?.is_some()))
}

pub(crate) fn import_save(record: &Installation, source: &Path) -> Result<String> {
    let plan = inspect(record, source)?;
    let profile = profile_dir(record);
    fs::create_dir_all(&profile)?;
    directory(&profile)?;
    let live = profile.join("saves");
    let temp = tempfile::tempdir_in(&profile)?;
    let stage = temp.path().join("saves");
    fs::create_dir(&stage)?;
    let storage = larp_storage(record, source)?;
    let original = crate::session_backup::inventory(&profile)?;
    let existing = live.try_exists()?;
    if existing {
        directory(&live)?;
        copy_tree_merge(&live, &stage)?;
    }
    if let Some(src) = &storage {
        let target = temp.path().join("storage");
        copy_tree_merge(&profile.join("storage"), &target)?;
        merge_storage(src, &target)?;
    }
    let mut targets = std::collections::HashMap::new();
    for slot in plan.slots {
        let path = slot_target(&stage, &slot, record.platform == TargetOs::Linux)?;
        targets.insert(slot, path.clone());
        if path.try_exists()? {
            fs::remove_dir_all(path)?;
        }
    }
    for version in plan.versions {
        let from = plan.root.join(&version);
        let to = targets
            .get(version.parent().context(INVALID)?)
            .context(INVALID)?
            .join(name(&version)?);
        fs::create_dir_all(&to)?;
        for file in ["0", "1", "manifest"] {
            let src = from.join(file);
            let len = regular(&src, LIMIT)?;
            let mut input = File::open(&src)?.take(len);
            let mut output = File::create_new(to.join(file))?;
            ensure!(std::io::copy(&mut input, &mut output)? == len, "{INVALID}");
            output.sync_all()?;
            ensure!(
                crate::session_backup::digest(&src)?
                    == crate::session_backup::digest(&to.join(file))?,
                "RA-SAVE-VERIFY {}",
                src.display()
            );
        }
        check_version(&to, &name(to.parent().context(INVALID)?)?[..8])?;
    }
    if !original.is_empty() {
        let backup = storage_layout::release_dir(
            &record.install_root,
            storage_layout::SAVE_BACKUPS,
            record.gpu,
            save_project(record),
            &record.version,
        );
        fs::create_dir_all(&backup)?;
        let saved = export_save(record, &backup)?;
        ensure!(
            crate::session_backup::inventory(Path::new(&saved))? == original,
            "RA-SAVE-007"
        );
    }
    let mut expected = crate::session_backup::inventory(temp.path())?;
    ensure!(!expected.is_empty(), "{INVALID}");
    if storage.is_none() {
        expected.extend(
            original
                .iter()
                .filter(|(p, _)| p.starts_with("storage"))
                .map(|(p, v)| (p.clone(), v.clone())),
        );
    }
    #[cfg(target_os = "linux")]
    for item in WalkDir::new(temp.path()).contents_first(true) {
        File::open(item?.path())?.sync_all()?;
    }
    ensure!(
        crate::session_backup::inventory(&profile)? == original,
        "RA-SAVE-007"
    );
    let mut moved = Vec::new();
    let result = (|| -> Result<()> {
        for part in SAVE_DIRS {
            let next = temp.path().join(part);
            if !next.try_exists()? {
                continue;
            }
            let dest = profile.join(part);
            let previous = temp.path().join(format!("previous-{part}"));
            let existed = dest.try_exists()?;
            if existed {
                fs::rename(&dest, &previous)?;
            }
            moved.push((dest.clone(), next.clone(), existed.then_some(previous)));
            fs::rename(&next, &dest)?;
        }
        #[cfg(target_os = "linux")]
        File::open(&profile)?.sync_all()?;
        ensure!(
            crate::session_backup::inventory(&profile)? == expected,
            "RA-SAVE-VERIFY {}",
            profile.display()
        );
        Ok(())
    })();
    if let Err(e) = result {
        let mut failed = false;
        for (dest, next, prev) in moved.into_iter().rev() {
            if !next.exists() && fs::rename(&dest, &next).is_err() {
                failed = true;
                continue;
            }
            if prev.is_some_and(|p| fs::rename(p, &dest).is_err()) {
                failed = true;
            }
        }
        if failed {
            bail!("RA-SAVE-005 {}: {e}", temp.keep().display());
        }
        return Err(e);
    }
    Ok(profile.display().to_string())
}
