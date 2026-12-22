//! Dependency-only repair never runs the installer or updates the selected project.
use super::*;

impl RunnerAutoApp {
    pub(super) fn dependency_repair_button(
        &mut self,
        ui: &mut egui::Ui,
        record: &Installation,
        engine: Option<&ExternalEngineInstallation>,
        idle: bool,
    ) {
        let project =
            engine.map_or_else(|| port_manager::native_card(record.project), |r| r.project);
        let proton=cfg!(target_os="linux") && (PROTON_PORTS.contains(&project) || project == HomeProjectCard::LarpCity) && record.platform==TargetOs::Linux;
        let supported = proton || cfg!(windows)
            && record.platform == TargetOs::Windows
            && record.gpu != GpuVendor::Unknown
            && !engine.is_some_and(|r| r.linked);
        if !supported {return;}
        let enabled = supported && idle && !self.working && !self.game_workload_active();
        let hint = if self.game_workload_active() {
            self.game_lock_hint()
        } else if proton {
            if project == HomeProjectCard::LarpCity { "Proton-GE Latest · Steam Runtime" } else { "Proton-GE Latest · Steam Runtime · DLLs" }
        } else if !supported {
            i18n::installation_text(
                self.locale,
                "Requires a managed Windows installation and a recognized GPU.",
            )
        } else {
            i18n::installation_text(
                self.locale,
                "Check SDKs and restore missing or damaged DLLs without changing saves or presets.",
            )
        };
        if !style::button_dense(
            ui,
            &self.pal,
            Operation::Repair.verb(self.locale),
            BtnKind::Secondary,
            Icon::Refresh,
            enabled,
        )
        .on_hover_text(hint)
        .clicked()
            || !enabled
        {
            return;
        }
        let root = record.install_root.clone();
        let gpu = record.gpu;
        let base = record.path.clone();
        let exe = engine
            .map(|r| r.executable.clone())
            .unwrap_or_else(|| base.join("bin/larp.exe"));
        let logs = engine
            .map(|r| storage_layout::engine_dir(&root, "logs", r, gpu))
            .unwrap_or_else(|| base.join("logs"));
        self.begin_dependency_repair(project, &record.version);
        let tx = self.tx.clone();
        let ctx = ui.ctx().clone();
        thread::spawn(move || {
            let result = (|| -> Result<()> {
                anyhow::ensure!(
                    exe.is_file() && exe.canonicalize()?.starts_with(base.canonicalize()?),
                    "RA-SDK-EXE · {}",
                    display_path(&exe)
                );
                sdk_cache::plain_chain(&base, exe.parent().context("RA-SDK-PATH")?)?;
                install_step(&tx, InstallStage::CheckVersion, true);
                #[cfg(target_os="linux")]
                if proton {
                    crate::proton::setup::install_latest(&tx)?;
                    if project == HomeProjectCard::LarpCity {
                        crate::proton::setup::check_selection(project)?;
                        return Ok(());
                    }
                    crate::proton::prepare(project,&tx)?;
                }
                integrations::runtimes::prepare(project, &exe, gpu, &logs, &root, Some(&tx))
            })()
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(WorkerEvent::RepairFinished(result));
            ctx.request_repaint();
        });
    }
    pub(super) fn begin_dependency_repair(&mut self, project: HomeProjectCard, version: &str) {
        self.operation = Operation::Repair;
        self.operation_target = format!("{} · {}", project.label(), version);
        self.restored_at = None;
        self.progress = None;
        self.retry_action = None;
        self.working = true;
        self.installing = true;
        self.install_steps = vec![(InstallStage::CheckVersion, false)];
        self.status = self
            .operation
            .stage(self.locale, &InstallStage::CheckVersion, true);
    }
    pub(super) fn finish_dependency_repair(&mut self, result: std::result::Result<(), String>) {
        self.working = false;
        self.installing = false;
        self.progress = None;
        self.disk = None;
        self.disk_dirty = true;
        match result {
            Ok(()) => {
                self.restored_at = Some(Instant::now());
                self.status = format!(
                    "{} · {}",
                    Operation::Repair.finished(self.locale),
                    self.operation_target
                );
                self.notifications
                    .push(NotificationKind::Success, &self.status);
            }
            Err(e) => {
                self.restored_at = None;
                self.status = format!(
                    "{} · {}",
                    Operation::Repair.failed(self.locale),
                    self.operation_target
                );
                self.error_dialog = Some(format!("RA-SDK-REPAIR\n{}\n{e}", self.status));
                self.last_error_snapshot = self.error_dialog.clone();
                self.notifications
                    .push(NotificationKind::Error, &self.status);
            }
        }
    }
}
