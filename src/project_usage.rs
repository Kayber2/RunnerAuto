//! Logical file sizes for one catalog project across its managed releases.
//! The scanner is read-only. No global driver cache, linked game tree or shared SDK.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Cache,
    Game,
    Data,
    Project,
    Logs,
    Download,
    Save,
    Preset,
    Benchmarks,
}
use Kind::*;
const KINDS: [Kind; 9] = [Cache, Game, Data, Project, Logs, Download, Save, Preset, Benchmarks];

impl Kind {
    pub(super) fn label(self, app: &RunnerAutoApp) -> &'static str {
        match self {
            Benchmarks => app.tr("Benchmarks · geral", "Benchmarks · all projects", "Benchmarks · todos"),
            Cache => app.tr("Cache", "Cache", "Caché"),
            Game => app.tr("Cache do jogo", "Game cache", "Caché del juego"),
            Data => app.tr("Data", "Data", "Datos"),
            Project => app.tr("Projeto", "Project", "Proyecto"),
            Logs => app.tr("Logs", "Logs", "Registros"),
            Download => app.tr("Download", "Download", "Descarga"),
            Save => app.tr("Backup > Save", "Backup > Save", "Copia > Partida"),
            Preset => app.tr("Backup > Preset", "Backup > Preset", "Copia > Preajuste"),
        }
    }
}
#[derive(Default, Clone, Copy)]
pub(super) struct Usage {
    sizes: [u64; 9],
    pub partial: bool,
}
impl Usage {
    pub(super) fn total(self) -> u64 {
        self.sizes.into_iter().fold(0, u64::saturating_add)
    }
    pub(super) fn sorted(self) -> [(Kind, u64); 9] {
        let mut rows = KINDS.map(|k| (k, self.sizes[k as usize]));
        rows.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        rows
    }
}
pub(super) fn size(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1048576 {
        format!("{:.1} KB", n as f64 / 1024.)
    } else {
        format_bytes(n)
    }
}
#[derive(Default)]
struct Scan {
    seen: HashSet<PathBuf>,
    usage: Usage,
}
impl Scan {
    fn add(&mut self, path: &Path, kind: Kind) {
        match path.try_exists() {
            Ok(false) => return,
            Err(_) => {
                self.usage.partial = true;
                return;
            }
            _ => {}
        }
        if recovery::check(path).is_err() {
            self.usage.partial = true;
            return;
        }
        let mut stack = vec![(path.to_owned(), kind)];
        while let Some((folder, bucket)) = stack.pop() {
            if !is_plain_layout_directory(&folder) {
                self.usage.partial = true;
                continue;
            }
            let Ok(key) = fs::canonicalize(&folder) else {
                self.usage.partial = true;
                continue;
            };
            if !self.seen.insert(key) {
                continue;
            }
            let Ok(entries) = fs::read_dir(folder) else {
                self.usage.partial = true;
                continue;
            };
            for entry in entries {
                let Ok(entry) = entry else {
                    self.usage.partial = true;
                    continue;
                };
                let Ok(ty) = entry.file_type() else {
                    self.usage.partial = true;
                    continue;
                };
                if ty.is_symlink() {
                    continue;
                }
                if ty.is_dir() {
                    let next = if bucket == Project {
                        match entry
                            .file_name()
                            .to_string_lossy()
                            .to_ascii_lowercase()
                            .as_str()
                        {
                            "cache" | "shader_cache" => Game,
                            "logs" => Logs,
                            "data" => Data,
                            _ => Project,
                        }
                    } else {
                        bucket
                    };
                    stack.push((entry.path(), next));
                } else if ty.is_file() {
                    let Ok(meta) = entry.metadata() else {
                        self.usage.partial = true;
                        continue;
                    };
                    #[cfg(windows)]
                    {
                        use std::os::windows::fs::MetadataExt;
                        if meta.file_attributes() & 0x400 != 0 {
                            continue;
                        }
                    }
                    let bytes = &mut self.usage.sizes[bucket as usize];
                    *bytes = bytes.saturating_add(meta.len());
                }
            }
        }
    }
    fn root(&mut self, root: &Path, card: HomeProjectCard, slug: &str) {
        if !root.is_absolute() {
            self.usage.partial = true;
            return;
        }
        for gpu in [
            GpuVendor::Amd,
            GpuVendor::Nvidia,
            GpuVendor::Intel,
            GpuVendor::Unknown,
        ] {
            let group = storage_layout::group(gpu);
            for (category, kind) in [
                ("Cache", Cache),
                (recovery::CACHE, Cache),
                ("Data", Data),
                ("Logs", Logs),
                ("Download/ports", Download),
                (storage_layout::SAVE_BACKUPS, Save),
                (storage_layout::PRESET_BACKUPS, Preset),
            ] {
                self.add(&root.join(category).join(group).join(slug), kind);
            }
            let ports = root.join("Ports").join(group);
            let linux=root.join("Ports/Linux").join(group);
            self.add(&linux.join(slug),Project);
            self.add(&linux.join(".runnerauto-rollback").join(slug),Project);
            if card.is_external_engine() {
                self.add(&ports.join(slug), Project);
            } else {
                for os in ["Windows", "Linux"] {
                    let suffix = if gpu == GpuVendor::Unknown {
                        "GPU"
                    } else {
                        group
                    };
                    let name = format!("{slug}-{os}-{suffix}");
                    self.add(&ports.join(&name), Project);
                    self.add(&ports.join(".runnerauto-rollback").join(name), Project);
                }
            }
        }
        for (category, kind) in [("Data", Data), ("Cache", Cache), ("Logs", Logs)] {
            self.add(&root.join(category).join(slug), kind);
        }
    }
}
pub(super) fn measure(config: &UserConfig, card: HomeProjectCard) -> Usage {
    // Shared by all projects, counted once for the current installation root.
    let mut scan=Scan::default();
    scan.add(&monitor::folder(config),Benchmarks);
    if card==HomeProjectCard::PengVIn {
        if let Some(p)=&config.pengvin.executable {
            if p.ends_with("PengVIn/current/pengvin"){
                if let Some(base)=p.ancestors().nth(2){scan.add(&base.canonicalize().unwrap_or_else(|_|base.into()),Project);}
            }else{scan.add(p,Project);}
        }
        return scan.usage;
    }
    let Some(slug) = card
        .larp_kind()
        .map(ProjectKind::slug)
        .or_else(|| card.engine_slug())
    else {
        return scan.usage;
    };
    let mut roots = vec![config.install_root.clone()];
    roots.extend(config.recovery_roots.iter().cloned());
    roots.extend(config.installations.iter().map(|r| r.install_root.clone()));
    roots.extend(
        config
            .external_engine_installations
            .iter()
            .filter(|e| !e.linked)
            .map(|e| storage_layout::engine_root(&config.install_root, e).to_owned()),
    );
    roots.sort();
    roots.dedup();
    for root in roots {
        scan.root(&root, card, slug)
    }
    // A migration may have preserved a second copy with a legacy suffix.
    // Only include registered installations, never an entire library root.
    for record in config
        .installations
        .iter()
        .filter(|r| Some(r.project) == card.larp_kind())
    {
        if record.path != record.install_root
            && record.path.starts_with(&record.install_root)
            && record.path.join("runnerauto.json").is_file()
        {
            scan.add(&record.path, Project);
        }
    }
    for engine in config
        .external_engine_installations
        .iter()
        .filter(|e| e.project == card)
    {
        let r = external_engine_as_installation(engine, &config.install_root);
        if !engine.linked
            && r.path.starts_with(
                r.install_root
                    .join("Ports")
                    .join(storage_layout::group(r.gpu))
                    .join(slug),
            )
        {
            scan.add(&r.path, Project);
        } else if engine.linked {
            for (name, kind) in [
                ("cache", Game),
                ("shader_cache", Game),
                ("data", Data),
                ("logs", Logs),
            ] {
                scan.add(&r.path.join(name), kind);
            }
        }
        if matches!(
            card,
            HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak
        ) {
            if card == HomeProjectCard::SherexAmd {
                for (_, path, system) in ops::cache_targets(&r) {
                    if !system {
                        scan.add(&path, Game)
                    }
                }
            }
            let profile = ops::profile_dir_readonly(&r);
            scan.add(&profile, Data);
        }
    }
    scan.usage
}
impl RunnerAutoApp {
    pub(super) fn ensure_disk_scan(&mut self) {
        let card = self.selected_home_project;
        if self.disk_project != Some(card) {
            self.disk_project = Some(card);
            self.disk = None;
        }
        if self.game_workload_active() || self.disk_scanning || self.working {
            return;
        }
        if self.disk.is_some()
            && !self.disk_dirty
            && self.disk_checked.elapsed() < DISK_RESCAN_AFTER
        {
            return;
        }
        self.disk_scanning = true;
        self.disk_dirty = false;
        let config = self.config.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkerEvent::DiskScanned(card, measure(&config, card)));
        });
    }
    pub(super) fn accept_usage(&mut self, card: HomeProjectCard, usage: Usage) {
        self.disk_scanning = false;
        if self.selected_home_project == card && self.disk_project == Some(card) && !self.disk_dirty
        {
            self.disk = Some(usage);
            self.disk_checked = Instant::now();
        }
    }
}
impl RunnerAutoApp {
    pub(super) fn draw_project_usage(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let label = self.tr("Armazenamento", "Storage", "Almacenamiento");
        let arrow = if self.storage_open { "▴" } else { "▾" };
        let total = self
            .disk
            .map(|u| size(u.total()))
            .unwrap_or_else(|| "…".to_string());
        let title = format!("{}  {total}  {arrow}", label.to_uppercase());
        if ui
            .add(
                egui::Button::new(
                    RichText::new(title)
                        .font(style::mono(style::FS_11))
                        .color(pal.text_secondary),
                )
                .frame(false),
            )
            .clicked()
        {
            self.storage_open = !self.storage_open;
            if self.storage_open && self.disk.is_some() && !self.disk_scanning {
                self.disk_dirty = true;
                ui.ctx().request_repaint();
            }
        }
        if !self.storage_open {
            return;
        }
        ui.add_space(style::SP_SM);
        ui.label(
            RichText::new(self.selected_home_project.label())
                .font(style::sans_medium(13.))
                .color(pal.success),
        );
        if self.disk_scanning {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        let Some(usage) = self.disk else {
            let msg = if self.disk_scanning {
                self.tr(
                    "Calculando tamanhos…",
                    "Calculating sizes…",
                    "Calculando tamaños…",
                )
            } else {
                self.tr("Cálculo pausado", "Calculation paused", "Cálculo en pausa")
            };
            ui.label(style::body(&pal, msg));
            return;
        };
        let total = usage.total();
        for (kind, bytes) in usage.sorted() {
            home_panels::kv_line(
                ui,
                &pal,
                kind.label(self),
                &size(bytes),
                if bytes == 0 {
                    pal.text_disabled
                } else {
                    pal.text_primary
                },
            );
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 1., pal.text_disabled.gamma_multiply(0.18));
            if bytes > 0 {
                let mut fill = rect;
                fill.set_width((rect.width() * bytes as f32 / total as f32).max(1.));
                ui.painter().rect_filled(fill, 1., pal.success);
            }
        }
        if usage.partial {
            ui.label(
                RichText::new(self.tr(
                    "Total parcial. Alguns arquivos não puderam ser lidos.",
                    "Partial total. Some files could not be read.",
                    "Total parcial. No se pudieron leer algunos archivos.",
                ))
                .color(pal.warning),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn write(root: &Path, dir: &str, n: usize) {
        let path = root.join(dir);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("f"), vec![0; n]).unwrap()
    }
    #[test]
    fn benchmarks_folder_is_global_including_pengvin() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg=UserConfig{install_root:tmp.path().into(),..Default::default()};
        write(tmp.path(),"Monitor/FPS/AMD",1700);
        write(tmp.path(),"Monitor/FPS/NVIDIA",23);
        write(tmp.path(),"Monitor/Other",999);
        for card in [HomeProjectCard::PengVIn,HomeProjectCard::LarpCity] {
            let u=measure(&cfg,card);
            assert_eq!(u.sizes[Benchmarks as usize],1723);
            assert_eq!(u.total(),1723);
        }
    }
    #[test]
    fn groups_all_versions_and_avoids_other_projects_and_nested_duplicates() {
        let root = tempfile::tempdir().unwrap();
        let p = root.path();
        let cfg = UserConfig {
            install_root: p.into(),
            recovery_roots: vec![p.into()],
            ..Default::default()
        };
        for (dir, n) in [
            ("Ports/AMD/JAXE/v1", 10),
            ("Ports/AMD/JAXE/v2", 11),
            ("Ports/AMD/JAXE/v2/cache", 2),
            ("Ports/AMD/JAXE/v1/shader_cache", 5),
            ("Ports/AMD/JAXE/v1/data", 2),
            ("Data/AMD/JAXE/v2", 3),
            ("Cache/AMD/JAXE/v1", 3),
            ("Cache/Preserved/AMD/JAXE/v2", 1),
            ("Logs/AMD/JAXE/v2", 6),
            ("Download/ports/AMD/JAXE/v2", 9),
            ("Backup/Save/AMD/JAXE/v2", 8),
            ("Backup/Preset/AMD/JAXE/v1", 1),
            ("Data/AMD/VODKA/v2", 100),
            ("Logs", 500),
            ("Ports/AMD/JAXE2", 60),
        ] {
            write(p, dir, n)
        }
        let u = measure(&cfg, HomeProjectCard::Jaxe);
        assert!(!u.partial);
        assert_eq!(u.sizes, [4, 7, 5, 21, 6, 9, 8, 1, 0]);
        assert_eq!(u.total(), 61);
        assert_eq!(u.sorted().map(|(_, b)| b), [21, 9, 8, 7, 6, 5, 4, 1, 0]);
        assert_eq!(measure(&cfg, HomeProjectCard::Vodka).total(), 100);
    }
    #[test]
    fn native_history_and_other_drives_stay_with_the_right_project() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let cfg = UserConfig {
            install_root: a.path().into(),
            recovery_roots: vec![b.path().into()],
            ..Default::default()
        };
        write(a.path(), "Ports/AMD/LarpCity-Windows-AMD", 4);
        write(a.path(), "Ports/AMD/LarpCity-Windows-AMD/bin/logs", 6);
        write(
            a.path(),
            "Ports/AMD/.runnerauto-rollback/LarpCity-Windows-AMD/snapshot",
            10,
        );
        write(a.path(), "Ports/AMD/LarpCityNeo-Windows-AMD", 200);
        write(b.path(), "Backup/Save/AMD/LarpCity/v1", 20);
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            b.path(),
            a.path().join("Ports/AMD/LarpCity-Windows-AMD/link"),
        )
        .unwrap();
        assert_eq!(
            measure(&cfg, HomeProjectCard::LarpCity).sizes,
            [0, 0, 0, 14, 6, 0, 20, 0, 0]
        );
    }
    #[test]
    fn registered_migration_copy_is_included_once() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let name = "Ports/AMD/LarpCity-Windows-AMD-legacy-2";
        write(root, name, 17);
        let record = Installation {
            id: "legacy2".into(),
            project: ProjectKind::LarpCity,
            version: "v1".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            path: root.join(name),
            install_root: root.into(),
            installed_at: String::new(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        };
        ops::write_marker(&record);
        let expected = 17
            + fs::metadata(record.path.join("runnerauto.json"))
                .unwrap()
                .len();
        let cfg = UserConfig {
            install_root: root.into(),
            installations: vec![record.clone(), record],
            ..Default::default()
        };
        assert_eq!(measure(&cfg, HomeProjectCard::LarpCity).total(), expected);
        assert_eq!(measure(&cfg, HomeProjectCard::LarpNeo).total(), 0);
    }
    #[test]
    fn switching_cards_rejects_late_scan_and_renders_sorted_sizes() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: tmp.path().into(),
                ..Default::default()
            },
            false,
        );
        app.storage_open = true;
        for card in HomeProjectCard::ALL {
            app.selected_home_project = card;
            app.disk_project = Some(card);
            app.disk = None;
            app.disk_dirty = false;
            app.accept_usage(HomeProjectCard::LegacyUnsupported, Usage::default());
            assert!(app.disk.is_none());
            app.accept_usage(
                card,
                Usage {
                    sizes: [1, 2, 3, 4, 5, 6, 7, 8, 9],
                    partial: false,
                },
            );
            for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
                app.locale = locale;
                let output = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(326.);
                        app.draw_project_usage(ui);
                    });
                });
                let labels: Vec<_> = output
                    .shapes
                    .into_iter()
                    .filter_map(|s| {
                        if let egui::Shape::Text(t) = s.shape {
                            Some(t.galley.text().to_owned())
                        } else {
                            None
                        }
                    })
                    .collect();
                assert!(labels[0].contains("45 B"));
                assert_eq!(labels[1], card.label());
                for (i, k) in KINDS.iter().rev().enumerate() {
                    assert_eq!(labels[2 + 2 * i], k.label(&app).to_uppercase());
                }
            }
        }
    }
}
