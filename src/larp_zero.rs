//! Adapter for Gatewayzero's Windows package. Never edit the upstream launcher.
use super::*;
#[cfg(any(windows, test))]
use crate::ops::XboxMode;

pub(super) fn matches_package(tag: &str, name: &str) -> bool {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let digits = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
    let base = match version.split_once("-rc") {
        Some((base, rc)) if digits(rc) => base,
        _ => version,
    };
    base.split('.').count() == 3
        && base.split('.').all(digits)
        && name == format!("larp-zer0-amd-{version}.zip")
}

pub(super) fn hardware(gpu: GpuVendor, names: &[String], avx2: bool) -> bool {
    avx2 && match gpu {
        GpuVendor::Nvidia => true,
        GpuVendor::Amd => !super::known_legacy_radeon(names),
        _ => false,
    }
}

const HOOK: &str = "# --- Title start command line ---";
fn launcher(root: &Path) -> Result<String> {
    let script = fs::read_to_string(root.join("start.ps1"))?;
    if script.matches(HOOK).count() != 1
        || !script.contains("@('--console', $script:consoleArg)")
        || !script.contains("$script:sawConsoleArg = ($Extra -match '--console')")
    {
        bail!("RA-ZER0-START-001 · start.ps1");
    }
    Ok(script)
}

pub(super) fn prepare(root: &Path) -> Result<()> {
    for file in [
        "bin/larp.exe",
        "bin/D3D12/D3D12Core.dll",
        "bin/fsr/amd_fidelityfx_loader_dx12.dll",
        "bin/xess/libxess_fg.dll",
        "config/options.ini",
        "config/settings.ini",
    ] {
        if !fs::metadata(root.join(file)).is_ok_and(|m| m.is_file() && m.len() > 0) {
            bail!("RA-ZER0-PACKAGE-001 · {file}");
        }
    }
    if !fs::read_dir(root.join("bin/shader-replace"))?
        .flatten()
        .any(|e| e.path().extension().is_some_and(|ext| ext == "dxil"))
    {
        bail!("RA-ZER0-PACKAGE-001 · bin/shader-replace");
    }
    launcher(root)?;
    let profile = root.join("data").join(SAVE_PROFILE);
    fs::create_dir_all(&profile)?;
    let settings = profile.join("settings.ini");
    if !settings.exists() {
        fs::copy(root.join("config/settings.ini"), &settings)?;
    }
    Ok(())
}

#[cfg(any(windows, test))]
pub(super) fn adapted(root: &Path, mode: XboxMode) -> Result<PathBuf> {
    let original = launcher(root)?;
    let settings = fs::read_to_string(root.join("data").join(SAVE_PROFILE).join("settings.ini"))?;
    let ini = crate::ini::IniFile::parse(&settings);
    // -Extra is appended after '--' by upstream. Insert the console before argv is
    // built, keeping the budget detection, SDK paths, logs and exit handling intact.
    let mut overrides = format!(
        "# RunnerAuto local profile\r\n$script:consoleArg = '{}'\r\n",
        mode.stem()
    );
    if let Some(fps) = ini
        .get_in_section("frame_rate", "picture")
        .filter(|f| matches!(f.as_str(), "30" | "40" | "60" | "120" | "240"))
    {
        overrides.push_str(&format!("$env:LARP_FRAME_RATE = '{fps}'\r\n"));
    }
    match ini.get_in_section("borderless", "picture").as_deref() {
        Some("on") => overrides.push_str("$env:LARP_DISPLAY_MODE = 'borderless'\r\n"),
        Some("off") => overrides.push_str("$env:LARP_DISPLAY_MODE = 'windowed'\r\n"),
        _ => {}
    }
    let script = original
        .replace(
            "$script:sawConsoleArg = ($Extra -match '--console')",
            "$script:sawConsoleArg = $true",
        )
        .replacen(HOOK, &format!("{overrides}{HOOK}"), 1);
    let path = root.join("runnerauto-start.ps1");
    integrations::atomic_write(&path, script.as_bytes())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_and_platforms() {
        assert!(matches_package("v1.0.1", "larp-zer0-amd-1.0.1.zip"));
        assert!(matches_package("v1.1.0-rc3", "larp-zer0-amd-1.1.0-rc3.zip"));
        assert!(!matches_package("v1.0.1", "larp-zer0-amd-1.0.1-src.zip"));
        assert!(!matches_package("v1.0.2", "larp-zer0-amd-1.0.1.zip"));
        assert!(!hardware(GpuVendor::Amd, &["RX 580".into()], true));
        assert!(!hardware(GpuVendor::Amd, &[], false));
        assert!(hardware(GpuVendor::Amd, &["RX 9060 XT".into()], true));
        assert!(hardware(GpuVendor::Nvidia, &[], true));
        assert!(!hardware(GpuVendor::Intel, &[], true));
    }
    #[test]
    fn native_installation_round_trip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let path = root.join("Ports/AMD/LarpZer0AMD-Windows-AMD");
        fs::create_dir_all(path.join("bin"))?;
        fs::write(path.join("start.ps1"), "invalid")?;
        fs::write(path.join("bin/larp.exe"), "")?;
        assert!(launcher(&path).is_err());
        let game = root.join("Pasta do jogo");
        let record = Installation {
            id: ops::make_installation_id(ProjectKind::LarpZero, &path),
            project: ProjectKind::LarpZero,
            path,
            platform: TargetOs::Windows,
            installed_at: String::new(),
            install_root: root.to_owned(),
            game_dir: Some(game.clone()),
            version: "v1.0.1".into(),
            gpu: GpuVendor::Amd,
            applied_profile: None,
            applied_profile_revision: 0,
        };
        ops::write_marker(&record);
        let found = ops::discover_installations(root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].game_dir.as_ref(), Some(&game));
        assert_eq!(found[0].project, ProjectKind::LarpZero);
        assert_eq!(
            ops::settings_ini_path(&found[0]),
            record.path.join("data/7952987A/settings.ini")
        );
        for mode in XboxMode::ALL {
            assert_eq!(
                ops::find_launcher(&found[0], mode),
                Some(record.path.join("start.ps1"))
            );
        }
        let card = HomeProjectCard::LarpZero;
        assert!(project_gpu_filter_matches(card, 1) && project_gpu_filter_matches(card, 2));
        assert_eq!(
            card.releases_url(),
            "https://github.com/Gatewayzero/larp-zer0-amd/releases"
        );
        Ok(())
    }
    #[test]
    #[ignore = "Set RUNNERAUTO_ZER0_FIXTURES to a directory with official ZIPs and releases JSON"]
    fn official_packages() -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("RUNNERAUTO_ZER0_FIXTURES").unwrap());
        let releases: Vec<GithubRelease> =
            serde_json::from_slice(&fs::read(dir.join("releases"))?)?;
        for gpu in [GpuVendor::Amd, GpuVendor::Nvidia] {
            let options =
                available_release_options(ProjectKind::LarpZero, &releases, TargetOs::Windows, gpu);
            assert_eq!(options[0].release.tag_name, "v1.0.1");
            assert!(options.iter().any(|o| o.release.tag_name == "v1.1.0-rc3"));
            assert!(options.iter().all(|o| !o.asset.name.contains("-src")));
            assert!(available_release_options(
                ProjectKind::LarpZero,
                &releases,
                TargetOs::Linux,
                gpu
            )
            .is_empty());
        }
        for tag in ["v1.0.1", "v1.1.0-rc3"] {
            let tmp = tempfile::tempdir()?;
            extract_zip_safe(&dir.join(format!("{tag}.zip")), tmp.path())?;
            let root = locate_package_root(tmp.path());
            let original = fs::read(root.join("start.ps1"))?;
            prepare(&root)?;
            let ini = root.join("data/7952987A/settings.ini");
            assert_eq!(fs::read(&ini)?, fs::read(root.join("config/settings.ini"))?);
            let custom = "[picture]\nframe_rate = 60\nborderless = off\n";
            fs::write(&ini, custom)?;
            prepare(&root)?;
            assert_eq!(fs::read_to_string(&ini)?, custom);
            let game = tmp.path().join("Jogo de teste á");
            fs::create_dir_all(&game)?;
            fs::write(game.join("game_scarlett_master.exe"), "")?;
            fs::write(
                root.join("game-dir.txt"),
                format!("\u{feff}{}\r\n", game.display()),
            )?;
            for mode in XboxMode::ALL {
                let script = fs::read_to_string(adapted(&root, mode)?)?;
                if let Some(ps) = std::env::var_os("RUNNERAUTO_ZER0_CHECK_PWSH") {
                    let result = std::process::Command::new(ps)
                        .args(["-NoProfile", "-NonInteractive", "-File"])
                        .arg(root.join("runnerauto-start.ps1"))
                        .arg("-Check")
                        .current_dir(&root)
                        .output()?;
                    let out = String::from_utf8_lossy(&result.stdout);
                    assert!(
                        result.status.success()
                            && out.contains(&format!("--console {}", mode.stem())),
                        "{out} {}",
                        String::from_utf8_lossy(&result.stderr)
                    );
                }
                assert!(script.contains(&format!("$script:consoleArg = '{}'", mode.stem())));
                assert!(script.contains("$env:LARP_FRAME_RATE = '60'"));
                assert!(script.contains("$env:LARP_DISPLAY_MODE = 'windowed'"));
            }
            assert_eq!(fs::read(root.join("start.ps1"))?, original);
        }
        Ok(())
    }
}
