//! Canonical GPU/project/release paths for managed storage.
use super::*;

pub(super) fn group(gpu: GpuVendor) -> &'static str {
    project_registry::gpu_group(gpu).unwrap_or("Unknown")
}
pub(super) fn release_dir(root: &Path, category: &str, gpu: GpuVendor, project: &str, version: &str) -> PathBuf {
    let category=match category {"data"=>"Data","cache"=>"Cache","logs"=>"Logs",other=>other};
    root.join(category).join(group(gpu)).join(project).join(ops::safe_filename(version.trim()))
}
// Managed ports use their own installation root, including secondary drives.
pub(super) fn engine_root<'a>(fallback: &'a Path, record: &'a ExternalEngineInstallation) -> &'a Path {
    if !record.linked {
        if let Some(owner)=port_owner(&record.path){return owner;}
        if let Some(ports) = record.path.ancestors().nth(3) {
            if ports.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ports")) {
                if let Some(root) = ports.parent() { return root; }
            }
        }
    }
    fallback
}
pub(super) fn engine_dir(root: &Path, category: &str, record: &ExternalEngineInstallation, fallback: GpuVendor) -> PathBuf {
    release_dir(engine_root(root, record), category, external_engine_record_gpu(record).unwrap_or(fallback), record.project.engine_slug().unwrap_or("external-port"), &record.version)
}
// Copy legacy data only when the destination does not exist; never delete the original.
pub(super) fn seed(source: &Path, target: &Path) -> Result<()> {
    if !target.exists() && source.is_dir() { ops::copy_tree_merge(source, target)?; }
    Ok(())
}

pub(super) fn engine_data(root: &Path, record: &ExternalEngineInstallation, fallback: GpuVendor) -> PathBuf {
    let target = engine_dir(root, "data", record, fallback);
    if record.project==HomeProjectCard::StivenLvdk && !record.linked {
        let dest=target.join(SAVE_PROFILE).join("settings.ini");
        let source=record.path.join("data").join(SAVE_PROFILE).join("settings.ini");
        if !dest.exists() && source.is_file() {
            if let Err(e)=fs::create_dir_all(target.join(SAVE_PROFILE)).and_then(|_| fs::copy(source,dest)){eprintln!("StivenLVDK · settings.ini · {e}");}
        }
    }
    // Existing legacy data is read in place if copying fails, so the editor and launcher agree.
    let legacy = engine_root(root, record).join("Data").join(record.project.engine_slug().unwrap_or("external-port"));
    if let Err(error) = seed(&legacy, &target) { eprintln!("RunnerAuto: {error:#}"); return legacy; }
    target
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_gpu_and_release() {
        let root = Path::new("root");
        let amd = release_dir(root, "data", GpuVendor::Amd, "VODKA", "v0.7.6");
        assert_eq!(amd, root.join("Data").join("AMD").join("VODKA").join("v0.7.6"));
        assert_ne!(amd, release_dir(root, "data", GpuVendor::Nvidia, "VODKA", "v0.7.6"));
        assert_ne!(amd, release_dir(root, "data", GpuVendor::Amd, "VODKA", "v0.7.5"));
    }
}

pub(super) const SAVE_BACKUPS: &str = "Backup/Save";
pub(super) const PRESET_BACKUPS: &str = "Backup/Preset";

// Move whole release folders. A conflicting release stays intact under a new name.
// Never merge two snapshots or follow an existing junction.
fn relocate(old: &Path, dest: &Path, depth: usize) -> Result<()> {
    if !is_plain_layout_directory(old) { return Ok(()); }
    if !dest.try_exists()? && fs::symlink_metadata(dest).is_err() {
        fs::rename(old, dest)?;
        return Ok(());
    }
    if !is_plain_layout_directory(dest) { bail!("Backup: {}", dest.display()); }
    for entry in fs::read_dir(old)? {
        let entry = entry?;
        let source = entry.path();
        let dir = is_plain_layout_directory(&source);
        if !dir && !entry.file_type()?.is_file() { continue; }
        let mut target = dest.join(entry.file_name());
        if target.try_exists()? {
            if depth > 0 && dir && is_plain_layout_directory(&target) {
                relocate(&source, &target, depth - 1)?;
                continue;
            }
            target = unique_migration_destination(dest, &entry.file_name());
        }
        if fs::symlink_metadata(&target).is_ok() { bail!("Backup: {}", target.display()); }
        fs::rename(source, target)?;
    }
    // Only remove a directory if it is empty.
    if fs::read_dir(old)?.next().is_none() { fs::remove_dir(old)?; }
    Ok(())
}

pub(super) fn prepare_backups(root: &Path) -> Result<()> {
    let base = root.join("Backup");
    fs::create_dir_all(&base)?;
    if !is_plain_layout_directory(&base) { bail!("Backup: {}", base.display()); }
    for (old, new) in [("Backup-Save", SAVE_BACKUPS), ("Backup-Preset", PRESET_BACKUPS)] {
        let dest = root.join(new);
        relocate(&root.join(old), &dest, 2)?;
        fs::create_dir_all(&dest)?;
        if !is_plain_layout_directory(&dest) { bail!("Backup: {}", dest.display()); }
    }
    // Older uninstall backups have no reliable GPU metadata. Leave unrelated files alone.
    let older = root.join("Backups");
    if is_plain_layout_directory(&older) {
        for entry in fs::read_dir(&older)? {
            let entry = entry?;
            let path = entry.path();
            if !is_plain_layout_directory(&path) { continue; }
            if entry.file_name() == "Presets" {
                relocate(&path, &root.join(PRESET_BACKUPS).join("Legacy"), 0)?;
            } else if is_plain_layout_directory(&path.join(SAVE_PROFILE)) {
                let parent = root.join(SAVE_BACKUPS).join("Legacy");
                fs::create_dir_all(&parent)?;
                if !is_plain_layout_directory(&parent) { bail!("Backup: {}", parent.display()); }
                let mut to = parent.join(entry.file_name());
                if to.try_exists()? { to = unique_migration_destination(&parent, &entry.file_name()); }
                if fs::symlink_metadata(&to).is_err() { fs::rename(path, to)?; }
            }
        }
        if fs::read_dir(&older)?.next().is_none() { fs::remove_dir(&older)?; }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn backup_migration_keeps_both_versions_and_is_repeatable() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for (prefix, data) in [("Backup-Preset", "old"), (PRESET_BACKUPS, "new")] {
        let dir = root.join(prefix).join("AMD/LarpCity/v1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.ini"), data).unwrap();
    }
    fs::create_dir_all(root.join("Backup-Save/Intel/JAXE/v1")).unwrap();
    fs::write(root.join("Backup-Save/Intel/JAXE/v1/slot"), "save").unwrap();
    fs::create_dir_all(root.join("Backups/old").join(SAVE_PROFILE)).unwrap();
    fs::write(root.join("Backups/keep.txt"), "user").unwrap();
    prepare_backups(root).unwrap();
    prepare_backups(root).unwrap();
    assert!(root.join("Backup/Save/Legacy/old").join(SAVE_PROFILE).is_dir());
    assert!(root.join("Backups/keep.txt").is_file());
    let project = root.join(PRESET_BACKUPS).join("AMD/LarpCity");
    assert_eq!(fs::read_to_string(project.join("v1/settings.ini")).unwrap(), "new");
    assert_eq!(fs::read_to_string(project.join("v1-legacy-1/settings.ini")).unwrap(), "old");
    assert_eq!(fs::read_to_string(root.join("Backup/Save/Intel/JAXE/v1/slot")).unwrap(), "save");
    assert!(!root.join("Backup-Save").exists() && !root.join("Backup-Preset").exists());
}

#[path = "root_names.rs"]
mod root_names;
pub(super) use root_names::{capitalize,migrate_roots,remap};

pub(crate) fn port_owner(path:&Path)->Option<&Path>{
    let parent=path.ancestors().nth(3)?;
    let ports=if parent.file_name()?=="Linux"{parent.parent()?}else{parent};
    if ports.file_name()?=="Ports"{ports.parent()}else{None}
}

#[cfg(target_os="linux")]
pub(crate) fn linux_group(root:&Path,group:&str)->Result<PathBuf>{
    let mut path=root.to_path_buf();
    for part in ["Ports","Linux",group]{
        path.push(part);
        if !path.try_exists()? {fs::create_dir(&path)?;}
        anyhow::ensure!(is_plain_layout_directory(&path),"RA-FOLDER-CONFLICT {}",path.display());
    }
    Ok(path)
}

#[cfg(target_os="linux")]
pub(crate) fn migrate_linux(root:&Path, records:&mut [Installation])->Result<()>{
    if !is_plain_layout_directory(&root.join("Ports")){return Ok(())}
    for r in ops::discover_installations(root).into_iter().filter(|r|r.platform==TargetOs::Linux){
        let group=group(r.gpu);
        let old=root.join("Ports").join(group);
        let name=format!("{}-Linux-{group}",r.project.slug());
        let src=old.join(&name);
        let dest=root.join("Ports/Linux").join(group).join(r.project.slug());
        if r.path!=src && r.path!=dest { continue }
        if !is_plain_layout_directory(&r.path) || !fs::symlink_metadata(r.path.join("runnerauto.json"))?.is_file(){continue;}
        if r.path==src {
            if !is_plain_layout_directory(&old){continue}
            let parent=linux_group(root,group)?;
            anyhow::ensure!(fs::symlink_metadata(&dest).is_err(),"RA-FOLDER-CONFLICT {}",dest.display());
            let backup=old.join(".runnerauto-rollback");
            let snapshots=backup.join(&name);
            if is_plain_layout_directory(&backup) && is_plain_layout_directory(&snapshots){
                let new=parent.join(".runnerauto-rollback");
                if !new.try_exists()?{fs::create_dir(&new)?;}
                let to=new.join(r.project.slug());
                anyhow::ensure!(is_plain_layout_directory(&new)&&fs::symlink_metadata(&to).is_err(),"RA-ROLLBACK-PATH");
                fs::rename(&snapshots,&to)?;
                if let Err(e)=fs::rename(&src,&dest){let _=fs::rename(&to,&snapshots);return Err(e.into())}
            }else{fs::rename(&src,&dest)?;}
        }
        for record in records.iter_mut().filter(|x|x.path==src && x.platform==TargetOs::Linux && x.project==r.project && x.gpu==r.gpu){
            record.path=dest.clone();
            ops::write_marker(record);
        }
    }
    Ok(())
}

#[cfg(all(test,target_os="linux"))]
#[test]
fn migrates_bazzite_layout_once(){
 let tmp=tempfile::tempdir().unwrap();
 let root=tmp.path();
 let old=root.join("Ports/AMD/LarpCity-Linux-AMD");
 let new=root.join("Ports/Linux/AMD/LarpCity");
 fs::create_dir_all(old.join("data")).unwrap();
 fs::write(old.join("data/save"),"save").unwrap();
 fs::write(old.join("runnerauto.json"),r#"{"platform":"Linux / Proton","gpu":"AMD Radeon","project":"LarpCity","id":"keep","version":"1.3.1"}"#).unwrap();
 let mut records=ops::discover_installations(root);
 assert_eq!(records.len(),1);
 migrate_linux(root,&mut records).unwrap();
 migrate_linux(root,&mut records).unwrap();
 assert_eq!(records[0].path,new);
 assert_eq!(fs::read(new.join("data/save")).unwrap(),b"save");
 assert_eq!(ops::discover_installations(root)[0].id,"keep");
 fs::create_dir_all(&old).unwrap();
 fs::copy(new.join("runnerauto.json"),old.join("runnerauto.json")).unwrap();
 assert!(migrate_linux(root,&mut records).is_err());
 assert!(old.exists() && new.exists());
}
