//! Per-release settings and portable profiles for the two direct adapters.
use super::*;
use std::collections::BTreeMap;
use HomeProjectCard::{Clancy, RadeonCity};
struct Definition {
    key: &'static str,
    description: &'static str,
    label: &'static str,
    experimental: bool,
    values: &'static [&'static str],
    env: Option<&'static str>,
    default: Option<&'static str>,
    target: &'static str,
}
fn definitions(p: HomeProjectCard) -> &'static [Definition] {
    match p {
        HomeProjectCard::StivenLvdk => include!("stiven_catalog.rs"),
        Clancy => include!("clancy_catalog.rs"),
        RadeonCity => include!("radeon_city_catalog.rs"),
        _ => &[],
    }
}
pub(super) fn quick(p: HomeProjectCard) -> &'static [external_quick::Field] {
    use std::sync::OnceLock;
    static STIVEN: OnceLock<Vec<external_quick::Field>> = OnceLock::new();
    static CITY: OnceLock<Vec<external_quick::Field>> = OnceLock::new();
    static CLANCY: OnceLock<Vec<external_quick::Field>> = OnceLock::new();
    let cache = match p {
        HomeProjectCard::StivenLvdk => &STIVEN,
        RadeonCity => &CITY,
        Clancy => &CLANCY,
        _ => return &[],
    };
    cache.get_or_init(|| {
        definitions(p)
            .iter()
            .filter(|d| {
                matches!(
                    d.key,
                    "display_mode"
                        | "borderless"
                        | "frame_rate"
                        | "upscaler"
                        | "upscaler_mode"
                        | "frame_generator"
                        | "frame_generation"
                        | "texture_detail"
                        | "draw_scale"
                        | "crowd_density"
                        | "traffic_density"
                )
            })
            .map(|d| external_quick::Field {
                key: d.key,
                values: d.values,
                env: d.env,
            })
            .collect()
    })
}
pub(super) fn game_file(path: &Path) -> bool {
    path.is_file()
        && path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("game_scarlett_master.exe"))
}
pub(super) fn allowed(
    p: HomeProjectCard,
    key: &str,
    value: &str,
    generator: &str,
    caps: gpu_caps::GpuCaps,
) -> bool {
    if value == "default" {
        return true;
    }
    if !definitions(p)
        .iter()
        .any(|d| d.key == key && d.values.contains(&value))
    {
        return false;
    }
    if value == "off" {
        return true;
    }
    match key {
        "reflex" | "reflex_warp" | "dlss_rr" | "nvapi_cvv" | "ray_reconstruction" => {
            caps.vendor == GpuVendor::Nvidia
        }
        "antilag2" => caps.vendor == GpuVendor::Amd,
        "frame_generation"
            if matches!(generator, "ditto" | "xess") || (p == Clancy && generator == "fsr") =>
        {
            value == "2x"
        }
        _ => true,
    }
}
pub(super) fn entries(p: HomeProjectCard) -> Vec<native_catalog::Entry> {
    definitions(p)
        .iter()
        .map(|s| native_catalog::Entry {
            tab: match s.key {
                "rc_resolution" | "display_mode" | "language" | "hdr" | "hdr_peak_nits"
                | "hdr_paper_white" | "vsync" => 0,
                "rc_fsr_version" | "dlss_rr" | "reflex_warp" | "antilag2" => 1,
                "rc_draw_scale" | "rc_dense_detail" | "rc_city_streaming" | "rc_pool_limit"
                | "crowd_density" | "traffic_density" | "draw_scale" => 2,
                _ => native_catalog::group(s.key, s.experimental),
            },
            key: s.key,
            label: s.label,
            description: s.description,
            kind: "Choice".into(),
            default: s.default,
            min: None,
            max: None,
            step: None,
            options: s.values.to_vec(),
            persistence_key: s.key,
            section: if s.target == "Launch" {
                "runnerauto"
            } else if s.experimental {
                "untested"
            } else {
                "picture"
            },
            apply_property: s.target.into(),
            environment: s.env,
        })
        .collect()
}
pub(super) fn layout(p: HomeProjectCard, dir: &Path) -> Result<PathBuf> {
    let folder = match p {
        Clancy => {
            anyhow::ensure!(
                dir.join("bin/shader-replace").is_dir(),
                "RA-CLANCY · bin/shader-replace"
            );
            "bin"
        }
        RadeonCity => {
            anyhow::ensure!(
                dir.join("RadeonCity.exe").is_file(),
                "RA-RC · RadeonCity.exe"
            );
            "RUNTIME"
        }
        _ => bail!("RA-PORT"),
    };
    let exe = dir
        .join(folder)
        .join(project_registry::get(p).context("RA-PORT")?.executable);
    anyhow::ensure!(exe.is_file(), "RA-PORT · {}", exe.display());
    Ok(exe)
}
pub(super) fn verify(p: HomeProjectCard, dir: &Path) -> Result<PathBuf> {
    let exe = layout(p, dir)?;
    let bytes = fs::read(&exe)?;
    anyhow::ensure!(
        bytes.starts_with(b"MZ")
            && integrations::runtimes::sdk_version(&bytes)
                == Some(if p == Clancy { 620 } else { 621 }),
        "RA-PORT · PE / D3D12SDKVersion"
    );
    if p == RadeonCity {
        anyhow::ensure!(
            hex::encode(Sha256::digest(&bytes))
                == "e510be2cd601910bc7cd35ac8b42c72993572ae113c225bc5eab18ec6c15b84c",
            "RA-RC · SHA-256"
        );
    } else {
        anyhow::ensure!(
            fs::read_dir(dir.join("bin/shader-replace"))?
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "dxil")),
            "RA-CLANCY · shader-replace/*.dxil"
        );
    }
    Ok(exe)
}
// Only the shader files are needed beside the bundled Radeon runtime.
// Reuse the official download if present. Do not enroll or modify a Sherex install.
pub(super) const SHEREX_BYTES: u64 = 126864276;
pub(super) fn prepare_city(root: &Path, dir: &Path, tx: &Sender<WorkerEvent>) -> Result<()> {
    const HASH: &str = "05f36a19e908ccd51f1e7a74dc1ad8718c5f9edbe9f9f75ae8ac0ecd27687ed8";
    const FILE: &str = "Sherex-AMD-2.4.28-win64.zip";
    let base = root.join("Download/ports/AMD/Sherex-AMD/2.4.28").join(FILE);
    let tmp = tempfile::tempdir_in(dir)?;
    let zip = if base.is_file() && sha256_file(&base)? == HASH {
        base
    } else {
        let path = tmp.path().join(FILE);
        let asset = GithubAsset {
            name: FILE.into(),
            size: SHEREX_BYTES,
            digest: Some(HASH.into()),
            browser_download_url: format!(
                "https://github.com/lyrio4148-code/Sherex-AMD/releases/download/2.4.28/{FILE}"
            ),
        };
        download_asset(&asset, &path, tx)?;
        anyhow::ensure!(
            sha256_file(&path)? == HASH,
            "RA-RC · Sherex AMD 2.4.28 SHA-256"
        );
        path
    };
    let mut archive = ZipArchive::new(File::open(zip)?)?;
    let out = dir.join("shader-replace-amd-wide");
    sdk_cache::plain_chain(dir,&out)?;
    fs::create_dir_all(&out)?;
    let mut count = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(name) = entry
            .name()
            .strip_prefix("Sherex-AMD-2.4.28/shader-replace-amd-wide/")
        else {
            continue;
        };
        anyhow::ensure!(
            name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
                && matches!(
                    name.rsplit('.').next(),
                    Some("dxil" | "views" | "interface")
                ),
            "RA-RC · shader"
        );
        let target=out.join(name);
        if target.try_exists()? {
            let meta=fs::symlink_metadata(&target)?;
            anyhow::ensure!(meta.is_file(),"RA-RC · shader");
            if meta.len()>0 {count+=1;continue;}
        }
        let mut file=tempfile::NamedTempFile::new_in(&out)?;
        let size = entry.size();
        anyhow::ensure!(io::copy(&mut entry, &mut file)? == size, "RA-RC · EOF");
        file.persist(&target)?;
        count += 1;
    }
    anyhow::ensure!(count == 158, "RA-RC · Sherex AMD 2.4.28");
    Ok(())
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Portable {
    kind: String,
    console: EngineConsoleMode,
    values: BTreeMap<String, String>,
}
fn path(root: &Path, r: &ExternalEngineInstallation) -> Result<PathBuf> {
    external_quick::settings_path(
        root,
        r,
        external_engine_record_gpu(r).context("RA-PORT · GPU")?,
    )
}
pub(super) fn capture(
    root: &Path,
    r: &ExternalEngineInstallation,
    console: EngineConsoleMode,
) -> Result<serde_json::Value> {
    let ini = external_quick::read(&path(root, r)?)?;
    let mut values: BTreeMap<String,String> = definitions(r.project)
        .iter()
        .filter_map(|s| {
            ini.get(s.key)
                .filter(|v| s.values.contains(&v.as_str()))
                .map(|v| (s.key.to_owned(), v))
        })
        .collect();
    // The shared v3.9 INI ships with RTX defaults. Export the Radeon core's
    // effective generator (bin/launch.ps1) without modifying the source INI.
    if r.project == HomeProjectCard::StivenLvdk && r.gpu == Some(GpuVendor::Amd) {
        values.remove("reflex");
        if values.get("frame_generator").is_some_and(|v|v=="dlss") {
            values.insert("frame_generator".into(),"mvfg".into());
        }
    }
    Ok(serde_json::to_value(Portable {
        kind: r.project.repository().into(),
        console,
        values,
    })?)
}
pub(super) fn decode(p: HomeProjectCard, value: serde_json::Value) -> Result<Portable> {
    let data: Portable = serde_json::from_value(value)?;
    anyhow::ensure!(data.kind == p.repository(), "RA-PRESET · {}", p.label());
    for (k, v) in &data.values {
        anyhow::ensure!(
            definitions(p)
                .iter()
                .any(|s| s.key == k && s.values.contains(&v.as_str())),
            "RA-PRESET · {k}"
        );
    }
    let get = |k: &str| data.values.get(k).map(String::as_str);
    anyhow::ensure!(
        get("rc_draw_scale").is_none() || get("draw_scale").is_none(),
        "RA-PRESET · draw_scale"
    );
    if get("CLANCY_XESS_FG").is_some() {
        anyhow::ensure!(get("frame_generator").is_none() && get("frame_generation").is_none() && get("upscaler")!=Some("off"),"RA-PRESET · CLANCY_XESS_FG");
    }
    if let Some(mult) = get("frame_generation").filter(|v| *v != "off") {
        anyhow::ensure!(get("upscaler") != Some("off"), "RA-PRESET · upscaler");
        if matches!(get("frame_generator"), Some("ditto" | "xess"))
            || (p == Clancy && get("frame_generator") == Some("fsr"))
        {
            anyhow::ensure!(mult == "2x", "RA-PRESET · frame_generation");
        }
    }
    Ok(data)
}
impl Portable {
    pub(super) fn validate_gpu(&self, p: HomeProjectCard, caps: gpu_caps::GpuCaps) -> Result<()> {
        let generator = self
            .values
            .get("frame_generator")
            .map(String::as_str)
            .unwrap_or("default");
        for (k, v) in &self.values {
            anyhow::ensure!(
                external_quick::allows(p, k, v, generator, caps),
                "RA-PRESET · {} · {k} = {v}",
                caps.vendor.label()
            );
        }
        Ok(())
    }
}
pub(super) fn apply(
    root: &Path,
    r: &ExternalEngineInstallation,
    value: serde_json::Value,
) -> Result<EngineConsoleMode> {
    let data = decode(r.project, value)?;
    let file = path(root, r)?;
    let mut ini = external_quick::read(&file)?;
    for e in entries(r.project) {
        external_quick::set(
            &mut ini,
            e.key,
            data.values
                .get(e.key)
                .map(String::as_str)
                .unwrap_or("default"),
            e.section,
        );
    }
    integrations::atomic_write(&file, ini.to_text().as_bytes())?;
    Ok(data.console)
}
// RadeonCity 0.6.0 src/Runtime.cs, Preset.All[8..10] and LaunchPlan.Create.
// The 75% draw distance is launcher-only. Never put it in the game's draw_scale.
pub(super) fn city_preset(ini: &mut ini::IniFile, near: bool) {
    for (key, value) in [
        ("rc_resolution", "1920x1080"),
        ("rc_fsr_version", if near { "4" } else { "3" }),
        ("rc_draw_scale", "0.75"),
        ("rc_city_streaming", "1"),
        ("rc_dense_detail", "1"),
        ("rc_near_textures", "1"),
        ("rc_pool_limit", "1"),
        ("rc_rdna3", "0"),
        ("texture_detail", "1 level down"),
        ("upscaler", "fsr"),
        ("upscaler_mode", if near { "quality" } else { "balanced" }),
        ("crowd_density", "75%"),
        ("traffic_density", "75%"),
        ("frame_generation", "off"),
        ("frame_rate", "30"),
    ] {
        external_quick::set(
            ini,
            key,
            value,
            if key.starts_with("rc_") {
                "runnerauto"
            } else {
                "picture"
            },
        );
    }
    ini.remove("draw_scale");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_profiles_use_documented_choices() {
        for near in [false, true] {
            let mut ini = ini::IniFile::parse("");
            city_preset(&mut ini, near);
            for item in ini.entries() {
                assert!(
                    entries(RadeonCity).iter().any(|e| e.key == item.key
                        && e.section == item.section
                        && e.options.contains(&item.value.as_str())),
                    "{}",
                    item.key
                );
            }
            assert_eq!(ini.get("frame_generation").as_deref(), Some("off"));
            assert_eq!(
                ini.get("rc_fsr_version").as_deref(),
                Some(if near { "4" } else { "3" })
            );
        }
    }
    #[test]
    fn gpu_matrix_and_launch_constraints() {
        let amd = GpuVendor::Amd;
        let arc = GpuVendor::Intel;
        for p in [RadeonCity, Clancy] {
            assert!(external_engine_is_compatible(
                p,
                TargetOs::Windows,
                amd,
                true
            ));
            assert!(!external_engine_is_compatible(
                p,
                TargetOs::Linux,
                amd,
                true
            ));
            assert!(card_art(p).is_some());
            for gpu in [GpuVendor::Nvidia, arc] {
                assert_eq!(
                    external_engine_is_compatible(p, TargetOs::Windows, gpu, true),
                    p == Clancy
                );
            }
        }
        assert!(!external_engine_hardware_compatible(
            Clancy,
            TargetOs::Windows,
            arc,
            true,
            &["Intel UHD".into()]
        ));
        assert!(external_engine_hardware_compatible(
            Clancy,
            TargetOs::Windows,
            arc,
            true,
            &["Intel Arc A770".into()]
        ));
    }
    #[test]
    fn profile_and_editor_constraints() {
        let amd = gpu_caps::GpuCaps::detect(GpuVendor::Amd, &[]);
        let nv = gpu_caps::GpuCaps::detect(GpuVendor::Nvidia, &["NVIDIA GeForce RTX 5090".into()]);
        for (p, g, max, caps) in [
            (Clancy, "mvfg", 6, amd),
            (Clancy, "fsr", 2, amd),
            (Clancy, "ditto", 2, amd),
            (Clancy, "dlss", 6, nv),
            (RadeonCity, "fsr", 4, amd),
            (RadeonCity, "xess", 2, amd),
        ] {
            for i in 2..=7 {
                assert_eq!(
                    external_quick::allows(p, "frame_generation", &format!("{i}x"), g, caps),
                    i <= max,
                    "{g} {i}"
                );
            }
        }
        assert!(!external_quick::allows(
            Clancy, "reflex", "boost", "fsr", amd
        ));
        assert!(!external_quick::allows(
            Clancy, "antilag2", "on", "dlss", nv
        ));
        let mut ini = ini::IniFile::parse(
            "[picture]\ndraw_scale = 90%\n[runnerauto]\nrc_draw_scale = 0.75\n",
        );
        external_quick::normalize(&mut ini, RadeonCity, "rc_draw_scale", "0.75", amd);
        assert!(ini.get("draw_scale").is_none());
        let text = ini.to_text();
        assert!(text.contains("; RunnerAuto: rc_draw_scale = 0.75"));
        let mut ini = ini::IniFile::parse(&text);
        assert_eq!(ini.get("rc_draw_scale").as_deref(), Some("0.75"));
        external_quick::normalize(&mut ini, RadeonCity, "draw_scale", "90%", amd);
        assert!(ini.get("rc_draw_scale").is_none());
        for values in [
            serde_json::json!({"upscaler":"off","frame_generation":"2x"}),
            serde_json::json!({"frame_generator":"fsr","frame_generation":"6x"}),
        ] {
            assert!(decode(Clancy,serde_json::json!({"kind":Clancy.repository(),"console":EngineConsoleMode::SeriesS,"values":values})).is_err());
        }
    }
    #[test]
    fn translated_editor_catalogs() {
        for project in [RadeonCity, Clancy, HomeProjectCard::StivenLvdk] {
            for locale in [UiLocale::PtBr, UiLocale::Es] {
                for item in entries(project) {
                    assert!(
                        i18n::translate_source(locale, item.label).is_some(),
                        "{}",
                        item.label
                    );
                    assert_ne!(
                        i18n::translate_description(locale, item.description),
                        item.description,
                        "{}",
                        item.key
                    );
                }
            }
        }
    }
    #[test]
    fn editor_roundtrips_every_choice() {
        for p in [RadeonCity, Clancy, HomeProjectCard::StivenLvdk] {
            for e in entries(p) {
                for value in e.options {
                    let mut ini = ini::IniFile::parse("[picture]\nunknown = safe\n");
                    external_quick::set(&mut ini, e.key, value, e.section);
                    let next = ini::IniFile::parse(&ini.to_text());
                    assert_eq!(
                        next.get(e.key).as_deref(),
                        Some(value),
                        "{} {}",
                        p.label(),
                        e.key
                    );
                    assert_eq!(next.get("unknown").as_deref(), Some("safe"));
                }
            }
        }
    }
    #[test]
    fn projects_and_formats() {
        for (p, name) in [
            (RadeonCity, "RadeonCity_0.6.0_RX7600.zip"),
            (Clancy, "Clancy-1.10.0.zip"),
        ] {
            assert!(project_registry::package_name_matches(p, name));
            for bad in [
                "Clancy-1.10.0-linux.zip",
                "Clancy-1.10.0.zip.sha256",
                "source.zip",
                "Clancy-.zip",
                "RadeonCity_0.1.0_RX7600.zip",
            ] {
                assert!(!project_registry::package_name_matches(p, bad));
            }
            let entries = entries(p);
            assert_eq!(entries.len(), if p == Clancy { 125 } else { 119 });
            let mut seen = HashSet::new();
            for e in &entries {
                assert!(seen.insert(e.key));
                assert!(!e.options.is_empty());
            }
            for f in external_quick::fields(p) {
                assert_eq!(
                    entries.iter().find(|e| e.key == f.key).unwrap().options,
                    f.values
                );
            }
            assert!(decode(p,serde_json::json!({"kind":p.repository(),"console":"SeriesS","values":{"frame_rate":"999"}})).is_err());
        }
    }
    #[test]
    #[ignore = "Needs three upstream Windows archives in RUNNERAUTO_FIXTURES"]
    fn official_packages() -> Result<()> {
        let files = PathBuf::from(std::env::var_os("RUNNERAUTO_FIXTURES").unwrap());
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let cache = root.join("Download/ports/AMD/Sherex-AMD/2.4.28");
        fs::create_dir_all(&cache)?;
        let sh = "Sherex-AMD-2.4.28-win64.zip";
        fs::copy(files.join(sh), cache.join(sh))?;
        let (tx, _rx) = std::sync::mpsc::channel();
        for (p, name, version) in [
            (Clancy, "Clancy-1.10.0.zip", "v1.10.0"),
            (RadeonCity, "RadeonCity_0.6.0_RX7600.zip", "v0.6.0"),
        ] {
            let gpu = GpuVendor::Amd;
            let stage = install_external_engine_package(
                p,
                &files.join(name),
                root,
                gpu,
                Some(version),
                &tx,
            )?;
            let mut record = engine_replace::publish_with_recovery(stage, None, None)?;
            assert!(normalize_external_engine_installation(&mut record, root));
            assert!(external_engine_installation_files_exist(&record));
            let file = path(root, &record)?;
            assert_eq!(
                file,
                ops::settings_ini_path(&external_engine_as_installation(&record, root))
            );
            integrations::atomic_write(&file, b"[picture]\nframe_rate = 60\nunknown = safe\n")?;
            let payload = capture(root, &record, EngineConsoleMode::SeriesX)?;
            assert!(!payload.to_string().contains("unknown"));
            fs::write(&file, "[picture]\nunknown = safe\n")?;
            assert_eq!(apply(root, &record, payload)?, EngineConsoleMode::SeriesX);
            let ini = external_quick::read(&file)?;
            assert_eq!(ini.get("frame_rate").as_deref(), Some("60"));
            assert_eq!(ini.get("unknown").as_deref(), Some("safe"));
            let data = storage_layout::engine_data(root, &record, gpu);
            let game = root.join("game folder/game_scarlett_master.exe");
            fs::create_dir_all(game.parent().unwrap())?;
            fs::write(&game, [])?;
            let other = game.with_file_name("wrong.exe");
            fs::write(&other, [])?;
            assert!(!game_file(&other));
            record.game_executable = Some(other);
            record.game_dir = Some(root.join("missing"));
            sync_managed_game_path(&mut record, game.parent())?;
            assert_eq!(record.game_executable.as_ref(), Some(&game));
            let gui = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(
                &gui,
                UserConfig {
                    install_root: root.into(),
                    ..Default::default()
                },
                false,
            );
            app.config.platform = TargetOs::Windows;
            app.gpu.vendor = gpu;
            app.config.external_engine_installations = vec![record.clone()];
            app.selected_home_project = p;
            for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
                app.locale = locale;
                app.screen = Screen::Home;
                assert_eq!(app.selected_external_launch_project(), Some(p));
                let output = gui.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        app.draw_project_hud(ui);
                    });
                });
                assert!(!output.shapes.is_empty());
                app.open_external_game_settings(&record, Screen::Home);
                app.selected_home_project = HomeProjectCard::MiniXs;
                assert_eq!(app.selected_external_launch_project(), Some(p));
                assert_eq!(
                    app.external_engine_installation(p).unwrap().path,
                    record.path
                );
                app.selected_home_project = p;
                for i in 0..native_catalog::GROUPS.len() {
                    app.external_settings_tab = i;
                    let frame = gui.run(Default::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            app.draw_external_project_settings(ui);
                        });
                    });
                    assert!(!frame.shapes.is_empty());
                }
                app.tx
                    .send(WorkerEvent::ExternalEngineLaunchFinished(
                        p,
                        Err("test".into()),
                    ))
                    .unwrap();
                app.process_events(&gui);
                let msg = app.error_dialog.take().unwrap();
                assert!(msg.starts_with(if p == Clancy {
                    "RA-CLANCY-PLAY-001"
                } else {
                    "RA-RC-PLAY-001"
                }));
                assert!(msg.contains(match locale {
                    UiLocale::PtBr => "Confira",
                    UiLocale::En => "Check",
                    UiLocale::Es => "Comprueba",
                }));
            }
            if p == RadeonCity {
                fs::write(game.with_file_name("bindings.ini"), [])?;
                fs::write(
                    &file,
                    "[picture]\nframe_generator = xess\nframe_generation = 2x\n",
                )?;
            }
            let preset = EnginePreset::default();
            let ctx = integrations::LaunchContext {
                record: &record,
                game_executable: &game,
                game_dir: game.parent().unwrap(),
                data_dir: &data,
                cache_dir: root,
                logs_dir: root,
                console: EngineConsoleMode::SeriesX,
                fps_limit: 60,
                upscaler: preset.upscaler,
                frame_generation: preset.frame_generation,
                window_mode: preset.window_mode,
                gpu,
            };
            let plan = integrations::adapter_for(p)
                .unwrap()
                .build_launch_plan(&ctx)?;
            if p == RadeonCity {
                assert!(plan
                    .environment
                    .iter()
                    .any(|(k, v)| k == "LARP_XESS_FG" && v == "2"));
                assert!(plan
                    .environment
                    .iter()
                    .any(|(k, v)| k == "LARP_MNK_BINDINGS" && Path::new(v).is_file()));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // Replace only the staged copy. Never run the upstream executable.
                fs::write(
                    &record.executable,
                    r#"#!/bin/sh
test "$1" = run && test -f "$2" && test "$3" = --execute && test "$4" = --console && test "$5" = series-x || exit 3
echo TEST_LAUNCH_OK
"#,
                )?;
                fs::set_permissions(&record.executable, fs::Permissions::from_mode(0o700))?;
                let (mut child, log, _) = integrations::launch(
                    &record,
                    &game,
                    root,
                    EnginePreset {
                        console: EngineConsoleMode::SeriesX,
                        ..Default::default()
                    },
                    gpu,
                    false,
                )?;
                assert!(child.wait()?.success());
                assert!(fs::read_to_string(log)?.contains("TEST_LAUNCH_OK"));
            }
            assert_eq!(plan.program, record.executable);
            assert_eq!(plan.args[1], game.as_os_str());
            assert_eq!(plan.args[4], "series-x");
            assert!(plan
                .environment
                .iter()
                .any(|(k, v)| k.to_string_lossy().ends_with("_SHADER_REPLACE")
                    && Path::new(v).is_dir()));
        }
        Ok(())
    }
}

// Generate each gallery texture once, at the same size as the decoded card art.
pub(super) fn card_art(card: HomeProjectCard) -> Option<egui::ColorImage> {
    let city = match card {
        RadeonCity => true,
        Clancy | HomeProjectCard::StivenLvdk => false,
        _ => return None,
    };
    let mut img = egui::ColorImage::new([372, 278], Color32::BLACK);
    for y in 0..278 {
        for x in 0..372 {
            let u = x as f32 / 372.;
            let v = y as f32 / 278.;
            let noise = ((x * 137 + y * 269 + x * y * 13) % 43) as f32 / 43.;
            let rgb = if card == HomeProjectCard::StivenLvdk {
                let band = ((u + v * 0.58) * 3.0).fract();
                let glow = (1. - (band-0.5).abs()*2.).powi(6) * (u-0.5).abs()*1.8;
                [24.+glow*214., 10.+glow*36., 22.+glow*115.]
            } else if city {
                let r = ((u - 0.74).powi(2) + ((v - 0.56) * 0.75).powi(2)).sqrt();
                let light = (1. - r * 1.55).max(0.);
                let mut col = [45. + light * 163., 13. + light * 47., 39. + light * 38.];
                if r < 0.205 && (y < 148 || y % 8 < 5) {
                    col = [255., 182. - v * 92., 92.];
                }
                for i in 0..3 {
                    let w = 12 + i * 8;
                    let block = (x + 11 * i) / w;
                    let top = 185 + 21 * i - ((block * block * 73 + block * 29 + 41 * i) % 72);
                    if y > top {
                        col = [71. - i as f32 * 24., 18., 43.];
                        if x % w > 2 && x % 4 == 0 && y % 6 < 2 && noise > 0.57 {
                            col = [242., 122., 63.];
                        }
                    }
                }
                col
            } else {
                let r = ((u - 0.25).powi(2) + ((v - 0.57) * 0.75).powi(2)).sqrt();
                let light = (1. - r).max(0.);
                let contour =
                    (v * 15. + (u * 6. + v * 3.).sin() * 2. + (u * 16. - v * 5.).cos() * 0.8)
                        .rem_euclid(1.);
                let grid = if contour < 0.06 || x % 46 == 0 || y % 46 == 0 {
                    22.
                } else {
                    0.
                };
                if (r - 0.215).abs() < 0.003
                    || (r - 0.18).abs() < 0.002
                    || ((x == 93 || y == 158) && r < 0.26)
                {
                    [219., 144., 65.]
                } else {
                    [
                        8. + grid,
                        26. + light * 66. + grid,
                        44. + light * 74. + grid,
                    ]
                }
            };
            let [r, g, b] = rgb.map(|c| (c + noise * 6.) as u8);
            img[(x, y)] = Color32::from_rgb(r, g, b);
        }
    }
    Some(img)
}
