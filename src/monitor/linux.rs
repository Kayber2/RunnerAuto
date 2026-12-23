//! Private Vulkan and MangoHud logs per launch. Never aggregate simultaneous swapchains.
use super::*;
use std::io::{BufRead, BufReader};
use std::process::Command;

pub(crate) struct Capture(pub(crate) tempfile::TempDir);
impl Capture {
    pub(crate) fn prepare(enabled: bool) -> Option<Self> {
        if !enabled {
            return None;
        }
        let dir = directories::BaseDirs::new()?
            .data_local_dir()
            .join("RunnerAuto/Capture");
        fs::create_dir_all(&dir).ok()?;
        tempfile::Builder::new()
            .prefix("runnerauto-fps-")
            .tempdir_in(dir)
            .ok()
            .map(Self)
    }
    pub(crate) fn pengvin_env(
        &self,
        cmd: &mut Command,
        boxed: bool,
        show: bool,
    ) -> Result<PathBuf> {
        let dir = self.0.path();
        let file = dir.join("MangoHud.conf");
        let settings = options(dir, show, "\n");
        fs::write(&file, format!("{settings}\n"))?;
        // PengVIn rebuilds the HUD environment for the title. Let the Vulkan
        // loader discover the session layer independently inside that process.
        let mut vars = vec![
            ("MANGOHUD", "1".to_string()),
            ("MANGOHUD_CONFIGFILE", file.display().to_string()),
            ("MANGOHUD_CONFIG", options(dir, show, ",")),
            ("RUNNERAUTO_CAPTURE", dir.display().to_string()),
        ];
        if let Ok((key, paths)) = install_present_layer(dir) {
            vars.push((key, paths));
            vars.push(("RUNNERAUTO_PRESENT", "1".into()));
        }
        for (key, value) in vars {
            if boxed {
                cmd.arg(format!("{key}={value}"));
            } else {
                cmd.env(key, value);
            }
        }
        Ok(file)
    }
    pub(crate) fn configure(&self, cmd: &mut Command) {
        configure(cmd, self.0.path());
    }
}
fn install_present_layer(dir: &Path) -> Result<(&'static str, String)> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let library = dir.join("librunnerauto_present.so");
    fs::write(
        &library,
        include_bytes!(concat!(env!("OUT_DIR"), "/librunnerauto_present.so")),
    )?;
    let manifest = serde_json::json!({
        "file_format_version":"1.0.0",
        "layer":{
            "name":"VK_LAYER_RUNNERAUTO_present", "type":"GLOBAL",
            "library_path":library, "api_version":"1.4.0", "implementation_version":"1",
            "description":"RunnerAuto frame timing",
            "enable_environment":{"RUNNERAUTO_PRESENT":"1"},
            "disable_environment":{"RUNNERAUTO_DISABLE_PRESENT":"1"}
        }
    });
    fs::write(dir.join("RunnerAuto.json"), serde_json::to_vec(&manifest)?)?;
    let key = if std::env::var_os("VK_IMPLICIT_LAYER_PATH").is_some_and(|p| !p.is_empty()) {
        "VK_IMPLICIT_LAYER_PATH"
    } else {
        "VK_ADD_IMPLICIT_LAYER_PATH"
    };
    let old = std::env::var_os(key).unwrap_or_default();
    let paths = std::env::join_paths(
        std::iter::once(dir.to_owned())
            .chain(std::env::split_paths(&old).filter(|p| !p.as_os_str().is_empty())),
    )?;
    Ok((
        key,
        paths
            .into_string()
            .map_err(|_| anyhow::anyhow!("Vulkan layer path"))?,
    ))
}

fn options(dir: &Path, show: bool, sep: &str) -> String {
    // MangoHud 0.7.2 skips autostart when no_display is set. Keep its
    // render loop alive even when the user wants a hidden overlay.
    let hidden = ["fps", "alpha=0", "background_alpha=0"].join(sep);
    let visibility = if show { "fps" } else { hidden.as_str() };
    [
        visibility,
        "autostart_log=1",
        "log_interval=0",
        "log_duration=0",
        "upload_logs=0",
        &format!("output_folder={}", dir.display()),
    ]
    .join(sep)
}
fn direct_source(card: HomeProjectCard) -> Option<&'static str> {
    match card {
        HomeProjectCard::PengVIn => Some("PengVIn / Vulkan"),
        HomeProjectCard::VictoryBogdy => Some("Victory Bogdy / Vulkan"),
        _ => None,
    }
}

pub(crate) fn configure_proton(cmd: &mut Command, dir: &Path, card: HomeProjectCard) {
    configure(cmd, dir);
    if direct_source(card).is_some() {
        // The loader runs inside Proton. Export the session path to the
        // command only, leaving MangoHud available on older loaders.
        if let Ok((key, paths)) = install_present_layer(dir) {
            cmd.env(key, paths).env("RUNNERAUTO_PRESENT", "1");
        }
    }
}

pub(crate) fn configure(cmd: &mut Command, dir: &Path) {
    let options = options(dir, false, ",");
    cmd.env("RUNNERAUTO_CAPTURE", dir)
        .env("MANGOHUD", "1")
        .env("MANGOHUD_CONFIG", options);
}

#[derive(Default)]
struct Samples {
    native: bool,
    previous_ns: Option<u64>,
    memory_read: Option<Instant>,
    driver_column: Option<usize>,
    driver: Option<String>,
    frames: metrics::Stream,
    last: Option<f64>,
    ram: Option<f64>,
    vram: Option<f64>,
    indexes: Option<(usize, Option<usize>, Option<usize>)>,
}
impl Samples {
    fn push(&mut self, line: &str) {
        let line = line.trim().trim_start_matches('\u{feff}');
        if self.native {
            let Ok(ns) = line.parse::<u64>() else { return };
            if let Some(previous) = self.previous_ns.replace(ns) {
                let dt = ns.saturating_sub(previous) as f64 / 1_000_000.;
                if (0.1..=60000.).contains(&dt) {
                    self.frames.push(dt);
                    self.last = Some(1000. / dt);
                }
            }
            return;
        }
        if self.indexes.is_none() {
            if let Some(i) = self.driver_column.take() {
                self.driver = line
                    .split(',')
                    .nth(i)
                    .map(|v| v.trim().trim_matches('"'))
                    .filter(|v| {
                        v.len() < 100
                            && v.chars().any(|c| c.is_ascii_digit())
                            && !v.contains(['/', '\\'])
                    })
                    .map(str::to_string);
            }
            self.driver_column = line.split(',').position(|c| {
                matches!(
                    c.trim().trim_matches('"').to_ascii_lowercase().as_str(),
                    "driver" | "gpu_driver" | "driver_version"
                )
            });
        }
        let mut cols = line.split(',');
        if line
            .split(',')
            .next()
            .is_some_and(|c| c.trim().trim_matches('"').eq_ignore_ascii_case("fps"))
        {
            let col = |name: &str| {
                line.trim()
                    .split(',')
                    .position(|c| c.trim().trim_matches('"').eq_ignore_ascii_case(name))
            };
            self.indexes = col("frametime").map(|ms| (ms, col("ram_used"), col("gpu_vram_used")));
            return;
        }
        let Some((ms, ram, vram)) = self.indexes else {
            return;
        };
        let mut elapsed = None;
        for (i, field) in cols.by_ref().enumerate() {
            if i != ms && Some(i) != ram && Some(i) != vram {
                continue;
            }
            let Some(value) = field
                .trim()
                .trim_matches('"')
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x > 0.)
            else {
                continue;
            };
            if i == ms && (0.1..=60000.).contains(&value) {
                elapsed = Some(value);
            }
            if Some(i) == ram {
                self.ram = Some(self.ram.unwrap_or(0.).max(value * 1024.));
            }
            if Some(i) == vram {
                self.vram = Some(self.vram.unwrap_or(0.).max(value * 1024.));
            }
        }
        if let Some(dt) = elapsed {
            self.frames.push(dt);
            self.last = Some(1000. / dt);
        }
    }
}
// Read memory outside the render thread. Only accept the process tagged
// with this session (a container PID can refer to another host process).
fn process_memory(path: &Path, tag: &str) -> Option<(Option<f64>, Option<f64>)> {
    let pid = path
        .file_stem()?
        .to_str()?
        .split('-')
        .nth(1)?
        .parse::<u32>()
        .ok()?;
    let root = PathBuf::from(format!("/proc/{pid}"));
    if !fs::read(root.join("environ"))
        .ok()?
        .split(|b| *b == 0)
        .any(|v| v == tag.as_bytes())
    {
        return None;
    }
    let mib = |line: &str| {
        let mut fields = line.split_whitespace().skip(1);
        let kb = fields.next()?.parse::<u64>().ok()?;
        (kb > 0 && matches!(fields.next(), Some("kB" | "KiB"))).then_some(kb as f64 / 1024.)
    };
    let status = fs::read_to_string(root.join("status")).ok()?;
    let ram = status
        .lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(mib);
    let mut vram = None;
    for fd in fs::read_dir(root.join("fd"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Ok(target) = fs::read_link(fd.path()) else {
            continue;
        };
        if !target.starts_with("/dev/dri") {
            continue;
        }
        if let Ok(info) = fs::read_to_string(root.join("fdinfo").join(fd.file_name())) {
            // Multiple descriptors can refer to the same DRM client.
            let value = info
                .lines()
                .find(|l| l.starts_with("drm-memory-vram:"))
                .and_then(mib);
            if value > vram {
                vram = value;
            }
        }
    }
    Some((ram, vram))
}
struct Log {
    input: BufReader<File>,
    pending: String,
    samples: Samples,
}
impl Log {
    fn read(&mut self, final_read: bool) -> Result<()> {
        let mut lines = 0;
        while final_read || lines < 10000 {
            lines += 1;
            let n = self
                .input
                .by_ref()
                .take(4096)
                .read_line(&mut self.pending)?;
            anyhow::ensure!(self.pending.len() < 4096, "MangoHud CSV");
            if n == 0 && self.pending.is_empty() {
                break;
            }
            if !final_read && !self.pending.ends_with('\n') {
                break;
            }
            if n > 0 && !self.pending.ends_with('\n') {
                continue;
            }
            self.samples.push(&self.pending);
            self.pending.clear();
        }
        Ok(())
    }
}
impl RunnerAutoApp {
    pub(crate) fn start_linux_fps(
        &mut self,
        capture: Option<Capture>,
        pid: u32,
        record: Option<(&Installation, XboxMode)>,
        external: Option<HomeProjectCard>,
    ) {
        let Some(capture) = capture else {
            if self.config.monitor.enabled {
                self.fps.notice = Some(Event::Error("RA-MANGO-DIR".into()));
            }
            return;
        };
        self.fps.finish(false);
        let prefs = self.config.monitor;
        let root = folder(&self.config);
        let (card, version, mut profile) = if let Some((r, mode)) = record {
            let target = performance_profiles::Target::native(r, self.caps_for(r.gpu));
            let mut profile = performance_profiles::monitoring_profile(
                &target,
                self.locale,
                mode == XboxMode::SeriesS,
            )
            .unwrap_or_else(|| serde_json::json!({}));
            profile["engine_preset"] = format!("{mode:?}").into();
            (
                port_manager::native_card(r.project),
                r.version.clone(),
                profile,
            )
        } else if let Some(card) = external {
            let r = self.config.external_engine_installations.iter().find(|e| {
                e.project == card
                    && self.active_game_session_key.as_deref() == Some(&external_engine_key(e))
            });
            let mode = self.config.engine_console(card);
            let mut data = r
                .and_then(|e| {
                    performance_profiles::Target::external(
                        &self.config.install_root,
                        e,
                        self.caps_for(e.gpu.unwrap_or(self.gpu.vendor)),
                    )
                    .ok()
                })
                .and_then(|t| {
                    performance_profiles::monitoring_profile(
                        &t,
                        self.locale,
                        mode == EngineConsoleMode::SeriesS,
                    )
                })
                .unwrap_or_else(|| serde_json::json!({}));
            data["engine_preset"] = format!("{mode:?}").into();
            (
                card,
                r.map(|e| e.version.clone())
                    .or_else(|| self.save_session.as_ref().map(|r| r.version.clone()))
                    .unwrap_or_default(),
                data,
            )
        } else {
            let cfg = &self.config.pengvin;
            let preset = match crate::pengvin_panel::selected_preset(
                cfg,
                self.gpu.vendor == GpuVendor::Nvidia,
            ) {
                Some("series_s") => "Series S".to_string(),
                Some("series_x") => "Series X".to_string(),
                Some("ps5") => "PS5".to_string(),
                Some("ps5_pro") => "PS5 Pro".to_string(),
                Some(id) => format!("profile.{id}"),
                None => "profile.custom".to_string(),
            };
            let mut profile = serde_json::json!({"graphics_preset":preset});
            let current = crate::pengvin_panel::benchmark_values(cfg);
            let get = |key: &str| {
                current
                    .get(&format!("display.{key}"))
                    .unwrap_or(&cfg.payload["display"][key])
            };
            if let Some(ms) = get("frame_interval").as_f64().filter(|v| *v > 0.) {
                profile["fps_limit"] = format!("{:.0}", 1000. / ms).into();
            }
            for (field, key) in [
                ("resolution", "output"),
                ("display_mode", "fullscreen"),
                ("upscaling", "upscaler"),
                ("upscaling_mode", "upscaler_quality"),
                ("frame_generator", "frame_generation"),
                ("frame_generation", "frame_generation_frames"),
            ] {
                if !get(key).is_null() {
                    profile[field] = get(key).clone();
                }
            }
            if let Some(v) = current.get("title.console") {
                profile["engine_preset"] = v.clone();
            }
            (
                HomeProjectCard::PengVIn,
                self.pengvin_library()
                    .map(|r| r.record.version)
                    .unwrap_or_else(|| "Radicle".into()),
                profile,
            )
        };
        if card != HomeProjectCard::PengVIn {
            profile["proton"] = crate::proton::capture_label(card).into();
        }
        profile["platform"] = "linux".into();
        let timestamp = chrono::Utc::now();
        let mut session = Session {
            timestamp,
            session_id: format!("{}-{pid}", timestamp.timestamp_micros()),
            runnerauto_version: env!("CARGO_PKG_VERSION").into(),
            project_id: card.memory_filter_id().into(),
            project_name: card.label().into(),
            project_version: version,
            gpu_vendor: vendor(self.gpu.vendor).into(),
            gpu: self.gpu.names.first().cloned(),
            driver_version: None,
            profile,
            process_id: pid,
            capture_source: "MangoHud / Vulkan".into(),
            capture_status: "running".into(),
            duration_seconds: 0,
            metrics: Default::default(),
        };
        let direct = direct_source(card);
        let (stop, rx) = mpsc::channel();
        self.fps.stop = Some(stop);
        self.fps.notice = None;
        let tx = self.fps.tx.clone();
        let ctx = self.fps.ctx.clone();
        self.fps.run(move || {
            let hardware = crate::linux_hardware::snapshot();
            let value = |key: &str| {
                hardware
                    .iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| value.as_str())
            };
            if let Some(driver) = value("Driver") {
                if driver
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    if let Ok(ver) =
                        fs::read_to_string(Path::new("/sys/module").join(driver).join("version"))
                    {
                        session.driver_version = Some(format!("{driver} {}", ver.trim()));
                    }
                }
            }
            if let Some(cpu) = value("CPU") {
                session.profile["cpu"] = cpu.into();
            }
            let total = |key: &str| {
                value(key)?
                    .split_whitespace()
                    .next()?
                    .parse::<f64>()
                    .ok()
                    .map(|gib| gib * 1024.)
            };
            let ram_total = total("RAM");
            let vram_total = total("VRAM");
            let mut logs = HashMap::<PathBuf, Log>::new();
            let mut checkpoint = Instant::now();
            let mut first = None;

            let start = Instant::now();
            let mut warned = false;
            let mut titles = if card == HomeProjectCard::LarpCity {
                title::Titles::new()
            } else {
                None
            };
            let tag = format!("RUNNERAUTO_CAPTURE={}", capture.0.path().display());
            let mut title_points = VecDeque::new();
            let mut title_stats = (0u64, 0.0f64, 0.0f64, 0u64);
            let _ = tx.send(Event::Running(session.clone()));
            ctx.request_repaint();
            loop {
                let end = match rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(interrupted) => Some(interrupted),
                    Err(mpsc::RecvTimeoutError::Disconnected) => Some(true),
                    _ => None,
                };
                for item in fs::read_dir(capture.0.path())?.flatten() {
                    let path = item.path();
                    let file = item.file_name().to_string_lossy().to_lowercase();
                    if !file.ends_with(".csv")
                        || file.ends_with("_summary.csv")
                        || logs.contains_key(&path)
                        || logs.len() >= 12
                        || !item.file_type()?.is_file()
                    {
                        continue;
                    }
                    if let Ok(f) = File::open(&path) {
                        logs.insert(
                            path,
                            Log {
                                input: BufReader::new(f),
                                pending: String::new(),
                                samples: Samples {
                                    native: direct.is_some()
                                        && file.starts_with("present-")
                                        && file
                                            .trim_end_matches(".csv")
                                            .split('-')
                                            .skip(1)
                                            .all(|v| v.parse::<u32>().is_ok()),
                                    ..Default::default()
                                },
                            },
                        );
                    }
                }
                for (path, log) in &mut logs {
                    let previous = log.samples.previous_ns;
                    log.read(end.is_some())?;
                    let data = &mut log.samples;
                    if prefs.memory
                        && data.native
                        && data.previous_ns != previous
                        && data
                            .memory_read
                            .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
                    {
                        data.memory_read = Some(Instant::now());
                        if let Some((ram, vram)) = process_memory(path, &tag) {
                            if ram > data.ram {
                                data.ram = ram;
                            }
                            if vram > data.vram {
                                data.vram = vram;
                            }
                        }
                    }
                }
                // Prefer direct presentation timestamps at equal duration. A
                // short-lived auxiliary window must not mask a longer game log.
                if let Some(log) = logs
                    .values()
                    .filter(|l| l.samples.last.is_some())
                    .max_by_key(|l| {
                        (
                            if direct.is_some() {
                                l.samples.frames.duration_seconds()
                            } else {
                                0
                            },
                            l.samples.native,
                            l.samples.frames.metrics().intervals,
                        )
                    })
                {
                    let source = if log.samples.native {
                        direct.expect("direct stream has a registered source")
                    } else {
                        "MangoHud / Vulkan"
                    };
                    if session.capture_source != source {
                        first = None;
                        session.capture_source = source.into();
                    }
                    let data = &log.samples;
                    if let Some(driver) = &data.driver {
                        session.driver_version = Some(driver.clone());
                    }
                    let previous = session.metrics.intervals;
                    session.metrics = data.frames.metrics();
                    let changed = session.metrics.intervals != previous;
                    first.get_or_insert_with(Instant::now);
                    // Use the duration of the chosen stream even on a delayed flush.
                    session.duration_seconds = data.frames.duration_seconds();
                    if prefs.memory {
                        session.metrics.ram_total_mb = ram_total;
                        session.metrics.vram_total_mb = vram_total;
                        session.metrics.ram_peak_mb = data.ram;
                        session.metrics.vram_peak_mb = data.vram;
                    }
                    if changed && prefs.live {
                        let _ = tx.send(Event::Live(
                            session.clone(),
                            data.frames.recent.or(data.last),
                            data.frames.graph(),
                        ));
                        ctx.request_repaint();
                    }
                    if prefs.recover && checkpoint.elapsed() >= Duration::from_secs(30) {
                        let _ = storage::checkpoint(&root, &session);
                        checkpoint = Instant::now();
                    }
                } else if let Some((fps, ms)) = titles.as_mut().and_then(|t| t.sample(pid, &tag)) {
                    let last_frame = Instant::now();
                    session.duration_seconds = last_frame
                        .saturating_duration_since(*first.get_or_insert(last_frame))
                        .as_secs();
                    session.capture_source = "LarpCity · XWayland / X11".into();
                    title_stats.0 += 1;
                    title_stats.1 += fps;
                    session.metrics.fps_average = Some(title_stats.1 / title_stats.0 as f64);
                    session.metrics.fps_max = Some(session.metrics.fps_max.unwrap_or(0.).max(fps));
                    if let Some(dt) = ms {
                        title_points.push_back((last_frame, dt));
                        if title_points.len() > 64 {
                            title_points.pop_front();
                        }
                        title_stats.2 += dt;
                        title_stats.3 += 1;
                        session.metrics.frametime_average_ms =
                            Some(title_stats.2 / title_stats.3 as f64);
                    }
                    if prefs.live {
                        let _ = tx.send(Event::Live(
                            session.clone(),
                            Some(fps),
                            title_points.clone(),
                        ));
                        ctx.request_repaint();
                    }
                    if prefs.recover && checkpoint.elapsed() >= Duration::from_secs(30) {
                        let _ = storage::checkpoint(&root, &session);
                        checkpoint = Instant::now();
                    }
                }
                if let Some(interrupted) = end {
                    if session.metrics.fps_average.is_none() {
                        return Ok(Event::Error(
                            if logs.is_empty() {
                                "RA-MANGO-NO-CSV"
                            } else {
                                "RA-MANGO-NO-FRAMES"
                            }
                            .into(),
                        ));
                    }
                    session.capture_status = if interrupted {
                        "interrupted"
                    } else {
                        "completed"
                    }
                    .into();
                    let _lock = {
                        let mut tries = 0;
                        loop {
                            match storage::lock(&root) {
                                Ok(file) => break file,
                                Err(e)
                                    if tries < 20
                                        && e.downcast_ref::<io::Error>().is_some_and(|e| {
                                            e.kind() == io::ErrorKind::WouldBlock
                                        }) =>
                                {
                                    tries += 1;
                                    thread::sleep(Duration::from_millis(50));
                                }
                                Err(e) => return Err(e),
                            }
                        }
                    };
                    storage::commit(&root, &session, prefs.limit)?;
                    return Ok(Event::Saved);
                }
                if first.is_none() && start.elapsed().as_secs() >= 15 && !warned {
                    warned = true;
                    let _ = tx.send(Event::Error("MangoHud · Vulkan · CSV".into()));
                    ctx.request_repaint();
                }
            }
        });
    }
}
#[test]
fn csv_real_columns_and_scope() {
    let mut samples = Samples::default();
    samples.push("os,cpu,gpu,ram");
    samples.push("fps,frametime,cpu_load,gpu_vram_used,ram_used,elapsed");
    samples.push("0,NaN,0,0,0,0");
    for _ in 0..120 {
        samples.push("50,20,21,5,10,2000000");
    }
    assert_eq!(samples.frames.metrics().fps_average, Some(50.));
    assert_eq!(samples.frames.metrics().fps_1_percent_low, Some(50.));
    assert_eq!(samples.ram, Some(10240.));
    assert_eq!(samples.vram, Some(5120.));
    assert!(Capture::prepare(false).is_none());
}

#[test]
fn linux_log_reaches_history_and_ranking() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: dir.path().to_owned(),
            ..Default::default()
        },
        false,
    );
    let capture = Capture::prepare(true).unwrap();
    let mut sample = String::from(
        "os,gpu_driver\nLinux,Mesa 25.1\nfps,frametime,cpu_load,gpu_vram_used,ram_used,elapsed\n",
    );
    sample.push_str(&"50,20,12,6,9,500\n".repeat(1500));
    fs::write(capture.0.path().join("game_test.csv"), sample).unwrap();
    app.config
        .pengvin
        .overrides
        .insert("display.output".into(), serde_json::json!("1920x1080"));
    app.config
        .pengvin
        .overrides
        .insert("title.console".into(), serde_json::json!("series-s"));
    app.start_linux_fps(Some(capture), 321, None, None);
    app.config.pengvin.overrides.clear();
    app.fps.finish(false);
    for job in app.fps.jobs.drain(..) {
        job.join().unwrap();
    }
    app.fps.drain();
    let root = folder(&app.config);
    let file = storage::path(&root, "AMD", "pengvin");
    let rows = storage::load(&file).unwrap();
    assert_eq!(rows.len(), 1);
    let s = rows[0].clone();
    assert_eq!(s.driver_version.as_deref(), Some("Mesa 25.1"));
    assert_eq!(s.profile["resolution"], "1920x1080");
    assert_eq!(s.profile["engine_preset"], "series-s");
    assert_eq!(s.metrics.fps_average, Some(50.));
    assert_eq!(s.metrics.intervals, 1500);
    assert_eq!(s.capture_source, "MangoHud / Vulkan");
    assert_eq!(s.duration_seconds, 30);
    assert_eq!(ranking::calculate(&root, &s).unwrap().unwrap().rank, 1);
}

#[test]
fn hidden_hud_keeps_logging_and_passes_options_inside_distrobox() {
    let cap = Capture::prepare(true).unwrap();
    let mut cmd = Command::new("distrobox");
    let file = cap.pengvin_env(&mut cmd, true, false).unwrap();
    let config = fs::read_to_string(file).unwrap();
    assert!(!config.contains("no_display"));
    assert!(config.contains("alpha=0\n"));
    assert!(cmd.get_args().any(|a| a == "MANGOHUD=1"));
    assert!(cmd.get_args().any(|a| a == "RUNNERAUTO_PRESENT=1"));
    assert!(cmd
        .get_args()
        .any(|a| a.to_string_lossy().contains("log_interval=0")));
}

#[test]
#[ignore = "Set RUNNERAUTO_TEST_MANGO_CSV to a real per-frame log of at least 30 seconds"]
fn replay_real_mango_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = RunnerAutoApp::new_with_config(
        &egui::Context::default(),
        UserConfig {
            install_root: dir.path().to_owned(),
            ..Default::default()
        },
        false,
    );
    let cap = Capture::prepare(true).unwrap();
    fs::copy(
        std::env::var_os("RUNNERAUTO_TEST_MANGO_CSV").unwrap(),
        cap.0.path().join("probe.csv"),
    )
    .unwrap();
    app.start_linux_fps(Some(cap), 321, None, None);
    for _ in 0..100 {
        thread::sleep(Duration::from_millis(50));
        app.fps.drain();
        if !app.fps.frametimes.is_empty() {
            break;
        }
    }
    assert!(!app.fps.frametimes.is_empty());
    assert!(app.fps.live.as_ref().unwrap().1.unwrap() > 0.);
    app.fps.finish(false);
    for job in app.fps.jobs.drain(..) {
        job.join().unwrap();
    }
    app.fps.drain();
    let root = folder(&app.config);
    let rows = storage::load(&storage::path(&root, "AMD", "pengvin")).unwrap();
    let s = &rows[0];
    eprintln!(
        "{} seconds, {} frames, avg {:?}, low {:?}",
        s.duration_seconds, s.metrics.intervals, s.metrics.fps_average, s.metrics.fps_1_percent_low
    );
    assert_eq!(ranking::calculate(&root, s).unwrap().unwrap().rank, 1);
    assert_eq!(storage::reset_benchmarks(&root).unwrap(), 1);
    assert!(ranking::Board::load(&root, "AMD").unwrap().rows.is_empty());
}

#[test]
fn pengvin_present_intervals_and_private_layer() {
    let cap = Capture::prepare(true).unwrap();
    let mut cmd = Command::new("pengvin");
    cap.pengvin_env(&mut cmd, false, false).unwrap();
    assert!(cmd.get_envs().any(|(k, _)| k == "RUNNERAUTO_PRESENT"));
    let path = cap.0.path().to_owned();
    assert!(path.join("RunnerAuto.json").is_file());
    assert!(path.join("librunnerauto_present.so").is_file());
    drop(cap);
    assert!(!path.exists());
    let mut s = Samples {
        native: true,
        ..Default::default()
    };
    for line in ["present_ns", "10000000", "bad", "30000000", "50000000"] {
        s.push(line);
    }
    assert_eq!(s.frames.metrics().intervals, 2);
    assert_eq!(s.frames.metrics().fps_average, Some(50.));
}

#[test]
#[ignore = "Set RUNNERAUTO_TEST_VULKAN_PROBE to the compiled headless Vulkan probe"]
fn pengvin_live_vulkan_ranking() {
    live_vulkan_ranking(HomeProjectCard::PengVIn, false, true);
}

#[test]
fn victory_enables_both_backends_for_this_launch_only() {
    let cap = Capture::prepare(true).unwrap();
    for card in [HomeProjectCard::VictoryBogdy, HomeProjectCard::Vodka] {
        let mut cmd = Command::new("umu-run");
        configure_proton(&mut cmd, cap.0.path(), card);
        let has = |name: &str| {
            cmd.get_envs()
                .any(|(key, value)| key == name && value.is_some())
        };
        assert!(has("MANGOHUD") && has("MANGOHUD_CONFIG"));
        assert_eq!(
            has("RUNNERAUTO_PRESENT"),
            card == HomeProjectCard::VictoryBogdy
        );
        assert_eq!(
            has("VK_ADD_IMPLICIT_LAYER_PATH") || has("VK_IMPLICIT_LAYER_PATH"),
            card == HomeProjectCard::VictoryBogdy
        );
    }
}

#[test]
#[ignore = "Requires the headless Vulkan probe"]
fn victory_direct_only() {
    live_vulkan_ranking(HomeProjectCard::VictoryBogdy, false, true);
}

#[test]
#[ignore = "Requires the headless Vulkan probe and MangoHud"]
fn victory_with_mangohud() {
    live_vulkan_ranking(HomeProjectCard::VictoryBogdy, true, true);
}

#[test]
#[ignore = "Requires the headless Vulkan probe and MangoHud"]
fn victory_mangohud_fallback() {
    live_vulkan_ranking(HomeProjectCard::VictoryBogdy, true, false);
}

#[cfg(test)]
fn live_vulkan_ranking(card: HomeProjectCard, mango: bool, direct: bool) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = RunnerAutoApp::new_with_config(
        &egui::Context::default(),
        UserConfig {
            install_root: dir.path().to_owned(),
            ..Default::default()
        },
        false,
    );
    let cap = Capture::prepare(true).unwrap();
    let mut cmd = Command::new("/usr/bin/env");
    let external = (card != HomeProjectCard::PengVIn).then_some(card);
    if external.is_some() {
        configure_proton(&mut cmd, cap.0.path(), card);
        if !direct {
            cmd.env("RUNNERAUTO_DISABLE_PRESENT", "1");
        }
        if !mango {
            cmd.env_remove("MANGOHUD").env("DISABLE_MANGOHUD", "1");
        }
    } else {
        // Exercise concurrent fallback discovery without adding its frames.
        fs::write(
            cap.0.path().join("hud.csv"),
            format!("fps,frametime\n{}", "50,20\n".repeat(100)),
        )
        .unwrap();
        cap.pengvin_env(&mut cmd, true, false).unwrap();
        cmd.arg("/usr/bin/env").args([
            "-u",
            "MANGOHUD",
            "-u",
            "MANGOHUD_CONFIG",
            "-u",
            "MANGOHUD_CONFIGFILE",
            "DISABLE_MANGOHUD=1",
        ]);
    }
    cmd.arg(std::env::var_os("RUNNERAUTO_TEST_VULKAN_PROBE").unwrap());
    let log_dir = cap.0.path().to_owned();
    let mut child = cmd.spawn().unwrap();
    app.start_linux_fps(Some(cap), child.id(), None, external);
    let mut live = false;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        thread::sleep(Duration::from_millis(100));
        app.fps.drain();
        live |= !app.fps.frametimes.is_empty();
    }
    if external.is_some() {
        let files = fs::read_dir(log_dir)
            .unwrap()
            .flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(files.iter().any(|n| n.starts_with("present-")), direct);
        assert_eq!(
            files.iter().any(|n| n.ends_with(".csv")
                && !n.starts_with("present-")
                && !n.ends_with("_summary.csv")),
            mango
        );
    }
    app.fps.finish(false);
    for job in app.fps.jobs.drain(..) {
        job.join().unwrap();
    }
    app.fps.drain();
    assert!(live);
    let root = folder(&app.config);
    let rows = storage::load(&storage::path(&root, "AMD", card.memory_filter_id())).unwrap();
    assert_eq!(rows.len(), 1);
    let s = &rows[0];
    eprintln!(
        "{} seconds, {} intervals, avg {:?}, low {:?}, RAM {:?}",
        s.duration_seconds,
        s.metrics.intervals,
        s.metrics.fps_average,
        s.metrics.fps_1_percent_low,
        s.metrics.ram_peak_mb
    );
    assert_eq!(s.project_id, card.memory_filter_id());
    assert_eq!(s.project_name, card.label());
    if direct {
        assert_eq!(s.capture_source, direct_source(card).unwrap());
        assert_eq!(s.metrics.intervals, 1600);
    } else {
        assert_eq!(s.capture_source, "MangoHud / Vulkan");
    }
    assert!(s.metrics.fps_average.unwrap() > 0.);
    assert!(s.metrics.fps_max.unwrap() > 0.);
    assert!(s.metrics.fps_1_percent_low.unwrap() > 0.);
    assert!(s.metrics.frametime_average_ms.unwrap() > 0.);
    assert!(s.metrics.ram_peak_mb.unwrap() > 0.);
    assert_eq!(ranking::calculate(&root, s).unwrap().unwrap().rank, 1);
}
