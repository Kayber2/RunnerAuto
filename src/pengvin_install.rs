use super::*;
use std::io::{BufRead, BufReader};
const ESTIMATE: u64 = 8 * 1024 * 1024 * 1024;

impl RunnerAutoApp {
    pub(crate) fn pengvin_destination(&mut self, operation: Operation) {
        if !self.config.pengvin.linked() {
            if let Some(path) = detect(&self.config.install_root) {
                let previous=self.config.pengvin.clone();
                self.config.pengvin.skip_detection=false;
                self.config.pengvin.executable=Some(path);
                if let Err(e)=save_config_checked(&self.config){self.config.pengvin=previous;self.error_dialog=Some(e.to_string());}
                return;
            }
        }
        let preferred = self.config.install_root.clone();
        let mut drives = ops::available_drives(&preferred);
        drives.sort_by_key(|d| {
            std::cmp::Reverse((
                d.writable && d.free >= ESTIMATE,
                d.install_root == preferred,
                d.free,
            ))
        });
        let Some(selected_root) = drives.first().map(|d| d.install_root.clone()) else {
            self.error_dialog = Some(
                self.tr(
                    "Nenhum destino disponível.",
                    "No destination available.",
                    "No hay destinos disponibles.",
                )
                .into(),
            );
            return;
        };
        self.retry_action = None;
        self.install_location_dialog = Some(InstallLocationDialog {
            operation,
            request: InstallRequest::PengVIn,
            title: "PengVIn".into(),
            version: "Radicle · main".into(),
            package_size: 0,
            update_existing: false,
            drives,
            selected_root,
            required_bytes: ESTIMATE,
            custom_error: String::new(),
        });
    }

    pub(crate) fn begin_pengvin(&mut self, root: PathBuf) {
        if self.working || self.game_workload_active() { return; }
        self.retry_action = Some(RetryAction::InstallPengvin(root.clone()));
        self.pengvin_activity = Some((std::time::Instant::now(), String::new()));
        self.working = true;
        self.installing = true;
        self.install_steps.clear();
        self.progress = None;
        let locale = self.locale;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = install(&root, locale, &tx).map(|path|(path,root)).map_err(|e| format!("RA-PENG-INSTALL\n{e:#}"));
            let _ = tx.send(WorkerEvent::PengVInFinished(result));
        });
    }
    pub(crate) fn complete_pengvin(&mut self, result: std::result::Result<(PathBuf,PathBuf), String>) {
        self.pengvin_activity = None;
        self.working = false;
        self.installing = false;
        self.progress = None;
        match result {
            Err(e) => {
                self.status = self
                    .tr(
                        "Falha na instalação do PengVIn.",
                        "PengVIn installation failed.",
                        "Error de instalación de PengVIn.",
                    )
                    .into();
                self.error_dialog = Some(e);
            }
            Ok((path,root)) => {
                self.retry_action = None;
                let skipped=std::mem::take(&mut self.config.pengvin.skip_detection);
                let old_root=self.config.pengvin.library_root.replace(root);
                let old = self.config.pengvin.executable.replace(path.clone());
                if let Err(e) = save_config_checked(&self.config) {
                    self.config.pengvin.executable = old;
                    self.config.pengvin.library_root=old_root;
                    self.config.pengvin.skip_detection=skipped;
                    self.error_dialog = Some(e.to_string());
                    return;
                }
                self.disk_dirty = true;
                self.finish_package("PengVIn", "Radicle", &path, Some(HomeProjectCard::PengVIn));
            }
        }
    }
}
fn install(root: &Path, locale: UiLocale, tx: &Sender<WorkerEvent>) -> Result<PathBuf> {
    install_step(tx, InstallStage::Destination, false);
    validate_install_destination(root, ESTIMATE)?;
    let root = root.canonicalize()?;
    let download = root.join("Download/ports/AMD/PengVIn/main");
    removal::download_preflight(&root, &download)?;
    fs::create_dir_all(&download)?;
    let temp = tempfile::Builder::new()
        .prefix(".pengvin-")
        .tempdir_in(&download)?;
    let log_dir = root.join("Logs/PengVIn");
    fs::create_dir_all(&log_dir)?;
    let log = log_dir.join(format!(
        "install-{}.log",
        chrono::Utc::now().timestamp_micros()
    ));
    let output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&log)?;
    let mut child = Command::new("bash")
        .args([
            "-c",
            include_str!("../scripts/pengvin-linux.sh"),
            "pengvin-install",
        ])
        .arg(&root)
        .arg(temp.path())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(output)
        .spawn()?;
    let mut current = InstallStage::Destination;
    let mut step = String::new();
    for line in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        if let Some(name) = line.strip_prefix("cargo:") {
            let _ = tx.send(WorkerEvent::PengVInCrate(name.chars().take(40).collect()));
            continue;
        }
        let next = match line.as_str() {
            "tools" => InstallStage::Runtime("Git · Distrobox · Rust".into()),
            "radicle" => InstallStage::Runtime("Radicle · SSH".into()),
            "identity" => InstallStage::Runtime(
                i18n::tr(
                    locale,
                    "Autenticação Radicle · confira o terminal",
                    "Radicle authentication · check the terminal",
                    "Autenticación Radicle · revisa la terminal",
                )
                .into(),
            ),
            "clone" => InstallStage::Download,
            "build" => InstallStage::Runtime("PengVIn · Cargo / Distrobox".into()),
            "verify" => InstallStage::ActivateVersion,
            _ => continue,
        };
        step = line;
        install_step(tx, current, true);
        current = next;
        install_step(tx, current.clone(), false);
    }
    let status = child.wait()?;
    if !status.success() {
        let hint = match step.as_str() {
            "tools" => i18n::tr(
                locale,
                "Confira Git, curl, OpenSSH e Distrobox no sistema.",
                "Check Git, curl, OpenSSH and Distrobox on the host.",
                "Comprueba Git, curl, OpenSSH y Distrobox en el sistema.",
            ),
            "radicle" => i18n::tr(
                locale,
                "Falha no download ou na verificação do Radicle.",
                "Radicle download or verification failed.",
                "Falló la descarga o verificación de Radicle.",
            ),
            "identity" => i18n::tr(
                locale,
                "Conclua rad auth e inicie o nó com rad node start.",
                "Complete rad auth and run rad node start.",
                "Completa rad auth y ejecuta rad node start.",
            ),
            "clone" => i18n::tr(
                locale,
                "O Radicle não conseguiu baixar o projeto. Confira a conexão com os pares.",
                "Radicle could not fetch the project. Check peer connectivity.",
                "Radicle no pudo descargar el proyecto. Comprueba la conexión con los pares.",
            ),
            _ => i18n::tr(
                locale,
                "Confira o log de compilação e o Distrobox.",
                "Check the build log and Distrobox.",
                "Revisa el registro de compilación y Distrobox.",
            ),
        };
        anyhow::bail!("{hint}\n{status}\n{}\n{}", pengvin_runtime::tail(&log), log.display());
    }
    let path = detect(&root).ok_or_else(|| {
        anyhow::anyhow!(
            "{}\n{}",
            i18n::tr(
                locale,
                "Executável do PengVIn ausente após a compilação.",
                "PengVIn executable missing after build.",
                "Falta el ejecutable de PengVIn tras la compilación."
            ),
            log.display()
        )
    })?;
    install_step(tx, current, true);
    // Temporary checkout is removed on both success and failure by TempDir.
    // Prune empty containers after successful installation, without touching other files.
    drop(temp);
    for folder in download.ancestors().take(3) {
        let _ = fs::remove_dir(folder);
    }
    Ok(path)
}

pub(crate) fn detect(root: &Path) -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new();
    let mut bases = vec![root.join("Ports/Linux/AMD"), root.join("Ports/Linux")];
    if let Some(d) = dirs {
        bases.push(d.data_dir().to_owned());
        bases.push(d.home_dir().join(".local/share"));
    }
    let path = find_binary(bases)?;
    if let Err(e) = expose(root, &path) {
        eprintln!("PengVIn: {e:#}");
    }
    Some(path)
}

// Keep the native update channel and Distrobox data in their original location.
pub(crate) fn expose(root: &Path, binary: &Path) -> Result<()> {
    if !binary.ends_with("PengVIn/current/pengvin") || !root.is_dir() {
        return Ok(());
    }
    crate::pengvin::check_binary(binary)?;
    let source = binary.ancestors().nth(2).unwrap().canonicalize()?;
    let alias = storage_layout::linux_group(root, "AMD")?.join("PengVIn");
    if fs::symlink_metadata(&alias).is_err() {
        std::os::unix::fs::symlink(source, alias)?;
    }
    Ok(())
}

fn find_binary(bases: Vec<PathBuf>) -> Option<PathBuf> {
    bases
        .into_iter()
        .map(|base| base.join("PengVIn/current/pengvin"))
        .find(|path| crate::pengvin::check_binary(path).is_ok())
}

#[test]
fn distrobox_default_install_with_current_symlink() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join(".local/share");
    let target = home.join("PengVIn/bd66bed");
    fs::create_dir_all(&target).unwrap();
    std::os::unix::fs::symlink("bd66bed", home.join("PengVIn/current")).unwrap();
    let bases = vec![temp.path().join("Ports/Linux"), home.clone()];
    fs::write(target.join("pengvin"), b"invalid").unwrap();
    assert!(find_binary(bases.clone()).is_none());
    fs::copy("/bin/true", target.join("pengvin")).unwrap();
    assert_eq!(
        find_binary(bases),
        Some(home.join("PengVIn/current/pengvin"))
    );
}

#[test]
fn pengvin_relinks_automatically_on_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Games/RunnerAuto");
    let current = tmp.path().join(".local/share/PengVIn/current");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&current).unwrap();
    let exe = current.join("pengvin");
    fs::copy("/bin/true", &exe).unwrap();
    expose(&root, &exe).unwrap();
    let link = root.join("Ports/Linux/AMD/PengVIn/current/pengvin");
    assert_eq!(detect(&root).unwrap(), link);
    assert_eq!(link.canonicalize().unwrap(), exe);
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: root,
            ..Default::default()
        },
        false,
    );
    assert!(app.config.pengvin.linked());
    app.library_query = "pengvin".into();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.draw_installed(ui));
    });
    app.config.pengvin.executable = None;
    let second = RunnerAutoApp::new_with_config(&ctx, app.config.clone(), false);
    assert!(second.config.pengvin.linked());
}

// The CLI selects the last GUI profile when --profile is omitted.
fn paths() -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let dirs = directories::BaseDirs::new().context("RA-PENG-HOME")?;
    let cfg = dirs.config_dir().join("PengVIn");
    let file = cfg.join("config.toml");
    let doc = if file.try_exists()? {
        fs::read_to_string(file)?.parse::<toml::Table>()?
    } else {
        toml::Table::new()
    };
    let gui = cfg.join("gui.json");
    let prefs = if gui.try_exists()? {
        serde_json::from_slice::<serde_json::Value>(&fs::read(gui)?)?
    } else {
        serde_json::Value::Null
    };
    let profile = prefs["profile"]
        .as_str()
        .and_then(|name| doc.get("profile")?.get(name));
    let resolve = |key: &str, default: PathBuf| -> Result<PathBuf> {
        let val = profile
            .and_then(|p| p.get("paths")?.get(key))
            .or_else(|| doc.get("paths")?.get(key));
        let Some(v) = val else { return Ok(default) };
        let p = PathBuf::from(v.as_str().context("RA-PENG-CONFIG")?);
        let p = if let Ok(rest) = p.strip_prefix("~") {
            dirs.home_dir().join(rest)
        } else {
            p
        };
        anyhow::ensure!(
            p.is_absolute()
                && p.parent().is_some()
                && !p.components().any(|c| c == std::path::Component::ParentDir),
            "RA-PENG-CONFIG"
        );
        Ok(p)
    };
    Ok((
        resolve("saves", dirs.data_dir().join("PengVIn/saves"))?,
        resolve("cache", dirs.cache_dir().join("PengVIn"))?,
        resolve("deps", dirs.data_dir().join("PengVIn/deps"))?,
        resolve("logs", dirs.state_dir().unwrap_or(dirs.data_dir()).join("PengVIn/runs"))?,
    ))
}
// For the standard XDG cache directory the entire folder is disposable. For a
// user-selected directory, only known PengVIn cache subdirectories may be emptied.
fn pengvin_cache_targets(cache: &Path, default: &Path, protected: &[PathBuf]) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(cache.is_absolute() && cache.parent().is_some()
        && !cache.components().any(|c| matches!(c, std::path::Component::ParentDir)),
        "RA-PENG-CACHE-PATH");
    if !cache.try_exists()? { return Ok(Vec::new()); }
    anyhow::ensure!(is_plain_layout_directory(cache), "RA-PENG-CACHE-PATH");
    let root = cache.canonicalize()?;
    for keep in protected {
        let resolved = keep.canonicalize().unwrap_or_else(|_| keep.clone());
        anyhow::ensure!(!resolved.starts_with(&root), "RA-PENG-CACHE-PATH");
    }
    let mut targets = Vec::new();
    let candidates = if cache == default {
        vec![cache.to_path_buf()]
    } else {
        ["mesa", "shader-objects", "shaders"].iter().map(|name| cache.join(name)).collect()
    };
    for candidate in candidates {
        if !candidate.try_exists()? { continue; }
        anyhow::ensure!(is_plain_layout_directory(&candidate), "RA-PENG-CACHE-PATH");
        let path = candidate.canonicalize()?;
        anyhow::ensure!(path.starts_with(&root), "RA-PENG-CACHE-PATH");
        for keep in protected {
            let resolved = keep.canonicalize().unwrap_or_else(|_| keep.clone());
            anyhow::ensure!(!path.starts_with(&resolved) && !resolved.starts_with(&path),
                "RA-PENG-CACHE-PATH");
        }
        targets.push(path);
    }
    Ok(targets)
}

impl RunnerAutoApp {
    pub(crate) fn open_pengvin_cache_dialog(&mut self) {
        if self.working || self.game_workload_active() { return; }
        let Some(dirs) = directories::BaseDirs::new() else { return };
        // Refresh native and RunnerAuto paths at click time rather than using the UI cache.
        let (record, cache) = match self.pengvin_save_record() {
            Ok(pair) => pair,
            Err(e) => { self.error_dialog = Some(e.to_string()); return; }
        };
        let (native_saves, _, native_deps, native_logs) = match paths() {
            Ok(v) => v,
            Err(e) => { self.error_dialog = Some(e.to_string()); return; }
        };
        let mut protected = vec![record.path.clone(), native_saves, native_deps, native_logs,
            dirs.config_dir().join("PengVIn"), dirs.data_dir().join("PengVIn")];
        for root in [&self.config.install_root, self.config.pengvin.library_root.as_ref().unwrap_or(&self.config.install_root)] {
            for name in ["Backup", "Data", "Download", "Logs", "Monitor", "Ports"] {
                protected.push(root.join(name));
            }
        }
        if let Some(path) = self.pengvin_game() { protected.push(path.to_path_buf()); }
        if let Some(path) = self.config.pengvin.executable.as_ref() {
            protected.push(path.clone());
        }
        // Paths outside the default cache are allowed only for known shader folders;
        // protect configured dependencies, logs and saves as well.
        for key in ["paths.deps", "paths.logs", "paths.saves"] {
            if let Some(path) = self.config.pengvin.overrides.get(key).and_then(serde_json::Value::as_str) {
                protected.push(PathBuf::from(path));
            }
        }
        let targets = match pengvin_cache_targets(&cache, &dirs.cache_dir().join("PengVIn"), &protected) {
            Ok(v) => v,
            Err(e) => { self.error_dialog = Some(e.to_string()); return; }
        };
        let id = record.id;
        self.cache_dialog = Some(CacheDialog {
            id: id.clone(), title: "PengVIn / Radicle / AMD".into(), scan: None, selected: Vec::new(),
        });
        let label = self.tr("Cache do PengVIn", "PengVIn cache", "Caché de PengVIn").to_owned();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let scan = targets.into_iter().map(|path| ops::CacheScan {
                label: label.clone(), bytes: ops::cache_size(&path), path, system: false, exists: true,
            }).collect();
            let _ = tx.send(WorkerEvent::CacheScanned(id, scan));
        });
    }

    pub(crate) fn pengvin_save_record(&self) -> Result<(Installation, PathBuf)> {
        let (path, cache, _, _) = paths()?;
        let override_path = |key: &str, default: PathBuf| -> Result<PathBuf> {
            let Some(value) = self.config.pengvin.overrides.get(key) else { return Ok(default); };
            let path = PathBuf::from(value.as_str().context("RA-PENG-CONFIG")?);
            anyhow::ensure!(path.is_absolute() && path.parent().is_some()
                && !path.components().any(|c| c == std::path::Component::ParentDir), "RA-PENG-CONFIG");
            Ok(path)
        };
        let path = override_path("paths.saves", path)?;
        let cache = override_path("paths.cache", cache)?;
        let id = format!(
            "pengvin-{}",
            ops::make_installation_id(ProjectKind::LarpCity, &path)
        );
        // This transient record is only for the shared SARC transfer dialog.
        Ok((
            Installation {
                id,
                path,
                install_root: self.config.install_root.clone(),
                project: ProjectKind::LarpCity,
                platform: TargetOs::Linux,
                gpu: GpuVendor::Amd,
                version: "Radicle".into(),
                game_dir: None,
                installed_at: String::new(),
                applied_profile: None,
                applied_profile_revision: 0,
            },
            cache,
        ))
    }
}
// A library entry can be an alias to the native tree. Never recursively remove either.
#[derive(Debug, PartialEq)]
struct ActiveBuild {
    binary: PathBuf,
    home: PathBuf,
    aliases: Vec<PathBuf>,
    shortcuts: Vec<PathBuf>,
}

fn active_build(config: &UserConfig, data: &Path, local: &Path) -> Option<ActiveBuild> {
    let exe = config.pengvin.executable.as_ref()?;
    if !exe.ends_with("PengVIn/current/pengvin") {
        return None;
    }
    let binary = crate::pengvin::check_binary(exe).ok()?;
    let home = exe.ancestors().nth(2)?.canonicalize().ok()?;
    let mut allowed = false;
    let mut aliases = vec![];
    let mut shortcuts = vec![];
    for base in [data, local] {
        let Ok(base) = base.canonicalize() else {
            continue;
        };
        if home == base.join("PengVIn") {
            allowed = true;
        }
    }
    for root in [
        Some(&config.install_root),
        config.pengvin.library_root.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        let Ok(root) = root.canonicalize() else {
            continue;
        };
        for suffix in ["Ports/Linux/AMD/PengVIn", "Ports/Linux/PengVIn"] {
            let alias = root.join(suffix);
            if home == alias {
                allowed = true;
            }
            if alias.is_symlink()
                && alias.parent()?.canonicalize().ok().as_deref() == alias.parent()
                && alias.canonicalize().ok()? == home
                && !aliases.contains(&alias)
            {
                aliases.push(alias);
            }
        }
    }
    if !allowed {
        return None;
    }
    let current = home.join("current");
    if current.is_symlink() {
        let version = binary.parent()?;
        let name = version.file_name()?.to_str()?;
        let (commit, hash) = name.split_once('-')?;
        if commit.len() != 12
            || hash.len() != 8
            || !commit
                .bytes()
                .chain(hash.bytes())
                .all(|b| b.is_ascii_hexdigit())
            || version.parent()? != home.join("versions")
            || version.join("pengvin") != binary
            || current.canonicalize().ok()? != version
        {
            return None;
        }
    } else if binary != current.join("pengvin") {
        return None;
    }
    for (name, mode) in [("pengvin", "gui"), ("pengvin-title", "run")] {
        let file = data.join("applications").join(format!("{name}.desktop"));
        if file.is_symlink() || !file.is_file() {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&file) {
            if text.lines().any(|line| line == format!("Icon={name}"))
                && text
                    .lines()
                    .filter_map(|line| line.strip_prefix("Exec="))
                    .any(|cmd| {
                        let Some(path) = cmd
                            .strip_suffix(&format!("\" {mode}"))
                            .and_then(|s| s.rsplit('"').next())
                        else {
                            return false;
                        };
                        Path::new(path).ends_with("PengVIn/current/pengvin")
                            && Path::new(path).canonicalize().ok().as_ref() == Some(&binary)
                    })
            {
                shortcuts.push(file);
            }
        }
    }
    Some(ActiveBuild {
        binary,
        home,
        aliases,
        shortcuts,
    })
}

impl ActiveBuild {
    fn remove(&self) -> Result<()> {
        anyhow::ensure!(
            !fs::read_dir("/proc")?
                .flatten()
                .any(|p| fs::read_link(p.path().join("exe")).ok().as_ref() == Some(&self.binary)),
            "RA-PENG-BUSY"
        );
        fs::remove_file(&self.binary).with_context(|| display_path(&self.binary))?;
        let current = self.home.join("current");
        if current.is_symlink() {
            let _ = fs::remove_file(current);
        }
        for alias in &self.aliases {
            if alias.is_symlink() && alias.canonicalize().ok().as_ref() == Some(&self.home) {
                let _ = fs::remove_file(alias);
            }
        }
        for file in &self.shortcuts {
            let _ = fs::remove_file(file);
        }
        // Only prune empty directories. Channel records, mods and user files stay intact.
        if let Some(folder) = self.binary.parent() {
            let _ = fs::remove_dir(folder);
        }
        Ok(())
    }
}

fn remove_pengvin(
    config: &mut UserConfig,
    expected: &Path,
    plan: Option<&ActiveBuild>,
    save: impl Fn(&UserConfig) -> Result<()>,
) -> Result<()> {
    let previous = config.pengvin.clone();
    anyhow::ensure!(
        previous
            .executable
            .as_ref()
            .and_then(|e| e.canonicalize().ok())
            .as_deref()
            == Some(expected),
        "RA-PENG-PATH"
    );
    if let Some(build) = plan {
        anyhow::ensure!(build.binary == expected, "RA-PENG-PATH");
    }
    config.pengvin.executable = None;
    config.pengvin.skip_detection = true;
    if let Err(e) = save(config) {
        config.pengvin = previous;
        return Err(e);
    }
    if let Some(build) = plan {
        if let Err(e) = build.remove() {
            config.pengvin = previous;
            save(config)?;
            return Err(e);
        }
    }
    Ok(())
}

impl RunnerAutoApp {
    pub(crate) fn draw_pengvin_removal(&mut self, ctx: &egui::Context) {
        let Some(expected) = self.pengvin_removal.clone() else {
            return;
        };
        let inspect = |cfg: &UserConfig| {
            directories::BaseDirs::new()
                .and_then(|d| active_build(cfg, d.data_dir(), &d.home_dir().join(".local/share")))
        };
        let plan = inspect(&self.config);
        let unlink = plan.is_none();
        let op = Operation::removal(unlink);
        let pal = self.pal;
        let ready = !self.working && !self.game_workload_active();
        let mut cancel = false;
        let mut confirm = false;
        let closed = style::modal(
            ctx,
            &pal,
            "pengvin-removal",
            op.destination(self.locale),
            500.,
            |ui| {
                ui.heading(if unlink {
                    self.tr(
                        "Desvincular PengVIn?",
                        "Unlink PengVIn?",
                        "¿Desvincular PengVIn?",
                    )
                } else {
                    self.tr(
                        "Desinstalar PengVIn?",
                        "Uninstall PengVIn?",
                        "¿Desinstalar PengVIn?",
                    )
                });
                ui.label(style::body(&pal,if unlink{
                self.tr("Pasta não reconhecida. Apenas o vínculo com o RunnerAuto será removido. Todos os arquivos serão mantidos.","Unrecognized folder. Only the RunnerAuto link will be removed. All files will be kept.","Carpeta no reconocida. Solo se eliminará el vínculo con RunnerAuto. Se conservarán todos los archivos.")
            }else{
                self.tr("A versão ativa também deixará de funcionar fora do RunnerAuto. Os downloads gerenciados serão removidos. O jogo, os saves, os perfis, os presets e o cache serão mantidos.","The active build will also be unavailable outside RunnerAuto. Managed downloads will be removed. Game files, saves, profiles, presets and cache will be kept.","La versión activa tampoco estará disponible fuera de RunnerAuto. Se eliminarán las descargas gestionadas. Se conservarán el juego, las partidas, los perfiles, los preajustes y la caché.")
            }));
                ui.add(egui::Label::new(display_path(&expected)).wrap());
                ui.add_space(style::SP_MD);
                ui.horizontal(|ui| {
                    cancel = style::button(
                        ui,
                        &pal,
                        self.tr("Cancelar", "Cancel", "Cancelar"),
                        BtnKind::Secondary,
                        Icon::None,
                        true,
                    )
                    .clicked();
                    confirm = style::button(
                        ui,
                        &pal,
                        op.verb(self.locale),
                        BtnKind::Danger,
                        Icon::Trash,
                        ready,
                    )
                    .clicked();
                });
            },
        );
        if closed || cancel {
            self.pengvin_removal = None;
        } else if ready && confirm {
            self.pengvin_removal = None;
            let result = (|| -> Result<()> {
                anyhow::ensure!(plan == inspect(&self.config), "RA-PENG-PATH");
                let root = self.config.pengvin.library_root.as_ref()
                    .unwrap_or(&self.config.install_root).clone();
                let download = root.join("Download/ports/AMD/PengVIn/main");
                if !unlink { removal::download_preflight(&root, &download)?; }
                // The native installer uses a temporary build directory, not the Radicle
                // user's shared repository as managed downloads.
                if !unlink { removal::remove_download(&root, &download)?; }
                remove_pengvin(&mut self.config, &expected, plan.as_ref(), save_config_checked)
            })();
            if let Err(e) = result {
                self.error_dialog = Some(format!(
                    "{}\n{e:#}",
                    self.tr(
                        "Feche o PengVIn e verifique as permissões da pasta.",
                        "Close PengVIn and check folder permissions.",
                        "Cierra PengVIn y revisa los permisos de la carpeta."
                    )
                ));
            } else {
                self.disk_dirty = true;
                self.status = if unlink {
                    self.tr(
                        "PengVIn desvinculado.",
                        "PengVIn unlinked.",
                        "PengVIn desvinculado.",
                    )
                } else {
                    self.tr(
                        "PengVIn desinstalado.",
                        "PengVIn uninstalled.",
                        "PengVIn desinstalado.",
                    )
                }
                .into();
            }
        }
    }
}
#[test]
fn pengvin_removal_preserves_user_files_and_restarts_unlinked() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join(".local/share");
    let home = data.join("PengVIn");
    let version = home.join("versions/bd66bedcb0c3-33587062");
    fs::create_dir_all(&version).unwrap();
    let binary = version.join("pengvin");
    fs::copy("/bin/true", &binary).unwrap();
    std::os::unix::fs::symlink("versions/bd66bedcb0c3-33587062", home.join("current")).unwrap();
    let root = tmp.path().join("Games/RunnerAuto");
    fs::create_dir_all(&root).unwrap();
    let exe = home.join("current/pengvin");
    expose(&root, &exe).unwrap();
    let alias = root.join("Ports/Linux/AMD/PengVIn");
    let mut cfg = UserConfig {
        install_root: root,
        ..Default::default()
    };
    cfg.pengvin.executable = Some(alias.join("current/pengvin"));
    let preserved = [
        home.join("saves/default/data"),
        home.join("profiles/test"),
        version.join("extra"),
        tmp.path().join("game/game_scarlett_master.exe"),
        data.join("applications/pengvin-title.desktop"),
    ];
    for p in &preserved {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "keep").unwrap();
    }
    let shortcut = data.join("applications/pengvin.desktop");
    fs::write(
        &shortcut,
        format!(
            "Icon=pengvin\nExec=distrobox enter -n box -- \"{}\" gui\n",
            exe.display()
        ),
    )
    .unwrap();
    let plan = active_build(&cfg, &data, &data).unwrap();
    assert!(
        remove_pengvin(&mut cfg, &binary, Some(&plan), |_| anyhow::bail!(
            "disk full"
        ))
        .is_err()
    );
    assert!(cfg.pengvin.linked() && binary.exists());
    remove_pengvin(&mut cfg, &binary, Some(&plan), |_| Ok(())).unwrap();
    assert!(
        !binary.exists()
            && !alias.is_symlink()
            && !home.join("current").is_symlink()
            && !shortcut.exists()
    );
    for p in preserved {
        assert_eq!(fs::read_to_string(p).unwrap(), "keep");
    }
    assert!(!cfg.pengvin.linked());
    let saved = serde_json::to_vec(&cfg).unwrap();
    let restored = RunnerAutoApp::new_with_config(
        &egui::Context::default(),
        serde_json::from_slice(&saved).unwrap(),
        false,
    );
    assert!(!restored.config.pengvin.linked());
}

#[test]
fn pengvin_external_link_never_removes_unknown_files() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("PengVIn");
    fs::create_dir_all(&home).unwrap();
    let external = d.path().join("other");
    fs::create_dir(&external).unwrap();
    let binary = external.join("pengvin");
    fs::copy("/bin/true", &binary).unwrap();
    std::os::unix::fs::symlink(&external, home.join("current")).unwrap();
    let mut cfg = UserConfig {
        install_root: d.path().to_owned(),
        ..Default::default()
    };
    cfg.pengvin.executable = Some(home.join("current/pengvin"));
    let plan = active_build(&cfg, d.path(), d.path());
    assert!(plan.is_none());
    remove_pengvin(&mut cfg, &binary, plan.as_ref(), |_| Ok(())).unwrap();
    assert!(binary.exists() && home.join("current").is_symlink() && cfg.pengvin.skip_detection);
}

#[test]
fn pengvin_library_single_action_row() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: tmp.path().to_owned(),
            reduce_motion: true,
            ..Default::default()
        },
        false,
    );
    app.locale = UiLocale::PtBr;
    app.config.pengvin.executable = Some(PathBuf::from("/bin/true"));
    let id = egui::Id::new(("installed-details", "native-pengvin")).with("session");
    for open in [false, true] {
        ctx.data_mut(|d| d.insert_temp(id, open));
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200., 700.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {let row=app.pengvin_library().unwrap();app.installed_card(ui,&row,true)});
            },
        );
        let text = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().trim().to_uppercase()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            text.iter().filter(|s| s.as_str() == "DESINSTALAR").count(),
            1,
            "{text:?}"
        );
        assert_eq!(text.iter().any(|s| s == "EXECUTÁVEL"), open,"{text:?}");
        for label in ["REINSTALAR", "HISTÓRICO", "LOGS", "PERFIS", "SAVES"] {
            assert!(!text.iter().any(|s| s == label));
        }
    }
}

#[test]
fn pengvin_cache_targets_keep_saves_and_unrelated_custom_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cache = tmp.path().join("cache/PengVIn");
    let saves = tmp.path().join("saves");
    fs::create_dir_all(cache.join("mesa"))?;
    fs::create_dir_all(&saves)?;
    fs::write(cache.join("mesa/shader"), "cache")?;
    fs::write(cache.join("unrelated"), "keep")?;
    fs::write(saves.join("slot"), "save")?;
    let custom = pengvin_cache_targets(&cache, &tmp.path().join("other"), &[saves.clone()])?;
    assert_eq!(custom, vec![cache.join("mesa").canonicalize()?]);
    ops::clear_cache(&custom);
    assert!(cache.join("unrelated").exists() && saves.join("slot").exists());
    assert!(!cache.join("mesa/shader").exists());
    assert_eq!(pengvin_cache_targets(&cache, &cache, &[saves.clone()])?, vec![cache.canonicalize()?]);
    assert!(pengvin_cache_targets(&cache, &cache, &[cache.join("saves")]).is_err());
    std::os::unix::fs::symlink(&saves, cache.join("shaders"))?;
    assert!(pengvin_cache_targets(&cache, &tmp.path().join("other"), &[saves]).is_err());
    Ok(())
}
