use super::*;
#[derive(Default)]
pub(super) struct Locator {
    job: Option<thread::JoinHandle<(Vec<PathBuf>, usize)>>,
    pub choices: Vec<PathBuf>,
    previous: Option<PathBuf>,
}
fn roots() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = directories::BaseDirs::new() {
        for suffix in [
            "Games",
            "Jogos",
            "Desktop",
            "Downloads",
            ".steam/steam/steamapps/common",
            ".local/share/Steam/steamapps/common",
            ".var/app/com.valvesoftware.Steam/data/Steam/steamapps/common",
            ".local/share/lutris",
            "GOG Games",
        ] {
            dirs.push(d.home_dir().join(suffix));
        }
    }
    #[cfg(windows)]
    for letter in b'A'..=b'Z' {
        let root = PathBuf::from(format!("{}:/", letter as char));
        if root.is_dir() {
            dirs.push(root);
        }
    }
    #[cfg(target_os = "linux")]
    {
        for base in [
            "/run/media",
            "/media",
            "/mnt",
            "/games",
            "/Games",
            "/var/mnt",
            "/srv/games",
        ] {
            dirs.push(base.into());
        }
        if let Ok(text) = fs::read_to_string("/proc/self/mountinfo") {
            for line in text.lines() {
                let Some((left, right)) = line.split_once(" - ") else {
                    continue;
                };
                if !matches!(
                    right.split_whitespace().next(),
                    Some(
                        "btrfs"
                            | "ext4"
                            | "ext3"
                            | "xfs"
                            | "vfat"
                            | "ntfs"
                            | "ntfs3"
                            | "exfat"
                            | "fuseblk"
                            | "zfs"
                            | "f2fs"
                            | "cifs"
                            | "nfs"
                            | "nfs4"
                    )
                ) {
                    continue;
                }
                if let Some(path) = left.split_whitespace().nth(4) {
                    let p = PathBuf::from(path.replace("\\040", " ").replace("\\134", "\\"));
                    if !["/boot", "/usr", "/etc", "/sys", "/dev", "/proc"]
                        .iter()
                        .any(|q| p.starts_with(q))
                    {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}
fn scan(roots: Vec<PathBuf>) -> (Vec<PathBuf>, usize) {
    let mut found = std::collections::BTreeSet::new();
    let mut errors = 0;
    let mut bases: Vec<PathBuf> = vec![];
    for p in roots {
        if let Ok(p) = p.canonicalize() {
            if !bases.iter().any(|b| p.starts_with(b)) {
                bases.retain(|b| !b.starts_with(&p));
                bases.push(p);
            }
        }
    }
    for root in bases {
        for item in WalkDir::new(root)
            .follow_links(false)
            .max_open(24)
            .into_iter()
            .filter_entry(|e| {
                if !e.file_type().is_dir() || e.depth() == 0 {
                    return true;
                }
                !matches!(
                    e.file_name().to_str(),
                    Some(
                        "Windows"
                            | "System Volume Information"
                            | "$Recycle.Bin"
                            | "node_modules"
                            | ".git"
                            | ".cache"
                            | ".cargo"
                            | ".rustup"
                            | "proc"
                            | "sys"
                            | "dev"
                            | "usr"
                            | "etc"
                            | "boot"
                            | "lost+found"
                            | "shadercache"
                            | "compatdata"
                            | "Trash"
                    )
                )
            })
        {
            match item {
                Ok(e)
                    if e.file_type().is_file()
                        && e.file_name()
                            .eq_ignore_ascii_case("game_scarlett_master.exe") =>
                {
                    if let Some(p) = e
                        .path()
                        .parent()
                        .filter(|p| p.join("game_scarlett_master.exe").is_file())
                    {
                        found.insert(p.to_owned());
                    }
                }
                Err(_) => errors += 1,
                _ => {}
            }
        }
    }
    (found.into_iter().collect(), errors)
}
impl RunnerAutoApp {
    pub(super) fn locating(&self) -> bool {
        self.locator.job.is_some()
    }
    pub(super) fn locate_game(&mut self, ctx: &egui::Context) {
        if self.locating() || self.working || self.game_workload_active() {
            return;
        }
        self.locator.previous = self.config.game_root_dir.clone();
        let current = self.locator.previous.clone();
        let ctx = ctx.clone();
        self.locator.job = Some(thread::spawn(move || {
            let mut paths = roots();
            paths.extend(current);
            let result = scan(paths);
            ctx.request_repaint();
            result
        }));
    }
    pub(super) fn poll_locator(&mut self, ctx: &egui::Context) {
        if self.locator.job.as_ref().is_some_and(|j| j.is_finished()) {
            let (v, errors) = self
                .locator
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or((vec![], 1));
            if errors > 0 {
                self.notifications.push(
                    NotificationKind::Warning,
                    self.tr(
                        "Algumas pastas não puderam ser lidas.",
                        "Some folders could not be read.",
                        "No se pudieron leer algunas carpetas.",
                    ),
                );
            }
            self.locator.choices = v;
            if self.locator.choices.is_empty() {
                self.notifications.push(
                    NotificationKind::Info,
                    self.tr(
                        "Jogo não encontrado. Pasta atual mantida.",
                        "Game not found. Current folder kept.",
                        "Juego no encontrado. Se conserva la carpeta actual.",
                    ),
                );
            }
        } else if self.locating() {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        if self.locator.choices.is_empty() || self.working || self.game_workload_active() {
            return;
        }
        if self.locator.choices.len() == 1 && self.config.game_root_dir == self.locator.previous {
            let p = self.locator.choices.remove(0);
            self.set_global_game_root(p);
            return;
        }
        let mut choice = None;
        let closed = style::modal(
            ctx,
            &self.pal,
            "found-games",
            self.tr(
                "Escolha a pasta do jogo",
                "Choose the game folder",
                "Elige la carpeta del juego",
            ),
            540.,
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(300.)
                    .show(ui, |ui| {
                        for p in &self.locator.choices {
                            if ui.button(display_path(p)).clicked() {
                                choice = Some(p.clone());
                            }
                        }
                    });
                if ui
                    .button(self.tr("Cancelar", "Cancel", "Cancelar"))
                    .clicked()
                {
                    choice = Some(PathBuf::new());
                }
            },
        );
        if closed || choice.is_some() {
            self.locator.choices.clear();
        }
        if let Some(p) = choice.filter(|p| !p.as_os_str().is_empty()) {
            self.set_global_game_root(p);
        }
    }
}
#[test]
fn search_deduplicates_and_keeps_all_matches() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    assert!(scan(vec![root.clone()]).0.is_empty());
    for name in ["A game", "B"] {
        let p = root.join(name);
        fs::create_dir(&p).unwrap();
        fs::write(p.join("game_scarlett_master.exe"), b"").unwrap();
    }
    assert_eq!(
        scan(vec![root.join("A game"), root.clone()]).0,
        vec![root.join("A game"), root.join("B")]
    );
}
