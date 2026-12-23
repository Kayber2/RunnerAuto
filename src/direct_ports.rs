//! Official split archive and CLI-only runtime layouts for the two 1.3.9 ports.
use super::*;
use HomeProjectCard::{LarpMoreBetter, VictoryBogdy};
pub const VICTORY: &str = "victory-bogdy-v3.1.0-windows-x64-x86-64-v3.zip";
pub const HASH: &str = "03402a3f5a4c821f9350c398a9f7201443dba07857cee04717fa6eb84ca3fc26";
const BASE: &str =
    "https://git.victorybogdy.com/victory-bogdy/victory-bogdy/releases/download/v3.1.0";
const SIZES: [u64; 4] = [50331648, 50331648, 50331648, 11865912];

// Dropped after the stage guard. Never remove a pre-existing or nonempty directory.
pub struct EmptyParent<'a>(Option<&'a Path>);
impl<'a> EmptyParent<'a> {
    pub fn new(parent: &'a Path) -> Self {
        Self(matches!(parent.try_exists(), Ok(false)).then_some(parent))
    }
}
impl Drop for EmptyParent<'_> {
    fn drop(&mut self) {
        if let Some(p) = self.0 {
            let _ = fs::remove_dir(p);
        }
    }
}

pub fn catalog(releases: &mut Vec<GithubRelease>) {
    releases.retain_mut(|r| {
        if r.tag_name != "v3.1.0" || r.prerelease {
            return false;
        }
        for (i, size) in SIZES.iter().enumerate() {
            let name = format!("{VICTORY}.{:03}", i + 1);
            if !r.assets.iter().any(|a| {
                a.name == name
                    && a.size == *size
                    && a.browser_download_url == format!("{BASE}/{name}")
            }) {
                return false;
            }
        }
        r.assets = vec![GithubAsset {
            name: VICTORY.into(),
            size: SIZES.iter().sum(),
            digest: Some(format!("sha256:{HASH}")),
            browser_download_url: format!("{BASE}/{VICTORY}.001"),
        }];
        true
    });
}
pub fn download(target: &Path, tx: &Sender<WorkerEvent>) -> Result<()> {
    let tmp = tempfile::tempdir_in(target.parent().context("RA-VICTORY-PATH")?)?;
    let archive = tmp.path().join(VICTORY);
    let mut output = File::create(&archive)?;
    for (i, size) in SIZES.iter().enumerate() {
        let name = format!("{VICTORY}.{:03}", i + 1);
        let segment = tmp.path().join(&name);
        let asset = GithubAsset {
            browser_download_url: format!("{BASE}/{name}"),
            name,
            size: *size,
            digest: None,
        };
        download_with_progress(
            &asset,
            &segment,
            tx,
            *size,
            Some((SIZES[..i].iter().sum(), SIZES.iter().sum())),
        )?;
        io::copy(&mut File::open(&segment)?, &mut output)?;
        fs::remove_file(segment)?;
    }
    output.sync_all()?;
    drop(output);
    anyhow::ensure!(
        sha256_file(&archive)? == HASH,
        "RA-INTEGRITY-FAILED · {VICTORY} · SHA-256"
    );
    fs::rename(archive, target)?;
    Ok(())
}
// Keep the render loop free of package scans. Startup, installation and Play
// perform the full check, including the executable and bundled libraries.
pub fn program(project: HomeProjectCard) -> Option<&'static str> {
    match project {
        LarpMoreBetter => Some("LarpMoreBetter-0.8.1/bin/larp.exe"),
        VictoryBogdy => Some("victory-amd.exe"),
        _ => None,
    }
}
pub fn runtime(project: HomeProjectCard, root: &Path) -> Result<PathBuf> {
    let exe = program(project).context("RA-PORT")?;
    let required: &[&str] = if project == LarpMoreBetter {
        &[
            "legal/LICENSE.txt",
            "legal/THIRD-PARTY.txt",
            "larp-znver5.exe",
        ]
    } else {
        &["LICENSE", "NOTICE.md"]
    };
    let path = root.join(exe);
    validate_pe_executable(&path, exe)?;
    let dir = path.parent().context("RA-PORT")?;
    for name in required.iter().copied().chain([
        "SDL3.dll",
        "D3D12/D3D12Core.dll",
        "fsr/amd_fidelityfx_loader_dx12.dll",
    ]) {
        anyhow::ensure!(
            dir.join(name).is_file(),
            "RA-ENGINE-INSTALL-001 · {} · {name}",
            project.label()
        );
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multipart_catalog_rejects_missing_parts_and_launchers() {
        let release = GithubRelease {
            tag_name: "v3.1.0".into(),
            name: None,
            body: None,
            published_at: None,
            prerelease: false,
            assets: SIZES
                .iter()
                .enumerate()
                .map(|(i, size)| {
                    let name = format!("{VICTORY}.{:03}", i + 1);
                    GithubAsset {
                        browser_download_url: format!("{BASE}/{name}"),
                        name,
                        size: *size,
                        digest: None,
                    }
                })
                .collect(),
        };
        let mut input = vec![release.clone()];
        catalog(&mut input);
        assert_eq!(
            engine_asset(VictoryBogdy, &input[0]).unwrap().size,
            162860856
        );
        for i in 0..4 {
            let mut input = vec![release.clone()];
            input[0].assets.remove(i);
            catalog(&mut input);
            assert!(input.is_empty());
        }
        assert!(!project_registry::package_name_matches(
            VictoryBogdy,
            "VIctory-Bogdy-Launcher.exe"
        ));
    }

    #[test]
    fn rejected_download_leaves_no_installation_folder() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (tx, _rx) = std::sync::mpsc::channel();
        for (project, name, tag) in [
            (LarpMoreBetter, "LarpMoreBetter-0.8.1.zip", "v0.8.1"),
            (VictoryBogdy, VICTORY, "v3.1.0"),
        ] {
            let path = root.path().join(name);
            fs::write(&path, b"invalid")?;
            assert!(install_external_engine_package(
                project,
                &path,
                root.path(),
                GpuVendor::Amd,
                Some(tag),
                &tx
            )
            .is_err());
            assert!(
                !external_engine_install_parent(root.path(), project, GpuVendor::Amd)?.exists()
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "RUNNERAUTO_FIXTURES with the complete LMB and joined Victory archives"]
    fn official_direct_packages() -> Result<()> {
        let fixtures = PathBuf::from(std::env::var_os("RUNNERAUTO_FIXTURES").context("fixtures")?);
        let root = tempfile::tempdir()?;
        let (tx, _rx) = std::sync::mpsc::channel();
        let game = root.path().join("Game Folder");
        fs::create_dir(&game)?;
        let title = game.join("game_scarlett_master.exe");
        fs::write(&title, [])?;
        for (project, name, tag, exe) in [
            (
                LarpMoreBetter,
                "LarpMoreBetter-0.8.1.zip",
                "v0.8.1",
                "larp.exe",
            ),
            (VictoryBogdy, VICTORY, "v3.1.0", "victory-amd.exe"),
        ] {
            let gpu = GpuVendor::Amd;
            let staged = install_external_engine_package(
                project,
                &fixtures.join(name),
                root.path(),
                gpu,
                Some(tag),
                &tx,
            )?;
            let mut record = engine_replace::publish_with_recovery(staged, None, None)?;
            assert!(normalize_external_engine_installation(
                &mut record,
                root.path()
            ));
            assert!(external_engine_installation_files_exist(&record));
            assert_eq!(record.executable.file_name().unwrap(), exe);
            let data = storage_layout::engine_data(root.path(), &record, gpu);
            let preset = EnginePreset::default();
            for console in [EngineConsoleMode::SeriesS, EngineConsoleMode::SeriesX] {
                let context = integrations::LaunchContext {
                    record: &record,
                    game_executable: &title,
                    game_dir: &game,
                    data_dir: &data,
                    cache_dir: root.path(),
                    logs_dir: root.path(),
                    console,
                    fps_limit: 60,
                    upscaler: preset.upscaler,
                    frame_generation: preset.frame_generation,
                    window_mode: preset.window_mode,
                    gpu,
                };
                let plan = integrations::adapter_for(project)
                    .unwrap()
                    .build_launch_plan(&context)?;
                assert_eq!(plan.program, record.executable);
                let mode = if console == EngineConsoleMode::SeriesS {
                    "series-s"
                } else {
                    "series-x"
                };
                assert_eq!(
                    plan.args,
                    [
                        "run",
                        title.to_str().unwrap(),
                        "--execute",
                        "--console",
                        mode,
                        "--"
                    ]
                );
            }
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(
                &ctx,
                UserConfig {
                    install_root: root.path().into(),
                    ..Default::default()
                },
                false,
            );
            app.config
                .external_engine_installations
                .push(record.clone());
            app.gpu.vendor = gpu;
            app.selected_home_project = project;
            app.locale = UiLocale::PtBr;
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_project_hud(ui));
            });
            let labels: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| {
                    if let egui::Shape::Text(t) = &s.shape {
                        Some(t.galley.text().to_uppercase())
                    } else {
                        None
                    }
                })
                .collect();
            for label in [
                "PRESET DO MOTOR",
                "PRESET GRÁFICO",
                "RESOLUÇÃO",
                "MODO JANELA",
                "UPSCALING",
                "MODO DE UPSCALING",
                "GERADOR DE QUADROS",
                "GERAÇÃO DE QUADROS",
                "LIMITE DE FPS",
            ] {
                assert!(
                    labels.iter().any(|t| t == label),
                    "{project:?} {label} {labels:?}"
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
#[ignore = "Downloads both official packages, requires network access"]
fn install_live_catalog() -> Result<()> {
    let root = tempfile::tempdir()?;
    let (tx, _rx) = std::sync::mpsc::channel();
    for project in [VictoryBogdy, LarpMoreBetter] {
        let gpu = GpuVendor::Amd;
        let releases = fetch_engine_releases(project, gpu)?;
        let release = releases
            .iter()
            .find(|r| engine_release_installable(project, gpu, r))
            .context("catalog")?;
        let record =
            download_and_install_engine(project, release, root.path(), gpu, None, true, &tx)?;
        assert!(has_verified_integrity(&record.path));
        assert!(external_engine_installation_files_exist(&record));
    }
    Ok(())
}
