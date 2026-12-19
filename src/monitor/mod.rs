use super::*;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
mod metrics;
mod storage;
mod ui;
#[cfg(windows)]
mod windows;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(super) struct Preferences {
    pub(super) enabled: bool,
    live: bool,
    memory: bool,
    recover: bool,
    limit: usize,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            live: true,
            memory: true,
            recover: true,
            limit: 100,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Session {
    session_id: String,
    timestamp: chrono::DateTime<chrono::Utc>,
    runnerauto_version: String,
    project_id: String,
    project_name: String,
    project_version: String,
    gpu_vendor: String,
    gpu: Option<String>,
    driver_version: Option<String>,
    profile: serde_json::Value,
    process_id: u32,
    capture_source: String,
    capture_status: String,
    duration_seconds: u64,
    metrics: metrics::Metrics,
}
fn vendor(v: GpuVendor) -> &'static str {
    match v {
        GpuVendor::Amd => "AMD",
        GpuVendor::Nvidia => "NVIDIA",
        GpuVendor::Intel => "INTEL",
        GpuVendor::Unknown => "UNKNOWN",
    }
}
fn folder(cfg: &UserConfig) -> PathBuf {
    cfg.install_root.join("Monitor").join("FPS")
}
#[cfg_attr(not(windows), allow(dead_code))]
enum Event {
    Running(String),
    History(PathBuf, Vec<Session>),
    Live(Session, Option<f64>),
    Empty,
    Error(String),
    Repair,
    Refresh,
}
#[cfg(windows)]
struct Task {
    prefs: Preferences,
    session: Session,
    root: PathBuf,
    dirs: Vec<PathBuf>,
    pid: u32,
    tx: Sender<Event>,
    ctx: egui::Context,
}
#[cfg(windows)]
impl Task {
    fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        self.ctx.request_repaint();
    }
}
pub(super) struct Monitor {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    ctx: egui::Context,
    stop: Option<Sender<bool>>,
    jobs: Vec<thread::JoinHandle<()>>,
    active: Option<String>,
    live: Option<(Session, Option<f64>)>,
    history: Vec<Session>,
    file: Option<PathBuf>,
    notice: Option<Event>,
    settings: bool,
    loading: bool,
}
impl Monitor {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            ctx: ctx.clone(),
            stop: None,
            jobs: vec![],
            active: None,
            live: None,
            history: vec![],
            file: None,
            notice: None,
            settings: false,
            loading: false,
        }
    }
    fn run(&mut self, f: impl FnOnce() -> Result<Event> + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.jobs.retain(|j| !j.is_finished());
        match thread::Builder::new()
            .name("RunnerAuto FPS".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("PresentMon")));
                let _ = tx.send(result.unwrap_or_else(|e| Event::Error(format!("{e:#}"))));
                ctx.request_repaint();
            }) {
            Ok(j) => self.jobs.push(j),
            Err(e) => {
                self.loading = false;
                self.notice = Some(Event::Error(e.to_string()))
            }
        }
    }
    pub(super) fn recover(&mut self, cfg: &UserConfig) {
        let root = folder(cfg);
        let prefs = cfg.monitor;
        if prefs.recover && root.is_dir() {
            self.run(move || {
                let _guard = storage::lock(&root)?;
                storage::recover(&root, prefs.limit)?;
                Ok(Event::Refresh)
            });
        }
    }
    pub(super) fn finish(&mut self, interrupted: bool) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(interrupted);
        }
        self.active = None;
        self.live = None;
    }
    pub(super) fn drain(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Running(id) => {
                    if self.stop.is_some() {
                        self.active = Some(id)
                    }
                }
                Event::History(path, rows) => {
                    if self.file.as_ref() == Some(&path) {
                        self.history = rows;
                        self.loading = false;
                    }
                }
                Event::Live(s, f) => {
                    if self.stop.is_some() {
                        self.live = Some((s, f))
                    }
                }
                Event::Refresh => {
                    self.file = None;
                    self.active = None;
                    self.live = None;
                }
                other => {
                    self.active = None;
                    self.live = None;
                    self.loading = false;
                    self.notice = Some(other);
                }
            }
        }
    }
    fn poll(&mut self, file: PathBuf) {
        self.drain();
        if self.file.as_ref() != Some(&file) {
            self.history.clear();
            self.file = Some(file.clone());
            self.loading = true;
            self.run(move || {
                let rows = storage::load(&file)?;
                Ok(Event::History(file, rows))
            });
        }
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.finish(true);
        for j in self.jobs.drain(..) {
            let _ = j.join();
        }
    }
}
#[cfg(windows)]
impl RunnerAutoApp {
    pub(super) fn start_fps(&mut self, pid: u32, mode: Option<XboxMode>) {
        let prefs = self.config.monitor;
        if !prefs.enabled || self.fps.stop.is_some() {
            return;
        }
        let Some(card) = self.session_project() else {
            return;
        };
        let Some(key) = self.active_game_session_key.as_ref() else {
            return;
        };
        let (version, target, engine, series_s) =
            if let Some(r) = self.config.installations.iter().find(|r| &r.id == key) {
                let m = mode.unwrap_or(self.config.launcher_mode);
                (
                    r.version.clone(),
                    Some(performance_profiles::Target::native(
                        r,
                        self.caps_for(r.gpu),
                    )),
                    format!("{m:?}"),
                    m == XboxMode::SeriesS,
                )
            } else if let Some(r) = self
                .config
                .external_engine_installations
                .iter()
                .find(|r| external_engine_key(r) == *key)
            {
                let m = self.config.engine_console(card);
                (
                    r.version.clone(),
                    performance_profiles::Target::external(
                        &self.config.install_root,
                        r,
                        self.caps_for(r.gpu.unwrap_or(self.gpu.vendor)),
                    )
                    .ok(),
                    format!("{m:?}"),
                    m == EngineConsoleMode::SeriesS,
                )
            } else {
                return;
            };
        let timestamp = chrono::Utc::now();
        let locale = self.locale;
        let session = Session {
            timestamp,
            session_id: format!("{}-{pid}", timestamp.timestamp_micros()),
            runnerauto_version: env!("CARGO_PKG_VERSION").into(),
            project_id: card.memory_filter_id().into(),
            project_name: card.label().into(),
            project_version: version,
            gpu_vendor: vendor(self.gpu.vendor).into(),
            gpu: self.gpu.names.first().cloned(),
            driver_version: None,
            profile: serde_json::Value::Null,
            process_id: 0,
            capture_source: "PresentMon 2.3.1 / ETW".into(),
            capture_status: "pending".into(),
            duration_seconds: 0,
            metrics: Default::default(),
        };
        let mut task = Task {
            root: folder(&self.config),
            dirs: self.active_game_scan_dirs(),
            prefs,
            session,
            pid,
            tx: self.fps.tx.clone(),
            ctx: self.fps.ctx.clone(),
        };
        let (tx, rx) = mpsc::channel();
        self.fps.stop = Some(tx);
        self.fps.notice = None;
        self.fps.run(move || {
            let mut profile = target
                .and_then(|t| performance_profiles::monitoring_profile(&t, locale, series_s))
                .unwrap_or_else(|| serde_json::json!({}));
            profile["engine_preset"] = engine.into();
            task.session.profile = profile;
            windows::collect(task, rx)?;
            Ok(Event::Refresh)
        });
    }
}
