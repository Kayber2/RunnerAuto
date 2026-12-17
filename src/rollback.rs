//! Local version snapshots for the native Larp family. CLI ports need their own adapters.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manifest {
    schema: u32,
    record: Installation,
    files: BTreeMap<PathBuf, String>,
}

#[derive(Clone)]
pub(super) struct Entry {
    path: PathBuf,
    manifest: Manifest,
}

pub(super) struct Dialog {
    record: Installation,
    entries: Vec<Entry>,
    selected: Option<usize>,
    confirm: bool,
}

pub(super) struct Restored {
    pub(super) record: Installation,
    pub(super) previous: PathBuf,
}

fn root(record: &Installation) -> Result<PathBuf> {
    let ports = record.install_root.join("ports");
    let parent = project_registry::gpu_group(record.gpu).map(|g| ports.join(g)).unwrap_or(ports.clone());
    let folder = format!("{}-{}-{}", record.project.slug(), match record.platform { TargetOs::Windows => "Windows", TargetOs::Linux => "Linux" }, match record.gpu { GpuVendor::Amd => "AMD", GpuVendor::Nvidia => "NVIDIA", GpuVendor::Intel => "Intel", GpuVendor::Unknown => "GPU" });
    anyhow::ensure!(record.path == parent.join(&folder), "RA-ROLLBACK-PATH");
    for path in [&record.install_root, &ports, &parent, &record.path] {
        anyhow::ensure!(is_plain_layout_directory(path), "RA-ROLLBACK-DIRECTORY: {}", path.display());
    }
    Ok(parent.join(".runnerauto-rollback").join(folder))
}

fn regular(path: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(path) else { return false; };
    if !m.is_file() || m.file_type().is_symlink() { return false; }
    #[cfg(windows)] { use std::os::windows::fs::MetadataExt; if m.file_attributes() & 0x400 != 0 { return false; } }
    true
}

fn hashes(tree: &Path) -> Result<BTreeMap<PathBuf, String>> {
    anyhow::ensure!(is_plain_layout_directory(tree), "RA-ROLLBACK-TREE");
    let mut result = BTreeMap::new();
    for item in WalkDir::new(tree).follow_links(false) {
        let item = item?;
        if item.file_type().is_dir() {
            anyhow::ensure!(is_plain_layout_directory(item.path()), "RA-ROLLBACK-LINK");
        } else {
            anyhow::ensure!(regular(item.path()), "RA-ROLLBACK-LINK");
            let key = item.path().strip_prefix(tree)?.to_path_buf();
            result.insert(key, sha256_file(item.path())?);
        }
    }
    anyhow::ensure!(!result.is_empty(), "RA-ROLLBACK-EMPTY");
    Ok(result)
}

fn manifest_path(snapshot: &Path) -> PathBuf {
    let mut name = snapshot.as_os_str().to_os_string(); name.push(".json"); PathBuf::from(name)
}

fn same_identity(a: &Installation, b: &Installation) -> bool {
    a.id == b.id && a.project == b.project && a.platform == b.platform && a.gpu == b.gpu && a.path == b.path && a.install_root == b.install_root
}

/// Save metadata before the original tree is moved. Orphan manifests are never offered.
pub(super) fn prepare_snapshot(record: &Installation, snapshot: &Path) -> Result<()> {
    let dir = root(record)?;
    anyhow::ensure!(snapshot.parent() == Some(dir.as_path()) && !snapshot.exists(), "RA-ROLLBACK-SNAPSHOT-PATH");
    anyhow::ensure!(is_plain_layout_directory(dir.parent().context("RA-ROLLBACK-ROOT")?) && is_plain_layout_directory(&dir), "RA-ROLLBACK-DIRECTORY");
    let manifest = Manifest { schema: 1, record: record.clone(), files: hashes(&record.path)? };
    let mut file = OpenOptions::new().create_new(true).write(true).open(manifest_path(snapshot))?;
    file.write_all(&serde_json::to_vec(&manifest)?)?;
    file.sync_all()?;
    Ok(())
}

fn entries(record: &Installation) -> Vec<Entry> {
    let Ok(dir) = root(record) else { return vec![]; };
    if !is_plain_layout_directory(&dir) || !dir.parent().is_some_and(is_plain_layout_directory) { return vec![]; }
    let Ok(children) = fs::read_dir(&dir) else { return vec![]; };
    let mut list = Vec::new();
    for child in children.flatten() {
        let path = child.path();
        if !is_plain_layout_directory(&path) { continue; }
        let sidecar = manifest_path(&path);
        if !regular(&sidecar) || fs::metadata(&sidecar).map(|m| m.len() > 32 * 1024 * 1024).unwrap_or(true) { continue; }
        let Ok(bytes) = fs::read(sidecar) else { continue; };
        let Ok(manifest) = serde_json::from_slice::<Manifest>(&bytes) else { continue; };
        if manifest.schema == 1 && same_identity(&manifest.record, record) && !manifest.files.is_empty() {
            list.push(Entry { path, manifest });
        }
    }
    list.sort_by(|a,b| b.path.cmp(&a.path));
    list
}

fn verify(entry: &Entry, active: &Installation) -> Result<()> {
    let dir = root(active)?;
    anyhow::ensure!(entry.path.parent() == Some(dir.as_path()) && same_identity(&entry.manifest.record, active), "RA-ROLLBACK-IDENTITY");
    anyhow::ensure!(is_plain_layout_directory(&dir) && dir.parent().is_some_and(is_plain_layout_directory), "RA-ROLLBACK-DIRECTORY");
    anyhow::ensure!(hashes(&entry.path)? == entry.manifest.files, "RA-ROLLBACK-INTEGRITY");
    Ok(())
}

fn preserve_current(active: &Path, stage: &Path) -> Result<()> {
    // The current user's saves, configuration and cache take precedence, including
    // deletions since the backup. The original snapshot is never edited.
    for name in ["data", "cache", "shader_cache", "options.ini", "controls.ini", "bindings.ini", "game-dir.txt", "launcher-settings.json"] {
        let target = stage.join(name);
        if target.is_dir() { fs::remove_dir_all(&target)?; }
        else if target.exists() { fs::remove_file(&target)?; }
        let source = active.join(name);
        if is_plain_layout_directory(&source) { ops::copy_tree_merge(&source, &target)?; }
        else if regular(&source) { fs::copy(&source, &target)?; }
        else if fs::symlink_metadata(&source).is_ok() { bail!("RA-ROLLBACK-USER-DATA"); }
    }
    Ok(())
}

fn restore(active: Installation, entry: Entry) -> Result<Restored> {
    verify(&entry, &active)?;
    anyhow::ensure!(ops::find_game_process(&[active.path.clone()]).is_none(), "RA-ROLLBACK-GAME-RUNNING");
    let parent = active.path.parent().context("RA-ROLLBACK-PARENT")?;
    let stage_dir = tempfile::Builder::new().prefix(".runnerauto-restore-").tempdir_in(parent)?;
    let stage = stage_dir.path().join("tree");
    ops::copy_tree_merge(&entry.path, &stage)?;
    anyhow::ensure!(hashes(&stage)? == entry.manifest.files, "RA-ROLLBACK-COPY-INTEGRITY");
    preserve_current(&active.path, &stage)?;
    let mut record = entry.manifest.record.clone();
    record.game_dir = active.game_dir.clone();
    record.applied_profile = active.applied_profile;
    record.applied_profile_revision = active.applied_profile_revision;
    // Write the marker to the isolated tree before activation; check the resulting version.
    let mut staged_record = record.clone(); staged_record.path = stage.clone();
    ops::write_marker(&staged_record);
    let marker: serde_json::Value = serde_json::from_slice(&fs::read(stage.join("runnerauto.json"))?)?;
    anyhow::ensure!(marker.get("version").and_then(|v| v.as_str()) == Some(record.version.as_str()), "RA-ROLLBACK-MARKER");
    let previous = root(&active)?.join(format!("restore-{}-{}", Local::now().format("%Y%m%d%H%M%S%3f"), std::process::id()));
    prepare_snapshot(&active, &previous)?;
    anyhow::ensure!(ops::find_game_process(&[active.path.clone()]).is_none(), "RA-ROLLBACK-GAME-RUNNING");
    fs::rename(&active.path, &previous)?;
    if let Err(e) = fs::rename(&stage, &active.path) {
        if let Err(recovery) = fs::rename(&previous, &active.path) { bail!("RA-ROLLBACK-RECOVERY: {e}; {recovery}; {}", previous.display()); }
        return Err(e.into());
    }
    Ok(Restored { record, previous })
}

impl RunnerAutoApp {
    pub(super) fn open_rollback(&mut self) {
        if self.working || self.game_workload_active() { return; }
        let Some(record) = self.config.installations.iter().find(|i| i.project == self.selected_project && i.platform == self.config.platform && i.gpu == self.gpu.vendor).cloned() else { return; };
        let entries = entries(&record);
        self.rollback_dialog = Some(Dialog { record, entries, selected: None, confirm: false });
    }

    pub(super) fn draw_rollback(&mut self, ctx: &egui::Context) {
        if self.rollback_in_progress {
            let width = (ctx.screen_rect().width() - 48.0).clamp(220.0, 440.0);
            style::modal(ctx, &self.pal, "rollback_progress", &self.tr_source("Version history"), width, |ui| {
                ui.horizontal(|ui| { ui.spinner(); ui.label(self.tr_source("Restoring version…")); });
            });
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        let Some(mut dialog) = self.rollback_dialog.take() else { return; };
        let pal = self.pal;
        let mut close = false;
        let mut start = false;
        let width = (ctx.screen_rect().width() - 48.0).clamp(220.0, 500.0);
        let closed = style::modal(ctx, &pal, "rollback_modal", &self.tr_source("Version history"), width, |ui| {
            ui.label(style::body(&pal, dialog.record.project.label()));
            ui.label(format!("{}: {}", self.tr_source("Current version"), dialog.record.version));
            ui.add_space(style::SP_SM);
            if dialog.entries.is_empty() {
                ui.label(self.tr_source("No rollback snapshot with a manifest is available."));
            } else {
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (index, entry) in dialog.entries.iter().enumerate() {
                        if ui.selectable_label(dialog.selected == Some(index), format!("{} · {}", entry.manifest.record.version, entry.manifest.record.installed_at)).clicked() {
                            dialog.selected = Some(index); dialog.confirm = false;
                        }
                    }
                });
                if dialog.confirm {
                    ui.label(self.tr_source("Restore the selected version? Current saves and settings are preserved."));
                }
                if style::button(ui, &pal, &self.tr_source(if dialog.confirm { "Confirm restoration" } else { "Restore version" }), BtnKind::Secondary, Icon::Back, dialog.selected.is_some() && !self.working && !self.game_workload_active()).clicked() {
                    if dialog.confirm { start = true; } else { dialog.confirm = true; }
                }
            }
            if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Ghost, Icon::Close, true).clicked() { close = true; }
        });
        if start {
            if let Some(entry) = dialog.selected.and_then(|i| dialog.entries.get(i)).cloned() {
                self.working = true;
                self.rollback_in_progress = true;
                self.status = self.tr_source("Restoring version…");
                let tx = self.tx.clone(); let repaint = ctx.clone();
                thread::spawn(move || {
                    let result = restore(dialog.record, entry).map_err(|e| format!("{e:#}"));
                    let _ = tx.send(WorkerEvent::RollbackFinished(result)); repaint.request_repaint();
                });
            }
        } else if !closed && !close { self.rollback_dialog = Some(dialog); }
    }

    pub(super) fn finish_rollback(&mut self, result: std::result::Result<Restored, String>) {
        self.working = false;
        self.rollback_in_progress = false;
        match result {
            Err(error) => { self.status = self.tr_source("Version restoration failed."); self.error_dialog = Some(format!("{}\n{error}", self.status)); }
            Ok(restored) => {
                let mut config = self.config.clone();
                if let Some(record) = config.installations.iter_mut().find(|i| same_identity(i, &restored.record)) {
                    *record = restored.record.clone();
                    if save_config_checked(&config).is_ok() {
                        self.config = config; self.disk = None; self.disk_dirty = true;
                        self.status = self.tr_source("Version restored."); return;
                    }
                }
                // Config could not be committed. Keep both trees; never delete either.
                let failed = restored.previous.with_file_name(format!("failed-restore-{}-{}", Local::now().format("%Y%m%d%H%M%S%3f"), std::process::id()));
                let recovery = fs::rename(&restored.record.path, &failed).and_then(|_| fs::rename(&restored.previous, &restored.record.path));
                if recovery.is_err() && !restored.record.path.exists() && failed.exists() { let _ = fs::rename(&failed, &restored.record.path); }
                self.status = self.tr_source("Version restoration failed.");
                self.error_dialog = Some(format!("{}\nRA-ROLLBACK-CONFIG: {}\n{}\n{:?}", self.status, restored.previous.display(), failed.display(), recovery));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(base: &Path) -> Installation {
        let path = base.join("ports").join("AMD").join(format!("{}-Windows-AMD", ProjectKind::LarpCity.slug()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("port.bin"), b"old version").unwrap();
        Installation { id: "test-larp".into(), project: ProjectKind::LarpCity, version: "v1".into(), platform: TargetOs::Windows, gpu: GpuVendor::Amd, path, install_root: base.to_owned(), installed_at: "test".into(), game_dir: None, applied_profile: None, applied_profile_revision: 0 }
    }
    #[test]
    fn modified_snapshot_is_rejected_and_active_tree_untouched() {
        let temp = tempfile::tempdir().unwrap(); let active = fixture(temp.path());
        let dir = root(&active).unwrap(); fs::create_dir_all(&dir).unwrap();
        let snapshot = dir.join("snapshot"); prepare_snapshot(&active, &snapshot).unwrap();
        fs::rename(&active.path, &snapshot).unwrap(); fs::create_dir_all(&active.path).unwrap();
        fs::write(active.path.join("port.bin"), b"active version").unwrap();
        let entry = entries(&active).pop().unwrap(); assert!(verify(&entry, &active).is_ok());
        fs::write(snapshot.join("port.bin"), b"modified").unwrap();
        assert!(verify(&entry, &active).is_err());
        assert_eq!(fs::read(active.path.join("port.bin")).unwrap(), b"active version");
    }
    #[test]
    fn preserve_current_removes_stale_save_and_keeps_current_data() {
        let temp = tempfile::tempdir().unwrap(); let active = temp.path().join("active"); let stage = temp.path().join("stage");
        fs::create_dir_all(active.join("data")).unwrap(); fs::create_dir_all(stage.join("data")).unwrap();
        fs::write(active.join("data/current"), b"new").unwrap(); fs::write(stage.join("data/stale"), b"old").unwrap();
        preserve_current(&active, &stage).unwrap();
        assert!(!stage.join("data/stale").exists()); assert_eq!(fs::read(stage.join("data/current")).unwrap(), b"new");
    }
}
