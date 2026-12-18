//! Blocking session worker. The bounded channel coalesces bursts without blocking the OS callback.
use super::*;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};

const QUIET: Duration = Duration::from_secs(5);
const MINUTES: [u64; 13] = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 120];

pub(super) fn default_minutes() -> u64 {
    20
}

pub(super) fn read_minutes<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<u64, D::Error> {
    Ok(serde_json::Value::deserialize(d)?
        .as_u64()
        .filter(|n| MINUTES.contains(n))
        .unwrap_or_else(default_minutes))
}

impl UserConfig {
    pub(super) fn backup_interval(&self) -> Option<Duration> {
        self.auto_backup_enabled
            .then(|| Duration::from_secs(self.auto_backup_minutes * 60))
    }
}

impl RunnerAutoApp {
    pub(super) fn draw_backup_preferences(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let previous = (
            self.config.auto_backup_enabled,
            self.config.auto_backup_minutes,
        );
        let (mut enabled, mut minutes) = previous;
        ui.label(style::caps_accent(
            &pal,
            self.tr(
                "Backup automático de saves",
                "Automatic save backups",
                "Copias automáticas de partidas",
            ),
        ));
        ui.add_space(style::SP_XS);
        style::row_card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width()-72.0).max(80.0));
                    ui.label(RichText::new(self.tr("ATIVAR BACKUP AUTOMÁTICO", "ENABLE AUTOMATIC BACKUPS", "ACTIVAR COPIAS AUTOMÁTICAS")).font(style::mono(style::FS_11)).color(pal.text_primary));
                    ui.add(egui::Label::new(RichText::new(self.tr(
                        "Verifica o save ao abrir e fechar o jogo. Durante a partida, copia apenas as alterações e respeita o intervalo entre backups. Vale para todos os projetos.",
                        "Checks saves at launch and exit. During play, only changed saves are backed up, with the selected interval between copies. Applies to all projects.",
                        "Comprueba las partidas al iniciar y cerrar el juego. Durante la sesión solo copia los cambios y respeta el intervalo entre copias. Se aplica a todos los proyectos."
                    )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    style::toggle(ui,&pal,&mut enabled);
                });
            });
            ui.add_space(style::SP_SM);
            ui.add_enabled_ui(enabled, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(style::caps(&pal,self.tr("Intervalo mínimo", "Minimum interval", "Intervalo mínimo")));
                    let options = MINUTES.map(|n| style::SelectOption::new(n,format!("{n} min")));
                    let selected = format!("{minutes} min");
                    style::select_menu(ui,&pal,"auto_backup_minutes",&mut minutes,&selected,&options,130.0);
                });
            });
        });
        if previous == (enabled, minutes) {
            return;
        }
        self.config.auto_backup_enabled = enabled;
        self.config.auto_backup_minutes = minutes;
        if let Err(err) = save_config_checked(&self.config) {
            (
                self.config.auto_backup_enabled,
                self.config.auto_backup_minutes,
            ) = previous;
            self.status = format!(
                "{} ({err:#})",
                self.tr(
                    "Não foi possível salvar as preferências de backup.",
                    "Could not save backup preferences.",
                    "No se pudieron guardar las preferencias de copia."
                )
            );
            self.notifications
                .push(NotificationKind::Warning, self.status.clone());
        } else if !self.game_launch_pending {
            self.start_save_monitor();
        }
    }
}

pub(super) struct Monitor {
    stop: Arc<AtomicBool>,
    seconds: Arc<AtomicU64>,
    wake: mpsc::SyncSender<()>,
    job: thread::JoinHandle<()>,
}

fn subscribe(
    profile: &Path,
    wake: mpsc::SyncSender<()>,
    failed: Arc<AtomicBool>,
) -> notify::Result<RecommendedWatcher> {
    // Watch the parent so a first save or a replaced profile is also detected.
    let parent = profile.parent().unwrap_or(profile);
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        match result {
            Err(_) => failed.store(true, Ordering::Release),
            Ok(event) => {
                if event.kind.is_access() {
                    return;
                }
                if !event.need_rescan()
                    && !event.paths.is_empty()
                    && !event.paths.iter().any(|path| {
                        let mut parts = path.components();
                        if !parts.any(|c| c.as_os_str().eq_ignore_ascii_case(SAVE_PROFILE)) {
                            return false;
                        }
                        parts.next().is_none_or(|c| {
                            c.as_os_str().eq_ignore_ascii_case("saves")
                                || c.as_os_str().eq_ignore_ascii_case("storage")
                        })
                    })
                {
                    return;
                }
            }
        }
        let _ = wake.try_send(());
    })?;
    watcher.watch(parent, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn due(changed: Instant, last: Option<Instant>, interval: Duration) -> Instant {
    let quiet = changed + QUIET;
    last.map_or(quiet, |time| quiet.max(time + interval))
}

impl Monitor {
    pub(super) fn start(
        record: Installation,
        tx: Sender<WorkerEvent>,
        mut interval: Duration,
    ) -> Self {
        let seconds = Arc::new(AtomicU64::new(interval.as_secs()));
        let setting = seconds.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, rx) = mpsc::sync_channel(1);
        let signal = wake.clone();
        let stopping = stop.clone();
        let job = thread::spawn(move || {
            let failed = Arc::new(AtomicBool::new(false));
            let mut profile = ops::profile_dir_readonly(&record);
            let mut watcher = subscribe(&profile, signal.clone(), failed.clone()).ok();
            let mut safety = Instant::now() + interval;
            // Reconcile the gap between the pre-launch snapshot and watcher registration.
            let mut pending = Some(Instant::now() + QUIET);
            let mut last = None;
            while !stopping.load(Ordering::Acquire) {
                let deadline = pending.unwrap_or(safety).min(safety);
                let changed = rx
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .is_ok();
                if stopping.load(Ordering::Acquire) {
                    break;
                }
                let now = Instant::now();
                let configured = Duration::from_secs(setting.load(Ordering::Acquire));
                if configured.is_zero() {
                    break;
                }
                if configured != interval {
                    interval = configured;
                    safety = now + interval;
                }
                if changed {
                    pending = Some(due(now, last, interval));
                }
                if failed.swap(false, Ordering::AcqRel) {
                    watcher.take();
                    pending = Some(due(now, last, interval));
                }
                if now >= safety {
                    profile = ops::profile_dir_readonly(&record);
                    watcher.take();
                    watcher = subscribe(&profile, signal.clone(), failed.clone()).ok();
                    safety = now + interval;
                    pending.get_or_insert(due(now, last, interval));
                }
                if pending.is_some_and(|at| now >= at) {
                    pending = None;
                    if session_backup::run(&record, "during", &tx) {
                        last = Some(Instant::now());
                    }
                }
            }
            drop(watcher);
            if setting.load(Ordering::Acquire) != 0 {
                session_backup::run(&record, "after", &tx);
            }
        });
        Self {
            stop,
            seconds,
            wake,
            job,
        }
    }

    pub(super) fn set_interval(&self, interval: Duration) {
        self.seconds.store(interval.as_secs(), Ordering::Release);
        let _ = self.wake.try_send(());
    }

    pub(super) fn cancel(self) -> thread::JoinHandle<()> {
        self.seconds.store(0, Ordering::Release);
        self.finish()
    }

    pub(super) fn finish(self) -> thread::JoinHandle<()> {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        self.job
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debounce_and_cooldown_keep_last_change() {
        let t = Instant::now();
        for minutes in MINUTES {
            let interval = Duration::from_secs(minutes * 60);
            assert_eq!(due(t, None, interval), t + QUIET);
            assert_eq!(due(t + QUIET, Some(t), interval), t + interval);
            assert_eq!(due(t + interval, Some(t), interval), t + interval + QUIET);
        }
    }

    #[test]
    fn defaults_migration_and_all_saved_choices() {
        let default = UserConfig::default();
        assert_eq!(default.backup_interval(), Some(Duration::from_secs(1200)));
        let mut json = serde_json::to_value(default).unwrap();
        json.as_object_mut().unwrap().remove("auto_backup_minutes");
        json.as_object_mut().unwrap().remove("auto_backup_enabled");
        let mut cfg: UserConfig = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(cfg.backup_interval(), Some(Duration::from_secs(1200)));
        for minutes in MINUTES {
            cfg.auto_backup_minutes = minutes;
            cfg.auto_backup_enabled = false;
            let mut restored: UserConfig =
                serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
            assert_eq!(restored.backup_interval(), None);
            restored.auto_backup_enabled = true;
            assert_eq!(
                restored.backup_interval(),
                Some(Duration::from_secs(minutes * 60))
            );
        }
        for invalid in [0, 1, 65, 121] {
            json["auto_backup_minutes"] = invalid.into();
            let restored: UserConfig = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(restored.auto_backup_minutes, 20);
        }
    }
    #[test]
    fn sees_first_save_without_import() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join(SAVE_PROFILE);
        let (tx, rx) = mpsc::sync_channel(1);
        let _watch = subscribe(&profile, tx, Arc::new(AtomicBool::new(false))).unwrap();
        fs::create_dir_all(profile.join("saves")).unwrap();
        fs::write(profile.join("saves/slot"), b"one").unwrap();
        rx.recv_timeout(Duration::from_secs(4)).unwrap();
    }

    #[test]
    fn exit_flushes_pending_change_without_waiting_for_cooldown() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        let path = root.join("LarpAMD-Windows-AMD");
        fs::create_dir_all(&path).unwrap();
        let record = Installation {
            id: ops::make_installation_id(ProjectKind::LarpAmd, &path),
            project: ProjectKind::LarpAmd,
            version: "amd-4.6.1".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            path,
            install_root: root.to_path_buf(),
            installed_at: "2026-12-08 13:00:00".into(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        };
        let profile = ops::profile_dir_readonly(&record);
        fs::create_dir_all(profile.join("storage")).unwrap();
        let (tx, _rx) = mpsc::channel();
        let interval = Duration::from_secs(1200);
        let disabled = Monitor::start(record.clone(), tx.clone(), interval);
        fs::write(profile.join("storage/slot"), b"skip").unwrap();
        disabled.cancel().join().unwrap();
        assert!(!root.join(storage_layout::SAVE_BACKUPS).exists());
        let worker = Monitor::start(record.clone(), tx, interval);
        worker.set_interval(Duration::from_secs(300));
        fs::write(profile.join("storage/slot"), b"first").unwrap();
        let dest = storage_layout::release_dir(
            root,
            storage_layout::SAVE_BACKUPS,
            record.gpu,
            ops::save_project(&record),
            &record.version,
        );
        let deadline = Instant::now() + Duration::from_secs(12);
        while !dest.join(".session-start").exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(100));
        }
        assert!(dest.join(".session-start").exists());
        fs::write(profile.join("storage/slot"), b"last").unwrap();
        worker.finish().join().unwrap();
        let last = fs::read_dir(dest)
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().ends_with("-after"))
            .unwrap();
        assert_eq!(
            fs::read(last.path().join(SAVE_PROFILE).join("storage/slot")).unwrap(),
            b"last"
        );
    }
}

#[test]
fn backup_controls_render_in_each_supported_language() {
    let root = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let config = UserConfig {
        install_root: root.path().to_owned(),
        ..Default::default()
    };
    let mut app = RunnerAutoApp::new_with_config(&ctx, config, false);
    for (locale, title, interval) in [
        (
            UiLocale::PtBr,
            "ATIVAR BACKUP AUTOMÁTICO",
            "INTERVALO MÍNIMO",
        ),
        (UiLocale::En, "ENABLE AUTOMATIC BACKUPS", "MINIMUM INTERVAL"),
        (
            UiLocale::Es,
            "ACTIVAR COPIAS AUTOMÁTICAS",
            "INTERVALO MÍNIMO",
        ),
    ] {
        app.locale = locale;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(620.0, 480.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_backup_preferences(ui));
            },
        );
        let mut labels = String::new();
        for s in output.shapes {
            if let egui::Shape::Text(t) = s.shape {
                labels.push_str(&t.galley.job.text.to_uppercase());
            }
        }
        for label in [title, interval, "20 MIN"] {
            assert!(labels.contains(label), "{label} missing from {labels}");
        }
    }
}
