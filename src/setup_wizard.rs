use std::{path::{Path, PathBuf}, sync::mpsc::{self, Receiver}, time::{Duration, Instant}};

const EXE: &str = "game_scarlett_master.exe";

pub fn validate(path: &Path) -> Option<PathBuf> {
    let folder = if path.is_file() && path.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.eq_ignore_ascii_case(EXE)) { path.parent()? } else { path };
    [folder.to_path_buf(), folder.join("game")].into_iter().find(|p| p.join(EXE).is_file())
}

pub struct Wizard {
    pub started: bool,
    pub found: Vec<PathBuf>,
    pub receiver: Option<Receiver<Vec<PathBuf>>>,
    pub error: String,
}
impl Wizard {
    pub fn new() -> Self { Self { started: false, found: Vec::new(), receiver: None, error: String::new() } }
    pub fn search(&mut self, roots: Vec<PathBuf>, ctx: egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.started = true;
        self.receiver = Some(rx);
        self.error.clear();
        std::thread::spawn(move || { let _ = tx.send(discover(roots)); ctx.request_repaint(); });
    }
}
fn discover(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    #[cfg(windows)]
    let mut roots = roots;
    #[cfg(windows)]
    for letter in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        for sub in ["Games", "Jogos", "Program Files", "Program Files (x86)", "SteamLibrary", "XboxGames", "Epic Games", "Rockstar Games", ""] {
            let root = drive.join(sub);
            if root.is_dir() { roots.push(root); }
        }
    }
    let mut found = Vec::new();
    let mut add = |p: PathBuf| { if let Some(p) = validate(&p) { if !found.contains(&p) { found.push(p); } } };
    for root in &roots {
        add(root.clone());
        for sub in ["Grand Theft Auto VI", "GTA VI", "Grand Theft Auto VI/game", "steamapps/common/Grand Theft Auto VI", "Rockstar Games/Grand Theft Auto VI"] { add(root.join(sub)); }
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    for root in roots {
        if Instant::now() >= deadline { break; }
        for entry in walkdir::WalkDir::new(root).max_depth(5).follow_links(false).into_iter().filter_entry(|e| {
            !e.file_type().is_symlink() && !matches!(e.file_name().to_str().unwrap_or("").to_ascii_lowercase().as_str(), "windows" | "users" | "programdata" | "$recycle.bin" | "system volume information" | "appdata" | "runnerauto" | "winsxs")
        }) {
            if Instant::now() >= deadline { break; }
            if let Ok(e) = entry { if e.file_type().is_file() && e.file_name().to_string_lossy().eq_ignore_ascii_case(EXE) { add(e.path().to_path_buf()); } }
        }
    }
    found
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn validates_parent_and_executable() {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path().join("game");
        std::fs::create_dir(&game).unwrap();
        assert!(validate(temp.path()).is_none());
        std::fs::write(game.join(EXE), []).unwrap();
        assert_eq!(validate(temp.path()), Some(game.clone()));
        assert_eq!(validate(&game.join(EXE)), Some(game));
    }
}
