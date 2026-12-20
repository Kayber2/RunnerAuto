use super::*;

/// One display list for Installed and Storage. Keep the original adapter and
/// selection key for every action, including projects with two GPU variants.
pub(super) struct Row {
    pub project: HomeProjectCard,
    pub record: Installation,
    pub engine: Option<ExternalEngineInstallation>,
    pub key: String,
    pub active: bool,
}
impl RunnerAutoApp {
    pub(super) fn library_rows(&self) -> Vec<Row> {
        let mut engines = self.config.external_engine_installations.clone();
        dedupe_library_engine_records(&mut engines, self.config.active_engine_path.as_deref());
        let mut rows: Vec<_> = self
            .config
            .installations
            .iter()
            .enumerate()
            .map(|(index, r)| Row {
                project: port_manager::native_card(r.project),
                record: r.clone(),
                engine: None,
                key: local_larp_selection_key(&r.id),
                active: self.is_local_card_active(index),
            })
            .chain(engines.into_iter().map(|r| Row {
                project: r.project,
                record: external_engine_as_installation(&r, &self.config.install_root),
                key: external_engine_selection_key(&r),
                active: self.config.active_engine_path.as_ref() == Some(&r.path),
                engine: Some(r),
            }))
            .collect();
        rows.sort_by(|a, b| {
            b.record
                .installed_at
                .cmp(&a.record.installed_at)
                .then_with(|| a.project.label().cmp(b.project.label()))
                .then_with(|| a.key.cmp(&b.key))
        });
        rows
    }

    pub(super) fn installed_card(&mut self, ui: &mut egui::Ui, row: &Row, idle: bool) {
        let pal = self.pal;
        let project = row.project;
        let record = &row.record;
        let engine = row.engine.as_ref();
        let is_active = row.active;
        let exe_mode = project_registry::get(project)
            .is_some_and(|i| i.game_path_mode == project_registry::GamePathMode::Executable);
        let game = if exe_mode {
            engine.and_then(|e| e.game_executable.as_deref())
        } else {
            record.game_dir.as_deref()
        };
        let resolved = engine.filter(|e|matches!(e.project,HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy|HomeProjectCard::RadeonCity)).and_then(|e|resolve_engine_game_dir(e,self.config.game_root_dir.as_deref())).map(|p|if exe_mode{p.join("game_scarlett_master.exe")}else{p});
        let game=if matches!(project,HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy|HomeProjectCard::RadeonCity){resolved.as_deref()}else{game};
        let missing = game.is_none() || (exe_mode && !game.is_some_and(Path::is_file));
        let latest = if engine.is_none() {
            self.latest_for_install(record)
        } else {
            None
        };
        let external = engine
            .filter(|r| {
                !r.linked
                    && record.gpu == self.gpu.vendor
                    && self.external_engine_supported(project)
            })
            .and_then(|_| self.newest_engine(project, record.gpu))
            .cloned();
        let update_available = latest
            .as_ref()
            .map(|v| &v.release)
            .or(external.as_ref())
            .is_some_and(|v| {
                self.package_action(project, v, Some(&record.version)) == Operation::Update
            });
        let border = if is_active && self.highlight_game_folder {
            pal.success
        } else if is_active {
            pal.border_visible
        } else {
            pal.border
        };
        let mut settings = false;
        let card=style::card_frame(&pal).inner_margin(egui::Margin::symmetric(style::SP_MD,style::SP_SM+2.)).stroke(Stroke::new(1_f32,border)).show(ui,|ui|{
            ui.set_width(ui.available_width());
            self.library_port_heading(ui,project,&record.version,row.key.clone(),|app,ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.label(RichText::new(project.label()).font(style::sans_medium(18.)).color(pal.text_display));
                    if has_verified_integrity(&record.path){
                        home_panels::integrity_hint(ui,&pal,app.tr("SHA-256 verificado","SHA-256 verified","SHA-256 verificado"),app.tr("O pacote oficial foi verificado antes da extração. Isso não monitora alterações posteriores nos arquivos locais.","The official package was verified before extraction. This does not monitor later changes to local files.","El paquete oficial se verificó antes de la extracción. Esto no supervisa cambios posteriores en los archivos locales."));
                    }
                    settings=style::icon_button(ui,&pal,Icon::Gear,if app.game_workload_active() {app.game_lock_hint()} else {app.tr("Configurações do jogo","Game settings","Configuración del juego")},idle).clicked();
                });
                ui.horizontal_wrapped(|ui|{
                    ui.spacing_mut().item_spacing.x=6.;
                    if let Some(kind)=project.larp_kind(){channel_badge(ui,&pal,app.locale,kind.channel());}
                    else{
                        let kind=match project{
                            HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity|HomeProjectCard::Clancy|HomeProjectCard::ProjectKovak|HomeProjectCard::Shadder=>app.tr("Runtime nativo","Native runtime","Runtime nativo"),
                            HomeProjectCard::SherexAmd=>app.tr("Script direto","Direct script","Script directo"),
                            HomeProjectCard::Jaxe=>app.tr("CLI nativo","Native CLI","CLI nativo"),
                            _=>app.tr("Projeto CLI","CLI project","Proyecto CLI")
                        };
                        style::chip_dense(ui,kind,pal.text_secondary);
                    }
                    if is_active{style::chip_dense(ui,app.tr("Ativo","Active","Activo"),pal.success);}
                    if update_available{style::chip_dense(ui,app.tr("Atualização disponível","Update available","Actualización disponible"),pal.warning);}
                    if engine.is_some_and(|e|!e.executable.is_file()){style::chip_dense(ui,app.tr("Arquivos ausentes","Files missing","Archivos ausentes"),pal.warning);}
                    if missing{style::chip_dense(ui,app.tr("Jogo não configurado","Game not configured","Juego no configurado"),pal.warning);}
                });
            });
            ui.add_space(2.);
            self.installation_details(ui,row.key.clone(),|ui|{
                let platform=format!("{} / {}",record.platform.label(),record.gpu.label()).to_uppercase();
                ui.columns(2,|cols|{
                    style::stat_row_tight(&mut cols[0],&pal,"ID",&record.id,pal.text_secondary,true);
                    style::stat_row_tight(&mut cols[1],&pal,self.tr("Plataforma","Platform","Plataforma"),&platform,pal.text_primary,true);
                });
                style::stat_row_tight(ui,&pal,self.tr("Instalado em", "Installed on", "Instalado el"),&record.installed_at,pal.text_primary,true);
                style::stat_row_tight(ui,&pal,self.tr("Pasta","Folder","Carpeta"),&display_path(&record.path),pal.text_primary,true);
                if let Some(e)=engine{
                    style::stat_row_tight(ui,&pal,self.tr("Executável","Executable","Ejecutable"),&display_path(&e.executable),if e.executable.is_file(){pal.text_primary}else{pal.warning},true);
                }
                let value=game.map(display_path).unwrap_or_else(||self.tr("NÃO CONFIGURADO","NOT CONFIGURED","NO CONFIGURADO").into());
                style::stat_row_tight(ui,&pal,self.tr("Jogo","Game","Juego"),&value,if missing{pal.text_disabled}else{pal.text_primary},false);
            });
            ui.label(RichText::new(self.tr("O RunnerAuto não hospeda nem distribui os arquivos originais do jogo.","RunnerAuto does not host or distribute original game files.","RunnerAuto no aloja ni distribuye los archivos originales del juego.")).font(style::sans(10.5)).color(pal.text_disabled));
            ui.add_space(style::SP_XS);
            ui.horizontal_wrapped(|ui|{
                ui.spacing_mut().item_spacing=egui::vec2(6.,6.);
                if update_available && style::button_dense(ui,&pal,Operation::Update.verb(self.locale),BtnKind::Success,Icon::Download,idle).session_hint(self).clicked(){
                    if let Some(option)=latest{self.start_install(option,true);}
                    else if let Some(release)=external{self.start_engine_download(project,release);}
                }
                self.library_actions(ui,record,engine,is_active);
            });
        });
        if is_active {
            let r = card.response.rect;
            ui.painter().rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(r.left(), r.top() + 12.),
                    egui::pos2(r.left() + 2., r.bottom() - 12.),
                ),
                Rounding::ZERO,
                pal.text_display,
            );
        }
        ui.add_space(style::SP_SM);
        if settings {
            match engine {
                None => self.open_game_settings(&record.id),
                Some(_) if project == HomeProjectCard::SherexAmd => {
                    self.select_home_project(project);
                    self.screen = Screen::Home;
                }
                Some(r) => self.open_external_game_settings(r, Screen::Installed),
            }
        }
    }
}
