//! Wine via X11/XWayland. Only withdraw console windows tagged for this
//! particular launch. Never close a process or target a game by its title.
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use x11rb::{connection::Connection, protocol::xproto::*};

const KEY: &str = "RUNNERAUTO_CONSOLE_SESSION";

pub fn configure(cmd: &mut Command, show: bool) -> Option<String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(1);
    if show {
        cmd.env_remove(KEY);
        return None;
    }
    let value = format!(
        "{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    );
    cmd.env(KEY, &value);
    Some(format!("{KEY}={value}"))
}

fn belongs_to_launch(env: &[u8], tag: &str) -> bool {
    env.split(|&b| b == 0).any(|v| v == tag.as_bytes())
}

fn console(class: &[u8], proc_name: &str) -> bool {
    let known = |v: &[u8]| {
        [
            b"wineconsole.exe".as_slice(),
            b"conhost.exe",
            b"wineconsole",
            b"conhost",
        ]
        .iter()
        .any(|s| v.eq_ignore_ascii_case(s))
    };
    class.split(|&b| b == 0).any(known) || known(proc_name.trim().as_bytes())
}

pub fn hide(child: u32, session: Option<String>) {
    let Some(tag) = session else { return };
    if std::env::var_os("DISPLAY").is_none() {
        return;
    }
    std::thread::spawn(move || {
        let _ = watch(child, &tag);
    });
}

fn watch(child: u32, tag: &str) -> Option<()> {
    let (c, screen) = x11rb::connect(None).ok()?;
    let root = c.setup().roots[screen].root;
    let atom = |n: &[u8]| Some(c.intern_atom(false, n).ok()?.reply().ok()?.atom);
    let list = atom(b"_NET_CLIENT_LIST")?;
    let pid = atom(b"_NET_WM_PID")?;

    let get = |w: u32, k: u32| {
        c.get_property(false, w, k, AtomEnum::ANY, 0, 512)
            .ok()?
            .reply()
            .ok()
    };

    for tick in 0..120 {
        if tick >= 40 && !std::path::Path::new(&format!("/proc/{child}")).exists() {
            break;
        }
        let windows = get(root, list)
            .and_then(|v| Some(v.value32()?.collect::<Vec<_>>()))
            .or_else(|| Some(c.query_tree(root).ok()?.reply().ok()?.children));
        if let Some(windows) = windows {
            for w in windows {
                let Some(id) = get(w, pid).and_then(|r| r.value32()?.next()) else {
                    continue;
                };
                let Some(class) = get(w, AtomEnum::WM_CLASS.into()) else {
                    continue;
                };
                if !console(
                    &class.value,
                    &fs::read_to_string(format!("/proc/{id}/comm")).unwrap_or_default(),
                ) {
                    continue;
                }
                let Ok(env) = fs::read(format!("/proc/{id}/environ")) else {
                    continue;
                };
                if !belongs_to_launch(&env, tag) {
                    continue;
                }
                // Iconifying leaves a taskbar entry. Unmapping withdraws
                // this window, without closing its process or log handles.
                if let Ok(cookie) = c.unmap_window(w) {
                    let _ = cookie.check();
                }
            }
        }
        std::thread::sleep(Duration::from_millis(if tick < 20 { 75 } else { 300 }));
    }
    Some(())
}

#[test]
fn excludes_games_and_terminals() {
    assert!(console(b"Wine\0ConHost.exe\0", "wine"));
    assert!(console(b"Wine", "wineconsole.exe\n"));
    assert!(!console(b"Wine\0vodka.exe\0", "vodka.exe"));
    assert!(!console(b"konsole", "konsole"));
}

#[test]
fn only_this_launch_and_hidden_mode() {
    let mut cmd = Command::new("bash");
    assert!(configure(&mut cmd, true).is_none());
    let tag = configure(&mut cmd, false).unwrap();
    let other = configure(&mut Command::new("bash"), false).unwrap();
    let env = format!("USER=runner\0{tag}\0HOME=/tmp\0");
    assert!(belongs_to_launch(env.as_bytes(), &tag));
    assert!(!belongs_to_launch(env.as_bytes(), &other));
    assert!(!belongs_to_launch(format!("{tag}0").as_bytes(), &tag));
    let output = cmd
        .args(["-c", "printf stdout; printf stderr >&2"])
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"stdout");
    assert_eq!(output.stderr, b"stderr");
}

#[test]
#[ignore = "Requires an isolated X11 display (Xvfb)"]
fn x11_withdraws_only_tagged_consoles() {
    use x11rb::wrapper::ConnectionExt as _;
    let (c, screen) = x11rb::connect(None).unwrap();
    let root = c.setup().roots[screen].root;
    let pid = c
        .intern_atom(false, b"_NET_WM_PID")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let mut cmd = Command::new("sleep");
    let session = configure(&mut cmd, false);
    let mut child = cmd.arg("4").spawn().unwrap();
    let window = |class: &[u8], owner: u32| {
        let id = c.generate_id().unwrap();
        c.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            id,
            root,
            0,
            0,
            150,
            80,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::default(),
        )
        .unwrap()
        .check()
        .unwrap();
        c.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            class,
        )
        .unwrap();
        c.change_property32(PropMode::REPLACE, id, pid, AtomEnum::CARDINAL, &[owner])
            .unwrap();
        c.map_window(id).unwrap().check().unwrap();
        id
    };
    let game = window(b"Wine\0larp.exe\0", child.id());
    let foreign = window(b"Wine\0conhost.exe\0", std::process::id());
    let first = window(b"Wine\0conhost.exe\0", child.id());
    let state = |w| {
        c.get_window_attributes(w)
            .unwrap()
            .reply()
            .unwrap()
            .map_state
    };
    hide(child.id(), None);
    assert_eq!(state(first), MapState::VIEWABLE);
    hide(child.id(), session);
    std::thread::sleep(Duration::from_millis(400));
    let second = window(b"Wine\0wineconsole.exe\0", child.id());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(state(first), MapState::UNMAPPED);
    assert_eq!(state(second), MapState::UNMAPPED);
    assert_eq!(state(game), MapState::VIEWABLE);
    assert_eq!(state(foreign), MapState::VIEWABLE);
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
}
