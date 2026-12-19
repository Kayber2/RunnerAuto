use super::*;
use metrics::Feed;
use std::{
    io::{BufRead, BufReader},
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::Stdio,
    sync::{Arc, Mutex},
};

type H = *mut std::ffi::c_void;
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    fn CloseHandle(h: H) -> i32;
    fn K32GetProcessMemoryInfo(h: H, info: *mut Counters, size: u32) -> i32;
    fn CreateJobObjectW(attr: usize, name: usize) -> H;
    fn SetInformationJobObject(h: H, class: i32, info: *const u64, len: u32) -> i32;
    fn AssignProcessToJobObject(h: H, p: H) -> i32;
    fn GetCurrentThread() -> H;
    fn SetThreadPriority(h: H, p: i32) -> i32;
}
#[repr(C)]
struct Counters {
    size: u32,
    faults: u32,
    peak: usize,
    working: usize,
    rest: [usize; 6],
}
fn ram(pid: u32) -> Option<f64> {
    unsafe {
        let h = OpenProcess(0x410, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut c: Counters = std::mem::zeroed();
        let ok = K32GetProcessMemoryInfo(h, &mut c, std::mem::size_of::<Counters>() as u32);
        CloseHandle(h);
        (ok != 0).then_some(c.working as f64 / 1048576.)
    }
}
#[repr(C)]
struct Item {
    name: *const u8,
    status: u32,
    value: i64,
}
#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryA(source: usize, user: usize, query: *mut H) -> u32;
    fn PdhAddEnglishCounterA(q: H, name: *const u8, user: usize, c: *mut H) -> u32;
    fn PdhCollectQueryData(q: H) -> u32;
    fn PdhGetFormattedCounterArrayA(
        c: H,
        fmt: u32,
        size: *mut u32,
        count: *mut u32,
        items: *mut Item,
    ) -> u32;
    fn PdhCloseQuery(q: H) -> u32;
}
struct Vram(H, H);
impl Drop for Vram {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
impl Vram {
    fn open() -> Option<Self> {
        unsafe {
            let mut q = std::ptr::null_mut();
            if PdhOpenQueryA(0, 0, &mut q) != 0 {
                return None;
            }
            let mut v = Self(q, std::ptr::null_mut());
            (PdhAddEnglishCounterA(
                q,
                b"\\GPU Process Memory(*)\\Dedicated Usage\0".as_ptr(),
                0,
                &mut v.1,
            ) == 0)
                .then_some(v)
        }
    }
    fn read(&self, pid: u32) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.0) != 0 {
                return None;
            }
            let (mut size, mut count) = (0, 0);
            PdhGetFormattedCounterArrayA(
                self.1,
                0x400,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            );
            if size == 0 || size > 4194304 {
                return None;
            }
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let ptr = buf.as_mut_ptr().cast::<Item>();
            if PdhGetFormattedCounterArrayA(self.1, 0x400, &mut size, &mut count, ptr) != 0
                || count as usize > buf.len() * 8 / std::mem::size_of::<Item>()
            {
                return None;
            }
            let prefix = format!("pid_{pid}_");
            let mut total = None;
            for x in std::slice::from_raw_parts(ptr, count as usize) {
                if !x.name.is_null()
                    && x.status <= 1
                    && x.value >= 0
                    && std::ffi::CStr::from_ptr(x.name.cast())
                        .to_bytes()
                        .starts_with(prefix.as_bytes())
                {
                    *total.get_or_insert(0.) += x.value as f64 / 1048576.;
                }
            }
            total
        }
    }
}
const PM: &[u8] = include_bytes!("../../tools/PresentMon-2.3.1-x64.exe");
const SHA: &str = "364e5d98d4d134bd54dd25c22ed2ca2f4883f8bc3ed6502bee0c151e3436d30c";
fn ensure(root: &Path) -> Result<PathBuf> {
    let dir = root.join("bin");
    let exe = dir.join("PresentMon-2.3.1-x64.exe");
    anyhow::ensure!(hex::encode(Sha256::digest(PM)) == SHA, "SHA-256");
    if fs::read(&exe).ok().as_deref() != Some(PM) {
        storage::atomic(&exe, PM)?;
    }
    let license = dir.join("LICENSE-PresentMon.txt");
    let text = include_bytes!("../../LICENSES/PresentMon-2.3.1.txt");
    if fs::read(&license).ok().as_deref() != Some(text.as_slice()) {
        storage::atomic(&license, text)?;
    }
    anyhow::ensure!(
        hex::encode(Sha256::digest(fs::read(&exe)?)) == SHA,
        "SHA-256"
    );
    Ok(exe)
}
fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    if let Some(dir) = exe.parent() {
        c.current_dir(dir);
    }
    c.creation_flags(0x08004000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
fn bounded(mut c: Command) -> Result<()> {
    let mut p = c.spawn()?;
    for _ in 0..80 {
        if let Some(exit) = p.try_wait()? {
            anyhow::ensure!(exit.success(), "PresentMon {exit}");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = p.kill();
    let _ = p.wait();
    bail!("PresentMon timeout")
}
pub(super) fn repair(root: &Path) -> Result<()> {
    let exe = ensure(root)?;
    let mut c = command(&exe);
    c.args([
        "--timed",
        "1",
        "--terminate_after_timed",
        "--no_csv",
        "--no_console_stats",
        "--session_name",
        "RunnerAutoProbe",
        "--process_id",
        &std::process::id().to_string(),
    ]);
    bounded(c)
}
struct Guard(Child, H);
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if !self.1.is_null() {
                CloseHandle(self.1);
            }
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn attach(p: &mut Guard) -> Result<()> {
    // JOBOBJECT_EXTENDED_LIMIT_INFORMATION on x64. Kill only the collector if the app dies.
    unsafe {
        p.1 = CreateJobObjectW(0, 0);
        let mut info = [0u64; 18];
        info[2] = 0x2000;
        if p.1.is_null()
            || SetInformationJobObject(p.1, 9, info.as_ptr(), 144) == 0
            || AssignProcessToJobObject(p.1, p.0.as_raw_handle() as H) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
    }
    Ok(())
}
fn candidates(root: u32, dirs: &[PathBuf]) -> HashSet<u32> {
    let mut ids = ops::find_game_processes(&[], &[root]);
    if ids.is_empty() && !dirs.is_empty() {
        ids = ops::find_game_processes(dirs, &[]);
    }
    ids.into_iter()
        .filter(|&pid| {
            let Some(path) = ops::process_executable_path(pid) else {
                return false;
            };
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            ![
                "launcher",
                "crash",
                "helper",
                "overlay",
                "updater",
                "conhost",
                "powershell",
                "cmd.exe",
                "webview",
                "presentmon",
                "splash",
                "reporter",
            ]
            .iter()
            .any(|s| name.contains(s))
                && (pid == root
                    || name == "game_scarlett_master.exe"
                    || ops::process_matches_any_dir(pid, dirs))
        })
        .collect()
}
pub(super) fn collect(mut task: Task, stop: Receiver<bool>) -> Result<()> {
    unsafe {
        SetThreadPriority(GetCurrentThread(), -1);
    }
    let root = &task.root;
    let _lock = storage::lock(root).or_else(|err| {
        if err
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.raw_os_error() == Some(33))
        {
            for _ in 0..25 {
                thread::sleep(Duration::from_millis(100));
                if let Ok(lock) = storage::lock(root) {
                    return Ok(lock);
                }
            }
        }
        Err(err)
    })?;
    let exe = ensure(root)?;
    if stop.try_recv().is_ok() {
        return Ok(());
    }
    let name = format!(
        "RunnerAuto-{}",
        &hex::encode(Sha256::digest(root.to_string_lossy().as_bytes()))[..16]
    );
    let mut initial = Feed::default();
    initial.allowed = candidates(task.pid, &task.dirs);
    let feed = Arc::new(Mutex::new(initial));
    let mut guard = Guard(
        command(&exe)
            .args([
                "--session_name",
                &name,
                "--stop_existing_session",
                "--output_stdout",
                "--v1_metrics",
                "--no_console_stats",
                "--no_track_gpu",
                "--no_track_input",
                "--no_track_display",
            ])
            .stdout(Stdio::piped())
            .spawn()?,
        std::ptr::null_mut(),
    );
    attach(&mut guard)?;
    let pipe = guard.0.stdout.take().context("stdout")?;
    let shared = feed.clone();
    let reader = thread::Builder::new().spawn(move || {
        unsafe {
            SetThreadPriority(GetCurrentThread(), -1);
        }
        let mut data = BufReader::new(pipe);
        let mut buf = Vec::with_capacity(512);
        loop {
            buf.clear();
            if !matches!(data.read_until(b'\n',&mut buf),Ok(n) if n>0) {
                break;
            }
            {
                let s = String::from_utf8_lossy(&buf);
                if let Ok(mut x) = shared.lock() {
                    x.line(&s)
                }
            }
        }
    })?;
    task.send(Event::Running(task.session.project_id.clone()));
    let start = Instant::now();
    let mut saved = start;
    let mut peaks = HashMap::new();
    let vram = task.prefs.memory.then(Vram::open).flatten();
    let mut fault = None;
    let interrupted = loop {
        let stop_now = match stop.recv_timeout(Duration::from_secs(2)) {
            Ok(v) => Some(v),
            Err(mpsc::RecvTimeoutError::Disconnected) => Some(true),
            _ => None,
        };
        let exit = guard.0.try_wait()?;
        if let Some(exit) = exit {
            fault = Some(format!("PresentMon / ETW · {exit}"));
        }
        let elapsed = start.elapsed().as_secs();
        let done = stop_now.is_some() || exit.is_some();
        if done && exit.is_none() {
            let mut c = command(&exe);
            c.args(["--session_name", &name, "--terminate_existing_session"]);
            let _ = bounded(c);
            for _ in 0..20 {
                if guard.0.try_wait()?.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            let _ = guard.0.kill();
            let _ = guard.0.wait();
        }
        if done {
            for _ in 0..200 {
                if reader.is_finished() {
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
        let allowed = if !done {
            Some(candidates(task.pid, &task.dirs))
        } else {
            None
        };
        let sample = {
            let mut f = feed.lock().map_err(|_| anyhow::anyhow!("CSV"))?;
            if let Some(a) = allowed {
                f.allowed = a;
            }
            f.sample()
        };
        if let Some((pid, mut metrics, live)) = sample {
            if task.prefs.memory {
                let (r, v) = peaks.entry(pid).or_insert((None::<f64>, None::<f64>));
                if let Some(x) = ram(pid) {
                    *r = Some(x.max(r.unwrap_or_default()))
                }
                if let Some(x) = vram.as_ref().and_then(|c| c.read(pid)) {
                    *v = Some(x.max(v.unwrap_or_default()))
                }
                metrics.ram_peak_mb = *r;
                metrics.vram_peak_mb = *v;
            }
            task.session.metrics = metrics;
            task.session.process_id = pid;
            task.session.duration_seconds = elapsed;
            if task.prefs.live && !done {
                task.send(Event::Live(task.session.clone(), live));
            }
            if task.prefs.recover && !done && saved.elapsed().as_secs() >= 60 {
                if let Err(e) = storage::checkpoint(root, &task.session) {
                    task.send(Event::Error(e.to_string()));
                }
                saved = Instant::now();
            }
        }
        if done {
            break stop_now.unwrap_or(true);
        }
    };
    drop(guard);
    if reader.is_finished() {
        let _ = reader.join();
    }
    if task.session.metrics.intervals > 0 {
        task.session.capture_status = if interrupted || fault.is_some() {
            "interrupted"
        } else {
            "completed"
        }
        .into();
        if task.prefs.recover {
            storage::checkpoint(root, &task.session)?;
        }
        storage::commit(root, &task.session, task.prefs.limit)?;
        if task.prefs.recover {
            fs::remove_file(root.join(format!(
                "{}.pending",
                task.session.timestamp.timestamp_micros()
            )))?;
        }
    } else if fault.is_none() {
        task.send(Event::Empty);
    }
    if let Some(e) = fault {
        bail!("{e}")
    }
    Ok(())
}
