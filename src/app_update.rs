//! Application updates are separate from port releases. Only the official, hashed Windows
//! installer is downloaded. No uninstall, forced replacement, or deletion of user data.
use super::*;
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};

const RELEASES: &str = "https://github.com/Kayber2/RunnerAuto/releases";
const MAX_INSTALLER: u64 = 512 * 1024 * 1024;
#[derive(Clone, Debug)]
struct Installer { tag: String, name: String, url: String, size: u64, sha256: String, msi: bool }
#[derive(Clone, Debug)]
struct Release { tag: String, installers: Vec<Installer> }
#[derive(Debug)]
struct Staged { temporary: Option<tempfile::TempDir>, folder: PathBuf, installer: PathBuf, asset: Installer }
#[derive(Default)]
pub(super) struct State {
    release: Option<Release>,
    selected: Option<usize>,
    check: Option<Receiver<Result<Option<Release>, String>>>,
    download: Option<Receiver<Result<Staged, String>>>,
    snapshot: Option<Receiver<Result<Staged, String>>>,
    bytes: Arc<AtomicU64>,
    staged: Option<Staged>,
    dialog: bool,
    message: Option<UpdateMessage>,
    failed: bool,
    last_notified_tag: Option<String>,
    next_check: Option<Instant>,
}
enum UpdateMessage {
    Text(&'static str),
    Release(&'static str, String),
    Failure(&'static str, String),
}

fn localized_detail(locale: UiLocale, raw: &str) -> String {
    if let Some(time) = raw.strip_prefix("HTTP 429 / 403: retry after Unix time ") {
        return i18n::ui_message(locale, "HTTP 429 / 403: retry after Unix time {time}", &[("time",time)]);
    }
    if let Some(path) = raw.strip_prefix("Update blocked. The application folder overlaps protected data (")
        .and_then(|s| s.strip_suffix(").")) {
        return i18n::ui_message(locale, "Update blocked. The application folder overlaps protected data ({path}).", &[("path",path)]);
    }
    // Preserve OS diagnostics, paths and URLs unless the whole message is known.
    if let Some((context, cause)) = raw.split_once(": ") {
        if let Some(label) = i18n::translate_source(locale, context) {
            return format!("{label}: {}", localized_detail(locale, cause));
        }
    }
    i18n::ui_text(locale, raw)
}

impl UpdateMessage {
    fn text(&self, locale: UiLocale) -> String {
        match self {
            Self::Text(key) => i18n::ui_text(locale, key),
            Self::Release(key, tag) => i18n::ui_message(locale, key, &[("tag",tag)]),
            Self::Failure(key, raw) => i18n::ui_message(locale, key, &[("error",&localized_detail(locale, raw))]),
        }
    }
}
impl State {
    fn message_text(&self, locale: UiLocale) -> String {
        self.message.as_ref().map(|m| m.text(locale)).unwrap_or_default()
    }

    pub(super) fn dialog_open(&self) -> bool { self.dialog }
    fn can_install(&self) -> bool {
        cfg!(all(windows, target_arch = "x86_64"))
            && self.release.as_ref().is_some_and(|r| !r.installers.is_empty())
    }
    fn should_notify(&mut self, tag: &str) -> bool {
        if self.last_notified_tag.as_deref() == Some(tag) { return false; }
        self.last_notified_tag = Some(tag.to_owned());
        true
    }
}
pub(super) fn version(tag: &str) -> Option<[u64; 3]> {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let parts: Vec<_> = tag.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) { return None; }
    Some([parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?])
}
fn installer_asset(tag: &str, asset: &GithubAsset) -> Option<Installer> {
    version(tag)?;
    let name = asset.name.to_ascii_lowercase();
    // Stable names are emitted by build_installers_windows.bat; accept cargo-packager's
    // versioned x64 names as well. Never treat a portable EXE, zip, or source as an installer.
    let msi = name == "runnerauto-setup-x64.msi" || (name.starts_with("runnerauto_") && name.contains("x64") && name.ends_with(".msi"));
    let exe = name == "runnerauto-setup-x64.exe" || (name.starts_with("runnerauto_") && name.contains("x64") && name.ends_with("-setup.exe"));
    if !msi && !exe { return None; }
    if !asset.name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')) || asset.size == 0 || asset.size > MAX_INSTALLER { return None; }
    let expected = format!("{RELEASES}/download/{tag}/{}", asset.name);
    if asset.browser_download_url != expected { return None; }
    Some(Installer { tag: tag.to_owned(), name: asset.name.clone(), url: expected, size: asset.size,
        sha256: normalize_sha256(asset.digest.as_deref()?)?, msi })
}
const MANIFESTS: [&str; 2] = [
    "https://raw.githubusercontent.com/Kayber2/RunnerAuto/main/update.json",
    "https://kayber2.github.io/RunnerAuto/update.json",
];
const MAX_MANIFEST: u64 = 256 * 1024;
const CHECK_INTERVAL: u64 = 15 * 60;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Check { Automatic, Manual }

fn reuse_cache(mode: Check, now: u64, checked: u64, tag: &str, installed: &str) -> bool {
    // A cached "up to date" result could predate a new publication, even on startup.
    mode == Check::Automatic && now.checked_sub(checked).is_some_and(|age| age < CHECK_INTERVAL)
        && version(tag) > version(installed)
}

fn consult_api(mode: Check, now: u64, retry_at: u64, best: Option<&str>, installed: &str) -> bool {
    now >= retry_at && (mode == Check::Manual || best.is_none_or(|tag| version(tag) <= version(installed)))
}

fn prefer_release(best: &mut Option<(Release, String)>, release: Release, body: String) {
    if best.as_ref().is_none_or(|(old, _)| version(&release.tag) > version(&old.tag)) {
        *best = Some((release, body));
    }
}
#[derive(Serialize, Deserialize)]
struct UpdateCache { checked: u64, retry_at: u64, payload: Option<String> }
fn now_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}
fn cache_path() -> Option<PathBuf> { Some(update_storage::local()?.join("Cache/app-update-cache.json")) }
fn save_update_cache(path: &Path, cache: &UpdateCache) -> Result<()> {
    let parent = path.parent().context("Update cache directory unavailable")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut tmp, cache)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
fn parse_update(payload: &str, manifest: bool) -> Result<Release> {
    let value: serde_json::Value = serde_json::from_str(payload)?;
    if manifest && value.get("schema_version").and_then(|v| v.as_u64()) != Some(1) { bail!("Unsupported update manifest"); }
    let release: GithubRelease = serde_json::from_value(value)?;
    if release.prerelease || version(&release.tag_name).is_none() { bail!("Invalid stable release"); }
    let mut installers: Vec<_> = release.assets.iter().filter_map(|a| installer_asset(&release.tag_name, a)).collect();
    installers.sort_by_key(|a| (a.msi, a.name.clone()));
    installers.dedup_by(|a, b| a.msi == b.msi && a.sha256 == b.sha256);
    if installers.is_empty() { bail!("No verified installer"); }
    Ok(Release { tag: release.tag_name, installers })
}
fn newer(release: Release, local: &str) -> Result<Option<Release>> {
    let installed = version(local).context("Invalid local version")?;
    Ok((version(&release.tag).context("Invalid release version")? > installed).then_some(release))
}
fn latest(mode: Check) -> Result<Option<Release>> {
    let now = now_seconds();
    let path = cache_path();
    let mut cache = path.as_ref().and_then(|p| File::open(p).ok()).and_then(|f| serde_json::from_reader(f.take(MAX_MANIFEST * 2)).ok()).unwrap_or(UpdateCache { checked: 0, retry_at: 0, payload: None });
    let cached = cache.payload.as_deref().and_then(|s| parse_update(s, false).ok());
    let installed = env!("CARGO_PKG_VERSION");
    if let Some(r) = cached.as_ref().filter(|r| reuse_cache(mode, now, cache.checked, &r.tag, installed)) {
        return newer(r.clone(), installed);
    }
    let client = Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(8)).timeout(Duration::from_secs(15)).user_agent(USER_AGENT).build()?;
    let api = format!("{GITHUB_API}/Kayber2/RunnerAuto/releases/latest");
    let mut best: Option<(Release, String)> = None;
    for (url, manifest) in MANIFESTS.into_iter().map(|u| (u, true)).chain(std::iter::once((api.as_str(), false))) {
        if !manifest && !consult_api(mode, now, cache.retry_at, best.as_ref().map(|(r, _)| r.tag.as_str()), installed) { continue; }
        let mut request = client.get(url).header("Accept", "application/json");
        if mode == Check::Manual {
            request = request.header("Cache-Control", "no-cache");
            if manifest { request = request.query(&[("check", now)]); }
        }
        let Ok(response) = request.send() else { continue; };
        if !manifest && matches!(response.status().as_u16(), 403 | 429) {
            let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            cache.retry_at = header("x-ratelimit-reset").unwrap_or(now).max(now.saturating_add(header("retry-after").unwrap_or(3600)));
            continue;
        }
        if !response.status().is_success() { continue; }
        let mut body = String::new();
        if response.take(MAX_MANIFEST + 1).read_to_string(&mut body).is_err() || body.len() as u64 > MAX_MANIFEST { continue; }
        if let Ok(release) = parse_update(&body, manifest) {
            prefer_release(&mut best, release, body);
        }
    }
    if let Some((release, body)) = best {
        if cached.as_ref().is_some_and(|old| version(&old.tag) > version(&release.tag)) { bail!("Update sources returned an older version than the cached release"); }
        cache.checked = now; cache.payload = Some(body);
        if let Some(p) = &path { let _ = save_update_cache(p, &cache); }
        return newer(release, installed);
    }
    if let Some(p) = &path { let _ = save_update_cache(p, &cache); }
    if now < cache.retry_at { bail!("HTTP 429 / 403: retry after Unix time {}", cache.retry_at); }
    bail!("Update sources unavailable; cached information may be outdated")
}
fn download(asset: Installer, progress: Arc<AtomicU64>) -> Result<Staged> {
    let base = update_storage::local().context("LocalAppData")?.join("Updates");
    fs::create_dir_all(&base)?;
    if !is_plain_layout_directory(&base) { bail!("The update folder is not a regular directory."); }
    let folder = tempfile::Builder::new().prefix("runnerauto-update-").tempdir_in(&base)?;
    let path = folder.path().join(&asset.name);
    let client = Client::builder().https_only(true).connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600)).user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() >= 5 || url.scheme() != "https" ||
                !matches!(url.host_str(), Some("github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com")) { attempt.error("Unauthorized redirect") }
            else { attempt.follow() }
        })).build()?;
    let mut response = client.get(&asset.url).send()?.error_for_status()?;
    if response.content_length().is_some_and(|n| n != asset.size) { bail!("The reported installer size does not match."); }
    let mut file = OpenOptions::new().create_new(true).write(true).open(&path)?;
    let mut buf = [0u8; 65536];
    let mut count = 0u64;
    let mut hash = Sha256::new();
    loop {
        let n = response.read(&mut buf)?;
        if n == 0 { break; }
        count = count.checked_add(n as u64).context("Invalid size")?;
        if count > asset.size { bail!("The installer exceeded the allowed size."); }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        progress.store(count, Ordering::Relaxed);
    }
    file.sync_all()?;
    drop(file);
    if count != asset.size || hex::encode(hash.finalize()) != asset.sha256 { bail!("Download blocked. Installer size or SHA-256 mismatch."); }
    let mut magic = [0u8; 8];
    File::open(&path)?.read_exact(&mut magic)?;
    if (asset.msi && magic != [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]) || (!asset.msi && &magic[..2] != b"MZ") {
        bail!("Unexpected installer format.");
    }
    Ok(Staged { installer:path, folder:folder.path().to_owned(), temporary:Some(folder), asset })
}

// A staged download is temporary until the user explicitly starts the update.
fn backup(mut staged: Staged) -> Result<Staged> {
    let cfg=config_file().context("settings.json")?;
    let base=update_storage::local().context("LocalAppData")?;
    if sha256_file(&staged.installer)? != staged.asset.sha256 {bail!("SHA-256 mismatch");}
    if let Some(folder)=staged.temporary.take(){let _=folder.keep();}
    if let Err(e)=update_storage::snapshot(&base,&staged.folder,&cfg,&staged.asset.tag,&staged.asset.sha256){
        update_storage::failure(&staged.folder,&format!("SNAPSHOT ERROR {e:#}"));
        return Err(e);
    }
    Ok(staged)
}

fn safe_program_location(config: &UserConfig) -> Result<()> {
    let exe = fs::canonicalize(std::env::current_exe()?)?;
    let program = exe.parent().context("Application folder unavailable")?;
    let mut protected = vec![config.install_root.clone()];
    protected.extend(config.installations.iter().flat_map(|r| [r.install_root.clone(), r.path.clone()]));
    protected.extend(config.external_engine_installations.iter().map(|r| r.path.clone()));
    protected.extend(config.game_root_dir.clone());
    if let Some(path) = config_file().and_then(|p| p.parent().map(Path::to_path_buf)) { protected.push(path); }
    // Current-user NSIS can install the app itself in LocalAppData/RunnerAuto.
    // Only the app binary and packaged resources are installer-owned.
    if let Some(root)=update_storage::local() {
        for name in ["Updates","Recovery","Logs","Cache"] {
            if let Ok(path)=fs::canonicalize(root.join(name)) {
                if program.starts_with(path) { bail!("Invalid installer location"); }
            }
        }
    }
    for path in protected {
        if let Ok(path) = fs::canonicalize(path) {
            if path.starts_with(program) || program.starts_with(&path) {
                bail!("Update blocked. The application folder overlaps protected data ({}).", path.display());
            }
        }
    }
    Ok(())
}
#[cfg(any(windows,test))]
fn validate_staged(staged:&Staged,base:&Path)->Result<()> {
    let a=&staged.asset;
    let name=staged.folder.file_name().and_then(|n|n.to_str()).unwrap_or("");
    let leaf=name.strip_prefix("runnerauto-update-").unwrap_or("");
    anyhow::ensure!(leaf.len()==6 && leaf.bytes().all(|b|b.is_ascii_alphanumeric())
        && staged.folder.parent()==Some(base) && is_plain_layout_directory(base)
        && is_plain_layout_directory(&staged.folder)
        && staged.installer==staged.folder.join(&a.name), "RA-UPDATE-PATH");
    let asset=GithubAsset{name:a.name.clone(),browser_download_url:a.url.clone(),size:a.size,digest:Some(a.sha256.clone())};
    let checked=installer_asset(&a.tag,&asset).context("RA-UPDATE-SOURCE")?;
    anyhow::ensure!(checked.msi==a.msi && version(&a.tag)>version(env!("CARGO_PKG_VERSION")), "RA-UPDATE-VERSION");
    let metadata=fs::symlink_metadata(&staged.installer)?;
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        anyhow::ensure!(metadata.file_attributes() & 0x400 == 0,"RA-UPDATE-REPARSE");
    }
    anyhow::ensure!(metadata.is_file() && metadata.len()==a.size && sha256_file(&staged.installer)?==checked.sha256,"RA-UPDATE-SHA256");
    Ok(())
}

#[cfg(windows)]
fn schedule(staged: &Staged) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let script = staged.folder.join("install-update.ps1");
    use std::os::windows::fs::OpenOptionsExt;
    let base=update_storage::local().context("LocalAppData")?.join("Updates");
    validate_staged(staged,&base)?;
    let system=ops::windows_system_dir()?;
    let ready=staged.folder.join("update.ready");
    anyhow::ensure!(!ready.try_exists()?,"RA-UPDATE-READY");
    let bytes=include_bytes!("../scripts/install-update.ps1");
    let mut file=OpenOptions::new().write(true).create_new(true).open(&script)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    let mut script_guard=OpenOptions::new().read(true).share_mode(1).open(&script)?;
    let mut saved=Vec::new();
    script_guard.read_to_end(&mut saved)?;
    anyhow::ensure!(saved==bytes,"RA-UPDATE-SCRIPT");
    let log = OpenOptions::new().create_new(true).write(true).open(staged.folder.join("install.log"))?;
    writeln!(&log, "{} RunnerAuto v{} -> {} | SHA-256 {}",
        Local::now().to_rfc3339(), env!("CARGO_PKG_VERSION"), staged.asset.tag, staged.asset.sha256)?;
    let mut child=Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"))
        .current_dir(&system).env("RA_UPDATE_SYSTEM",&system)
        .args(["-NoProfile", "-NonInteractive", "-File"]).arg(&script)
        .env("RA_UPDATE_INSTALLER", &staged.installer)
        .env("RA_UPDATE_SHA256", &staged.asset.sha256)
        .env("RA_UPDATE_PID", std::process::id().to_string())
        .env("RA_UPDATE_EXE", std::env::current_exe()?)
        .env("RA_UPDATE_MSI", if staged.asset.msi { "1" } else { "0" })
        .env("RA_UPDATE_LOG", staged.folder.join("installer.log"))
        .stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log))
        .creation_flags(0x08000000).spawn()?;
    // Never close the app until policy permits the helper and it holds the verified file open.
    for _ in 0..300 {
        if let Some(status)=child.try_wait()? { bail!("RA-UPDATE-POLICY · {status} · {}",staged.folder.join("install.log").display()); }
        if fs::read(&ready).ok().as_deref()==Some(staged.asset.sha256.as_bytes()){
            let _=fs::remove_file(&ready);
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _=child.kill();let _=child.wait();
    bail!("RA-UPDATE-TIMEOUT")
}
#[cfg(not(windows))]
fn schedule(_: &Staged) -> Result<()> { bail!("Installer updates are only available on Windows.") }

impl RunnerAutoApp {
    /// Shared startup/manual check. Network failure never blocks the local library.
    pub(super) fn start_app_update_check(&mut self, ctx: &egui::Context, mode: Check) {
        if self.app_update.check.is_some() || self.app_update.download.is_some()
            || self.app_update.snapshot.is_some() || self.app_update.dialog { return; }
        self.app_update.next_check = None;
        self.app_update.message = Some(UpdateMessage::Text("Checking official releases..."));
        self.app_update.failed = false;
        self.app_update.release = None;
        self.app_update.selected = None;
        self.app_update.staged = None;
        let (tx, rx) = mpsc::channel();
        self.app_update.check = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(latest(mode).map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }

    /// Notification and About use one updater state and the existing installer dialog.
    pub(super) fn activate_app_update_notice(&mut self, tag: &str) {
        if self.app_update.release.as_ref().is_some_and(|r| r.tag == tag)
            && self.app_update.can_install() {
            self.app_update.dialog = true;
        } else {
            self.screen = Screen::Settings;
            self.preferences_tab = PreferencesTab::About;
        }
        self.show_notifications = false;
        self.notifications.mark_read();
    }

    pub(super) fn poll_app_update(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.app_update.check {
            let result = match rx.try_recv() {
                Ok(v) => Some(v), Err(mpsc::TryRecvError::Disconnected) => Some(Err("Update check interrupted.".into())),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.app_update.check = None;
                self.app_update.next_check = Some(Instant::now() + Duration::from_secs(CHECK_INTERVAL));
                self.app_update.selected = None;
                self.app_update.release = None;
                self.app_update.failed = result.is_err();
                match result {
                    Ok(Some(release)) => {
                        self.app_update.message = Some(UpdateMessage::Release(if release.installers.is_empty() {
                            "{tag} is available; no x64 installer with SHA-256 was published."
                        } else {
                            "{tag} is available on the official GitHub."
                        }, release.tag.clone()));
                        if self.app_update.should_notify(&release.tag) {
                            self.notifications.push_app_update(self.locale, &release.tag);
                        }
                        self.app_update.release = Some(release);
                    }
                    Ok(None) => self.app_update.message = Some(UpdateMessage::Text("You are on the latest stable version.")),
                    Err(err) => self.app_update.message = Some(UpdateMessage::Failure("Could not check for updates: {error}", err.to_string())),
                }
            }
        }
        // Keep an offered installer and any staged download intact. Poll only on
        // normal UI ticks, never wake a sleeping game session for a network check.
        if self.app_update.release.is_none() && self.app_update.next_check.is_some_and(|at| Instant::now() >= at)
            && !self.working && !self.game_workload_active() {
            self.start_app_update_check(ctx, Check::Automatic);
        }
        if let Some(rx) = &self.app_update.download {
            let result = match rx.try_recv() {
                Ok(v) => Some(v), Err(mpsc::TryRecvError::Disconnected) => Some(Err("Download interrupted.".into())),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.app_update.download = None;
                self.working = false;
                self.app_update.failed = result.is_err();
                match result {
                    Ok(staged) => { self.app_update.staged = Some(staged); self.app_update.message = Some(UpdateMessage::Text("Installer downloaded; SHA-256 verified.")); }
                    Err(err) => self.app_update.message = Some(UpdateMessage::Failure("Update blocked: {error}", err.to_string())),
                }
            }
        }
        if let Some(rx) = &self.app_update.snapshot {
            let result = match rx.try_recv() {
                Ok(v) => Some(v), Err(mpsc::TryRecvError::Disconnected) => Some(Err("Backup interrupted.".into())),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.app_update.snapshot = None;
                self.working = false;
                match result {
                    Ok(_) => {
                        self.app_update.dialog = false;
                        self.exit_from_tray = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(err) => {
                        self.app_update.failed = true;
                        self.app_update.staged = None; // a fresh download gets a fresh backup directory
                        self.app_update.message = Some(UpdateMessage::Failure("Installation did not start: {error}", err));
                    }
                }
            }
        }
        if self.app_update.check.is_some() || self.app_update.download.is_some() || self.app_update.snapshot.is_some() { ctx.request_repaint_after(Duration::from_millis(120)); }
    }
    /// Compact status/action in the About hero, below the version badge.
    pub(super) fn draw_app_update_status(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let checking = self.app_update.check.is_some();
        let downloading = self.app_update.download.is_some();
        let backing_up = self.app_update.snapshot.is_some();
        let can_install = self.app_update.can_install();
        let available = self.app_update.release.is_some();
        let idle = !self.working && !self.game_workload_active();
        let busy = checking || downloading || backing_up;
        // All states use a single short text line. Technical details stay in the tooltip.
        let (label, color, install_action) = if checking {
            (self.tr("VERIFICANDO...", "CHECKING...", "COMPROBANDO..."), pal.text_secondary, false)
        } else if downloading {
            (self.tr("BAIXANDO...", "DOWNLOADING...", "DESCARGANDO..."), pal.success, false)
        } else if backing_up {
            (self.tr("PREPARANDO BACKUP...", "PREPARING BACKUP...", "PREPARANDO COPIA..."), pal.success, false)
        } else if self.app_update.failed {
            (self.tr("ERRO · TENTAR NOVAMENTE", "ERROR · RETRY", "ERROR · REINTENTAR"), pal.accent, can_install)
        } else if can_install {
            (self.tr("INSTALAR ATUALIZAÇÃO", "INSTALL UPDATE", "INSTALAR ACTUALIZACIÓN"), pal.success, true)
        } else if available {
            (self.tr("ATUALIZAÇÃO INDISPONÍVEL", "UPDATE UNAVAILABLE", "ACTUALIZACIÓN NO DISPONIBLE"), pal.warning, false)
        } else if !self.app_update.message.is_none() {
            (self.tr("ATUALIZADO · VERIFICAR", "UP TO DATE · CHECK", "AL DÍA · COMPROBAR"), pal.success, false)
        } else {
            (self.tr("VERIFICAR ATUALIZAÇÃO", "CHECK FOR UPDATE", "BUSCAR ACTUALIZACIÓN"), pal.success, false)
        };
        let enabled = !busy && (!install_action || idle);
        let tooltip = if self.app_update.message.is_none() {
            self.tr("Consultar releases oficiais no GitHub.", "Check official GitHub releases.", "Consultar releases oficiales en GitHub.").to_owned()
        } else if install_action && !idle {
            format!("{}\n{}", self.app_update.message_text(self.locale), self.tr("Encerre o jogo e outras operações antes de instalar.", "Close the game and other operations before installing.", "Cierre el juego y otras operaciones antes de instalar."))
        } else if available && !can_install {
            format!("{}\n{}", self.app_update.message_text(self.locale), self.tr("Instalação integrada requer Windows x64 e um instalador verificável. Clique para consultar novamente.", "Integrated installation requires Windows x64 and a verifiable installer. Click to check again.", "La instalación integrada requiere Windows x64 y un instalador verificable. Pulse para comprobar de nuevo."))
        } else {
            self.app_update.message_text(self.locale)
        };
        let response = ui.add(egui::Label::new(RichText::new(label).font(style::sans_medium(9.5)).color(if enabled || busy { color } else { pal.text_disabled }))
            .sense(if enabled { egui::Sense::click() } else { egui::Sense::hover() }));
        let response = response.on_hover_text(tooltip);
        if enabled && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if enabled && response.clicked() {
            if install_action {
                self.app_update.dialog = true;
            } else {
                self.start_app_update_check(ui.ctx(), Check::Manual);
            }
        }
    }
    pub(super) fn draw_app_update_dialog(&mut self, ctx: &egui::Context) {
        if !self.app_update.dialog { return; }
        let Some(release) = self.app_update.release.clone() else { self.app_update.dialog = false; return; };
        let pal = self.pal;
        let busy = self.app_update.download.is_some() || self.app_update.snapshot.is_some();
        let idle = !self.working && !self.game_workload_active();
        let mut download_now = false; let mut install_now = false;
        let closed = style::modal(ctx, &pal, "runnerauto-update", &self.tr_source("RunnerAuto update"), 550.0, |ui| {
            ui.label(RichText::new(format!("v{} → {}", env!("CARGO_PKG_VERSION"), release.tag)).font(style::sans_medium(24.0)).color(pal.text_primary));
            ui.label(style::body(&pal, &self.tr_source("The official installer starts after RunnerAuto closes. Use the same installer type and application folder; do not uninstall the current version.")));
            ui.label(style::body(&pal, self.tr("Suas configurações e dados serão preservados automaticamente. Saves e presets permanecem nas pastas dos projetos.", "Your settings and data will be preserved automatically. Saves and presets stay in their project folders.", "Tus ajustes y datos se conservarán automáticamente. Las partidas y los presets permanecen en sus carpetas.")));
            if self.app_update.staged.is_none() {
                if !busy {
                    ui.label(style::body(&pal, &self.tr_source("After verification, confirm the installation before RunnerAuto closes.")));
                }
                ui.label(style::caps(&pal, &self.tr_source("Choose the installer used for your current installation")));
                ui.add_enabled_ui(!busy, |ui| {
                    for (i, asset) in release.installers.iter().enumerate() {
                        if ui.radio_value(&mut self.app_update.selected, Some(i), format!("{} · {}", if asset.msi { "MSI" } else { "EXE / NSIS" }, asset.name)).clicked() { self.app_update.failed = false; }
                    }
                });
            }
            ui.separator();
            ui.label(RichText::new(self.app_update.message_text(self.locale)).color(if self.app_update.failed { pal.warning } else { pal.text_secondary }));
            if self.app_update.download.is_some() {
                let total = self.app_update.selected.and_then(|i| release.installers.get(i)).map(|a| a.size).unwrap_or(1);
                let read = self.app_update.bytes.load(Ordering::Relaxed);
                style::segment_bar(ui, &pal, Some((read as f64 / total as f64).clamp(0.0, 1.0) as f32), ui.available_width(), 10.0, pal.success);
                ui.label(format!("{} / {}", format_bytes(read), format_bytes(total))); ui.spinner();
            } else if self.app_update.snapshot.is_some() {
                ui.spinner();
                ui.label(self.tr_source("Preserving and verifying data before opening the installer..."));
            } else if let Some(staged) = &self.app_update.staged {
                ui.label(RichText::new(self.tr_source("✓ Download and SHA-256 verified")).color(pal.success));
                ui.label(style::body(&pal, &format!("{} · {}", self.tr("Instalador", "Installer", "Instalador"), staged.installer.display())));
                if style::button(ui, &pal, &self.tr_source("Install now"), BtnKind::Success, Icon::Install, idle).clicked() { install_now = true; }
            } else if style::button(ui, &pal, &self.tr_source("Download and install"), BtnKind::Success, Icon::Download, idle && self.app_update.selected.is_some()).clicked() { download_now = true; }
        });
        if closed && !busy { self.app_update.dialog = false; self.app_update.staged = None; return; }
        if download_now {
            if let Some(asset) = self.app_update.selected.and_then(|i| release.installers.get(i)).cloned() {
                self.working = true; self.app_update.failed = false;
                self.app_update.message = Some(UpdateMessage::Text("Downloading the official installer..."));
                self.app_update.bytes.store(0, Ordering::Relaxed);
                let progress = self.app_update.bytes.clone();
                let (tx, rx) = mpsc::channel(); self.app_update.download = Some(rx);
                thread::spawn(move || { let _ = tx.send(download(asset, progress).map_err(|e| format!("{e:#}"))); });
            }
        }
        if install_now {
            match safe_program_location(&self.config).and_then(|_| save_config_checked(&self.config)) {
                Ok(()) => if let Some(staged) = self.app_update.staged.take() {
                    self.working = true; self.app_update.failed = false;
                    self.app_update.message = Some(UpdateMessage::Text("Creating a safety backup..."));
                    let (tx, rx) = mpsc::channel(); self.app_update.snapshot = Some(rx);
                    thread::spawn(move || { let _ = tx.send(backup(staged).and_then(|staged|{
                        schedule(&staged).inspect_err(|e|update_storage::failure(&staged.folder,&format!("START ERROR {e:#}")))?;
                        Ok(staged)
                    }).map_err(|e| format!("{e:#}"))); });
                },
                Err(e) => { self.app_update.failed = true; self.app_update.message = Some(UpdateMessage::Failure("Update blocked: {error}", format!("{e:#}"))); }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_update_notice_is_not_repeated_for_the_same_version() {
        let mut state = State::default();
        assert!(state.should_notify("v1.0.1"));
        assert!(!state.should_notify("v1.0.1"));
        assert!(state.should_notify("v1.0.2"));
        assert!(!state.should_notify("v1.0.2"));
    }

    #[test]
    fn manual_check_ignores_fresh_cache_and_respects_rate_limits() {
        assert!(!reuse_cache(Check::Manual, 105, 100, "v1.2.0", "1.1.0"));
        assert!(!reuse_cache(Check::Automatic, 105, 100, "v1.1.0", "1.1.0"));
        assert!(reuse_cache(Check::Automatic, 105, 100, "v1.2.0", "1.1.0"));
        assert!(!reuse_cache(Check::Automatic, 100 + CHECK_INTERVAL, 100, "v1.2.0", "1.1.0"));
        assert!(consult_api(Check::Manual, 105, 100, Some("v1.1.0"), "1.1.0"));
        assert!(!consult_api(Check::Manual, 105, 110, None, "1.1.0"));
        assert!(consult_api(Check::Automatic, 105, 100, None, "1.1.0"));
        assert!(consult_api(Check::Automatic, 105, 100, Some("v1.1.0"), "1.1.0"));
        assert!(!consult_api(Check::Automatic, 105, 100, Some("v1.2.0"), "1.1.0"));
    }

    #[test]
    fn newer_api_installer_wins_over_stale_manifest() {
        let mut best = None;
        for tag in ["v1.1.0", "v1.2.0", "v1.1.0"] {
            let body = serde_json::json!({"schema_version":1,"tag_name":tag,"assets":[{
                "name":"RunnerAuto-setup-x64.exe","size":19655775,
                "browser_download_url":format!("{RELEASES}/download/{tag}/RunnerAuto-setup-x64.exe"),
                "digest":format!("sha256:{}", "a".repeat(64))
            }]}).to_string();
            prefer_release(&mut best, parse_update(&body, true).unwrap(), body);
        }
        let (release, body) = best.unwrap();
        assert_eq!(release.tag, "v1.2.0");
        assert_eq!(parse_update(&body, false).unwrap().tag, release.tag);
        assert_eq!(release.installers.len(), 1);
    }

    #[test]
    fn app_release_reaches_about_and_notifications_independently_of_ports() -> Result<()> {
        let root = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
            install_root: root.path().into(), ..Default::default()
        }, false);
        app.notifications.push(NotificationKind::Info, "2 instalação(ões) têm uma nova versão disponível.");
        // Replay the public v1.2.0 response when supplied, otherwise use an offline fixture.
        let body = match std::env::var_os("RUNNERAUTO_V120_MANIFEST") {
            Some(path) => fs::read_to_string(path)?,
            None => serde_json::json!({"schema_version":1, "tag_name":"v1.2.0", "assets":[{
                "name":"RunnerAuto-setup-x64.exe","size":19655775,
                "browser_download_url":format!("{RELEASES}/download/v1.2.0/RunnerAuto-setup-x64.exe"),
                "digest":"sha256:8deb39428862f5a4bd4cecfecab76da9c16e395cf736477335f62cbf2bc6a9b3"
            }]}).to_string(),
        };
        if let Some(path) = std::env::var_os("RUNNERAUTO_V110_CACHE") {
            let cache: UpdateCache = serde_json::from_reader(File::open(path)?)?;
            let old = parse_update(cache.payload.as_deref().unwrap(), false)?;
            let now = cache.checked + 120;
            assert_eq!(old.tag, "v1.1.0");
            for mode in [Check::Automatic, Check::Manual] {
                assert!(!reuse_cache(mode, now, cache.checked, &old.tag, "1.1.0"));
                assert!(consult_api(mode, now, cache.retry_at, Some(&old.tag), "1.1.0"));
            }
        }
        assert!(newer(parse_update(&body, true)?, "1.2.0")?.is_none());
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            app.app_update.check = Some(rx);
            tx.send(Ok(newer(parse_update(&body, true)?, "1.1.0")?)).unwrap();
            app.poll_app_update(&ctx);
        }
        let items = app.notifications.entries();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].app_update_tag.as_deref(), Some("v1.2.0"));
        assert!(items[0].message.contains("RunnerAuto v1.2.0"));
        assert!(items[1].app_update_tag.is_none());
        let release = app.app_update.release.as_ref().unwrap();
        assert_eq!(release.installers[0].tag, "v1.2.0");
        assert_eq!(release.installers[0].name, "RunnerAuto-setup-x64.exe");
        app.activate_app_update_notice("v1.2.0");
        assert_eq!(app.app_update.dialog_open(), cfg!(all(windows, target_arch="x86_64")));
        Ok(())
    }

    #[test]
    fn staged_installer_is_bound_to_directory_version_and_content(){
        let d=tempfile::tempdir().unwrap();
        let folder=d.path().join("runnerauto-update-abc123");fs::create_dir(&folder).unwrap();
        let name="RunnerAuto-setup-x64.exe";
        let installer=folder.join(name);fs::write(&installer,b"MZ123").unwrap();
        let asset=Installer{tag:"v99.1.0".into(),url:format!("{RELEASES}/download/v99.1.0/{name}"),name:name.into(),msi:false,size:5,sha256:sha256_file(&installer).unwrap()};
        let mut s=Staged{installer,folder,asset,temporary:None};
        validate_staged(&s,d.path()).unwrap();
        assert!(validate_staged(&s,&s.folder).is_err());
        fs::write(&s.installer,b"MZ124").unwrap();
        assert!(validate_staged(&s,d.path()).is_err());
        s.asset.sha256=sha256_file(&s.installer).unwrap();
        s.asset.tag="v0.1.0".into();s.asset.url=format!("{RELEASES}/download/v0.1.0/{name}");
        assert!(validate_staged(&s,d.path()).is_err());
    }
    #[test]
    fn update_helper_obeys_policy(){
        let source=include_str!("../scripts/install-update.ps1");
        assert!(source.contains("FileShare]::Read") && source.contains("update.ready"));
        assert!(!source.to_ascii_lowercase().contains("-verb runas"));
    }
    #[test]
    fn stable_versions_only() {
        assert!(version("v1.10.0") > version("v1.9.0"));
        assert!(version("v1.2.3-beta").is_none());
        assert!(version("v1.2").is_none());
    }
    #[test]
    fn rejects_portable_or_unverified_installer() {
        let mut a = GithubAsset { name: "RunnerAuto-setup-x64.exe".into(), browser_download_url: format!("{RELEASES}/download/v1.1.0/RunnerAuto-setup-x64.exe"), size: 100, digest: Some(format!("sha256:{}", "a".repeat(64))) };
        assert!(installer_asset("v1.1.0", &a).is_some());
        a.digest = None; assert!(installer_asset("v1.1.0", &a).is_none());
        a.name = "RunnerAuto-portable.exe".into(); a.digest = Some("a".repeat(64));
        assert!(installer_asset("v1.1.0", &a).is_none());
    }

    #[test]
    fn updater_changes_language_without_changing_paths_or_versions() {
        let msg = UpdateMessage::Failure("Update blocked: {error}", "Download interrupted.".into());
        assert_eq!(msg.text(UiLocale::PtBr), "Atualização bloqueada: Download interrompido.");
        assert_eq!(msg.text(UiLocale::Es), "Actualización bloqueada: Descarga interrumpida.");
        assert_eq!(msg.text(UiLocale::En), "Update blocked: Download interrupted.");
        let path = r"C:\Jogos\Ação (RTX)\settings.json";
        for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
            assert!(localized_detail(locale, &format!("Update blocked. The application folder overlaps protected data ({path}).")).contains(path));
            assert!(UpdateMessage::Release("{tag} is available on the official GitHub.", "v1.3.2".into()).text(locale).contains("v1.3.2"));
            assert!(localized_detail(locale,"HTTP 429 / 403: retry after Unix time 123456").contains("123456"));
        }
    }
}
