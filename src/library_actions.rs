//! One command row for every installed port. Adapters supply capabilities and paths.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    OpenPreset,
    Export,
    Import,
}

fn game_folder(record:&Installation,engine:Option<&ExternalEngineInstallation>,global:Option<&Path>)->Option<PathBuf>{
    let exe_dir=engine.and_then(|r|r.game_executable.as_deref()).and_then(Path::parent);
    let local=engine.and_then(|r|r.game_dir.as_deref()).or(record.game_dir.as_deref());
    let candidates=[exe_dir,local,global];
    candidates.into_iter().flatten().find(|p|p.join("game_scarlett_master.exe").is_file())
        .or_else(||candidates.into_iter().flatten().find(|p|p.is_dir())).map(Path::to_path_buf)
}

impl RunnerAutoApp {
    pub(super) fn save_record(&self, id: &str) -> Option<Installation> {
        self.config
            .installations
            .iter()
            .find(|r| r.id == id)
            .cloned()
            .or_else(|| {
                self.config
                    .external_engine_installations
                    .iter()
                    .find(|r| {
                        external_engine_key(r) == id
                            && project_registry::get(r.project)
                                .is_some_and(|p| p.supports_save_management)
                    })
                    .map(|r| external_engine_as_installation(r, &self.config.install_root))
            })
    }

    pub(super) fn start_import_save(&mut self, record: Installation, source: PathBuf) {
        if self.working || self.game_workload_active() {
            return;
        }
        self.working = true;
        self.status = i18n::ui_text(self.locale, "Save import started.");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ops::import_save(&record, &source).map_err(|e| format!("{e:#}"));
            let _ = tx.send(WorkerEvent::ImportFinished(result));
        });
    }

    fn library_game_path(
        &mut self,
        record: &Installation,
        engine: Option<&ExternalEngineInstallation>,
    ) {
        self.highlight_game_folder = false;
        if let Some(r) = engine.filter(|r| {
            project_registry::get(r.project)
                .is_some_and(|p| p.game_path_mode == project_registry::GamePathMode::Executable)
        }) {
            let mut dialog = rfd::FileDialog::new()
                .set_title(self.tr(
                    "Selecione game_scarlett_master.exe",
                    "Select game_scarlett_master.exe",
                    "Seleccione game_scarlett_master.exe",
                ))
                .add_filter("game_scarlett_master.exe", &["exe"]);
            if let Some(parent) = r
                .game_executable
                .as_deref()
                .and_then(Path::parent)
                .or(self.config.game_root_dir.as_deref())
            {
                dialog = dialog.set_directory(parent);
            }
            if let Some(file) = dialog.pick_file() {
                self.configure_engine_game_path(&r.path, file);
            }
            return;
        }
        let title = self.tr(
            "Selecione a pasta que contém game_scarlett_master.exe",
            "Select the folder containing game_scarlett_master.exe",
            "Seleccione la carpeta que contiene game_scarlett_master.exe",
        );
        if let Some(dir) = pick_game_folder_dialog(
            title,
            record
                .game_dir
                .as_deref()
                .or(self.config.game_root_dir.as_deref()),
        ) {
            if let Some(r) = engine {
                self.configure_engine_game_path(&r.path, dir);
            } else if let Some(index) = self.index_of(&record.id) {
                self.start_configure(index, dir);
            }
        }
    }

    pub(super) fn library_menu(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        enabled: bool,
        can_export: bool,
        save_label: &str,
    ) -> Option<bool> {
        self.action_menu(ui, key, false, enabled, can_export, save_label)
            .map(|action| action == MenuAction::Export)
    }

    fn action_menu(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        preset: bool,
        enabled: bool,
        can_export: bool,
        label: &str,
    ) -> Option<MenuAction> {
        let popup = ui.make_persistent_id(("library-menu", key, preset));
        // Opening the preset directory must remain available during a game.
        let button = style::button_dense(
            ui, &self.pal, label, BtnKind::Secondary, Icon::Save, preset || enabled,
        ).session_hint(self);
        if button.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        let mut result = None;
        egui::popup::popup_below_widget(
            ui, popup, &button,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(210.0);
                let (export, import) = if preset {
                    if ui.button(self.tr("ABRIR PRESET", "OPEN PRESET", "ABRIR PRESET"))
                        .on_hover_text(self.tr(
                            "Abre a pasta de presets JSON do RunnerAuto para este projeto.",
                            "Opens this project's RunnerAuto JSON preset folder.",
                            "Abre la carpeta de presets JSON de RunnerAuto para este proyecto.",
                        )).clicked()
                    {
                        result = Some(MenuAction::OpenPreset);
                    }
                    (
                        self.tr("Exportar preset JSON", "Export preset JSON", "Exportar preset JSON"),
                        self.tr("Importar preset JSON", "Import preset JSON", "Importar preset JSON"),
                    )
                } else {
                    (
                        self.tr("Exportar save", "Export save", "Exportar partida"),
                        self.tr("Importar save", "Import save", "Importar partida"),
                    )
                };
                if ui.add_enabled(enabled && can_export, egui::Button::new(export))
                    .session_hint(self).clicked()
                {
                    result = Some(MenuAction::Export);
                }
                if ui.add_enabled(enabled, egui::Button::new(import))
                    .session_hint(self).clicked()
                {
                    result = Some(MenuAction::Import);
                }
                if result.is_some() {
                    ui.memory_mut(|m| m.close_popup());
                }
            },
        );
        result
    }

    pub(super) fn library_actions(
        &mut self,
        ui: &mut egui::Ui,
        record: &Installation,
        engine: Option<&ExternalEngineInstallation>,
        active: bool,
    ) {
        let pal = self.pal;
        let project =
            engine.map_or_else(|| port_manager::native_card(record.project), |r| r.project);
        let integration = project_registry::get(project);
        let target = match engine {
            Some(r) => LibraryTarget::ExternalEngine(r.path.clone()),
            None => LibraryTarget::LarpInstallation(record.id.clone()),
        };
        let idle = !self.working
            && !self.game_workload_active()
            && self.save_jobs.iter().all(|j| j.is_finished());
        let (state, ready) = self.library_action_state(record, active);
        let compatible = if matches!(project,HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity) {
            record.gpu==self.gpu.vendor && self.external_engine_supported(project) && engine.is_some_and(external_engine_installation_files_exist)
        } else {engine.is_none() || record.gpu == GpuVendor::Unknown || project_registry::supports_gpu(project, record.gpu)};
        let integrated = engine.is_none() || project.has_play_integration();
        let label = match state {
            _ if !compatible => self.tr("NÃO COMPATÍVEL", "NOT COMPATIBLE", "NO COMPATIBLE"),
            "JOGAR" if !integrated => self.tr("NÃO INTEGRADO", "NOT INTEGRATED", "NO INTEGRADO"),
            "JOGAR" => self.tr("JOGAR", "PLAY", "JUGAR"),
            "EXECUTANDO" => self.tr("EXECUTANDO", "RUNNING", "EN EJECUCIÓN"),
            "EM USO" => self.tr("EM USO", "IN USE", "EN USO"),
            _ => self.tr("USAR", "USE", "USAR"),
        };
        let enabled = idle
            && ready
            && compatible
            && (!active || integrated)
            && engine.is_none_or(|r| r.executable.is_file());
        if style::button_dense(
            ui,
            &pal,
            label,
            BtnKind::Success,
            if state == "JOGAR" {
                Icon::Play
            } else {
                Icon::Check
            },
            enabled,
        )
        .session_hint(self).clicked()
        {
            self.config.active_id = engine.is_none().then(|| record.id.clone());
            self.config.active_engine_path = engine.map(|r| r.path.clone());
            self.active_game_session_key = None;
            if self.selected_home_project!=project { self.show_release_notes=false; }
            self.selected_home_project = project;
            if let Some(kind)=project.larp_kind(){
                if self.selected_project!=kind{self.selected_release_tag.clear();}
                self.selected_project=kind;
            }
            save_config(&self.config);
            if active {
                self.request_play();
            } else {
                self.status = i18n::ui_message(
                    self.locale,
                    "{project} is now the active project.",
                    &[("project", project.label())],
                );
                self.notifications
                    .push(NotificationKind::Success, self.status.clone());
            }
        }
        let running=self.game_workload_active();
        let highlight = self.highlight_game_folder && active && !running;
        if style::button_dense(
            ui,
            &pal,
            self.tr("Pasta do game", "Game folder", "Carpeta del juego"),
            if highlight {
                BtnKind::Success
            } else {
                BtnKind::Secondary
            },
            Icon::Folder,
            idle || running,
        )
        .on_hover_text(if running {self.tr_source("Open the game folder without changing the current session.")} else {self.tr_source("Game folder")}).clicked()
        {
            if running {
                match game_folder(record,engine,self.config.game_root_dir.as_deref()) {
                    Some(dir)=>if let Err(e)=open_folder(&dir) {
                        self.error_dialog=Some(format!("RA-GAME-FOLDER · {}\n{e:#}",display_path(&dir)));
                    },
                    None=>self.error_dialog=Some(self.tr_source("The game folder is not configured or no longer exists.")),
                }
            } else { self.library_game_path(record, engine); }
        }
        if style::button_dense(
            ui,
            &pal,
            self.tr("Abrir pasta", "Open folder", "Abrir carpeta"),
            BtnKind::Secondary,
            Icon::External,
            true,
        )
        .on_hover_text(self.tr(
            "Abre a pasta do projeto no explorador de arquivos.",
            "Opens the project folder in the file explorer.",
            "Abre la carpeta del proyecto en el explorador de archivos.",
        ))
        .clicked()
        {
            if let Err(error) = open_folder(&record.path) {
                self.error_dialog=Some(format!("RA-FOLDER · {}\n{error:#}",display_path(&record.path)));
                self.last_error_snapshot = self.error_dialog.clone();
                self.notifications.push(
                    NotificationKind::Error,
                    i18n::ui_message(
                        self.locale,
                        "Could not open the project folder: {error}",
                        &[("error", &format!("{error:#}"))],
                    ),
                );
            }
        }
        if highlight {
            ui.ctx().request_repaint_after(Duration::from_millis(90));
            ui.spinner();
            ui.label(
                RichText::new(self.tr(
                    "Configure a pasta do game para iniciar este projeto.",
                    "Set the game folder to launch this project.",
                    "Configure la carpeta del juego para iniciar este proyecto.",
                ))
                .font(style::sans(10.5))
                .color(pal.warning),
            );
        }
        let presets = integration.is_none_or(|p| p.supports_preset_exchange);
        match self.action_menu(ui, &record.id, true, idle && presets, true, "PRESET") {
            Some(MenuAction::Export) => self.export_preset_with_dialog(target.clone()),
            Some(MenuAction::Import) => self.choose_preset_import_file(target.clone()),
            Some(MenuAction::OpenPreset) => {
                let folder = integration.map(|p| p.id).unwrap_or(match record.project {
                    ProjectKind::LarpCity => "larpcity-larp",
                    ProjectKind::LarpNeo => "larpcity-neo",
                    ProjectKind::LarpZero => "gatewayzero-larp-zer0-amd",
                    ProjectKind::LarpAmd => "iceboerg00-larp-amd",
                });
                self.open_port_preset_folder(&record.install_root, folder);
            }
            None => {}
        }
        let saves = self.has_saves.get(&record.id).copied().unwrap_or(false);
        if let Some(export) = self.library_menu(
            ui,
            &record.id,
            idle && integration.is_none_or(|p| p.supports_save_management),
            saves,
            self.tr("SALVAR", "SAVE", "GUARDAR"),
        ) {
            self.choose_save_transfer(record, export);
        }
        if style::button_dense(
            ui,
            &pal,
            self.tr("Cache", "Cache", "Caché"),
            BtnKind::Secondary,
            Icon::Database,
            idle && integration.is_none_or(|p| p.supports_cache_management),
        )
        .session_hint(self).clicked()
        {
            self.open_cache_dialog(record);
        }
        self.dependency_repair_button(ui,record,engine,idle);
        let op=Operation::removal(engine.is_some_and(|r|r.linked));
        let remove=if self.removing_id.as_ref()==Some(&record.id){op.ongoing(self.locale)}else{op.verb(self.locale)};
        if style::button_dense(ui, &pal, remove, BtnKind::Danger, Icon::Trash, idle).session_hint(self).clicked() {
            self.removal = removal::Options::inspect(record, engine.is_some_and(|r| r.linked));
            self.uninstall_dialog = Some(target);
        }
    }

    pub(super) fn choose_save_transfer(&mut self, record: &Installation, export: bool) {
        if self.working
            || self.game_workload_active()
            || self.save_jobs.iter().any(|job| !job.is_finished())
        {
            return;
        }
        let title = if export {
            self.tr(
                "Escolha onde salvar a cópia do save",
                "Choose where to save the save copy",
                "Elija dónde guardar la copia de la partida",
            )
        } else {
            self.tr(
                "Selecione a pasta ou backup do save",
                "Select the save folder or backup",
                "Seleccione la carpeta o copia de seguridad",
            )
        };
        if let Some(folder) = rfd::FileDialog::new().set_title(title).pick_folder() {
            if export {
                self.working = true;
                self.status = i18n::ui_message(
                    self.locale,
                    "Operation started: {action} · {project}",
                    &[
                        ("action", &i18n::ui_text(self.locale, "Export save")),
                        ("project", ops::save_project(record)),
                    ],
                );
                let tx = self.tx.clone();
                let install = record.clone();
                thread::spawn(move || {
                    let result = ops::export_save(&install, &folder).map_err(|e| format!("{e:#}"));
                    let _ = tx.send(WorkerEvent::ExportFinished(result));
                });
            } else {
                self.working = true;
                self.status=self.tr("Validando save…","Validating save…","Validando partida…").to_string();
                let tx=self.tx.clone();
                let install=record.clone();
                thread::spawn(move || {
                    let result=ops::validate_save_import(&install,&folder)
                        .map(|()|(install.id,folder)).map_err(|e|format!("{e:#}"));
                    let _=tx.send(WorkerEvent::SaveValidated(result));
                });
            }
        }
    }
    pub(super) fn open_cache_dialog(&mut self, record: &Installation) {
        if self.working || self.game_workload_active() {
            return;
        }
        let install = record.clone();
        self.cache_dialog = Some(CacheDialog {
            id: record.id.clone(),
            title: format!(
                "{} / {} / {}",
                ops::save_project(record),
                record.version,
                record.gpu.label()
            ),
            scan: None,
            selected: Vec::new(),
        });
        let tx = self.tx.clone();
        thread::spawn(move || {
            let scan = ops::scan_cache(&install);
            let _ = tx.send(WorkerEvent::CacheScanned(install.id, scan));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_popup_contains_folder_and_exchange_in_three_locales() {
        let root = tempfile::tempdir().unwrap();
        for (locale, open, export, import) in [
            (UiLocale::PtBr, "ABRIR PRESET", "Exportar preset JSON", "Importar preset JSON"),
            (UiLocale::En, "OPEN PRESET", "Export preset JSON", "Import preset JSON"),
            (UiLocale::Es, "ABRIR PRESET", "Exportar preset JSON", "Importar preset JSON"),
        ] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
                install_root: root.path().to_owned(), ..Default::default()
            }, false);
            app.locale = locale;
            let mut labels = String::new();
            for _ in 0..3 {
                let output = ctx.run(egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600., 500.))),
                    ..Default::default()
                }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let popup = ui.make_persistent_id(("library-menu", "preset-test", true));
                        ui.memory_mut(|m| m.open_popup(popup));
                        assert!(app.action_menu(ui, "preset-test", true, false, false, "PRESET").is_none());
                    });
                });
                for shape in output.shapes {
                    if let egui::Shape::Text(t) = shape.shape {
                        labels.push_str(&t.galley.job.text);
                        labels.push(' ');
                    }
                }
            }
            for label in [open, export, import] {
                assert!(labels.contains(label), "{locale:?} {label}: {labels}");
            }
        }
    }
    
    #[test]
    fn all_ports_render_the_same_actions_and_confirmation() {
        let ctx = egui::Context::default();
        let root = tempfile::tempdir().unwrap();
        let mut config = UserConfig::default();
        config.install_root = root.path().to_path_buf();
        let mut app = RunnerAutoApp::new_with_config(&ctx, config, false);
        app.locale = UiLocale::PtBr;
        app.config.platform=TargetOs::Windows;
        app.gpu.vendor=GpuVendor::Amd;
        app.gpu.names=vec!["AMD Radeon RX 7600".into()];
        for project in HomeProjectCard::ALL {
            let path = root.path().join(project.label());
            fs::create_dir_all(&path).unwrap();
            let (install, external, target) = match port_manager::port(project).unwrap().adapter {
                port_manager::Adapter::Native(kind) => {
                    let r = Installation {
                        id: kind.slug().to_owned(),
                        project: kind,
                        version: "v1".into(),
                        gpu: GpuVendor::Amd,
                        platform: TargetOs::Windows,
                        path,
                        install_root: root.path().to_path_buf(),
                        installed_at: String::new(),
                        game_dir: None,
                        applied_profile: None,
                        applied_profile_revision: 0,
                    };
                    app.config.installations.push(r.clone());
                    let target = LibraryTarget::LarpInstallation(r.id.clone());
                    (r, None, target)
                }
                port_manager::Adapter::External(info) => {
                    let r = ExternalEngineInstallation {
                        project,
                        path: path.clone(),
                        gpu: Some(GpuVendor::Amd),
                        executable: match project {
                            HomeProjectCard::StivenLvdk => {
                                fs::create_dir_all(path.join("bin/larp-amd")).unwrap();
                                integrations::stiven::core(&path,GpuVendor::Amd)
                            }
                            HomeProjectCard::Clancy => {
                                fs::create_dir_all(path.join("bin/shader-replace")).unwrap();
                                path.join("bin").join(info.executable)
                            }
                            HomeProjectCard::RadeonCity => {
                                fs::create_dir_all(path.join("RUNTIME")).unwrap();
                                fs::write(path.join("RadeonCity.exe"),b"MZtest").unwrap();
                                path.join("RUNTIME").join(info.executable)
                            }
                            _=>path.join(info.executable),
                        },
                        version: "v1".into(),
                        game_dir: None,
                        game_executable: None,
                        installed_at: String::new(),
                        linked: false,
                    };
                    fs::write(&r.executable, b"MZtest").unwrap();
                    app.config.external_engine_installations.push(r.clone());
                    (
                        external_engine_as_installation(&r, root.path()),
                        Some(r),
                        LibraryTarget::ExternalEngine(path),
                    )
                }
            };
            app.uninstall_dialog = Some(target);
            assert_eq!(game_folder(&install, external.as_ref(), Some(root.path())), Some(root.path().to_owned()));
            let mut labels = Vec::new();
            for _ in 0..3 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1200.0, 760.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                app.library_actions(ui, &install, external.as_ref(), false)
                            });
                        });
                        app.draw_dialogs(ctx);
                    },
                );
                for shape in output.shapes {
                    if let egui::Shape::Text(t) = shape.shape {
                        labels.push(t.galley.job.text.to_uppercase());
                    }
                }
            }
            assert!(!labels.iter().any(|t| t.contains("SALVAR CÓPIA DO SAVE")));
            assert!(!labels.iter().any(|t| t.trim() == "ABRIR PASTA PRESET"));
            assert!(!labels.iter().any(|t| t.trim() == "ABRIR PRESET"));
            for label in [
                "USAR",
                "PASTA DO GAME",
                "ABRIR PASTA",
                "PRESET",
                "SALVAR",
                "CACHE",
                "REPARAR DEPENDÊNCIAS",
                "DESINSTALAR",
                "CONFIRMAR DESINSTALAÇÃO",
                "APAGAR CACHE",
            ] {
                assert!(labels.iter().any(|t| t.contains(label)), "{project:?} {label}: {labels:?}");
            }
        }
    }
}
