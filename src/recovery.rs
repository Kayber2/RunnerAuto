//! Reinstallation only. Work on the installer thread, before publishing the staged tree.
//! Archive paths never come from a manifest. Only the fixed data slots below may be restored.
use super::*;
use std::collections::BTreeMap;

pub(super) const CACHE: &str = "Cache/Preserved";
const META: &str = "recovery.json";
const INVALID: &str = "RA-RECOVERY-INVALID";
type Inventory = BTreeMap<PathBuf, (u64, String)>;
type Slots = Vec<(&'static str, PathBuf)>;

fn save_slots(profile: &Path) -> Slots {
    ["saves", "storage"]
        .into_iter()
        .map(|n| (n, profile.join(n)))
        .collect()
}
fn cache_slots(r: &Installation) -> Slots {
    ops::cache_targets(r)
        .into_iter()
        .filter(|t| !t.2)
        .map(|(_, p, _)| {
            let key = if p.parent() == Some(r.path.as_path()) {
                if p.ends_with("cache") {
                    "cache"
                } else {
                    "shader_cache"
                }
            } else if r.id.starts_with("cli-sherex-amd-") {
                if p.ends_with("cache") {
                    "shared-cache"
                } else {
                    "shared-shaders"
                }
            } else {
                "managed"
            };
            (key, p)
        })
        .collect()
}
fn archived(base: &Path, slots: &Slots) -> Slots {
    slots
        .iter()
        .map(|&(name, _)| (name, base.join(name)))
        .collect()
}
pub(super) fn check(p: &Path) -> Result<()> {
    anyhow::ensure!(
        p.is_absolute()
            && !p
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        INVALID
    );
    sdk_cache::plain_chain(p.ancestors().last().context(INVALID)?, p)
}
fn inventory(slots: &Slots) -> Result<Inventory> {
    let mut files = Inventory::new();
    for (key, path) in slots {
        check(path)?;
        if !path.try_exists()? {
            continue;
        }
        for item in WalkDir::new(path)
            .follow_root_links(false)
            .follow_links(false)
        {
            let item = item?;
            let p = item.path();
            if is_plain_layout_directory(p) {
                continue;
            }
            anyhow::ensure!(item.file_type().is_file(), INVALID);
            let rel = Path::new(key).join(p.strip_prefix(path)?);
            anyhow::ensure!(rel.to_str().is_some(), INVALID);
            files.insert(rel, (item.metadata()?.len(), session_backup::digest(p)?));
        }
    }
    Ok(files)
}
fn space(path: &Path, files: &Inventory) -> Result<()> {
    let bytes = files.values().map(|x| x.0).sum::<u64>();
    anyhow::ensure!(fs2::available_space(path)? >= bytes, "RA-RECOVERY-SPACE");
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    project: String,
    gpu: String,
    version: String,
    saved_at: String,
    files: Inventory,
    driver: Option<String>,
}
fn driver() -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = PathBuf::from(std::env::var_os("SystemRoot")?)
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let query = concat!(
            "Get-CimInstance Win32_VideoController -OperationTimeoutSec 5 | ",
            "Sort-Object PNPDeviceID | ForEach-Object { if ($_.DriverVersion) { ",
            "$_.PNPDeviceID + '/' + $_.DriverVersion } }"
        );
        let result = Command::new(exe)
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", query])
            .output()
            .ok()?;
        if result.status.success() && !result.stdout.is_empty() {
            return Some(hex::encode(Sha256::digest(result.stdout)));
        }
    }
    None
}
fn write_manifest(r: &Installation, dir: &Path, files: Inventory, cache: bool) -> Result<()> {
    let manifest = Manifest {
        project: ops::save_project(r).into(),
        gpu: storage_layout::group(r.gpu).into(),
        version: r.version.clone(),
        saved_at: Local::now().to_rfc3339(),
        files,
        driver: if cache { driver() } else { None },
    };
    fs::write(dir.join(META), serde_json::to_vec(&manifest)?)?;
    Ok(())
}
pub(super) fn check_save_space(profile: &Path, dest: &Path) -> Result<()> {
    check(profile)?;
    let mut required = 0u64;
    for item in WalkDir::new(profile)
        .follow_root_links(false)
        .follow_links(false)
    {
        let entry = item?;
        if is_plain_layout_directory(entry.path()) {
            continue;
        }
        anyhow::ensure!(entry.file_type().is_file(), INVALID);
        required = required.saturating_add(entry.metadata()?.len());
    }
    anyhow::ensure!(fs2::available_space(dest)? >= required, "RA-RECOVERY-SPACE");
    Ok(())
}
pub(super) fn seal_save(r: &Installation, temp: &Path) -> Result<()> {
    let files = inventory(&save_slots(&temp.join(SAVE_PROFILE)))?;
    anyhow::ensure!(!files.is_empty(), INVALID);
    write_manifest(r, temp, files, false)
}
pub(super) fn archive_cache(r: &Installation) -> Result<()> {
    let slots = cache_slots(r);
    let files = inventory(&slots)?;
    if files.is_empty() {
        return Ok(());
    }
    let base = storage_layout::release_dir(
        &r.install_root,
        CACHE,
        r.gpu,
        ops::save_project(r),
        &r.version,
    );
    check(&base)?;
    anyhow::ensure!(
        !base.starts_with(&r.path) && !slots.iter().any(|(_, p)| base.starts_with(p)),
        INVALID
    );
    fs::create_dir_all(&base)?;
    space(&base, &files)?;
    let tmp = tempfile::tempdir_in(&base)?;
    for (key, p) in &slots {
        ops::copy_tree_merge(p, &tmp.path().join(key))?;
    }
    anyhow::ensure!(
        files == inventory(&archived(tmp.path(), &slots))? && files == inventory(&slots)?,
        INVALID
    );
    write_manifest(r, tmp.path(), files, true)?;
    fs::rename(
        tmp.path(),
        base.join(
            Local::now()
                .format("uninstall-%Y%m%d-%H%M%S-%6f")
                .to_string(),
        ),
    )?;
    Ok(())
}

struct CopyData {
    source: Slots,
    files: Inventory,
    stamp: chrono::NaiveDateTime,
    version: String,
    gpu: String,
    driver: Option<String>,
    legacy: bool,
}
impl CopyData {
    fn label(&self, locale: UiLocale) -> String {
        let bytes = self.files.values().map(|v| v.0).sum::<u64>();
        let mut size = if bytes < 1024 {
            format!("{bytes} B")
        } else {
            format_bytes(bytes)
        };
        if locale != UiLocale::En {
            size = size.replace('.', ",");
        }
        let fmt = if locale == UiLocale::En {
            "%m/%d/%Y  %H:%M:%S"
        } else {
            "%d/%m/%Y  %H:%M:%S"
        };
        format!(
            "{}   ·   {}   ·   {}   ·   {}",
            self.stamp.format(fmt),
            self.version,
            self.gpu,
            size
        )
    }
}
fn read_copy(
    dir: &Path,
    slots: &Slots,
    cache: bool,
    project: &str,
    gpu: &str,
    version: &str,
    legacy_cache: bool,
) -> Result<Option<CopyData>> {
    check(dir)?;
    let data = if cache {
        dir.to_owned()
    } else {
        dir.join(SAVE_PROFILE)
    };
    let source = archived(&data, slots);
    let files = inventory(&source)?;
    let meta = dir.join(META);
    let mut version = version.to_string();
    let mut fingerprint = None;
    let legacy = match fs::symlink_metadata(&meta) {
        Ok(m) => {
            anyhow::ensure!(m.is_file(), INVALID);
            false
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(e) => return Err(e.into()),
    };
    let stamp = if !legacy {
        let m: Manifest = serde_json::from_slice(&fs::read(meta)?)?;
        anyhow::ensure!(
            m.project == project
                && m.gpu == gpu
                && ops::safe_filename(m.version.trim()) == version
                && m.files == files,
            INVALID
        );
        version = m.version;
        fingerprint = m.driver;
        chrono::DateTime::parse_from_rfc3339(&m.saved_at)?
            .with_timezone(&Local)
            .naive_local()
    } else if legacy_cache {
        chrono::DateTime::<Local>::from(fs::metadata(dir)?.modified()?).naive_local()
    } else {
        anyhow::ensure!(!cache, INVALID);
        chrono::NaiveDateTime::parse_from_str(
            dir.file_name().and_then(|s| s.to_str()).context(INVALID)?,
            "uninstall-%Y%m%d-%H%M%S-%6f",
        )?
    };
    if files.is_empty() || (!cache && !ops::profile_has_save(&data)?) {
        return Ok(None);
    }
    Ok(Some(CopyData {
        source,
        files,
        stamp,
        version,
        gpu: gpu.into(),
        driver: fingerprint,
        legacy,
    }))
}

#[derive(Default)]
struct Catalog {
    items: Vec<CopyData>,
    invalid: bool,
}
impl Catalog {
    fn add(&mut self, item: Result<Option<CopyData>>) {
        match item {
            Ok(Some(copy)) => self.items.push(copy),
            Ok(None) => {}
            Err(_) => self.invalid = true,
        }
    }
    // Older builds left the versioned runtime cache in place. Only offer
    // orphaned releases that have no preserved snapshot or live installation.
    fn scan_managed(&mut self, r: &Installation, root: &Path, slots: &Slots) -> Result<()> {
        let Some((_, live)) = slots.iter().find(|s| s.0 == "managed") else {
            return Ok(());
        };
        let gpu = storage_layout::group(r.gpu);
        if gpu == "Unknown" {
            return Ok(());
        }
        let project = ops::save_project(r);
        let group = Path::new(gpu).join(project);
        let folder = root.join("Cache").join(&group);
        if !folder.try_exists()? {
            return Ok(());
        }
        check(&folder)?;
        let ports = root.join("Ports").join(&group);
        let mut in_use = HashSet::new();
        if ports.try_exists()? {
            check(&ports)?;
            for item in fs::read_dir(&ports)? {
                let path = item?.path();
                let m = path.join("runnerauto-engine.json");
                if is_plain_layout_directory(&path)
                    && fs::symlink_metadata(&m).is_ok_and(|t| t.is_file())
                {
                    let old: ExternalEngineInstallation = serde_json::from_slice(&fs::read(m)?)?;
                    in_use.insert(ops::safe_filename(old.version.trim()));
                }
            }
        }
        for item in fs::read_dir(folder)? {
            let item = item?;
            let dir = item.path();
            let version = item.file_name().to_string_lossy().to_string();
            if !item.file_type()?.is_dir()
                || &dir == live
                || version.starts_with('.')
                || in_use.contains(&version)
                || ports.join(&version).exists()
                || root.join(CACHE).join(&group).join(&version).exists()
            {
                continue;
            }
            let source: Slots = slots
                .iter()
                .map(|&(name, _)| {
                    (
                        name,
                        if name == "managed" {
                            dir.clone()
                        } else {
                            root.join(CACHE).join(&group).join(&version).join(name)
                        },
                    )
                })
                .collect();
            let files = inventory(&source)?;
            if files.is_empty() {
                continue;
            }
            self.items.push(CopyData {
                source,
                files,
                stamp: chrono::DateTime::<Local>::from(item.metadata()?.modified()?).naive_local(),
                version,
                gpu: gpu.into(),
                driver: None,
                legacy: true,
            });
        }
        Ok(())
    }
    fn scan(&mut self, r: &Installation, root: &Path, slots: &Slots, cache: bool) -> Result<()> {
        let project = ops::save_project(r);
        for gpu in ["AMD", "NVIDIA", "Intel", "Unknown"] {
            if cache && (gpu != storage_layout::group(r.gpu) || gpu == "Unknown") {
                continue;
            }
            let folder = root
                .join(if cache {
                    CACHE
                } else {
                    storage_layout::SAVE_BACKUPS
                })
                .join(gpu)
                .join(project);
            if !folder.try_exists()? {
                continue;
            }
            check(&folder)?;
            for release in fs::read_dir(folder)? {
                let release = release?;
                if !release.file_type()?.is_dir() {
                    continue;
                }
                let dir = release.path();
                check(&dir)?;
                let version = release.file_name().to_string_lossy().into_owned();
                if cache && (dir.join("cache").exists() || dir.join("shader_cache").exists()) {
                    self.add(read_copy(&dir, slots, true, project, gpu, &version, true));
                }
                for item in fs::read_dir(dir)? {
                    let item = item?;
                    if item.file_name().to_string_lossy().starts_with("uninstall-") {
                        self.add(read_copy(
                            &item.path(),
                            slots,
                            cache,
                            project,
                            gpu,
                            &version,
                            false,
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Keep,
    Fresh,
    Restore(usize),
}
struct Section {
    list: Catalog,
    current: bool,
    choice: Choice,
    shared: bool,
}
pub(super) struct Prompt {
    title: String,
    save: Section,
    cache: Section,
    answer: Sender<Option<(Section, Section)>>,
}
impl Section {
    fn visible(&self) -> bool {
        !self.list.items.is_empty() || self.list.invalid || self.current
    }
    fn build(
        r: &Installation,
        roots: &HashSet<PathBuf>,
        slots: &Slots,
        cache: bool,
        shared: bool,
    ) -> Result<Self> {
        let mut list = Catalog::default();
        for root in roots {
            if cache && list.scan_managed(r, root, slots).is_err() {
                list.invalid = true
            }
            if list.scan(r, root, slots, cache).is_err() {
                list.invalid = true
            }
        }
        list.items.sort_by_key(|c| std::cmp::Reverse(c.stamp));
        let current = if cache {
            !inventory(slots)?.is_empty()
        } else {
            ops::profile_has_save(slots[0].1.parent().context(INVALID)?)?
        };
        let choice = if current || shared || (list.items.is_empty() && !list.invalid) {
            Choice::Keep
        } else if list.items.first().is_some_and(|c| {
            !cache || (c.version == r.version && c.driver.is_some() && c.driver == driver())
        }) {
            Choice::Restore(0)
        } else {
            Choice::Fresh
        };
        Ok(Self {
            list,
            current,
            choice,
            shared,
        })
    }
}

// Keep both sides on the destination volume. On failure unwind previously
// published slots in reverse order, retaining the old directory if rollback fails.
struct Change {
    dest: PathBuf,
    tmp: tempfile::TempDir,
    moved: bool,
    installed: bool,
}
#[derive(Default)]
pub(super) struct Transaction(Vec<Change>);
impl Transaction {
    fn replace(&mut self, slots: &Slots, section: &Section, stage_root: &Path) -> Result<()> {
        if section.shared || section.choice == Choice::Keep {
            return Ok(());
        }
        let copy = match section.choice {
            Choice::Restore(i) => Some(section.list.items.get(i).context(INVALID)?),
            _ => None,
        };
        if let Some(c) = copy {
            anyhow::ensure!(inventory(&c.source)? == c.files, INVALID);
        }
        let mut pending = Vec::new();
        for (i, (_, dest)) in slots.iter().enumerate() {
            let source = copy.map(|c| &c.source[i].1);
            check(dest)?;
            let exists = dest.try_exists()?;
            let restore = source.is_some_and(|p| p.is_dir());
            if !exists && !restore {
                continue;
            }
            let parent = dest.parent().context(INVALID)?;
            fs::create_dir_all(parent)?;
            let scratch = if dest.starts_with(stage_root) {
                stage_root.parent().context(INVALID)?
            } else {
                parent
            };
            let tmp = tempfile::Builder::new()
                .prefix(".ra-recovery-")
                .tempdir_in(scratch)?;
            if let Some(c) = copy.filter(|_| restore) {
                let (name, from) = &c.source[i];
                let expected: Inventory = c
                    .files
                    .iter()
                    .filter(|(p, _)| p.starts_with(name))
                    .map(|(p, v)| (p.clone(), v.clone()))
                    .collect();
                space(parent, &expected)?;
                let stage = tmp.path().join("new");
                ops::copy_tree_merge(from, &stage)?;
                anyhow::ensure!(inventory(&vec![(*name, stage)])? == expected, INVALID);
            }
            pending.push((
                Change {
                    dest: dest.clone(),
                    tmp,
                    moved: false,
                    installed: false,
                },
                exists,
                restore,
            ));
        }
        for (change, exists, restore) in pending {
            self.0.push(change);
            let entry = self.0.last_mut().context(INVALID)?;
            if exists {
                fs::rename(&entry.dest, entry.tmp.path().join("old"))?;
                entry.moved = true;
            }
            if restore {
                fs::rename(entry.tmp.path().join("new"), &entry.dest)?;
                entry.installed = true;
            }
        }
        anyhow::ensure!(
            inventory(slots)? == copy.map(|c| c.files.clone()).unwrap_or_default(),
            INVALID
        );
        Ok(())
    }
    pub(super) fn commit(mut self) {
        self.0.clear();
    }
}
impl Drop for Transaction {
    fn drop(&mut self) {
        while let Some(entry) = self.0.pop() {
            if (entry.installed && fs::rename(&entry.dest, entry.tmp.path().join("new")).is_err())
                || (entry.moved && fs::rename(entry.tmp.path().join("old"), &entry.dest).is_err())
            {
                eprintln!("RA-RECOVERY-ROLLBACK {}", entry.tmp.keep().display());
            }
        }
    }
}
pub(super) fn prepare(r: &Installation, tx: &Sender<WorkerEvent>) -> Result<Transaction> {
    let config = config_file()
        .and_then(|p| fs::read(p).ok())
        .and_then(|v| serde_json::from_slice::<UserConfig>(&v).ok())
        .unwrap_or_default();
    let mut roots: HashSet<_> = config.recovery_roots.into_iter().collect();
    roots.insert(config.install_root.clone());
    roots.insert(r.install_root.clone());
    let shared = config
        .external_engine_installations
        .iter()
        .any(|old| old.path.is_dir() && old.project.engine_slug() == Some(ops::save_project(r)));
    prepare_in(r, tx, &roots, shared)
}
fn prepare_in(
    r: &Installation,
    tx: &Sender<WorkerEvent>,
    roots: &HashSet<PathBuf>,
    shared: bool,
) -> Result<Transaction> {
    let mut transaction = Transaction::default();
    let profile = ops::profile_dir_readonly(r);
    let saves = save_slots(&profile);
    let caches = cache_slots(r);
    let sherex = r.id.starts_with("cli-sherex-amd-");
    let kovak = r.id.starts_with("cli-project-kovak-");
    let common = shared || ((sherex || kovak) && !sdk_cache::last_version(&r.path)?);
    let shared_save = common && (sherex || kovak) && !profile.starts_with(&r.path);
    let save = Section::build(r, roots, &saves, false, shared_save)?;
    let before = if save.current && !save.shared {
        Some(inventory(&saves)?)
    } else {
        None
    };
    let cache = Section::build(r, roots, &caches, true, common && sherex)?;
    if !save.visible() && !cache.visible() {
        return Ok(transaction);
    }
    let (answer, rx) = mpsc::channel();
    let title = format!(
        "{}   ·   {}   ·   {}",
        ops::save_project(r),
        r.version,
        storage_layout::group(r.gpu)
    );
    tx.send(WorkerEvent::Recovery(Box::new(Prompt {
        title,
        save,
        cache,
        answer,
    })))
    .map_err(|_| anyhow::anyhow!("RA-RECOVERY-CANCEL"))?;
    let (save, cache) = rx.recv().ok().flatten().context("RA-RECOVERY-CANCEL")?;
    if save.choice != Choice::Keep && !save.shared {
        anyhow::ensure!(
            ops::profile_dir_readonly(r) == profile,
            "RA-RECOVERY-CHANGED"
        );
        if let Some(expected) = before {
            anyhow::ensure!(inventory(&saves)? == expected, "RA-RECOVERY-CHANGED");
        }
        if ops::profile_has_save(&profile)? {
            anyhow::ensure!(save.current, "RA-RECOVERY-CHANGED");
            backup_before_removal(r, true)?;
        }
        // A pre-versioned profile may be shared. Seed this release before
        // replacing its slots, never rename the legacy source itself.
        let target = if let Some(slug) = ops::managed_data_project(r) {
            // Never fall back to writing into the shared legacy tree.
            let dest =
                storage_layout::release_dir(&r.install_root, "data", r.gpu, slug, &r.version)
                    .join(SAVE_PROFILE);
            check(&dest)?;
            dest
        } else {
            profile.clone()
        };
        if profile != target {
            let parent = target.parent().context(INVALID)?;
            let source = profile.parent().context(INVALID)?;
            check(source)?;
            fs::create_dir_all(parent.parent().context(INVALID)?)?;
            let tmp = tempfile::tempdir_in(parent.parent().context(INVALID)?)?;
            ops::copy_tree_merge(source, tmp.path())?;
            anyhow::ensure!(
                inventory(&save_slots(&tmp.path().join(SAVE_PROFILE)))? == inventory(&saves)?,
                INVALID
            );
            fs::rename(tmp.path(), parent)?;
            anyhow::ensure!(
                inventory(&save_slots(&target))? == inventory(&saves)?,
                INVALID
            );
        }
        transaction.replace(&save_slots(&target), &save, &r.path)?;
    }
    if cache.choice != Choice::Keep && !cache.shared {
        let current = inventory(&caches)?;
        if !current.is_empty()
            && !cache.list.items.iter().any(|item| {
                !item.legacy
                    && item.files == current
                    && inventory(&item.source).is_ok_and(|actual| actual == current)
            })
        {
            archive_cache(r)?;
        }
        transaction.replace(&caches, &cache, &r.path)?;
    }
    Ok(transaction)
}

impl RunnerAutoApp {
    fn draw_recovery_section(&self, ui: &mut egui::Ui, section: &mut Section, cache: bool) {
        let pal = self.pal;
        if !section.visible() {
            return;
        }
        ui.add_space(style::SP_MD);
        ui.label(style::caps(
            &pal,
            if cache {
                self.tr("Cache do jogo", "Game cache", "Caché del juego")
            } else {
                self.tr("Save do jogo", "Saved game", "Partida guardada")
            },
        ));
        if section.shared {
            ui.label(self.tr(
                "Dados compartilhados com outra instalação serão mantidos.",
                "Data shared with another installation will be kept.",
                "Se conservarán los datos compartidos con otra instalación.",
            ));
            return;
        }
        if section.current {
            ui.radio_value(
                &mut section.choice,
                Choice::Keep,
                if cache {
                    self.tr(
                        "Manter a cache atual",
                        "Keep current cache",
                        "Conservar la caché actual",
                    )
                } else {
                    self.tr(
                        "Manter o save atual",
                        "Keep current save",
                        "Conservar la partida actual",
                    )
                },
            );
            ui.label(style::body(
                &pal,
                self.tr(
                    "Antes de substituir os dados atuais, uma cópia será criada.",
                    "Current data will be backed up before replacement.",
                    "Se creará una copia de los datos actuales antes de sustituirlos.",
                ),
            ));
        }
        ui.radio_value(
            &mut section.choice,
            Choice::Fresh,
            if cache {
                self.tr(
                    "Começar com cache limpa",
                    "Start with an empty cache",
                    "Empezar con la caché vacía",
                )
            } else {
                self.tr(
                    "Começar um novo jogo",
                    "Start a new game",
                    "Empezar una partida nueva",
                )
            },
        );
        if !section.list.items.is_empty() {
            ui.label(if cache {
                self.tr(
                    "Usar cache anterior",
                    "Reuse previous cache",
                    "Usar una caché anterior",
                )
            } else {
                self.tr(
                    "Restaurar um save anterior",
                    "Restore a previous save",
                    "Restaurar una partida anterior",
                )
            });
            for (i, item) in section.list.items.iter().enumerate() {
                ui.radio_value(
                    &mut section.choice,
                    Choice::Restore(i),
                    item.label(self.locale),
                )
                .on_hover_text(display_path(&item.source[0].1));
            }
            if cache {
                ui.label(style::body(&pal,self.tr("Se a versão, GPU ou driver mudou, prefira uma cache limpa.","If the version, GPU or driver changed, start with an empty cache.","Si cambió la versión, la GPU o el controlador, es preferible empezar con la caché vacía.")));
            }
            if matches!(section.choice,Choice::Restore(i) if section.list.items[i].legacy) {
                ui.label(self.tr(
                    "Cópia antiga sem verificação de integridade original.",
                    "Older copy without an original integrity checksum.",
                    "Copia antigua sin suma de verificación original.",
                ));
            }
        }
        if section.list.invalid {
            ui.label(self.tr(
                "Algumas cópias não puderam ser validadas e foram omitidas.",
                "Some copies could not be verified and were omitted.",
                "Se omitieron algunas copias que no se pudieron verificar.",
            ));
        }
    }

    pub(super) fn draw_recovery(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.recovery.take() else {
            return;
        };
        let mut cancel = false;
        let mut confirm = false;
        let pal = self.pal;
        let closed = style::modal(
            ctx,
            &pal,
            "recovery_modal",
            self.tr(
                "Dados da instalação anterior",
                "Previous installation data",
                "Datos de la instalación anterior",
            ),
            (ctx.screen_rect().width() - 72.).clamp(300., 520.),
            |ui| {
                ui.label(
                    RichText::new(&prompt.title)
                        .font(style::sans_medium(18.0))
                        .color(pal.text_display),
                );
                ui.label(style::body(
                    &pal,
                    self.tr(
                        "Escolha os dados que deseja usar. As cópias antigas serão mantidas.",
                        "Choose which data to use. Previous copies will be kept.",
                        "Elige los datos que quieres usar. Se conservarán las copias anteriores.",
                    ),
                ));
                egui::ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 260.).clamp(120., 430.))
                    .show(ui, |ui| {
                        self.draw_recovery_section(ui, &mut prompt.save, false);
                        self.draw_recovery_section(ui, &mut prompt.cache, true);
                    });
                ui.add_space(style::SP_MD);
                ui.horizontal_wrapped(|ui| {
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
                        self.operation.verb(self.locale),
                        BtnKind::Primary,
                        Icon::None,
                        !self.game_workload_active()
                            && self.save_jobs.iter().all(|job| job.is_finished()),
                    )
                    .clicked();
                });
            },
        );
        if closed || cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            let _ = prompt.answer.send(None);
        } else if confirm {
            let _ = prompt.answer.send(Some((prompt.save, prompt.cache)));
        } else {
            self.recovery = Some(prompt);
        }
    }
}

#[cfg(test)]
mod tests;
