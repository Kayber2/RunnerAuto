#[cfg(target_os="linux")] mod title;
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
mod metrics;
#[cfg(target_os="linux")] pub(crate) mod linux;
mod ranking;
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
    #[serde(default)]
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
pub(super) fn folder(cfg: &UserConfig) -> PathBuf {
    cfg.install_root.join("Monitor").join("FPS")
}
pub(crate) fn history_file(cfg: &UserConfig, gpu: GpuVendor, card: HomeProjectCard) -> PathBuf {
    storage::path(&folder(cfg), vendor(gpu), card.memory_filter_id())
}
/// Highest peak of the saved sessions lasting at least 30 s.
pub(crate) fn best_fps(file: &Path) -> Option<f64> {
    best_of(&storage::load(file).ok()?)
}

/// Snapshot of the statistics shown in the Home carousel hero panel.
/// Ranking values come from the same board and scoring function used by the monitor dashboard.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HomeHeroMetrics {
    pub best_fps: Option<f64>,
    pub fps_average: Option<f64>,
    pub fps_1_percent_low: Option<f64>,
    pub score: Option<f64>,
}

pub(crate) fn home_hero_metrics(
    cfg: &UserConfig,
    gpu: GpuVendor,
    card: HomeProjectCard,
) -> HomeHeroMetrics {
    let file = history_file(cfg, gpu, card);
    let board = ranking::Board::load(&folder(cfg), vendor(gpu)).ok();
    let summary = board
        .as_ref()
        .and_then(|board| ranking::summary(board, card.memory_filter_id()));
    let project_row = board.as_ref().and_then(|board| {
        board
            .rows
            .iter()
            .find(|row| row.session.project_id == card.memory_filter_id())
    });

    HomeHeroMetrics {
        best_fps: best_fps(&file),
        fps_average: project_row
            .and_then(|row| row.session.metrics.fps_average)
            .filter(|value| value.is_finite() && *value > 0.0),
        fps_1_percent_low: project_row
            .and_then(|row| row.session.metrics.fps_1_percent_low)
            .filter(|value| value.is_finite() && *value > 0.0),
        score: summary.map(|ranking| ranking.score),
    }
}
fn best_of(sessions: &[Session]) -> Option<f64> {
    sessions
        .iter()
        .filter(|s| s.duration_seconds >= 30)
        .filter_map(|s| s.metrics.fps_max)
        .filter(|v| v.is_finite() && *v > 0.)
        .max_by(f64::total_cmp)
}
#[cfg(test)]
#[test]
fn best_fps_needs_a_long_enough_valid_session() {
    let row = |seconds: u64, fps: Option<f64>| -> Session {
        let mut s: Session = serde_json::from_value(serde_json::json!({
            "session_id": "a", "timestamp": "2026-12-01T00:00:00Z", "runnerauto_version": "1.3.7",
            "project_id": "vodka", "project_name": "VODKA", "project_version": "1", "gpu_vendor": "AMD",
            "gpu": null, "driver_version": null, "process_id": 1, "capture_source": "t",
            "capture_status": "completed", "duration_seconds": seconds, "metrics": {}
        }))
        .unwrap();
        s.metrics.fps_max = fps;
        s
    };
    assert_eq!(best_of(&[]), None);
    assert_eq!(best_of(&[row(29, Some(200.)), row(30, Some(88.)), row(90, Some(0.)), row(90, None)]), Some(88.));
    assert_eq!(best_fps(Path::new("does-not-exist/vodka.json")), None);
}
#[cfg_attr(not(windows), allow(dead_code))]
enum Event {
    Running(Session),
    History(PathBuf, Result<Vec<Session>>),
    Live(Session, Option<f64>, VecDeque<(Instant, f64)>),
    Empty,
    Error(String),
    Repair,
    Refresh,
    Saved,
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
    panel_visible: Arc<AtomicBool>,
}
#[cfg(windows)]
impl Task {
    fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        if self.panel_visible.load(Ordering::Relaxed) {
            self.ctx.request_repaint();
        }
    }
}
pub(super) struct Monitor {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    ctx: egui::Context,
    pub(super) panel_visible: Arc<AtomicBool>,
    frametimes: VecDeque<(Instant, f64)>,
    live_samples: VecDeque<(Instant, f64)>,
    benchmarks: ui::Benchmarks,
    launch: Option<(u32, Option<XboxMode>)>,
    restart_pending: bool,
    stop: Option<Sender<bool>>,
    jobs: Vec<thread::JoinHandle<()>>,
    active: Option<String>,
    live: Option<(Session, Option<f64>)>,
    history: Vec<Session>,
    history_error: Option<String>,
    file: Option<PathBuf>,
    notice: Option<Event>,
    pub(super) storage_changed: bool,
    /// Bumped with the benchmarks, so other caches of the history reload.
    pub(super) revision: u64,
    settings: bool,
    loading: bool,
}
impl Monitor {
    pub(super) fn pauses_carousel(&self) -> bool {
        self.settings || self.loading || self.active.is_some() || self.jobs.iter().any(|j| !j.is_finished())
    }
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            ctx: ctx.clone(),
            panel_visible: Arc::new(AtomicBool::new(false)),
            frametimes: VecDeque::new(),
            live_samples: VecDeque::with_capacity(120),
            benchmarks: Default::default(),
            launch: None,
            restart_pending: false,
            stop: None,
            jobs: vec![],
            active: None,
            live: None,
            history: vec![],
            history_error: None,
            file: None,
            notice: None,
            storage_changed:false,
            revision: 0,
            settings: false,
            loading: false,
        }
    }
    fn run(&mut self, f: impl FnOnce() -> Result<Event> + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let panel_visible = self.panel_visible.clone();
        self.jobs.retain(|j| !j.is_finished());
        match thread::Builder::new()
            .name("RunnerAuto FPS".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("PresentMon")));
                let _ = tx.send(result.unwrap_or_else(|e| Event::Error(format!("{e:#}"))));
                if panel_visible.load(Ordering::Relaxed) || cfg!(target_os="linux") {
                    ctx.request_repaint();
                }
            }) {
            Ok(j) => self.jobs.push(j),
            Err(e) => {
                self.loading = false;
                self.notice = Some(Event::Error(e.to_string()))
            }
        }
    }
    pub(super) fn initialize_storage(&mut self, cfg: &UserConfig) {
        let root = folder(cfg);
        match storage::clear_once(&root) {
            Ok(_) => self.recover(cfg),
            Err(error) => {
                let message = format!(
                    "Não foi possível preparar o histórico em {}: {error:#}",
                    root.display()
                );
                eprintln!("RunnerAuto Monitor: {message}");
                self.notice = Some(Event::Error(message));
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
        self.launch = None;
        self.pause_capture(interrupted);
    }
    fn pause_capture(&mut self, interrupted: bool) {
        self.restart_pending = false;
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(interrupted);
        }
        self.active = None;
        self.live = None;
        self.frametimes.clear();
        self.live_samples.clear();
    }
    pub(super) fn carousel_live_fps(&self, card: HomeProjectCard) -> Option<f64> {
        let (session, _) = self.live.as_ref()?;
        if self.stop.is_none() || session.project_id != card.memory_filter_id() { return None; }
        let (at, fps) = self.live_samples.back()?;
        if at.elapsed() > Duration::from_secs(5) { return None; }
        Some(*fps).filter(|v| v.is_finite() && *v >= 0.)
    }

    pub(super) fn drain(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Running(session) => {
                    if self.stop.is_some() {
                        self.active = Some(session.project_id.clone());
                        self.live = Some((session, None));
                    }
                }
                Event::History(path, rows) => {
                    if self.file.as_ref() == Some(&path) {
                        match rows {
                            Ok(data) => self.history = data,
                            Err(error) => self.history_error = Some(format!("{} · {error:#}", path.display())),
                        }
                        self.loading = false;
                    }
                }
                Event::Live(s, f, graph) => {
                    if self.stop.is_some() {
                        self.notice=None;
                        self.active=Some(s.project_id.clone());
                        if !graph.is_empty() { self.frametimes = graph; }
                        let now = Instant::now();
                        if let Some(fps) = f.filter(|value| value.is_finite() && *value >= 0.0) {
                            self.live_samples.push_back((now, fps));
                        }
                        while self.live_samples.front().is_some_and(|(at, _)| {
                            now.duration_since(*at) > Duration::from_secs(30)
                        }) {
                            self.live_samples.pop_front();
                        }
                        while self.live_samples.len() > 120 {
                            self.live_samples.pop_front();
                        }
                        let current_fps = f.or_else(|| {
                            self.live.as_ref()
                                .filter(|(previous, _)| previous.project_id == s.project_id)
                                .and_then(|(_, previous_fps)| *previous_fps)
                        });
                        self.live = Some((s, current_fps));
                    }
                }
                Event::Refresh | Event::Saved => {
                    self.storage_changed=true;
                    self.file = None;
                    self.loading = false;
                    if self.stop.is_none() {
                        self.active = None;
                        self.live = None;
                        self.frametimes.clear();
                        self.live_samples.clear();
                        self.notice = None;
                    }
                    self.benchmarks.invalidate();
                    self.revision += 1;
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
        if self.file.as_ref() != Some(&file) {
            self.history.clear();
            self.history_error = None;
            self.file = Some(file.clone());
            self.loading = true;
            self.run(move || {
                let rows = storage::load(&file);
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
        self.fps.launch = Some((pid, mode));
        self.fps.restart_pending = self.config.monitor.enabled;
        self.resume_fps_if_ready();
    }

    pub(super) fn resume_fps_if_ready(&mut self) {
        if !self.fps.restart_pending { return; }
        // Wait without blocking the UI until the previous ETW session has
        // released its lock and queued its final history events.
        if self.fps.jobs.iter().any(|job| !job.is_finished()) {
            self.fps.ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        self.fps.drain();
        self.fps.restart_pending = false;
        let Some((root_pid, mode)) = self.fps.launch else { return };
        if self.stopping_game || self.game_stop_requested { return; }
        let pid = self.external_game_pid.unwrap_or(root_pid);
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
            capture_source: windows::CAPTURE_SOURCE.into(),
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
            panel_visible: self.fps.panel_visible.clone(),
        };
        let (tx, rx) = mpsc::channel();
        self.fps.stop = Some(tx);
        self.fps.frametimes.clear();
        self.fps.live_samples.clear();
        self.fps.notice = None;
        self.fps.run(move || {
            let mut profile = target
                .and_then(|t| performance_profiles::monitoring_profile(&t, locale, series_s))
                .unwrap_or_else(|| serde_json::json!({}));
            profile["engine_preset"] = engine.into();
            profile["platform"]="windows".into();
            #[cfg(target_arch="x86_64")]
            {
                // Rust 1.93 requires unsafe for CPUID. Newer compilers expose it as safe.
                #[allow(unused_unsafe)]
                fn cpu_leaf(leaf: u32) -> std::arch::x86_64::CpuidResult {
                    // SAFETY: every x86-64 processor supports CPUID. Check the extended
                    // leaf limit below before requesting the processor brand string.
                    unsafe { std::arch::x86_64::__cpuid(leaf) }
                }
                // Extended CPU brand string, queried once per capture.
                if cpu_leaf(0x80000000).eax >= 0x80000004 {
                    let mut bytes=Vec::new();
                    for leaf in 0x80000002..=0x80000004 {
                        let v=cpu_leaf(leaf);
                        for word in [v.eax,v.ebx,v.ecx,v.edx] {bytes.extend(word.to_le_bytes());}
                    }
                    profile["cpu"]=String::from_utf8_lossy(&bytes).trim_matches(char::from(0)).trim().into();
                }
            }
            task.session.profile = profile;
            windows::collect(task, rx)?;
            Ok(Event::Refresh)
        });
    }
}

impl Monitor {
    pub(super) fn inspector_peak(&self, project: HomeProjectCard, version: &str) -> Option<(f64, Option<f64>)> {
        self.history.iter().filter(|s| s.project_id == project.memory_filter_id() && s.project_version == version && s.metrics.vram_peak_mb.is_some())
            .max_by_key(|s| s.timestamp).map(|s| (s.metrics.vram_peak_mb.unwrap_or_default(), s.metrics.vram_total_mb))
    }
}

#[cfg(test)]
#[test]
fn pause_preserves_launch_until_game_ends() {
    let mut monitor = Monitor::new(&egui::Context::default());
    monitor.launch = Some((123, Some(XboxMode::SeriesS)));
    let (tx, rx) = mpsc::channel();
    monitor.stop = Some(tx);
    monitor.pause_capture(false);
    assert_eq!(rx.try_recv().unwrap(), false);
    assert_eq!(monitor.launch, Some((123, Some(XboxMode::SeriesS))));
    assert!(monitor.stop.is_none());
    monitor.restart_pending = true;
    monitor.finish(false);
    assert!(monitor.launch.is_none());
    assert!(!monitor.restart_pending);
}
