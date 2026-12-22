//! Each VODKA variant has a reusable, project-level SDK. Other adapters
//! deploy their runtime files directly into the individual installation.
use super::*;

const LOCK: &str = ".runnerauto-sdk.lock";

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Availability {
    #[default]
    Absent,
    Shared,
    Removable,
}

fn stored(root: &Path, gpu: GpuVendor, project: HomeProjectCard) -> PathBuf {
    root.join("Cache/SDK")
        .join(storage_layout::group(gpu))
        .join(project.engine_slug().expect("SDK project"))
}

pub(super) fn plain_chain(root: &Path, dir: &Path) -> Result<()> {
    let mut check = root.to_path_buf();
    for part in dir.strip_prefix(root)?.components() {
        check.push(part);
        match fs::symlink_metadata(&check) {
            Ok(_) if !is_plain_layout_directory(&check) => bail!("RA-SDK-PATH {}", check.display()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn location(root: &Path, gpu: GpuVendor, project: HomeProjectCard) -> Result<PathBuf> {
    anyhow::ensure!(matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna), "RA-SDK-PATH");
    let legacy = external_engine_install_parent(root, project, gpu)?.join("SDK");
    let cache = stored(root, gpu, project);
    plain_chain(root, &legacy)?;
    plain_chain(root, &cache)?;
    Ok(if legacy.try_exists()? { legacy } else { cache })
}

fn alone(parent: &Path, selected: Option<&std::ffi::OsStr>) -> Result<bool> {
    for child in fs::read_dir(parent)? {
        let path = child?.path();
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("SDK"))
            || selected.is_some_and(|version| {
                path_component_eq_os(path.file_name().unwrap_or_default(), version)
            })
        {
            continue;
        }
        return Ok(false);
    }
    Ok(true)
}

pub(super) fn availability(record: &Installation, linked: bool) -> Availability {
    if linked || !record.id.starts_with("cli-vodka-") {
        return Availability::Absent;
    }
    let project = if record.id.starts_with("cli-vodka-rdna-") { HomeProjectCard::VodkaRdna } else { HomeProjectCard::Vodka };
    let Ok(sdk) = location(&record.install_root, record.gpu, project) else {
        return Availability::Absent;
    };
    if !sdk.is_dir() {
        return Availability::Absent;
    }
    let Some(parent) = record.path.parent() else {
        return Availability::Absent;
    };
    if alone(parent, record.path.file_name()).unwrap_or(false) {
        Availability::Removable
    } else {
        Availability::Shared
    }
}

fn check_idle(dir: &Path) -> Result<()> {
    let lock = dir.join(LOCK);
    if lock.try_exists()? {
        anyhow::ensure!(fs::symlink_metadata(&lock)?.is_file(), "RA-SDK-PATH");
        let file = OpenOptions::new().read(true).write(true).open(lock)?;
        fs2::FileExt::try_lock_exclusive(&file).context("RA-SDK-BUSY")?;
    }
    Ok(())
}

fn keep(root: &Path, gpu: GpuVendor, legacy: &Path, project: HomeProjectCard) -> Result<()> {
    let cache = stored(root, gpu, project);
    plain_chain(root, &cache)?;
    anyhow::ensure!(!cache.try_exists()?, "RA-SDK-CONFLICT {}", cache.display());
    check_idle(legacy)?;
    fs::create_dir_all(cache.parent().context("RA-SDK-PATH")?)?;
    fs::rename(legacy, cache)?;
    Ok(())
}

// Called after validating the version's ownership and before deleting it.
// Unexpected siblings, other releases and links always prevent SDK removal.
pub(super) fn prepare_removal(target: &Path, gpu: GpuVendor, remove: bool) -> Result<()> {
    let parent = target.parent().context("RA-SDK-PATH")?;
    let root = storage_layout::port_owner(target).context("RA-SDK-PATH")?;
    if !alone(parent, target.file_name())? {
        return Ok(());
    }
    let project = if parent.file_name().is_some_and(|n| n.eq_ignore_ascii_case("VODKA-RDNA")) { HomeProjectCard::VodkaRdna } else { HomeProjectCard::Vodka };
    let sdk = location(root, gpu, project)?;
    if !sdk.try_exists()? {
        return Ok(());
    }
    if remove {
        check_idle(&sdk)?;
        fs::remove_dir_all(&sdk)?;
    } else if sdk == parent.join("SDK") {
        keep(root, gpu, &sdk, project)?;
    }
    Ok(())
}

// Recover only SDK-only leftovers marked by RunnerAuto, never unowned files.
pub(super) fn recover_orphan(root: &Path) {
    for gpu in [GpuVendor::Amd, GpuVendor::Nvidia, GpuVendor::Intel] {
        let Ok(parent) = external_engine_install_parent(root, HomeProjectCard::Vodka, gpu) else {
            continue;
        };
        let sdk = parent.join("SDK");
        if plain_chain(root, &sdk).is_ok()
            && sdk.join(LOCK).is_file()
            && alone(&parent, None).unwrap_or(false)
            && keep(root, gpu, &sdk, HomeProjectCard::Vodka).is_ok()
        {
            let _ = fs::remove_dir(parent);
        }
    }
}

pub(super) fn last_version(path: &Path) -> Result<bool> {
    alone(path.parent().context("RA-SDK-PATH")?, path.file_name())
}
