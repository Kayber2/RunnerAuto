//! "Project presets" reset: every installed project goes back to its install-time
//! presets. Nothing is downloaded or reinstalled and saves are never selected.
use super::*;

impl RunnerAutoApp {
    pub(super) fn reset_project_presets(&mut self, ctx: &egui::Context) {
        let (mut restored, mut skipped, mut errors) = (0usize, 0usize, Vec::new());
        let mut done = HashSet::new();
        let mut targets = Vec::new();
        for index in 0..self.config.installations.len() {
            let record = self.config.installations[index].clone();
            let target = performance_profiles::Target::native(&record, self.caps_for(record.gpu));
            targets.push((record.project.label().to_owned(), target, vec![record.path.join("options.ini")]));
            self.config.installations[index].applied_profile = None;
            self.config.installations[index].applied_profile_revision = 0;
            ops::write_marker(&self.config.installations[index]);
        }
        for record in self.config.external_engine_installations.clone() {
            // Linked installations belong to the user: their files stay as they are.
            if record.linked { skipped += 1; continue; }
            let caps = self.caps_for(external_engine_record_gpu(&record).unwrap_or(self.gpu.vendor));
            let name = record.project.label().to_owned();
            match performance_profiles::Target::external_mode(&self.config.install_root, &record, caps, true) {
                Ok(target) => targets.push((name, target, Vec::new())),
                Err(error) => errors.push(format!("{name}: {error:#}")),
            }
        }
        self.config.launcher_mode = XboxMode::default();
        for (name, target, extra) in targets {
            self.config.set_engine_console(target.project, EngineConsoleMode::default());
            if !done.insert(target.path.clone()) { continue; }
            match target.restore_install_defaults(&extra, self.locale) {
                Ok(seeded) => {
                    if seeded { target.mark_series_s(&mut self.config); }
                    restored += 1;
                }
                Err(error) => errors.push(format!("{name}: {error:#}")),
            }
        }
        if self.config.pengvin.executable.is_some() {
            let p = &mut self.config.pengvin;
            p.overrides.clear();
            p.payload = serde_json::Value::Null;
            p.initialized = false;
            p.preset = None;
            p.custom = None;
            #[cfg(target_os = "linux")]
            ctx.data_mut(|d| d.remove::<pengvin_panel::Panel>(egui::Id::new("pengvin-settings-draft")));
            restored += 1;
        }
        save_config(&self.config);
        performance_profiles::invalidate(ctx);
        self.quick = None;
        self.quick_fps_pending = false;
        self.settings_editor = None;
        let summary = self.tr(
            "Presets restaurados: {count}. Instalações vinculadas ignoradas: {skipped}.",
            "Presets restored: {count}. Linked installations skipped: {skipped}.",
            "Ajustes restaurados: {count}. Instalaciones vinculadas omitidas: {skipped}.",
        ).replace("{count}", &restored.to_string()).replace("{skipped}", &skipped.to_string());
        if errors.is_empty() {
            self.notifications.push(NotificationKind::Success, &summary);
        } else {
            self.error_dialog = Some(format!("RA-RESET-001\n{}", errors.join("\n")));
        }
        self.status = summary;
    }
}
