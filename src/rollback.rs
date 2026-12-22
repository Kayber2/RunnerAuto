//! Shared history dialog for native snapshots and managed, side-by-side engine versions.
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

enum History {
    Native(Installation, Vec<Entry>),
    Engine(ExternalEngineInstallation, Vec<ExternalEngineInstallation>),
}

pub(super) struct Dialog {
    history: History,
    rows: Vec<String>,

    selected: Option<usize>,
    confirm: bool,
}

pub(super) struct Restored {
    pub(super) record: Installation,
    pub(super) previous: PathBuf,
}

fn root(record: &Installation) -> Result<PathBuf> {
    let ports = record.install_root.join("Ports");
    let parent = project_registry::gpu_group(record.gpu)
        .map(|g| ports.join(g))
        .unwrap_or(ports.clone());
    let folder = format!(
        "{}-{}-{}",
        record.project.slug(),
        match record.platform {
            TargetOs::Windows => "Windows",
            TargetOs::Linux => "Linux",
        },
        match record.gpu {
            GpuVendor::Amd => "AMD",
            GpuVendor::Nvidia => "NVIDIA",
            GpuVendor::Intel => "Intel",
            GpuVendor::Unknown => "GPU",
        }
    );
    let (parent,folder)=if record.platform==TargetOs::Linux && record.path.starts_with(ports.join("Linux")){
        anyhow::ensure!(is_plain_layout_directory(&ports.join("Linux")),"RA-ROLLBACK-PATH");
        (ports.join("Linux").join(storage_layout::group(record.gpu)),record.project.slug().to_owned())
    }else{(parent,folder)};
    anyhow::ensure!(record.path == parent.join(&folder), "RA-ROLLBACK-PATH");
    for path in [&record.install_root, &ports, &parent, &record.path] {
        anyhow::ensure!(
            is_plain_layout_directory(path),
            "RA-ROLLBACK-DIRECTORY: {}",
            path.display()
        );
    }
    Ok(parent.join(".runnerauto-rollback").join(folder))
}

fn regular(path: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(path) else {
        return false;
    };
    if !m.is_file() || m.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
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
    let mut name = snapshot.as_os_str().to_os_string();
    name.push(".json");
    PathBuf::from(name)
}

fn same_identity(a: &Installation, b: &Installation) -> bool {
    a.id == b.id
        && a.project == b.project
        && a.platform == b.platform
        && a.gpu == b.gpu
        && a.path == b.path
        && a.install_root == b.install_root
}

/// Save metadata before the original tree is moved. Orphan manifests are never offered.
pub(super) fn prepare_snapshot(record: &Installation, snapshot: &Path) -> Result<()> {
    let dir = root(record)?;
    anyhow::ensure!(
        snapshot.parent() == Some(dir.as_path()) && !snapshot.exists(),
        "RA-ROLLBACK-SNAPSHOT-PATH"
    );
    anyhow::ensure!(
        is_plain_layout_directory(dir.parent().context("RA-ROLLBACK-ROOT")?)
            && is_plain_layout_directory(&dir),
        "RA-ROLLBACK-DIRECTORY"
    );
    let manifest = Manifest {
        schema: 1,
        record: record.clone(),
        files: hashes(&record.path)?,
    };
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(manifest_path(snapshot))?;
    file.write_all(&serde_json::to_vec(&manifest)?)?;
    file.sync_all()?;
    Ok(())
}

fn entries(record: &Installation) -> Vec<Entry> {
    let Ok(dir) = root(record) else {
        return vec![];
    };
    if !is_plain_layout_directory(&dir) || !dir.parent().is_some_and(is_plain_layout_directory) {
        return vec![];
    }
    let Ok(children) = fs::read_dir(&dir) else {
        return vec![];
    };
    let mut list = Vec::new();
    for child in children.flatten() {
        let path = child.path();
        if !is_plain_layout_directory(&path) {
            continue;
        }
        let sidecar = manifest_path(&path);
        if !regular(&sidecar)
            || fs::metadata(&sidecar)
                .map(|m| m.len() > 32 * 1024 * 1024)
                .unwrap_or(true)
        {
            continue;
        }
        let Ok(bytes) = fs::read(sidecar) else {
            continue;
        };
        let Ok(mut manifest) = serde_json::from_slice::<Manifest>(&bytes) else {
            continue;
        };
        manifest.record.path = storage_layout::remap(&record.install_root, &manifest.record.path);
        if record.platform==TargetOs::Linux {
            let group=storage_layout::group(record.gpu);
            if manifest.record.path==record.install_root.join("Ports").join(group).join(format!("{}-Linux-{group}",record.project.slug())){
                manifest.record.path=record.path.clone();
            }
        }
        if manifest.schema == 1
            && same_identity(&manifest.record, record)
            && !manifest.files.is_empty()
        {
            list.push(Entry { path, manifest });
        }
    }
    list.sort_by(|a, b| b.path.cmp(&a.path));
    list
}

fn verify(entry: &Entry, active: &Installation) -> Result<()> {
    let dir = root(active)?;
    anyhow::ensure!(
        entry.path.parent() == Some(dir.as_path()) && same_identity(&entry.manifest.record, active),
        "RA-ROLLBACK-IDENTITY"
    );
    anyhow::ensure!(
        is_plain_layout_directory(&dir) && dir.parent().is_some_and(is_plain_layout_directory),
        "RA-ROLLBACK-DIRECTORY"
    );
    anyhow::ensure!(
        hashes(&entry.path)? == entry.manifest.files,
        "RA-ROLLBACK-INTEGRITY"
    );
    Ok(())
}

fn preserve_current(active: &Path, stage: &Path) -> Result<()> {
    // The current user's saves, configuration and cache take precedence, including
    // deletions since the backup. The original snapshot is never edited.
    for name in [
        "data",
        "cache",
        "shader_cache",
        "options.ini",
        "controls.ini",
        "bindings.ini",
        "game-dir.txt",
        "launcher-settings.json",
    ] {
        let target = stage.join(name);
        if target.is_dir() {
            fs::remove_dir_all(&target)?;
        } else if target.exists() {
            fs::remove_file(&target)?;
        }
        let source = active.join(name);
        if is_plain_layout_directory(&source) {
            ops::copy_tree_merge(&source, &target)?;
        } else if regular(&source) {
            fs::copy(&source, &target)?;
        } else if fs::symlink_metadata(&source).is_ok() {
            bail!("RA-ROLLBACK-USER-DATA");
        }
    }
    Ok(())
}

fn restore(active: Installation, entry: Entry, tx: &Sender<WorkerEvent>) -> Result<Restored> {
    verify(&entry, &active)?;
    anyhow::ensure!(
        ops::find_game_process(&[active.path.clone()]).is_none(),
        "RA-ROLLBACK-GAME-RUNNING"
    );
    install_step(tx, InstallStage::CheckVersion, true);
    install_step(tx, InstallStage::PrepareRestore, false);
    let parent = active.path.parent().context("RA-ROLLBACK-PARENT")?;
    let stage_dir = tempfile::Builder::new()
        .prefix(".runnerauto-restore-")
        .tempdir_in(parent)?;
    let stage = stage_dir.path().join("tree");
    ops::copy_tree_merge(&entry.path, &stage)?;
    anyhow::ensure!(
        hashes(&stage)? == entry.manifest.files,
        "RA-ROLLBACK-COPY-INTEGRITY"
    );
    install_step(tx, InstallStage::PrepareRestore, true);
    install_step(tx, InstallStage::KeepData, false);
    preserve_current(&active.path, &stage)?;
    let mut record = entry.manifest.record.clone();
    record.game_dir = active.game_dir.clone();
    record.applied_profile = active.applied_profile;
    record.applied_profile_revision = active.applied_profile_revision;
    // Write the marker to the isolated tree before activation; check the resulting version.
    let mut staged_record = record.clone();
    staged_record.path = stage.clone();
    ops::write_marker(&staged_record);
    let marker: serde_json::Value =
        serde_json::from_slice(&fs::read(stage.join("runnerauto.json"))?)?;
    anyhow::ensure!(
        marker.get("version").and_then(|v| v.as_str()) == Some(record.version.as_str()),
        "RA-ROLLBACK-MARKER"
    );
    let previous = root(&active)?.join(format!(
        "restore-{}-{}",
        Local::now().format("%Y%m%d%H%M%S%3f"),
        std::process::id()
    ));
    prepare_snapshot(&active, &previous)?;
    anyhow::ensure!(
        ops::find_game_process(&[active.path.clone()]).is_none(),
        "RA-ROLLBACK-GAME-RUNNING"
    );
    install_step(tx, InstallStage::KeepData, true);
    install_step(tx, InstallStage::SwitchVersion, false);
    fs::rename(&active.path, &previous)?;
    if let Err(e) = fs::rename(&stage, &active.path) {
        if let Err(recovery) = fs::rename(&previous, &active.path) {
            bail!(
                "RA-ROLLBACK-RECOVERY: {e}; {recovery}; {}",
                previous.display()
            );
        }
        return Err(e.into());
    }
    install_step(tx, InstallStage::SwitchVersion, true);
    install_step(tx, InstallStage::SaveSelection, false);
    Ok(Restored { record, previous })
}

fn validate_engine_restore(
    current: &ExternalEngineInstallation,
    selected: &ExternalEngineInstallation,
    tx: &Sender<WorkerEvent>,
) -> Result<ExternalEngineInstallation> {
    let restored = engine_replace::history(current)?
        .into_iter()
        .find(|v| {
            v.path == selected.path
                && v.version == selected.version
                && v.executable == selected.executable
        })
        .context("RA-ROLLBACK-CHANGED")?;
    install_step(tx, InstallStage::CheckVersion, true);
    install_step(tx, InstallStage::SwitchVersion, false);
    anyhow::ensure!(
        ops::find_game_process(&[current.path.clone(), restored.path.clone()]).is_none(),
        "RA-ROLLBACK-GAME-RUNNING"
    );
    Ok(restored)
}

impl RunnerAutoApp {
    pub(super) fn history_button(&mut self, ui: &mut egui::Ui, installed: bool) {
        let ready = installed
            && !self.working
            && !self.game_workload_active()
            && self.save_jobs.iter().all(|j| j.is_finished());
        if !style::icon_button(
            ui,
            &self.pal,
            Icon::History,
            &self.tr_source("Version history"),
            ready,
        )
        .clicked()
        {
            return;
        }
        let (history, rows) = if self.selected_home_project.is_external_engine() {
            let Some(record) = self.external_engine_installation(self.selected_home_project) else {
                return;
            };
            let versions = match engine_replace::history(&record) {
                Ok(v) => v,
                Err(error) => {
                    self.error_dialog = Some(format!("RA-ROLLBACK-PATH\n{error:#}"));
                    return;
                }
            };
            let rows = versions
                .iter()
                .map(|v| format!("{} · {}", v.version, v.installed_at))
                .collect();
            (History::Engine(record, versions), rows)
        } else {
            let Some(record) = self
                .config
                .installations
                .iter()
                .find(|i| {
                    i.project == self.selected_project
                        && i.platform == self.config.platform
                        && i.gpu == self.gpu.vendor
                })
                .cloned()
            else {
                return;
            };
            let versions = entries(&record);
            let rows = versions
                .iter()
                .map(|v| {
                    format!(
                        "{} · {}",
                        v.manifest.record.version, v.manifest.record.installed_at
                    )
                })
                .collect();
            (History::Native(record, versions), rows)
        };
        self.rollback_dialog = Some(Dialog {
            history,
            rows,
            selected: None,
            confirm: false,
        });
    }

    fn activate_history_version(
        &mut self,
        current: &ExternalEngineInstallation,
        mut restored: ExternalEngineInstallation,
    ) -> Result<()> {
        anyhow::ensure!(
            restored.executable.is_file() && !self.game_workload_active(),
            "RA-ROLLBACK-CHANGED"
        );
        let mut config = self.config.clone();
        let item = config
            .external_engine_installations
            .iter_mut()
            .find(|v| {
                v.path == current.path
                    && v.project == current.project
                    && v.version == current.version
                    && !v.linked
            })
            .context("RA-ROLLBACK-PATH")?;
        restored.game_dir = item.game_dir.clone().or(restored.game_dir);
        restored.game_executable = item.game_executable.clone().or(restored.game_executable);
        *item = restored.clone();
        config.active_engine_path = Some(restored.path.clone());
        config.active_id = None;
        save_config_checked(&config)?;
        self.config = config;
        self.selected_engine_tags
            .insert(restored.project, restored.version);
        Ok(())
    }
    fn start_history_progress(&mut self, project: &str, version: &str) {
        self.operation = Operation::Restore;
        self.operation_target = format!("{project} · {version}");
        self.restored_at = None;
        self.restore_started = Some(Instant::now());
        self.pending_activation = None;
        self.rollback_in_progress = true;
        self.working = true;
        self.progress = None;
        self.install_steps = vec![(InstallStage::CheckVersion, false)];
        self.status = self.tr_source("Restoring version…");
    }
    fn history_success(&mut self) {
        self.show_release_notes = false;
        self.working = false;
        self.rollback_in_progress = false;
        self.restored_at = Some(Instant::now());
        for (_, done) in &mut self.install_steps {
            *done = true
        }
        self.disk = None;
        self.disk_dirty = true;
        self.refresh_saves();
        self.status = self.operation.finished(self.locale).to_owned();
        self.notifications.push(
            NotificationKind::Success,
            format!("{} · {}", self.status, self.operation_target),
        );
    }
    pub(super) fn finish_engine_restore(
        &mut self,
        old: ExternalEngineInstallation,
        result: std::result::Result<ExternalEngineInstallation, String>,
    ) {
        // Keep quick local switches visible without sleeping on the UI thread.
        if !self.config.reduce_motion
            && self
                .restore_started
                .is_some_and(|t| t.elapsed() < Duration::from_millis(500))
        {
            if let Ok(selected) = result {
                self.pending_activation = Some((old, selected));
                return;
            }
        }
        match result.and_then(|selected| {
            self.activate_history_version(&old, selected)
                .map_err(|e| format!("{e:#}"))
        }) {
            Ok(()) => self.history_success(),
            Err(error) => self.finish_rollback(Err(error)),
        }
    }
    pub(super) fn draw_rollback(&mut self, ctx: &egui::Context) {
        if self.rollback_in_progress {
            if let Some((old, selected)) = self.pending_activation.take() {
                self.finish_engine_restore(old, Ok(selected));
            }
            return;
        }
        let Some(mut dialog) = self.rollback_dialog.take() else {
            return;
        };
        let pal = self.pal;
        let mut close = false;
        let mut start = false;
        let width = (ctx.screen_rect().width() - 48.0).clamp(220.0, 500.0);
        let closed = style::modal(
            ctx,
            &pal,
            "rollback_modal",
            &self.tr_source("Version history"),
            width,
            |ui| {
                let (name, version) = match &dialog.history {
                    History::Native(r, _) => (r.project.label(), &r.version),
                    History::Engine(r, _) => (r.project.label(), &r.version),
                };
                ui.label(style::body(&pal, name));
                ui.label(format!(
                    "{}: {}",
                    self.tr_source("Current version"),
                    version
                ));
                ui.add_space(style::SP_SM);
                if dialog.rows.is_empty() {
                    if matches!(&dialog.history, History::Engine(..)) {
                        ui.label(self.tr(
                            "Nenhuma outra versão local compatível foi encontrada.",
                            "No other compatible local version was found.",
                            "No se encontró otra versión local compatible.",
                        ));
                    } else {
                        ui.label(
                            self.tr_source("No rollback snapshot with a manifest is available."),
                        );
                    }
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for (index, entry) in dialog.rows.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        dialog.selected == Some(index),
                                        entry.as_str(),
                                    )
                                    .clicked()
                                {
                                    dialog.selected = Some(index);
                                    dialog.confirm = false;
                                }
                            }
                        });
                    if dialog.confirm {
                        if matches!(&dialog.history, History::Engine(..)) {
                            ui.label(self.tr("Ativar esta versão local? Cada versão mantém seus próprios dados. A pasta atual será preservada.", "Activate this local version? Each version keeps its own data. The current folder will be preserved.", "¿Activar esta versión local? Cada versión conserva sus datos. Se mantendrá la carpeta actual."));
                        } else {
                            ui.label(self.tr_source("Restore the selected version? Current saves and settings are preserved."));
                        }
                    }
                    if style::button(
                        ui,
                        &pal,
                        &self.tr_source(if dialog.confirm {
                            "Confirm restoration"
                        } else {
                            "Restore version"
                        }),
                        BtnKind::Secondary,
                        Icon::Back,
                        dialog.selected.is_some() && !self.working && !self.game_workload_active(),
                    )
                    .clicked()
                    {
                        if dialog.confirm {
                            start = true;
                        } else {
                            dialog.confirm = true;
                        }
                    }
                }
                if style::button(
                    ui,
                    &pal,
                    self.tr("Cancelar", "Cancel", "Cancelar"),
                    BtnKind::Ghost,
                    Icon::Close,
                    true,
                )
                .clicked()
                {
                    close = true;
                }
            },
        );
        if start && !closed && !close {
            let Some(index) = dialog.selected else { return };
            match dialog.history {
                History::Engine(record, versions) => {
                    let Some(selected) = versions.get(index).cloned() else {
                        return;
                    };
                    self.start_history_progress(record.project.label(), &selected.version);
                    let tx = self.tx.clone();
                    let repaint = ctx.clone();
                    thread::spawn(move || {
                        let result = validate_engine_restore(&record, &selected, &tx)
                            .map_err(|err| format!("{err:#}"));
                        let _ = tx.send(WorkerEvent::EngineRestoreReady(record, result));
                        repaint.request_repaint();
                    });
                }
                History::Native(record, versions) => {
                    let Some(entry) = versions.get(index).cloned() else {
                        return;
                    };
                    self.start_history_progress(
                        record.project.label(),
                        &entry.manifest.record.version,
                    );
                    let tx = self.tx.clone();
                    let repaint = ctx.clone();
                    thread::spawn(move || {
                        let result = restore(record, entry, &tx).map_err(|e| format!("{e:#}"));
                        let _ = tx.send(WorkerEvent::RollbackFinished(result));
                        repaint.request_repaint();
                    });
                }
            }
        } else if !closed && !close {
            self.rollback_dialog = Some(dialog);
        }
    }

    pub(super) fn finish_rollback(&mut self, result: std::result::Result<Restored, String>) {
        self.working = false;
        self.rollback_in_progress = false;
        match result {
            Err(error) => {
                self.status = self.tr_source("Version restoration failed.");
                self.error_dialog = Some(format!("{}\n{error}", self.status));
            }
            Ok(restored) => {
                let mut config = self.config.clone();
                if let Some(record) = config
                    .installations
                    .iter_mut()
                    .find(|i| same_identity(i, &restored.record))
                {
                    *record = restored.record.clone();
                    if save_config_checked(&config).is_ok() {
                        self.config = config;
                        self.disk = None;
                        self.disk_dirty = true;
                        self.selected_release_tag = restored.record.version.clone();
                        self.history_success();
                        return;
                    }
                }
                // Config could not be committed. Keep both trees; never delete either.
                let failed = restored.previous.with_file_name(format!(
                    "failed-restore-{}-{}",
                    Local::now().format("%Y%m%d%H%M%S%3f"),
                    std::process::id()
                ));
                let recovery = fs::rename(&restored.record.path, &failed)
                    .and_then(|_| fs::rename(&restored.previous, &restored.record.path));
                if recovery.is_err() && !restored.record.path.exists() && failed.exists() {
                    let _ = fs::rename(&failed, &restored.record.path);
                }
                self.status = self.tr_source("Version restoration failed.");
                self.error_dialog = Some(format!(
                    "{}\nRA-ROLLBACK-CONFIG: {}\n{}\n{:?}",
                    self.status,
                    restored.previous.display(),
                    failed.display(),
                    recovery
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(base: &Path) -> Installation {
        let path = base
            .join("Ports")
            .join("AMD")
            .join(format!("{}-Windows-AMD", ProjectKind::LarpCity.slug()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("port.bin"), b"old version").unwrap();
        Installation {
            id: "test-larp".into(),
            project: ProjectKind::LarpCity,
            version: "v1".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            path,
            install_root: base.to_owned(),
            installed_at: "test".into(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        }
    }
    #[test]
    fn restore_reports_real_steps_and_keeps_current_data_and_previous_tree() {
        let temp = tempfile::tempdir().unwrap();
        let mut active = fixture(temp.path());
        let snapshot = root(&active).unwrap().join("snapshot");
        fs::create_dir_all(snapshot.parent().unwrap()).unwrap();
        prepare_snapshot(&active, &snapshot).unwrap();
        fs::rename(&active.path, &snapshot).unwrap();
        active.version = "v2".into();
        fs::create_dir_all(active.path.join("data")).unwrap();
        fs::write(active.path.join("port.bin"), b"v2").unwrap();
        fs::write(active.path.join("data/save"), b"current").unwrap();
        let entry = entries(&active).pop().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let restored = restore(active, entry, &tx).unwrap();
        assert_eq!(restored.record.version, "v1");
        assert_eq!(
            fs::read(restored.record.path.join("port.bin")).unwrap(),
            b"old version"
        );
        assert_eq!(
            fs::read(restored.record.path.join("data/save")).unwrap(),
            b"current"
        );
        assert_eq!(fs::read(restored.previous.join("port.bin")).unwrap(), b"v2");
        let completed: Vec<_> = rx
            .try_iter()
            .filter_map(|event| match event {
                WorkerEvent::InstallStep(stage, true) => Some(stage),
                _ => None,
            })
            .collect();
        assert_eq!(
            completed,
            [
                InstallStage::CheckVersion,
                InstallStage::PrepareRestore,
                InstallStage::KeepData,
                InstallStage::SwitchVersion
            ]
        );
    }
    #[test]
    fn modified_snapshot_is_rejected_and_active_tree_untouched() {
        let temp = tempfile::tempdir().unwrap();
        let active = fixture(temp.path());
        let dir = root(&active).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let snapshot = dir.join("snapshot");
        prepare_snapshot(&active, &snapshot).unwrap();
        fs::rename(&active.path, &snapshot).unwrap();
        fs::create_dir_all(&active.path).unwrap();
        fs::write(active.path.join("port.bin"), b"active version").unwrap();
        let entry = entries(&active).pop().unwrap();
        assert!(verify(&entry, &active).is_ok());
        fs::write(snapshot.join("port.bin"), b"modified").unwrap();
        assert!(verify(&entry, &active).is_err());
        assert_eq!(
            fs::read(active.path.join("port.bin")).unwrap(),
            b"active version"
        );
    }
    #[test]
    fn preserve_current_removes_stale_save_and_keeps_current_data() {
        let temp = tempfile::tempdir().unwrap();
        let active = temp.path().join("active");
        let stage = temp.path().join("stage");
        fs::create_dir_all(active.join("data")).unwrap();
        fs::create_dir_all(stage.join("data")).unwrap();
        fs::write(active.join("data/current"), b"new").unwrap();
        fs::write(stage.join("data/stale"), b"old").unwrap();
        preserve_current(&active, &stage).unwrap();
        assert!(!stage.join("data/stale").exists());
        assert_eq!(fs::read(stage.join("data/current")).unwrap(), b"new");
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;
    #[test]
    fn local_history_shows_target_then_result_without_download() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: temp.path().into(),
                ..Default::default()
            },
            false,
        );
        let render = |app: &RunnerAutoApp| {
            let mut text = Vec::new();
            for _ in 0..3 {
                for s in ctx
                    .run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1024., 768.),
                            )),
                            ..Default::default()
                        },
                        |ctx| app.draw_install_overlay(ctx),
                    )
                    .shapes
                {
                    if let egui::Shape::Text(t) = s.shape {
                        text.push(t.galley.text().to_owned())
                    }
                }
            }
            text.join(" ")
        };
        for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
            app.locale = locale;
            app.progress = Some(0.42);
            app.begin_dependency_repair(HomeProjectCard::Jaxe,"v2026.12.18.16");
            app.install_steps.push((InstallStage::Runtime("XeSS".into()),false));
            let modal=render(&app);
            assert!(modal.contains(Operation::Repair.ongoing(locale)) && modal.contains("JAXE · v2026.12.18.16") && modal.contains("XeSS"),"{modal}");
            app.finish_dependency_repair(Ok(()));
            assert!(render(&app).contains(Operation::Repair.finished(locale)));
            assert!(!app.installing && !app.working);
            app.begin_dependency_repair(HomeProjectCard::Vodka,"v0.8.1");
            app.finish_dependency_repair(Err("RA-SDK".into()));
            assert!(render(&app).is_empty() && app.error_dialog.take().is_some());
            app.start_history_progress("JAXE", "v2026.12.18.1");
            let visible = render(&app);
            assert!(
                visible.contains(Operation::Restore.ongoing(locale))
                    && visible.contains("JAXE · v2026.12.18.1"),
                "{visible}"
            );
            assert!(!visible.contains('%') && !visible.to_lowercase().contains("download"));
            app.history_success();
            assert!(render(&app).contains(Operation::Restore.finished(locale)));
            app.restored_at = Some(Instant::now() - Duration::from_secs(2));
            assert!(render(&app).is_empty());
            app.start_history_progress("JAXE", "v1");
            app.finish_rollback(Err("RA-ROLLBACK-CHANGED".into()));
            assert!(!app.working && app.error_dialog.is_some() && render(&app).is_empty());
        }
    }
}
