#[path="modules.rs"]
mod modules;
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
#[allow(dead_code)] // Remaining fields are part of the Win32 FFI layout.
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_physical: u64,
    available_physical: u64,
    total_page_file: u64,
    available_page_file: u64,
    total_virtual: u64,
    available_virtual: u64,
    available_extended_virtual: u64,
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}
#[repr(C)]
#[allow(dead_code)] // Unread fields are required to match DXGI_ADAPTER_DESC exactly.
struct DxgiAdapterDesc {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    subsystem_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid_low: u32,
    adapter_luid_high: i32,
    flags: u32,
}
#[link(name = "dxgi")]
extern "system" {
    fn CreateDXGIFactory1(iid: *const Guid, factory: *mut H) -> i32;
}

struct ComHandle(H);
impl Drop for ComHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let vtable = *(self.0 as *mut *mut *mut std::ffi::c_void);
                let release: unsafe extern "system" fn(H) -> u32 =
                    std::mem::transmute(*vtable.add(2));
                release(self.0);
            }
        }
    }
}

fn system_ram_total_mb() -> Option<f64> {
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_physical: 0,
        available_physical: 0,
        total_page_file: 0,
        available_page_file: 0,
        total_virtual: 0,
        available_virtual: 0,
        available_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0 && status.total_physical > 0)
        .then_some(status.total_physical as f64 / 1_048_576.0)
}

fn system_vram_total_mb(gpu_name: Option<&str>, gpu_vendor: &str) -> Option<f64> {
    const IID_IDXGI_FACTORY1: Guid = Guid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };
    let mut raw_factory = std::ptr::null_mut();
    let created = unsafe { CreateDXGIFactory1(&IID_IDXGI_FACTORY1, &mut raw_factory) };
    if created < 0 || raw_factory.is_null() {
        return None;
    }
    let factory = ComHandle(raw_factory);
    let factory_vtable = unsafe { *(factory.0 as *mut *mut *mut std::ffi::c_void) };
    let enum_adapter: unsafe extern "system" fn(H, u32, *mut H) -> i32 =
        unsafe { std::mem::transmute(*factory_vtable.add(7)) };
    let expected_vendor = match gpu_vendor {
        "AMD" => Some(0x1002),
        "NVIDIA" => Some(0x10de),
        "INTEL" => Some(0x8086),
        _ => None,
    };
    let requested_name = gpu_name
        .map(|name| name.to_ascii_lowercase().chars().filter(|ch| ch.is_ascii_alphanumeric()).collect::<String>())
        .filter(|name| !name.is_empty());
    let mut vendor_matches = Vec::new();

    for index in 0..32u32 {
        let mut raw_adapter = std::ptr::null_mut();
        let result = unsafe { enum_adapter(factory.0, index, &mut raw_adapter) };
        if result < 0 || raw_adapter.is_null() {
            break;
        }
        let adapter = ComHandle(raw_adapter);
        let vtable = unsafe { *(adapter.0 as *mut *mut *mut std::ffi::c_void) };
        let get_desc: unsafe extern "system" fn(H, *mut DxgiAdapterDesc) -> i32 =
            unsafe { std::mem::transmute(*vtable.add(8)) };
        let mut desc = unsafe { std::mem::zeroed::<DxgiAdapterDesc>() };
        if unsafe { get_desc(adapter.0, &mut desc) } < 0 {
            continue;
        }
        if desc.dedicated_video_memory == 0 {
            continue;
        }
        let name = String::from_utf16_lossy(&desc.description)
            .trim_end_matches('\0')
            .to_ascii_lowercase();
        if expected_vendor == Some(desc.vendor_id) && requested_name.as_ref().is_some_and(|requested| {
            let normalized = name.chars().filter(|ch| ch.is_ascii_alphanumeric()).collect::<String>();
            normalized.contains(requested) || requested.contains(&normalized)
        }) {
            return Some(desc.dedicated_video_memory as f64 / 1_048_576.0);
        }
        if expected_vendor == Some(desc.vendor_id) {
            vendor_matches.push(desc.dedicated_video_memory);
        }
    }
    if requested_name.is_none() && vendor_matches.len() == 1 {
        return vendor_matches
            .first()
            .map(|bytes| *bytes as f64 / 1_048_576.0);
    }
    None
}

fn system_memory_totals(gpu_name: Option<&str>, gpu_vendor: &str) -> (Option<f64>, Option<f64>) {
    (
        system_ram_total_mb(),
        system_vram_total_mb(gpu_name, gpu_vendor),
    )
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
pub(super) const CAPTURE_SOURCE: &str = "PresentMon 2.3.1 / ETW";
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
    // Query in parallel so that CIM startup does not delay PresentMon.
    let gpu=task.session.gpu.clone();
    let mut driver=Some(thread::spawn(move||->Option<String>{
        use std::os::windows::process::CommandExt;
        let exe=PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let output=Command::new(exe).creation_flags(0x08000000).env("RA_GPU",gpu?)
            .args(["-NoProfile","-NonInteractive","-Command","Get-CimInstance Win32_VideoController -OperationTimeoutSec 5 | Where-Object Name -eq $env:RA_GPU | Select-Object -First 1 -ExpandProperty DriverVersion"]).output().ok()?;
        let version=String::from_utf8(output.stdout).ok()?.trim().to_owned();
        (output.status.success()&&!version.is_empty()&&version.chars().all(|c|c.is_ascii_digit()||c=='.')).then_some(version)
    }));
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
    task.send(Event::Running(task.session.clone()));
    let start = Instant::now();
    let mut saved = start;
    let mut candidate_scan = start;
    let mut observed_pid=0;
    let mut next_inventory=0;
    let (ram_total_mb, vram_total_mb) =
        system_memory_totals(task.session.gpu.as_deref(), &task.session.gpu_vendor);
    let mut peaks = HashMap::new();
    let vram = task.prefs.memory.then(Vram::open).flatten();
    let mut fault = None;
    let interrupted = loop {
        let stop_now = match stop.recv_timeout(Duration::from_secs(1)) {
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
        let allowed = if !done && candidate_scan.elapsed() >= Duration::from_secs(
            if task.session.process_id == 0 { 2 } else { 10 }
        ) {
            candidate_scan = Instant::now();
            Some(candidates(task.pid, &task.dirs))
        } else {
            None
        };
        let visible = task.prefs.live && !done && task.panel_visible.load(Ordering::Relaxed);
        let (sample,graph) = {
            let mut f = feed.lock().map_err(|_| anyhow::anyhow!("CSV"))?;
            if let Some(a) = allowed {
                f.allowed = a;
            }
            let sample=f.sample();
            let graph=if visible && sample.as_ref().is_some_and(|(_,m,_)|m.intervals!=task.session.metrics.intervals) {
                f.graph()
            } else {VecDeque::new()};
            (sample,graph)
        };
        if let Some((pid, mut metrics, live)) = sample {
            if pid!=observed_pid || elapsed>=next_inventory {
                if driver.as_ref().is_some_and(|d|d.is_finished()){task.session.driver_version=driver.take().and_then(|j|j.join().ok()).flatten();}
                if pid!=observed_pid { task.session.profile["modules"]=serde_json::json!([]); }
                observed_pid=pid;
                next_inventory=elapsed+if elapsed<10 {10}else{60};
                let files=modules::scan(pid);
                if !files.is_empty(){task.session.profile["modules"]=serde_json::json!(files);}
            }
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
            metrics.ram_total_mb = ram_total_mb;
            metrics.vram_total_mb = vram_total_mb;
            task.session.metrics = metrics;
            task.session.process_id = pid;
            task.session.duration_seconds = elapsed;
            if visible {
                task.send(Event::Live(task.session.clone(), live, graph));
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
        task.send(Event::Saved);
    } else if fault.is_none() {
        task.send(Event::Empty);
    }
    if let Some(e) = fault {
        bail!("{e}")
    }
    Ok(())
}
