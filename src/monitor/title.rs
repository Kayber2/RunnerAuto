// LarpCity publishes an aggregate in its X11/XWayland window title.
// Never turn those samples into a fictitious distribution of frame intervals.
use super::*;
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ConnectionExt},
    rust_connection::RustConnection,
};
fn parse(s: &str) -> Option<(f64, Option<f64>)> {
    let lower = s.to_ascii_lowercase();
    let (_, tail) = lower.split_once("larpcity")?;
    let (before, after) = tail.split_once(" fps")?;
    let number = |v: &str| {
        v.replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0. && *v <= 10000.)
    };
    let fps = number(before.split_whitespace().last()?)?;
    let ms = after
        .split_once(" ms/frame")
        .and_then(|(v, _)| number(v.split_whitespace().last()?));
    Some((fps, ms))
}
pub(super) struct Titles {
    conn: RustConnection,
    root: u32,
    list: u32,
    pid: u32,
    name: u32,
    window: Option<u32>,
}
impl Titles {
    pub(super) fn new() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let atom = |n: &[u8]| Some(conn.intern_atom(false, n).ok()?.reply().ok()?.atom);
        Some(Self {
            root,
            list: atom(b"_NET_CLIENT_LIST")?,
            pid: atom(b"_NET_WM_PID")?,
            name: atom(b"_NET_WM_NAME")?,
            window: None,
            conn,
        })
    }
    fn get(&self, w: u32, key: u32) -> Option<x11rb::protocol::xproto::GetPropertyReply> {
        self.conn
            .get_property(false, w, key, AtomEnum::ANY, 0, 1024)
            .ok()?
            .reply()
            .ok()
    }
    fn read(&self, w: u32, group: u32, tag: &str) -> Option<(f64, Option<f64>)> {
        let pid = self.get(w, self.pid)?.value32()?.next()?;
        if pid == 0 || pid > i32::MAX as u32 {
            return None;
        }
        // Only accept the launched process group or its tagged Proton children.
        if pid != group && unsafe { libc::getpgid(pid as i32) } != group as i32 {
            let env = fs::read(format!("/proc/{pid}/environ")).ok()?;
            if !env.split(|b| *b == 0).any(|var| var == tag.as_bytes()) {
                return None;
            }
        }
        let data = self.get(w, self.name)?;
        parse(&String::from_utf8_lossy(&data.value))
    }
    pub(super) fn sample(&mut self, group: u32, tag: &str) -> Option<(f64, Option<f64>)> {
        if let Some(w) = self.window {
            if let Some(sample) = self.read(w, group, tag) {
                return Some(sample);
            }
            self.window = None;
        }
        for w in self.get(self.root, self.list)?.value32()?.take(256) {
            if let Some(sample) = self.read(w, group, tag) {
                self.window = Some(w);
                return Some(sample);
            }
        }
        None
    }
}
#[test]
fn title_from_bazzite() {
    assert_eq!(
        parse("Americas | LarpCity v1.3.1-linux 60 fps 16.7 ms/frame 11 draws/frame"),
        Some((60., Some(16.7)))
    );
    assert!(parse("Other 60 fps").is_none());
    assert!(parse("LarpCity NaN fps").is_none());
}
