//! Keep setup, GUI and gameplay in the same environment as PengVIn's official launcher.
use super::*;
use std::io::{Read, Seek, SeekFrom};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Action {
    Run,
    Retry,
    Setup,
    Mesa,
}
use Action::*;
impl Action {
    pub(crate) fn game(self) -> bool {
        matches!(self, Run | Retry)
    }
    pub(crate) fn verb(self) -> &'static str {
        match self {
            Run | Retry => "run",
            Setup | Mesa => "setup",
        }
    }
    pub(crate) fn next(self, code: Option<i32>, output: &str) -> Option<Self> {
        match (self, code) {
            (Run, Some(11))
                if output.contains("no patched RADV at ")
                    && output.contains("pengvin setup builds it") =>
            {
                Some(Mesa)
            }
            (Mesa, Some(0)) => Some(Retry),
            _ => None,
        }
    }
}
pub(crate) struct Job {
    pub stop: Option<std::thread::JoinHandle<()>>,
    pub child: std::process::Child,
    pub action: Action,
    pub log: PathBuf,
    pub started: Instant,
}
pub(crate) fn tail(path: &Path) -> String {
    let read = || -> std::io::Result<String> {
        let mut file = fs::File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(4096)))?;
        let mut buf = Vec::new();
        file.take(4096).read_to_end(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).trim().to_owned())
    };
    read().unwrap_or_default()
}

pub(crate) fn selected_profile(cfg: &Path) -> Option<String> {
    let prefs = fs::read(cfg.join("gui.json")).ok()?;
    let prefs: serde_json::Value = serde_json::from_slice(&prefs).ok()?;
    let name = prefs["profile"].as_str()?;
    let config = fs::read_to_string(cfg.join("config.toml"))
        .ok()?
        .parse::<toml::Table>()
        .ok()?;
    config.get("profile")?.get(name)?;
    Some(name.to_owned())
}

// Read only the container name, never execute the desktop command or its arguments.
fn box_name(text: &str, exe: &Path) -> Option<String> {
    let line = text.lines().find_map(|l| l.strip_prefix("Exec="))?;
    let (prefix, rest) = line.split_once(" -- ")?;
    let mut args = prefix.split_ascii_whitespace().map(|a| a.trim_matches('"'));
    if Path::new(args.next()?).file_name()? != "distrobox"
        || args.next()? != "enter"
        || args.next()? != "-n"
    {
        return None;
    }
    let name = args.next()?;
    if args.next().is_some()
        || !name.as_bytes().first()?.is_ascii_alphanumeric()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return None;
    }
    let bin = rest
        .strip_suffix(" gui")?
        .trim_matches('"')
        .replace("%%", "%");
    if !Path::new(&bin).is_absolute() || fs::canonicalize(bin).ok()? != exe {
        return None;
    }
    Some(name.to_owned())
}

#[cfg(test)]
pub(crate) fn command(root: &Path, exe: &Path, action: Action) -> Command {
    command_inner(root,exe,action,None).expect("no capture configuration")
}
pub(crate) fn command_inner(root:&Path,exe:&Path,action:Action,
    capture:Option<(&crate::monitor::linux::Capture,bool)>) -> Result<Command> {
    let mut locations = vec![root.join("Ports/Linux"), root.join("Ports/Linux/AMD")];
    if let Some(d) = directories::BaseDirs::new() {
        locations.insert(0, d.data_dir().to_owned());
        locations.push(d.home_dir().join(".local/share"));
    }
    let container = locations.into_iter().find_map(|base| {
        let text = fs::read_to_string(base.join("applications/pengvin.desktop")).ok()?;
        box_name(&text, exe)
    });
    let container = container.or_else(|| {
        // Older RunnerAuto installers redirected XDG_DATA_HOME. The menu entry may be gone.
        // Use only the fixed official box name, never any arguments from logs.
        // An update may only log the Radicle fetch. Check earlier installs too.
        let logs = root.join("Logs/PengVIn");
        let found = fs::read_dir(logs)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with("install-")
                    || !name.ends_with(".log")
                    || !entry.file_type().is_ok_and(|f| f.is_file())
                {
                    return false;
                }
                let mut buf = Vec::new();
                fs::File::open(entry.path())
                    .and_then(|f| f.take(32768).read_to_end(&mut buf))
                    .is_ok()
                    && String::from_utf8_lossy(&buf)
                        .contains("Setting up the pengvin Distrobox to build in")
            });
        found.then(|| "pengvin".to_owned())
    });
    let container = container.or_else(|| has_box().then(|| "pengvin".to_owned()));
    // Immutable hosts (Bazzite, Silverblue) cannot build Mesa: create the box first.
    if container.is_none() && matches!(action, Setup | Mesa) && on_path("distrobox") && !host_can_build() {
        let mut cmd = Command::new("/bin/bash");
        cmd.args(["-c", CREATE_BOX, "pengvin-box", include_str!("../scripts/pengvin-mesa.sh")])
            .arg(exe);
        return Ok(finish(cmd, action));
    }
    let cmd = if let Some(name) = container {
        let mut c = Command::new("distrobox");
        c.args(["enter", "-n", &name, "--"]);
        if name == "pengvin" && matches!(action, Setup | Mesa) {
            c.args([
                "/bin/bash",
                "-c",
                include_str!("../scripts/pengvin-mesa.sh"),
                "pengvin-mesa",
            ]);
        }
        if let Some((cap,show))=capture {
            c.arg("/usr/bin/env");
            cap.pengvin_env(&mut c,true,show)?;
        }
        c.arg(exe);
        c
    } else {
        let mut native=Command::new(exe);
        if let Some((cap,show))=capture { cap.pengvin_env(&mut native,false,show)?; }
        native
    };
    Ok(finish(cmd, action))
}

const CREATE_BOX: &str = r#"set -eu
script=$1; shift
distrobox create --yes -n pengvin -i docker.io/library/archlinux:latest
exec distrobox enter -n pengvin -- /bin/bash -c "$script" pengvin-mesa "$@"
"#;

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}
fn host_can_build() -> bool {
    ["c++", "ninja", "glslangValidator"].iter().all(|t| on_path(t))
}
fn has_box() -> bool {
    Command::new("distrobox")
        .args(["list", "--no-color"])
        .stdin(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.split('|').nth(1).is_some_and(|n| n.trim() == "pengvin"))
        })
}

fn finish(mut cmd: Command, action: Action) -> Command {
    cmd.arg(action.verb());
    if action == Mesa {
        // Unlike run, setup does not select the last GUI profile by default.
        if let Some(dirs) = directories::BaseDirs::new() {
            let cfg = dirs.config_dir().join("PengVIn");
            if let Some(name) = selected_profile(&cfg) {
                cmd.arg("--profile").arg(name);
            }
        }

    }
    cmd.stdin(std::process::Stdio::null());
    cmd
}

#[test]
fn missing_radv_repairs_once() {
    let msg="pengvin: no patched RADV at /home/user/.local/share/PengVIn/deps/mesa-inst/share/vulkan/icd.d/radeon_icd.x86_64.json: pengvin setup builds it";
    assert_eq!(Run.next(Some(11), msg), Some(Mesa));
    assert_eq!(Mesa.next(Some(0), ""), Some(Retry));
    assert_eq!(Retry.next(Some(11), msg), None);
    assert_eq!(Mesa.next(Some(40), "build failed"), None);
    assert_eq!(
        Run.next(Some(11), "no Vulkan driver manifest at /other"),
        None
    );
    assert_eq!(Run.next(Some(13), msg), None);
}
#[test]
fn official_shortcut_and_legacy_box() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bin = tmp.path().join("home with spaces/PengVIn/current/pengvin");
    fs::create_dir_all(bin.parent().unwrap())?;
    fs::copy("/bin/true", &bin)?;
    let dir = tmp.path().join("Ports/Linux/applications");
    fs::create_dir_all(&dir)?;
    let line = format!(
        r#"Exec="/usr/bin/distrobox" enter -n "pengvin" -- "{}" gui"#,
        bin.display()
    );
    fs::write(dir.join("pengvin.desktop"), &line)?;
    let cmd = command(tmp.path(), &bin, Setup);
    assert_eq!(cmd.get_program(), "distrobox");
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            "enter",
            "-n",
            "pengvin",
            "--",
            "/bin/bash",
            "-c",
            include_str!("../scripts/pengvin-mesa.sh"),
            "pengvin-mesa",
            bin.to_str().unwrap(),
            "setup"
        ]
    );
    assert!(box_name(&line.replace("pengvin\" --", "--root\" --"), &bin).is_none());
    assert!(box_name(&line, Path::new("/bin/false")).is_none());
    fs::remove_file(dir.join("pengvin.desktop"))?;
    let logs = tmp.path().join("Logs/PengVIn");
    fs::create_dir_all(&logs)?;
    fs::write(
        logs.join("install-123.log"),
        "==> Setting up the pengvin Distrobox to build in",
    )?;
    fs::write(logs.join("install-999.log"), "Fetching rad:...")?;
    assert_eq!(command(tmp.path(), &bin, Mesa).get_program(), "distrobox");
    assert_eq!(command(tmp.path(), &bin, Run).get_program(), "distrobox");
    Ok(())
}

#[test]
fn launch_repair_and_retry_with_mock_distrobox() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(root) = std::env::var_os("RA_TEST_PENGVIN_ROOT") {
        let root = PathBuf::from(root);
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: root.clone(),
                ..Default::default()
            },
            false,
        );
        app.config.monitor.enabled = false;
        let game = root.join("game folder");
        fs::create_dir_all(&game)?;
        fs::write(game.join("game_scarlett_master.exe"), "")?;
        app.config.game_root_dir = Some(game.clone());
        app.launch_pengvin();
        let start = Instant::now();
        while app.pengvin_child.is_some() {
            assert!(start.elapsed() < Duration::from_secs(8));
            std::thread::sleep(Duration::from_millis(15));
            app.poll_pengvin(&ctx);
        }
        assert!(app.error_dialog.is_none(), "{:?}", app.error_dialog);
        assert_eq!(
            fs::read_to_string(root.join("calls"))?,
            format!(
                "run --game {0}\nsetup mesa\nrun --game {0}\n",
                game.display()
            )
        );
        // Reuse the isolated mock to check stop, double click and immediate relaunch.
        for _ in 0..2 {
            let running = root.join("running");
            app.launch_pengvin();
            let start = Instant::now();
            while !running.exists() {
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(20));
            }
            app.stop_pengvin();
            app.stop_pengvin();
            while app.pengvin_child.is_some() {
                assert!(start.elapsed() < Duration::from_secs(16));
                app.poll_pengvin(&ctx);
                thread::sleep(Duration::from_millis(20));
            }
            assert!(app.status.is_empty() && app.error_dialog.is_none());
            assert!(fs::read_to_string(root.join("Logs/PengVIn/run.log"))?.contains("root stopped"));
            let pid = fs::read_to_string(&running)?.trim().parse()?;
            assert!(live_start(pid).is_none());
            fs::remove_file(running)?;
        }
        return Ok(());
    }
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let exe = root.join("Ports/Linux/AMD/PengVIn/current/pengvin");
    fs::create_dir_all(exe.parent().unwrap())?;
    fs::copy("/bin/true", &exe)?;
    let logs = root.join("Logs/PengVIn");
    fs::create_dir_all(&logs)?;
    fs::write(
        logs.join("install-1797827773671941.log"),
        "==> Setting up the pengvin Distrobox to build in",
    )?;
    fs::write(
        logs.join("install-1797829577054575.log"),
        "Fetching rad:...",
    )?;
    let shim = root.join("distrobox");
    fs::write(
        &shim,
        r#"#!/bin/sh
set -eu
test "$3" = pengvin
shift 4
if [ "$1" = /bin/bash ]; then
    test "$2" = -c
    test "$4" = pengvin-mesa
    shift 4
fi
test -x "$1"
shift
echo "$*" >> "$RA_TEST_PENGVIN_ROOT/calls"
if [ "$1" = setup ]; then
    test "$2" = mesa
    echo prepared > "$RA_TEST_PENGVIN_ROOT/ready"
elif [ ! -e "$RA_TEST_PENGVIN_ROOT/ready" ]; then
    echo 'pengvin: no patched RADV at /home/user/.local/share/PengVIn/deps/mesa-inst/share/vulkan/icd.d/radeon_icd.x86_64.json: pengvin setup builds it' >&2
    exit 11
elif [ -f "$RA_TEST_PENGVIN_ROOT/first" ]; then
    /bin/sleep 25 &
    child=$!
    trap 'kill -0 "$child" && echo "root stopped"; exit 143' TERM
    echo "$child" > "$RA_TEST_PENGVIN_ROOT/running"
    wait "$child"
else
    echo ok > "$RA_TEST_PENGVIN_ROOT/first"
fi
"#,
    )?;
    fs::set_permissions(shim, fs::Permissions::from_mode(0o755))?;
    let out = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "pengvin_runtime::launch_repair_and_retry_with_mock_distrobox",
            "--nocapture",
        ])
        .env("HOME", root)
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("RA_TEST_PENGVIN_ROOT", root)
        .env("PATH", root)
        .output()?;
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(root.join("ready").exists());
    Ok(())
}

pub(crate) fn is_intentional_stop(code: Option<i32>, signal: Option<i32>, requested: bool) -> bool {
    requested || matches!(code, Some(143 | 137 | 130)) || matches!(signal, Some(15 | 9 | 2))
}

// /proc start time distinguishes survivors from unrelated processes reusing a PID.
fn live_start(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if matches!(fields.next()?, "Z" | "X") { return None; }
    fields.nth(18)?.parse().ok()
}

pub(crate) fn stop_tree(root: u32, dirs: &[PathBuf], executable: Option<&Path>) {
    use std::collections::HashMap;
    let mut tracked = HashMap::new();
    // A manually linked binary may live in a shared bin directory. Match only
    // the actual executable there, then use the shared process tree walker.
    let image = executable.and_then(|p| p.canonicalize().ok());
    let collect = |tracked: &mut HashMap<u32, u64>, roots: &[u32]| {
        let mut seeds = roots.to_vec();
        if let Some(exe) = image.as_ref() {
            if let Some(parent) = exe.parent() {
                seeds.extend(ops::find_game_processes(&[parent.to_owned()], &[])
                    .into_iter().filter(|&pid| ops::process_executable_path(pid).as_ref() == Some(exe)));
            }
        }
        for pid in ops::find_game_processes(dirs, &seeds) {
            if pid > 1 && pid != std::process::id() {
                if let Some(start) = live_start(pid) { tracked.entry(pid).or_insert(start); }
            }
        }
    };
    let send = |pid: u32, start: u64, signal| {
        if live_start(pid) == Some(start) {
            // SAFETY: positive PID, restricted to this launch and checked immediately above.
            unsafe { libc::kill(pid as i32, signal); }
        }
    };
    collect(&mut tracked, &[root]);
    if let Some(&start) = tracked.get(&root) {
        send(root, start, libc::SIGTERM);
        let deadline = Instant::now() + Duration::from_secs(10);
        while live_start(root) == Some(start) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(100));
        }
    }
    let roots: Vec<_> = tracked.iter().filter_map(|(&pid, &start)|
        (live_start(pid) == Some(start)).then_some(pid)).collect();
    collect(&mut tracked, &roots);
    for (&pid, &start) in &tracked {
        if pid != root { send(pid, start, libc::SIGTERM); }
    }
    for round in 0..40 {
        tracked.retain(|&pid, start| live_start(pid) == Some(*start));
        if tracked.is_empty() { break; }
        if round == 30 {
            for (&pid, &start) in &tracked { send(pid, start, libc::SIGKILL); }
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn stop_statuses_are_scoped_to_the_job() {
    for requested in [false, true] {
        for code in [143, 137, 130] {
            assert!(is_intentional_stop(Some(code), None, requested));
        }
        for signal in [15, 9, 2] {
            assert!(is_intentional_stop(None, Some(signal), requested));
        }
        for code in [0, 1, 11] {
            assert_eq!(is_intentional_stop(Some(code), None, requested), requested);
        }
        assert_eq!(is_intentional_stop(None, Some(11), requested), requested);
    }
}
