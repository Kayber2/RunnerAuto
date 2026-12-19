//! Inventário de armazenamento sob demanda; não cria diretórios durante a medição.
use super::*;

const CATEGORIES: [(&str, &str, &str, &str); 7] = [
    ("Ports", "Projetos e SDKs", "Projects and SDKs", "Proyectos y SDKs"),
    ("Download", "Downloads", "Downloads", "Descargas"),
    ("Data", "Dados dos jogos", "Game data", "Datos de juegos"),
    ("Cache", "Caches", "Caches", "Cachés"),
    ("Logs", "Logs", "Logs", "Registros"),
    (storage_layout::PRESET_BACKUPS, "Backup de presets", "Preset backups", "Copias de presets"),
    (storage_layout::SAVE_BACKUPS, "Backup de saves", "Save backups", "Copias de partidas"),
];

#[derive(Default)]
pub(super) struct State {
    roots: Vec<PathBuf>,
    scans: Vec<RootScan>,
    worker: Option<Receiver<(Vec<RootScan>, HashMap<PathBuf, (u64, usize)>)>>,
    save_usage: HashMap<PathBuf, (u64, usize)>,
    message: String,
    confirm: Option<PathBuf>,
    updates: Option<update_storage::Usage>,
    update_job: Option<Receiver<update_storage::Usage>>,
    show_history: bool,
    show_recovery: bool,
}
impl State {
    pub(super) fn invalidate(&mut self) {
        self.roots.clear();
        self.confirm = None;
    }
}
struct FolderScan {
    path: PathBuf,
    bytes: u64,
    errors: usize,
    children: BTreeMap<PathBuf, u64>,
}
struct RootScan {
    path: PathBuf,
    categories: Vec<FolderScan>,
    disk: Option<(u64, u64)>,
    config_only: bool,
    automatic: Vec<session_backup::Group>,
}
fn measure(path: PathBuf, depth: usize) -> FolderScan {
    let mut result = FolderScan { path, bytes: 0, errors: 0, children: BTreeMap::new() };
    if !result.path.exists() { return result; }
    if !is_plain_layout_directory(&result.path) { result.errors += 1; return result; }
    let root = result.path.clone();
    let entries = WalkDir::new(&root).follow_links(false).into_iter().filter_entry(|e| {
        !e.file_type().is_dir() || is_plain_layout_directory(e.path())
    });
    for entry in entries {
        let entry = match entry { Ok(v) => v, Err(_) => { result.errors += 1; continue; } };
        if !entry.file_type().is_file() { continue; }
        let size = match entry.metadata() { Ok(m) => m.len(), Err(_) => { result.errors += 1; continue; } };
        result.bytes = result.bytes.saturating_add(size);
        if let Ok(rel) = entry.path().strip_prefix(&root) {
            let dirs = rel.parent().unwrap_or(Path::new(""));
            let mut key = PathBuf::new();
            for component in dirs.components().take(depth) {
                key.push(component.as_os_str());
                let count = result.children.entry(key.clone()).or_default();
                *count = count.saturating_add(size);
            }
        }
    }
    result
}
fn scan(roots: Vec<PathBuf>, config_dir: Option<PathBuf>) -> Vec<RootScan> {
    let mut result: Vec<_> = roots.into_iter().map(|path| {
        let mut automatic = Vec::new();
        let categories = CATEGORIES.iter().map(|(name, _, _, _)| {
            if *name == storage_layout::SAVE_BACKUPS {
                let mut folder = measure(path.join(name), 4);
                automatic = session_backup::groups(&folder.path, &folder.children);
                folder.children.retain(|rel,_| rel.components().count() <= 3);
                folder
            } else {
                measure(path.join(name), if *name == "Download" { 4 } else { 3 })
            }
        }).collect();
        RootScan { disk: ops::disk_space(&path), path, categories, config_only: false, automatic }
    }).collect();
    if let Some(path) = config_dir {
        result.push(RootScan { disk: ops::disk_space(&path), categories: vec![measure(path.clone(), 1)], path, config_only: true, automatic: Vec::new() });
    }
    result
}
fn fraction(value: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { ((value as f64 / total as f64) as f32).clamp(0.0, 1.0) }
}
fn open(path: &Path, error: &mut Option<String>) {
    if let Err(e) = open_folder(path) { *error = Some(format!("RA-FOLDER-001\n{e:#}")); }
}
impl RunnerAutoApp {
    pub(super) fn draw_storage_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let idle = !self.working && !self.game_workload_active();
        let mut roots = vec![self.config.install_root.clone()];
        roots.extend(self.config.installations.iter().map(|r| r.install_root.clone()));
        roots.extend(self.config.external_engine_installations.iter().filter(|r| !r.linked).map(|r| storage_layout::engine_root(&self.config.install_root, r).to_path_buf()));
        let mut seen = HashSet::new();
        roots.retain(|r| seen.insert(fs::canonicalize(r).unwrap_or_else(|_| r.clone())));
        let cfg = config_file().and_then(|p| p.parent().map(Path::to_path_buf));
        let mut refresh = roots != self.storage_page.roots;
        if let Some(rx) = &self.storage_page.worker {
            match rx.try_recv() {
                Ok((scans, usage)) => { self.storage_page.scans = scans; self.storage_page.save_usage = usage; self.storage_page.worker = None; }
                Err(mpsc::TryRecvError::Disconnected) => { self.storage_page.worker = None; self.storage_page.message = self.tr_source("Storage read failed."); }
                Err(mpsc::TryRecvError::Empty) => { ui.ctx().request_repaint_after(Duration::from_millis(150)); }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(style::caps_accent(&pal, self.tr("Armazenamento", "Storage", "Almacenamiento")));
            if style::button_dense(ui, &pal, self.tr("Atualizar leitura", "Refresh usage", "Actualizar lectura"), BtnKind::Secondary, Icon::Refresh, self.storage_page.worker.is_none()).clicked() { refresh = true; }
            if self.storage_page.worker.is_some() { ui.spinner(); }
        });
        ui.label(style::caps(&pal, &self.tr_source("Destination for new installations")));
        ui.add(egui::Label::new(RichText::new(display_path(&self.config.install_root)).font(style::mono(12.0)).color(pal.text_primary)).wrap());
        ui.horizontal_wrapped(|ui| {
            if style::button_dense(ui, &pal, &self.tr_source("Open folder"), BtnKind::Secondary, Icon::Folder, self.config.install_root.is_dir()).clicked() { open(&self.config.install_root, &mut self.error_dialog); }
            #[cfg(windows)]
            if let Some(base) = directories::BaseDirs::new() {
                let path = base.config_dir().join("RunnerAuto");
                if path.is_dir() &&
                    style::button_dense(ui, &pal, &self.tr_source("Settings folder"), BtnKind::Ghost, Icon::Folder, true).clicked() { open(&path, &mut self.error_dialog); }
            }
        });
        if refresh && self.storage_page.worker.is_none() {
            self.storage_page.confirm = None;
            self.storage_page.roots = roots.clone();
            let (tx, rx) = mpsc::channel();
            self.storage_page.worker = Some(rx);
            self.storage_page.message.clear();
            let config = self.config.clone();
            thread::spawn(move || {
                let mut usage = HashMap::new();
                let profiles = config.installations.iter().map(ops::profile_dir_readonly)
                    .chain(config.external_engine_installations.iter().map(|r| ops::profile_dir_readonly(&external_engine_as_installation(r, &config.install_root))));
                for path in profiles {
                    usage.entry(path.clone()).or_insert_with(|| {
                        let saves = measure(path.join("saves"), 0);
                        let storage = measure(path.join("storage"), 0);
                        (saves.bytes.saturating_add(storage.bytes), saves.errors + storage.errors)
                    });
                }
                let _ = tx.send((scan(roots, cfg), usage));
            });
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        if !self.storage_page.message.is_empty() { ui.label(&self.storage_page.message); }
        ui.add_space(style::SP_SM);
        ui.label(style::body(&pal, &self.tr_source("Logical file size. Folder bars compare usage within each root; details are not counted again.")));
        let mut folder_to_open = None;
        for root in &self.storage_page.scans {
            ui.push_id(&root.path, |ui| {
                style::card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(style::caps_accent(&pal, &self.tr_source(if root.config_only { "Application settings" } else { "Usage by directory" })));
                    ui.add(egui::Label::new(display_path(&root.path)).wrap());
                    if let Some((free, total)) = root.disk {
                        ui.label(self.tr_source("Volume: {used} used · {free} free of {total}")
                            .replace("{used}", &format_bytes(total.saturating_sub(free)))
                            .replace("{free}", &format_bytes(free))
                            .replace("{total}", &format_bytes(total)));
                        style::segment_bar(ui, &pal, Some(fraction(total.saturating_sub(free), total)), ui.available_width(), 10.0, pal.accent);
                    }
                    let total = root.categories.iter().fold(0u64, |n, folder| n.saturating_add(folder.bytes));
                    ui.label(RichText::new(self.tr_source("{total} in measured folders").replace("{total}", &format_bytes(total))).font(style::sans_medium(18.0)).color(pal.success));
                    for (i, folder) in root.categories.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            let label = if root.config_only { "AppData".to_owned() } else { i18n::ui_text(self.locale, CATEGORIES[i].2) };
                            ui.horizontal(|ui| {
                                ui.label(format!("{label} · {} · {:.1}%", format_bytes(folder.bytes), 100.0 * fraction(folder.bytes, total)));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if style::button_dense(ui, &pal, &self.tr_source("Open"), BtnKind::Ghost, Icon::Folder, folder.path.is_dir()).clicked() { folder_to_open = Some(folder.path.clone()); }
                                });
                            });
                            style::segment_bar(ui, &pal, Some(fraction(folder.bytes, total)), ui.available_width(), 8.0, pal.success);
                            if folder.errors > 0 { ui.label(RichText::new(self.tr_source("Partial read: {count} errors").replace("{count}", &folder.errors.to_string())).color(pal.warning)); }
                            if !folder.children.is_empty() {
                                egui::CollapsingHeader::new(self.tr_source("Show subfolders")).show(ui, |ui| {
                                    for (rel, size) in &folder.children {
                                        ui.push_id(rel, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(format!("{} · {}", display_path(rel), format_bytes(*size)));
                                                if style::button_dense(ui, &pal, &self.tr_source("Open"), BtnKind::Ghost, Icon::Folder, true).clicked() { folder_to_open = Some(folder.path.join(rel)); }
                                            });
                                            style::segment_bar(ui, &pal, Some(fraction(*size, folder.bytes)), ui.available_width(), 5.0, pal.accent);
                                        });
                                    }
                                });
                            }
                        });
                    }
                });
            });
        }
        if let Some(path) = folder_to_open { open(&path, &mut self.error_dialog); }
        ui.add_space(style::SP_MD);
        let ready = idle && self.save_monitor.is_none() && self.save_jobs.iter().all(|job| job.is_finished());
        self.draw_update_files(ui, ready, refresh);
        ui.add_space(style::SP_MD);
        self.draw_automatic_backups(ui, ready && !refresh && self.storage_page.worker.is_none());
        ui.add_space(style::SP_MD);
        self.draw_storage_saves(ui, ready && !self.working);
    }
    fn draw_update_files(&mut self, ui:&mut egui::Ui, ready:bool, refresh:bool) {
        let pal=self.pal;
        if let Some(rx)=&self.storage_page.update_job {
            match rx.try_recv(){
                Ok(stats)=>{ self.storage_page.updates=Some(stats); self.storage_page.update_job=None; }
                Err(mpsc::TryRecvError::Disconnected)=>{self.storage_page.update_job=None; self.storage_page.updates=Some(Default::default());self.storage_page.message=self.tr_source("Storage read failed.").into();}
                Err(mpsc::TryRecvError::Empty)=>{ui.spinner();ui.ctx().request_repaint_after(Duration::from_millis(120));}
            }
        }
        let mut clean=false;
        let mut open_path=None;
        style::row_card_frame(&pal).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(style::caps_accent(&pal,self.tr("Arquivos de atualização","Update files","Archivos de actualización")));
            let Some(u)=&self.storage_page.updates else{return};
            for (label,size) in [
                (self.tr("Instaladores","Installers","Instaladores"),u.installers),
                (self.tr("Recuperação e backups antigos","Recovery and legacy backups","Recuperación y copias anteriores"),u.recovery),
                (self.tr("Scripts, logs e outros arquivos","Scripts, logs and other files","Scripts, registros y otros archivos"),u.other),
                (self.tr("Total","Total","Total"),u.installers+u.recovery+u.other),
                (self.tr("Instaladores que podem ser removidos","Installers safe to remove","Instaladores que se pueden eliminar"),u.eligible)
            ]{ui.horizontal_wrapped(|ui|{ui.label(label);ui.label(RichText::new(format_bytes(size)).font(style::mono(12.)).color(pal.success));});}
            let Some(base)=update_storage::local() else{return};
            let mut history=self.storage_page.show_history;
            let mut recovery=self.storage_page.show_recovery;
            ui.horizontal_wrapped(|ui|{
                clean=style::button_dense(ui,&pal,self.tr("Limpar arquivos temporários","Clean temporary files","Limpiar archivos temporales"),BtnKind::Secondary,Icon::Trash,ready&&u.eligible>0&&self.storage_page.update_job.is_none()).clicked();
                if style::button_dense(ui,&pal,self.tr("Gerenciar recuperação","Manage recovery","Gestionar recuperación"),BtnKind::Secondary,Icon::Folder,true).clicked(){recovery=!recovery;}
                if style::button_dense(ui,&pal,self.tr("Abrir pasta","Open folder","Abrir carpeta"),BtnKind::Ghost,Icon::Folder,true).clicked(){open_path=Some(base.join("Updates"));}
                if style::button_dense(ui,&pal,self.tr("Ver histórico de atualizações","View update history","Ver historial de actualizaciones"),BtnKind::Ghost,Icon::About,true).clicked(){history=!history;}
            });
            if recovery{
                ui.label(format!("{} · {}",self.tr("Operações sem confirmação","Unconfirmed operations","Operaciones sin confirmar"),u.retained));
                ui.label(self.tr("Se a configuração estiver ausente ou inválida, o app tenta recuperar a cópia verificada de uma atualização pendente. Confira projetos e preferências. As cópias antigas com saves são preservadas.","If settings are missing or invalid, the app tries a verified pending update snapshot. Review projects and preferences. Older backups containing saves are retained.","Si faltan ajustes o no son válidos, la aplicación intenta recuperar una copia verificada de una actualización pendiente. Revisa proyectos y preferencias. Se conservan las copias antiguas con partidas."));
                for path in [Some(base.join("Recovery")),update_storage::legacy_updates()].into_iter().flatten(){
                    if path.is_dir() && ui.link(display_path(&path)).clicked(){open_path=Some(path);}
                }
            }
            if history{
                if u.history.is_empty(){ui.label(self.tr("Sem registros de atualização.","No update records.","Sin registros de actualización."));}
                for entry in &u.history{ui.label(entry);}
                if ui.link(display_path(&base.join("Logs"))).clicked(){open_path=Some(base.join("Logs"));}
            }
            self.storage_page.show_history=history;
            self.storage_page.show_recovery=recovery;
        });
        if let Some(path)=open_path{if let Err(e)=create_and_open_folder(&path){self.error_dialog=Some(format!("RA-FOLDER-001\n{e:#}"));}}
        if (clean||refresh||self.storage_page.updates.is_none())&&self.storage_page.update_job.is_none(){
            let (tx,rx)=mpsc::channel();
            self.storage_page.update_job=Some(rx);
            thread::spawn(move||{if clean{update_storage::run(true);}let _=tx.send(update_storage::run(false));});
            ui.ctx().request_repaint();
        }
    }
    fn draw_automatic_backups(&mut self, ui: &mut egui::Ui, ready: bool) {
        let pal = self.pal;
        let mut confirm = self.storage_page.confirm.clone().filter(|_| ready);
        let mut selected = None;
        let mut folder = None;
        let size = |bytes| if bytes < 1024 { format!("{bytes} B") } else { format_bytes(bytes) };
        let total = self.storage_page.scans.iter().flat_map(|root| &root.automatic)
            .fold(0u64, |n, g| n.saturating_add(g.bytes));
        style::card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(style::caps_accent(&pal, self.tr("Backups automáticos", "Automatic backups", "Copias automáticas")));
                if self.storage_page.worker.is_some() { ui.spinner(); }
                else { ui.label(RichText::new(size(total)).color(pal.success)); }
            });
            if total == 0 && self.storage_page.worker.is_none() {
                ui.label(self.tr("Nenhum backup automático identificado.", "No automatic backups identified.", "No se identificaron copias automáticas."));
            }
            for root in &self.storage_page.scans {
                if root.automatic.is_empty() { continue; }
                ui.add(egui::Label::new(RichText::new(display_path(&root.path.join(storage_layout::SAVE_BACKUPS))).font(style::mono(11.0)).color(pal.text_secondary)).wrap());
                for group in &root.automatic {
                    let path = &group.project;
                    let project = path.file_name().unwrap_or_default().to_string_lossy();
                    let gpu = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
                    ui.push_id(path, |ui| {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{project} · {gpu}")).color(pal.text_primary));
                            ui.label(format!("{} · {} {}", size(group.bytes), self.tr("Cópias", "Copies", "Copias"), group.count()));
                            if style::button_dense(ui, &pal, &self.tr_source("Open"), BtnKind::Ghost, Icon::Folder, true).clicked() {
                                folder = Some(path.clone());
                            }
                            if style::button_dense(ui, &pal, self.tr("Limpar", "Clear", "Limpiar"), BtnKind::Secondary, Icon::Trash, ready && confirm.as_ref() != Some(path)).clicked() {
                                confirm = Some(path.clone());
                            }
                        });
                        style::segment_bar(ui, &pal, Some(fraction(group.bytes, total)), ui.available_width(), 5.0, pal.accent);
                        if confirm.as_ref() == Some(path) {
                            ui.label(RichText::new(format!("{project} · {gpu} · {}", size(group.bytes))).color(pal.warning));
                            ui.label(self.tr("Excluir permanentemente os backups automáticos de todas as versões deste projeto nesta GPU e pasta? O save atual, as cópias manuais e os backups alterados serão mantidos.",
                                "Permanently delete automatic backups of all versions of this project in this GPU folder? Current saves, manual copies and modified backups will be kept.",
                                "¿Eliminar permanentemente las copias automáticas de todas las versiones de este proyecto en esta carpeta de GPU? Se conservarán las partidas actuales, las copias manuales y las modificadas."));
                            ui.horizontal_wrapped(|ui| {
                                if style::button_dense(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { confirm = None; }
                                if style::button_dense(ui, &pal, self.tr("Excluir backups", "Delete backups", "Eliminar copias"), BtnKind::Danger, Icon::Trash, ready).clicked() {
                                    selected = Some(group.clone());
                                    confirm = None;
                                }
                            });
                        }
                    });
                }
            }
        });
        self.storage_page.confirm = confirm;
        if let Some(path) = folder { open(&path, &mut self.error_dialog); }
        if let Some(group) = selected {
            self.working = true;
            self.status = self.tr("Verificando e removendo backups…", "Checking and deleting backups…", "Verificando y eliminando copias…").to_owned();
            let tx = self.tx.clone();
            thread::spawn(move || {
                let (removed, skipped) = group.clear();
                let _ = tx.send(WorkerEvent::BackupsCleaned(removed, skipped));
            });
        }
    }
    fn draw_storage_saves(&mut self, ui: &mut egui::Ui, idle: bool) {
        let pal = self.pal;
        let rows=self.library_rows();
        style::card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::caps_accent(&pal, &self.tr_source("Saves and maintenance")));
            ui.label(style::body(&pal, &self.tr_source("Export a copy of saves, import with confirmation, or manage caches individually. Write actions require the game to be closed.")));
            if rows.is_empty() { ui.label(self.tr_source("No project registered.")); }
            for row in rows {
                ui.push_id(&row.key, |ui| {
                    ui.separator();
                    let install=&row.record;
                    ui.label(RichText::new(format!("{} · {} · {}", row.project.label(), install.version, install.gpu.label())).color(pal.text_primary));
                    let profile=ops::profile_dir_readonly(install);
                    let entry=project_registry::get(row.project);
                    self.draw_save_actions(ui,&profile,install,idle && install.path.is_dir() && !row.engine.as_ref().is_some_and(|r|r.linked),
                        entry.is_none_or(|e|e.supports_save_management),entry.is_none_or(|e|e.supports_cache_management));
                    let Some(record)=row.engine else{return};
                    ui.horizontal_wrapped(|ui| {
                        let exe = record.executable.is_file();
                        let core = record.executable.parent().is_some_and(|p| p.join("D3D12/D3D12Core.dll").is_file());
                        ui.label(RichText::new(self.tr_source(if exe { "Executable found" } else { "Executable missing" })).color(if exe { pal.success } else { pal.warning }));
                        ui.label(RichText::new(self.tr_source(if core { "D3D12Core.dll found" } else { "D3D12Core.dll not found next to the engine" })).color(if core { pal.success } else { pal.warning }));
                        if style::button_dense(ui, &pal, &self.tr_source("Prepare dependencies"), BtnKind::Secondary, Icon::Gear, cfg!(windows) && idle && exe && !record.linked && external_engine_record_gpu(&record).is_some_and(|g| g != GpuVendor::Unknown)).clicked() {
                            let root = storage_layout::engine_root(&self.config.install_root, &record).to_path_buf();
                            let gpu = external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown);
                            let logs = storage_layout::engine_dir(&root, "logs", &record, gpu);
                            let record = record.clone();
                            let tx = self.tx.clone();
                            let success_template = self.tr_source("Preparation of dependencies for {project} is complete.");
                            self.working = true;
                            self.status = self.tr_source("Preparing project dependencies...");
                            thread::spawn(move || {
                                let project_name = record.project.label().to_owned();
                                let result = integrations::runtimes::prepare(record.project, &record.executable, gpu, &logs, &root, None)
                                    .map(|_| success_template.replace("{project}", &project_name)).map_err(|err| format!("{err:#}"));
                                let _ = tx.send(WorkerEvent::ConfigureFinished(result));
                            });
                        }
                    });
                });
            }
        });
    }
    fn draw_save_actions(&mut self, ui: &mut egui::Ui, profile: &Path, record: &Installation, idle: bool, supported: bool, cache: bool) {
        let pal = self.pal;
        let has_save = self.has_saves.get(&record.id).copied().unwrap_or(false);
        ui.add(egui::Label::new(RichText::new(display_path(profile)).font(style::mono(10.5)).color(pal.text_secondary)).wrap());
        if let Some((bytes, errors)) = self.storage_page.save_usage.get(profile).copied() {
            let partial = if errors > 0 { self.tr_source(" (partial read)") } else { String::new() };
            let storage_label = self.tr_source("Saves + storage: {size}{partial}")
                .replace("{size}", &format_bytes(bytes))
                .replace("{partial}", &partial);
            ui.label(RichText::new(storage_label).color(pal.text_secondary));
        }
        ui.horizontal_wrapped(|ui| {
            if style::button_dense(ui, &pal, &self.tr_source("Open data"), BtnKind::Ghost, Icon::Folder, supported && profile.is_dir()).clicked() { open(profile, &mut self.error_dialog); }
            if let Some(export) = self.library_menu(ui, &record.id, false, idle && supported, has_save,
                self.tr("SAVES", "SAVES", "PARTIDAS")) {
                self.choose_save_transfer(record, export);
            }
            if cache && style::button_dense(ui, &pal, &self.tr_source("Manage cache"), BtnKind::Secondary, Icon::Trash, idle).clicked() { self.open_cache_dialog(record); }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_are_not_double_counted() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Ports");
        fs::create_dir_all(root.join("AMD/VODKA")).unwrap();
        fs::write(root.join("AMD/VODKA/file"), [0; 17]).unwrap();
        let row = measure(root, 2);
        assert_eq!(row.bytes, 17);
        assert_eq!(row.children[Path::new("AMD")], 17);
        assert_eq!(row.children[Path::new("AMD/VODKA")], 17);
    }
}

#[test]
fn storage_counts_managed_bytes_without_including_manual_exports() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join(storage_layout::SAVE_BACKUPS);
    let release = base.join("AMD/Project-Kovak/v0.8.0");
    let folder = "auto-v2-20261218-012258-888026-during";
    let path = release.join(folder);
    fs::create_dir_all(path.join(SAVE_PROFILE).join("saves")).unwrap();
    fs::write(path.join(SAVE_PROFILE).join("saves/slot"), b"progress").unwrap();
    let manifest = serde_json::json!({
        "format":"RunnerAuto-save-rotating-v2", "folder":folder, "phase":"during",
        "sha256":{"saves/slot":hex::encode(Sha256::digest(b"progress"))}
    }).to_string();
    fs::write(path.join("manifest.json"), &manifest).unwrap();
    fs::write(release.join("manual.zip"), b"manual").unwrap();
    let mut roots = scan(vec![root.path().to_owned()], None);
    let group = roots[0].automatic.pop().unwrap();
    assert_eq!(group.count(), 1);
    assert_eq!(group.bytes, manifest.len() as u64 + 8);
    assert_eq!(group.clear(), (1, 0));
    assert!(release.join("manual.zip").exists());
    assert!(scan(vec![root.path().to_owned()], None)[0].automatic.is_empty());
}
