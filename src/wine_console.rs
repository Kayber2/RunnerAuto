//! Ask the desktop to minimize a Wine console belonging to this launch only.
//! No terminal, log viewer or game window is created, closed or unmapped.
use std::{fs, process::Command, time::Duration};
use x11rb::{connection::Connection, protocol::xproto::*};

pub fn configure(cmd: &mut Command, show: bool) {
    if !show {
        cmd.env("RUNNERAUTO_CONSOLE_PARENT", std::process::id().to_string());
    }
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

pub fn minimize(child: u32, show: bool) {
    if show || std::env::var_os("DISPLAY").is_none() {
        return;
    }
    std::thread::spawn(move || {
        let _ = watch(child);
    });
}

fn watch(child: u32) -> Option<()> {
    let (c, screen) = x11rb::connect(None).ok()?;
    let root = c.setup().roots[screen].root;
    let atom = |n: &[u8]| Some(c.intern_atom(false, n).ok()?.reply().ok()?.atom);
    let list = atom(b"_NET_CLIENT_LIST")?;
    let pid = atom(b"_NET_WM_PID")?;
    let change = atom(b"WM_CHANGE_STATE")?;
    let get = |w: u32, k: u32| {
        c.get_property(false, w, k, AtomEnum::ANY, 0, 512)
            .ok()?
            .reply()
            .ok()
    };
    let tag = format!("RUNNERAUTO_CONSOLE_PARENT={}", std::process::id());
    for _ in 0..90 {
        if !std::path::Path::new(&format!("/proc/{child}")).exists() {
            break;
        }
        if let Some(windows) = get(root, list) {
            for w in windows.value32().into_iter().flatten() {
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
                if !env.split(|&b| b == 0).any(|v| v == tag.as_bytes()) {
                    continue;
                }
                let event = ClientMessageEvent::new(32, w, change, [3u32, 0, 0, 0, 0]);
                c.send_event(
                    false,
                    root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    event,
                )
                .ok()?
                .check()
                .ok()?;
                return Some(());
            }
        }
        std::thread::sleep(Duration::from_millis(350));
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
