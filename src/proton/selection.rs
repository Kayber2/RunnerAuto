use super::*;
use std::ffi::OsString;

fn preference(card: HomeProjectCard) -> Result<PathBuf> {
    let key = if card == HomeProjectCard::LarpCity {
        "LarpCity"
    } else {
        card.engine_slug().context("RA-PROTON-PORT")?
    };
    Ok(data()?.join("Selections").join(format!("{key}.json")))
}

fn read(card: HomeProjectCard) -> Result<Option<PathBuf>> {
    match fs::read(preference(card)?) {
        // A UMU-Proton choice saved by an older release falls back to Auto.
        Ok(bytes) => Ok(serde_json::from_slice::<Option<PathBuf>>(&bytes)?
            .filter(|p| !name(p).starts_with("UMU-"))),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

pub(super) fn save(card: HomeProjectCard, path: Option<&Path>) -> Result<()> {
    integrations::atomic_write(&preference(card)?, &serde_json::to_vec(&path)?)
}

fn version(p: &Path) -> Vec<u32> {
    display(p)
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse().ok())
        .collect()
}

fn name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or("Proton")
}

fn ge(p: &Path) -> bool {
    name(p) == "GE-Latest" || name(p).starts_with("GE-Proton") || name(p) == "Proton-GE Latest"
}

fn scan(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = entry.path();
            let n = name(&p);
            let supported_name = ge(&p)
                || n.starts_with("Proton ")
                || n.starts_with("Proton-CachyOS")
                || n.starts_with("Proton-EM");
            // UMU-Proton distributions are not a selectable runtime. umu-run remains the
            // compatibility launcher used underneath Proton, not a Proton choice.
            if n.starts_with("UMU-") || !supported_name {
                continue;
            }
            if !p.join("proton").is_file() {
                continue;
            }
            if let Ok(real) = p.canonicalize() {
                if seen.insert(real) {
                    paths.push(p);
                }
            }
        }
    }
    paths.sort();
    paths
}

pub(super) fn installed() -> Vec<PathBuf> {
    let Some(d) = directories::BaseDirs::new() else {
        return vec![];
    };
    let mut dirs = vec![];
    for steam in [
        d.data_dir().join("Steam"),
        d.home_dir().join(".steam/root"),
        d.home_dir()
            .join(".var/app/com.valvesoftware.Steam/data/Steam"),
    ] {
        dirs.push(steam.join("compatibilitytools.d"));
        dirs.push(steam.join("steamapps/common"));
    }
    dirs.push(d.data_dir().join("umu/compatibilitytools"));
    scan(&dirs)
}

// Newest GE-Proton wins; the "Proton-GE Latest" folder breaks ties.
fn preferred(paths: &[PathBuf]) -> Option<PathBuf> {
    paths
        .iter()
        .filter(|p| ge(p))
        .max_by_key(|p| (version(p), name(p) == "Proton-GE Latest"))
        .cloned()
}

pub(super) fn has_ge() -> bool {
    preferred(&installed()).is_some()
}

fn automatic(paths: &[PathBuf]) -> OsString {
    preferred(paths)
        .map(PathBuf::into_os_string)
        .unwrap_or_else(|| "GE-Proton".into())
}

pub(super) fn display(p: &Path) -> String {
    let n = name(p);
    if n == "Proton-GE Latest" {
        if let Ok(s) = fs::read_to_string(p.join("version")) {
            if let Some(tag) = s.split_whitespace().find(|s| s.starts_with("GE-Proton")) {
                return format!("{tag} (Latest)");
            }
        }
    }
    n.trim_end_matches("-x86_64").to_string()
}

pub(super) fn resolve(card: HomeProjectCard) -> Result<(OsString, Option<PathBuf>)> {
    let choices = installed();
    let Some(p) = read(card)? else {
        return Ok((automatic(&choices), None));
    };
    anyhow::ensure!(
        choices.contains(&p),
        "RA-PROTON-MISSING · {} · PERFIL / PROTON",
        p.display()
    );
    // Explicit selections never convert an existing automatic or other runtime's prefix.
    use sha2::{Digest, Sha256};
    let mut key = Sha256::new();
    key.update(p.as_os_str().as_encoded_bytes());
    if let Ok(bytes) = fs::read(p.join("version")) {
        key.update(bytes);
    }
    let project = if card == HomeProjectCard::LarpCity {
        "LarpCity"
    } else {
        card.engine_slug().context("RA-PROTON-PORT")?
    };
    let dir = data()?
        .join("SelectedPrefixes")
        .join(project)
        .join(hex::encode(key.finalize()));
    Ok((p.into_os_string(), Some(dir)))
}

pub(crate) fn configure(cmd: &mut Command, card: HomeProjectCard, log: &fs::File) -> Result<()> {
    let (runtime, prefix) = resolve(card)?;
    cmd.env("PROTONPATH", &runtime);
    if let Some(dir) = prefix {
        fs::create_dir_all(&dir)?;
        cmd.env("WINEPREFIX", dir);
    }
    record(cmd, log)
}

pub(crate) fn record(cmd: &Command, mut log: &fs::File) -> Result<()> {
    use std::io::Write;
    for (k, v) in cmd.get_envs() {
        if k == "PROTONPATH" || k == "WINEPREFIX" {
            if let Some(value) = v {
                writeln!(
                    log,
                    "[RunnerAuto] {}={}",
                    k.to_string_lossy(),
                    value.to_string_lossy()
                )?;
            }
        }
    }
    Ok(())
}

pub(crate) fn row(app: &mut RunnerAutoApp, ui: &mut egui::Ui) {
    let card = app.selected_home_project;
    let pal = app.pal.performance();
    if card == HomeProjectCard::PengVIn {
        home_panels::setting_row(ui, &pal, "Proton", |ui| {
            ui.label(style::caps(
                &pal,
                &i18n::ui_text(app.locale, "proton.native"),
            ));
        });
        return;
    }
    if card != HomeProjectCard::LarpCity && !PROTON_PORTS.contains(&card) {
        return;
    }
    let id = egui::Id::new(("proton-selection", card));
    type Snapshot = (Instant, Vec<PathBuf>, Option<PathBuf>, String);
    let cached = ui.data_mut(|d| d.get_temp::<Snapshot>(id));
    let (_, paths, current, auto) = match cached {
        Some(c) if c.0.elapsed() < Duration::from_secs(3) => c,
        _ => {
            let paths = installed();
            let auto = display(Path::new(&automatic(&paths)));
            let current = match read(card) {
                Ok(c) => c,
                Err(e) => {
                    ui.label(format!("RA-PROTON · {e}"));
                    return;
                }
            };
            let c = (Instant::now(), paths, current, auto);
            ui.data_mut(|d| d.insert_temp(id, c.clone()));
            c
        }
    };
    let mut selected = current.clone();
    let mut opts = vec![style::SelectOption::new(None, format!("Auto · {auto}"))
        .description(i18n::ui_text(app.locale, "proton.auto"))];
    for path in &paths {
        opts.push(
            style::SelectOption::new(Some(path.clone()), display(path)).description(format!(
                "{} · {}",
                i18n::ui_text(app.locale, "proton.prefix"),
                path.display()
            )),
        );
    }
    let title = match current.as_ref() {
        None => format!(
            "Auto · {}",
            auto.replace("GE-Proton", "GE ").replace(" (Latest)", "")
        ),
        Some(p) if !paths.contains(p) => i18n::ui_text(app.locale, "proton.missing"),
        Some(p) => display(p)
            .replace("GE-Proton", "GE ")
            .replace(" (Latest)", ""),
    };
    let idle = !app.working && !app.game_workload_active();
    ui.add_enabled_ui(idle, |ui| {
        home_panels::setting_row(ui, &pal, "Proton", |ui| {
            let (response, _) = style::select_menu(
                ui,
                &pal,
                ("runtime", card),
                &mut selected,
                &title,
                &opts,
                style::SELECT_WIDTH,
            );
            response.on_hover_text(current.as_ref().map_or(auto, |p| p.display().to_string()));
        });
    });
    if idle && selected != current {
        if let Some(path) = selected {
            // Explicit runtime changes are never applied silently. The confirmation is
            // per project; resolve() assigns an isolated prefix when the next launch runs.
            let pending_id = egui::Id::new(("proton-runtime-pending", card));
            ui.data_mut(|data| data.insert_temp(pending_id, path));
        } else {
            match save(card, None) {
                Ok(()) => {
                    ui.data_mut(|d| d.remove::<Snapshot>(id));
                    app.status = i18n::ui_text(app.locale, "proton.saved");
                }
                Err(e) => app.error_dialog = Some(format!("RA-PROTON · {e:#}")),
            }
        }
    }

    let pending_id = egui::Id::new(("proton-runtime-pending", card));
    let pending = ui.data_mut(|data| data.get_temp::<PathBuf>(pending_id));
    if let Some(path) = pending {
        let runtime = display(&path);
        let title = i18n::tr(app.locale,
            "Confirmar runtime Proton", "Confirm Proton runtime", "Confirmar runtime Proton");
        let mut confirm = false;
        let mut cancel = false;
        let closed = style::modal(ui.ctx(), &pal, &format!("proton-runtime-confirm-{card:?}"), title, 520.0, |body| {
            let prompt = i18n::ui_message(app.locale, "Use {runtime} for this project?", &[("runtime", &runtime)]);
            body.label(style::body(&pal, &prompt));
            body.add_space(style::SP_SM);
            body.label(style::body(&pal, i18n::tr(app.locale,
                "A seleção fica salva somente para este projeto. Na próxima execução, o RunnerAuto usará um prefixo separado para esse runtime.",
                "This choice is saved for this project only. On the next launch, RunnerAuto will use a separate prefix for this runtime.",
                "Esta elección se guarda solo para este proyecto. En el próximo inicio, RunnerAuto usará un prefijo separado para este runtime.")));
            body.add_space(style::SP_MD);
            body.horizontal(|body| {
                if style::button(body, &pal, &i18n::tr(app.locale, "Cancelar", "Cancel", "Cancelar"), style::BtnKind::Secondary, style::Icon::None, true).clicked() { cancel = true; }
                if style::button(body, &pal, &i18n::tr(app.locale, "Confirmar e usar", "Confirm and use", "Confirmar y usar"), style::BtnKind::Success, style::Icon::Check, true).clicked() { confirm = true; }
            });
        });
        if confirm {
            match save(card, Some(&path)) {
                Ok(()) => {
                    ui.data_mut(|data| { data.remove::<PathBuf>(pending_id); data.remove::<Snapshot>(id); });
                    app.status = i18n::tr(app.locale,
                        "Runtime Proton salvo para a próxima execução.",
                        "Proton runtime saved for the next launch.",
                        "Runtime Proton guardado para el próximo inicio.").to_string();
                }
                Err(error) => app.error_dialog = Some(format!("RA-PROTON · {error:#}")),
            }
        } else if cancel || closed {
            ui.data_mut(|data| data.remove::<PathBuf>(pending_id));
        }
    }
}

#[test]
fn research_and_local_versions() {
    let tmp = tempfile::tempdir().unwrap();
    for n in [
        "GE-Proton11-16",
        "GE-Proton11-17",
        "UMU-Proton-11.0-2e-x86_64",
        "UMU-GE-Proton11-17",
        "Proton Experimental",
        "Proton 11.0-3",
        "Proton-CachyOS-11.0-20261204",
        "Proton-EM-11.0-6",
        "GE-Proton11-9",
        "Proton-GE Latest",
    ] {
        let dir = tmp.path().join(n);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("proton"), "").unwrap();
    }
    let paths = scan(&[tmp.path().into(), tmp.path().into()]);
    assert_eq!(paths.len(), 8);
    for wanted in ["Proton 11.0-3", "Proton-CachyOS-11.0-20261204", "Proton-EM-11.0-6"] {
        assert!(paths.iter().any(|path| name(path) == wanted), "runtime ausente: {wanted}");
    }
    assert!(!paths.iter().any(|path| name(path).starts_with("UMU-")));
    assert!(preferred(&paths).unwrap().ends_with("GE-Proton11-17"));
    fs::write(
        tmp.path().join("Proton-GE Latest/version"),
        "1797275376 GE-Proton11-19",
    )
    .unwrap();
    assert!(preferred(&paths).unwrap().ends_with("Proton-GE Latest"));
}
