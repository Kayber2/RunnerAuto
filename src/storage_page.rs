//! Inventário de armazenamento sob demanda; não cria diretórios durante a medição.
use super::*;

const CATEGORIES: [(&str, &str, &str, &str); 7] = [
    ("ports", "Ports e SDKs", "Ports and SDKs", "Ports y SDKs"),
    ("Download", "Downloads", "Downloads", "Descargas"),
    ("data", "Dados dos jogos", "Game data", "Datos de juegos"),
    ("cache", "Caches", "Caches", "Cachés"),
    ("logs", "Logs", "Logs", "Registros"),
    ("Backup-Preset", "Backup de presets", "Preset backups", "Copias de presets"),
    ("Backup-Save", "Backup de saves", "Save backups", "Copias de partidas"),
];

#[derive(Default)]
pub(super) struct State {
    roots: Vec<PathBuf>,
    scans: Vec<RootScan>,
    worker: Option<Receiver<(Vec<RootScan>, HashMap<PathBuf, (u64, usize)>)>>,
    save_usage: HashMap<PathBuf, (u64, usize)>,
    message: String,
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
        let categories = CATEGORIES.iter().map(|(name, _, _, _)| {
            measure(path.join(name), if *name == "Download" { 4 } else { 3 })
        }).collect();
        RootScan { disk: ops::disk_space(&path), path, categories, config_only: false }
    }).collect();
    if let Some(path) = config_dir {
        result.push(RootScan { disk: ops::disk_space(&path), categories: vec![measure(path.clone(), 1)], path, config_only: true });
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
        ui.add(egui::Label::new(RichText::new(self.config.install_root.display().to_string()).font(style::mono(12.0)).color(pal.text_primary)).wrap());
        ui.horizontal_wrapped(|ui| {
            if style::button_dense(ui, &pal, &self.tr_source("Open folder"), BtnKind::Secondary, Icon::Folder, self.config.install_root.is_dir()).clicked() { open(&self.config.install_root, &mut self.error_dialog); }
            #[cfg(windows)]
            if let Some(base) = directories::BaseDirs::new() {
                let path = base.config_dir().join("RunnerAuto");
                if path.is_dir() &&
                    style::button_dense(ui, &pal, "Roaming / RunnerAuto", BtnKind::Ghost, Icon::Folder, true).clicked() { open(&path, &mut self.error_dialog); }
            }
        });
        if refresh && self.storage_page.worker.is_none() {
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
                    ui.add(egui::Label::new(root.path.display().to_string()).wrap());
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
                                                ui.label(format!("{} · {}", rel.display(), format_bytes(*size)));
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
        self.draw_storage_saves(ui, idle);
    }
    fn draw_storage_saves(&mut self, ui: &mut egui::Ui, idle: bool) {
        let pal = self.pal;
        let local = self.config.installations.clone();
        let engines = self.config.external_engine_installations.clone();
        style::card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::caps_accent(&pal, &self.tr_source("Saves and maintenance")));
            ui.label(style::body(&pal, &self.tr_source("Export a copy of saves, import with confirmation, or manage caches individually. Write actions require the game to be closed.")));
            if local.is_empty() && engines.is_empty() { ui.label(self.tr_source("No port registered.")); }
            for (index, record) in local.iter().enumerate() {
                ui.push_id(&record.id, |ui| {
                    ui.separator();
                    ui.label(RichText::new(format!("{} · {} · {}", record.project.label(), record.version, record.gpu.label())).color(pal.text_primary));
                    let profile = ops::profile_dir_readonly(record);
                    self.draw_save_actions(ui, &profile, &record.id, idle && record.path.is_dir(), true, Some(index), None);
                });
            }
            for record in engines {
                let id = external_engine_key(&record);
                ui.push_id(&id, |ui| {
                    ui.separator();
                    ui.label(RichText::new(format!("{} · {} · {}", record.project.label(), record.version, external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown).label())).color(pal.text_primary));
                    let install = external_engine_as_installation(&record, &self.config.install_root);
                    let profile = ops::profile_dir_readonly(&install);
                    let save_supported = project_registry::get(record.project).is_some_and(|i| i.supports_save_management);
                    let cache_supported = project_registry::get(record.project).is_some_and(|i| i.supports_cache_management);
                    self.draw_save_actions(ui, &profile, &id, idle && !record.linked && record.path.is_dir(), save_supported, None, Some(&record));
                    ui.horizontal_wrapped(|ui| {
                        let exe = record.executable.is_file();
                        let core = record.executable.parent().is_some_and(|p| p.join("D3D12/D3D12Core.dll").is_file());
                        ui.label(RichText::new(self.tr_source(if exe { "Executable found" } else { "Executable missing" })).color(if exe { pal.success } else { pal.warning }));
                        ui.label(RichText::new(self.tr_source(if core { "D3D12Core.dll found" } else { "D3D12Core.dll not found next to the engine" })).color(if core { pal.success } else { pal.warning }));
                        if cache_supported && style::button_dense(ui, &pal, &self.tr_source("Manage cache"), BtnKind::Secondary, Icon::Trash, idle && !record.linked).clicked() { self.open_engine_cache_dialog(&record); }
                        if style::button_dense(ui, &pal, &self.tr_source("Prepare dependencies"), BtnKind::Secondary, Icon::Gear, cfg!(windows) && idle && exe && !record.linked && external_engine_record_gpu(&record).is_some_and(|g| g != GpuVendor::Unknown)).clicked() {
                            let root = storage_layout::engine_root(&self.config.install_root, &record).to_path_buf();
                            let gpu = external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown);
                            let logs = storage_layout::engine_dir(&root, "logs", &record, gpu);
                            let record = record.clone();
                            let tx = self.tx.clone();
                            let success_template = self.tr_source("Preparation of dependencies for {project} is complete.");
                            self.working = true;
                            self.status = self.tr_source("Preparing port dependencies...");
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
    fn draw_save_actions(&mut self, ui: &mut egui::Ui, profile: &Path, id: &str, idle: bool, supported: bool, index: Option<usize>, engine: Option<&ExternalEngineInstallation>) {
        let pal = self.pal;
        let has_save = self.has_saves.get(id).copied().unwrap_or(false);
        ui.add(egui::Label::new(RichText::new(profile.display().to_string()).font(style::mono(10.5)).color(pal.text_secondary)).wrap());
        if let Some((bytes, errors)) = self.storage_page.save_usage.get(profile).copied() {
            let partial = if errors > 0 { self.tr_source(" (partial read)") } else { String::new() };
            let storage_label = self.tr_source("Saves + storage: {size}{partial}")
                .replace("{size}", &format_bytes(bytes))
                .replace("{partial}", &partial);
            ui.label(RichText::new(storage_label).color(pal.text_secondary));
        }
        ui.horizontal_wrapped(|ui| {
            if style::button_dense(ui, &pal, &self.tr_source("Open data"), BtnKind::Ghost, Icon::Folder, supported && profile.is_dir()).clicked() { open(profile, &mut self.error_dialog); }
            if style::button_dense(ui, &pal, &self.tr_source("Export save"), BtnKind::Secondary, Icon::Save, idle && supported && has_save).clicked() {
                if let Some(dest) = rfd::FileDialog::new().pick_folder() {
                    if let Some(i) = index { self.start_export_save(i, dest); }
                    else if let Some(r) = engine { self.start_export_engine_save(r.clone(), dest); }
                }
            }
            if style::button_dense(ui, &pal, &self.tr_source("Import save"), BtnKind::Secondary, Icon::Install, idle && supported).clicked() {
                if let Some(source) = rfd::FileDialog::new().pick_folder() { self.import_dialog = Some((id.to_owned(), source)); }
            }
            if index.is_some() && style::button_dense(ui, &pal, &self.tr_source("Manage cache"), BtnKind::Secondary, Icon::Trash, idle).clicked() { self.open_cache_dialog(id); }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_are_not_double_counted() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("ports");
        fs::create_dir_all(root.join("AMD/VODKA")).unwrap();
        fs::write(root.join("AMD/VODKA/file"), [0; 17]).unwrap();
        let row = measure(root, 2);
        assert_eq!(row.bytes, 17);
        assert_eq!(row.children[Path::new("AMD")], 17);
        assert_eq!(row.children[Path::new("AMD/VODKA")], 17);
    }
}
