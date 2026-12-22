use super::*;
// cmd.exe cannot use extended-length DOS paths as ordinary working directories.
fn cmd_path(path: &Path) -> Result<PathBuf> {
    let text = path.to_str().context("O caminho do Sherex não é Unicode válido.")?;
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        // The managed install uses a local drive. UNC working directories are
        // not supported by cmd.exe, and must not silently fall back to System32.
        if rest.as_bytes().get(1..3) == Some(b":\\") && rest.as_bytes()[0].is_ascii_alphabetic() {
            return Ok(PathBuf::from(rest));
        }
        bail!("O Sherex precisa de uma pasta local em uma unidade do Windows: {}", path.display());
    }
    if text.starts_with(r"\\") {
        bail!("O Sherex precisa de uma pasta local, não de um caminho UNC: {}", path.display());
    }
    Ok(path.to_path_buf())
}

/// The official 2.4.28 wrapper hardcodes --console series-s. Preserve its
/// environment, launch flags, diagnostics and game path handling in a sibling copy.
fn series_x_wrapper(bytes: &[u8]) -> Result<Vec<u8>> {
    let from = b"--console series-s";
    let matches: Vec<usize> = bytes.windows(from.len()).enumerate()
        .filter_map(|(i, part)| (part == from.as_slice()).then_some(i)).collect();
    if matches.len() != 1 {
        bail!("Não foi possível identificar unicamente o argumento --console series-s do script Sherex. A seleção Series X não foi aplicada.");
    }
    let mut result = bytes.to_vec();
    let i = matches[0];
    result[i..i + from.len()].copy_from_slice(b"--console series-x");
    Ok(result)
}

/// Build overrides from the same native INI displayed by the profile panel.
fn apply_fg_environment(plan: &mut LaunchPlan, ini: &IniFile) {
    for field in crate::external_quick::fields(HomeProjectCard::SherexAmd).iter()
        .filter(|f| matches!(f.key, "frame_generator" | "frame_generation"))
    {
        let Some(var) = field.env else { continue; };
        // An explicit native choice takes priority over stale inherited variables.
        // Automatic (missing/invalid value) delegates the choice to the engine.
        match ini.get(field.key).filter(|value| field.values.contains(&value.as_str())) {
            Some(value) => plan.environment.push((var.into(), value.into())),
            None => plan.clear_environment.push(var.into()),
        }
    }
}

// The environment accepts a render fraction, while settings.ini uses a mode name.
fn apply_scale(plan: &mut LaunchPlan, ini: &IniFile) {
    let key = "LARP_UPSCALER_SCALE";
    let mode = ini.get("upscaler_mode");
    let scale = crate::sherex_catalog::SETTINGS.iter().find(|s| s.key == "upscaler_mode")
        .and_then(|s| s.choices.iter().find(|c| Some(c.text) == mode.as_deref()));
    match (ini.get("upscaler").as_deref(), scale) {
        (Some("fsr" | "xess"), Some(choice)) => plan.environment.push((key.into(), choice.value.to_string().into())),
        _ => plan.clear_environment.push(key.into()),
    }
}

pub struct SherexAdapter;
impl PortAdapter for SherexAdapter {
    fn project(&self) -> HomeProjectCard { HomeProjectCard::SherexAmd }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        let mut plan = build_wrapper_plan(c)?;
        #[cfg(target_os="linux")]
        {
            plan.program=plan.working_dir.join("vodka.exe");
            plan.args=vec!["run".into(),c.game_executable.as_os_str().into(),"--execute".into(),"--console".into(),console_name(c.console).into()];
            let settings=crate::sherex_profile::settings_path()?;
            let data=settings.parent().and_then(Path::parent).context("RA-SHEREX-DATA")?;
            plan.environment=vec![env_pair("LARP_DATA_DIR",data),env_pair("LARP_CACHE_DIR",c.cache_dir)];
            plan.display_name="Sherex AMD · Proton";
        }
        let path = crate::sherex_profile::settings_path()?;
        let native = crate::external_quick::read(&path)?;
        apply_fg_environment(&mut plan, &native);
        apply_scale(&mut plan, &native);
        Ok(plan)
    }
}

fn build_wrapper_plan(c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        // Use the very same registered wrapper whose adjacent runtime was prepared.
        let script = &c.record.executable;
        let name = script.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let mut command_text = if name.eq_ignore_ascii_case("JOGAR-sem-launcher.cmd") {
            r#""".\JOGAR-sem-launcher.cmd" "%RUNNERAUTO_SHEREX_GAME_DIR%"""#
        } else if name.eq_ignore_ascii_case("JOGAR-sem-launcher.bat") {
            r#""".\JOGAR-sem-launcher.bat" "%RUNNERAUTO_SHEREX_GAME_DIR%"""#
        } else {
            bail!("O pacote Sherex não contém um JOGAR-sem-launcher.cmd/.bat registrado. O launcher gráfico não será aberto.");
        };
        if !script.is_file() { bail!("O script Sherex não foi encontrado: {}", script.display()); }
        let folder = script.parent().context("Script Sherex sem pasta-pai.")?;
        if !folder.join("vodka.exe").is_file() {
            bail!("O vodka.exe do Sherex não foi encontrado ao lado do script: {}", folder.display());
        }
        let working_dir = cmd_path(folder)?;
        let game_dir = cmd_path(c.game_dir)?;
        let game_text = game_dir.to_str().context("A pasta do jogo não é Unicode válida.")?;
        // Upstream writes jogo.txt with an unquoted echo of the argument.
        // Do not feed shell metacharacters into that upstream batch statement.
        if game_text.chars().any(|ch| matches!(ch, '&' | '|' | '<' | '>' | '^' | '"' | '\r' | '\n' | '%')) {
            bail!("A pasta do jogo contém caracteres incompatíveis com o script oficial do Sherex: {}", game_dir.display());
        }
        if c.console == EngineConsoleMode::SeriesX {
            if c.record.linked {
                bail!("A seleção Series X no Sherex exige uma instalação gerenciada pelo RunnerAuto.");
            }
            let adjusted = series_x_wrapper(&fs::read(script)?)?;
            atomic_write(&folder.join("runnerauto-sherex-series-x.cmd"), &adjusted)?;
            command_text = r#""".\runnerauto-sherex-series-x.cmd" "%RUNNERAUTO_SHEREX_GAME_DIR%"""#;
        }
        Ok(LaunchPlan {
            program: PathBuf::from("cmd.exe"),
            args: vec!["/D".into(), "/S".into(), "/V:OFF".into(), "/C".into(), command_text.into()],
            working_dir,
            environment: vec![env_pair("RUNNERAUTO_SHEREX_GAME_DIR", &game_dir)],
            clear_environment: vec![], stdin_text: None,
            log_name: "runnerauto-sherex-launch.log", display_name: "Sherex JOGAR-sem-launcher", create_new_console: true,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fg_provider_and_multiplier_are_independent_of_upscaler_and_old_environment() {
        for (upscaler, generator) in [("xess", "fsr"), ("fsr", "xess"), ("fsr", "fsr")] {
            let mut ini = IniFile::parse(&format!("[picture]\nupscaler = {upscaler}\nframe_generator = xess\nframe_generation = 2x\n"));
            crate::external_quick::set(&mut ini, "frame_generator", generator, "picture");
            let mut plan = LaunchPlan {
                program: "cmd.exe".into(), args: vec![], working_dir: PathBuf::new(),
                environment: vec![], clear_environment: vec![], stdin_text: None,
                log_name: "test.log", display_name: "test", create_new_console: false,
            };
            let mut scale_plan = LaunchPlan {
                program: "cmd.exe".into(), args: vec![], working_dir: PathBuf::new(),
                environment: vec![], clear_environment: vec![], stdin_text: None,
                log_name: "test.log", display_name: "test", create_new_console: false,
            };
            apply_scale(&mut scale_plan, &IniFile::parse("[picture]\nupscaler = fsr\nupscaler_mode = performance\n"));
            assert!(scale_plan.environment.contains(&("LARP_UPSCALER_SCALE".into(), "0.5".into())));
            apply_fg_environment(&mut plan, &IniFile::parse(&ini.to_text()));
            assert!(plan.environment.contains(&("LARP_FRAME_GENERATOR".into(), generator.into())));
            assert!(plan.environment.contains(&("LARP_FRAME_GENERATION".into(), "2x".into())));
            assert!(plan.clear_environment.is_empty());
            assert_eq!(ini.get("upscaler").as_deref(), Some(upscaler));
            let mut cmd = Command::new("cmd.exe");
            cmd.env("LARP_FRAME_GENERATOR", "dlss");
            cmd.envs(plan.environment.iter().map(|(key, value)| (key, value)));
            for key in &plan.clear_environment { cmd.env_remove(key); }
            assert_eq!(cmd.get_envs().find(|(key, _)| *key == std::ffi::OsStr::new("LARP_FRAME_GENERATOR")).and_then(|(_, value)| value), Some(std::ffi::OsStr::new(generator)));
            plan.environment.clear();
            apply_fg_environment(&mut plan, &IniFile::parse("[picture]\nframe_generator = default\n"));
            assert!(plan.environment.is_empty());
            assert!(plan.clear_environment.contains(&OsString::from("LARP_FRAME_GENERATOR")));
            assert!(plan.clear_environment.contains(&OsString::from("LARP_FRAME_GENERATION")));
        }
    }

    #[test]
    fn series_x_preserves_other_arguments_and_requires_known_wrapper() {
        let original = b"vodka.exe run game.exe --execute --console series-s --stream-budget 2500 -- -skipToIIS\r\n";
        assert_eq!(series_x_wrapper(original).unwrap().as_slice(), b"vodka.exe run game.exe --execute --console series-x --stream-budget 2500 -- -skipToIIS\r\n");
        assert!(series_x_wrapper(b"echo no console flag").is_err());
        assert!(series_x_wrapper(b"--console series-s --console series-s").is_err());
    }

    #[test]
    fn normalizes_verbatim_drive_and_refuses_unc() {
        assert_eq!(cmd_path(Path::new(r"\\?\C:\Games\Sherex AMD")).unwrap(),
            PathBuf::from(r"C:\Games\Sherex AMD"));
        assert_eq!(cmd_path(Path::new(r"D:\Games\Game Folder")).unwrap(),
            PathBuf::from(r"D:\Games\Game Folder"));
        assert!(cmd_path(Path::new(r"\\?\UNC\server\share\Sherex")).is_err());
        assert!(cmd_path(Path::new(r"\\server\share\Sherex")).is_err());
    }

    #[test]
    fn registered_script_does_not_use_graphical_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let graphical = root.join("sherex-launcher.exe");
        std::fs::write(&graphical, b"fixture").unwrap();
        let mut record = ExternalEngineInstallation {
            project: HomeProjectCard::SherexAmd, gpu: Some(GpuVendor::Amd), version: "test".into(),
            path: root.clone(), executable: graphical, installed_at: String::new(),
            game_dir: None, game_executable: None, linked: false,
        };
        let game = root.join("game_scarlett_master.exe");
        let context = LaunchContext { record: &record, game_executable: &game, game_dir: &root,
            data_dir: &root, cache_dir: &root, logs_dir: &root, console: EngineConsoleMode::SeriesS,
            fps_limit: 60, upscaler: EngineUpscalerMode::Auto, frame_generation: EngineFrameGeneration::Off,
            window_mode: EngineWindowMode::Borderless, gpu: GpuVendor::Amd };
        assert!(build_wrapper_plan(&context).is_err());
        std::fs::write(root.join("vodka.exe"), b"fixture").unwrap();
        for name in ["JOGAR-sem-launcher.cmd", "JOGAR-sem-launcher.bat"] {
            let script = root.join(name);
            std::fs::write(&script, b"fixture").unwrap();
            record.executable = script.clone();
            let context = LaunchContext { record: &record, game_executable: &game, game_dir: &root,
                data_dir: &root, cache_dir: &root, logs_dir: &root, console: EngineConsoleMode::SeriesS,
                fps_limit: 60, upscaler: EngineUpscalerMode::Auto, frame_generation: EngineFrameGeneration::Off,
                window_mode: EngineWindowMode::Borderless, gpu: GpuVendor::Amd };
            let plan = build_wrapper_plan(&context).unwrap();
            assert_eq!(plan.program, PathBuf::from("cmd.exe"));
            assert_eq!(plan.args, vec![OsString::from("/D"), OsString::from("/S"), OsString::from("/V:OFF"), OsString::from("/C"),
                OsString::from(format!(r#""".\{}" "%RUNNERAUTO_SHEREX_GAME_DIR%"""#, name))]);
            assert_eq!(plan.environment, vec![env_pair("RUNNERAUTO_SHEREX_GAME_DIR", &cmd_path(&root).unwrap())]);
            assert_eq!(plan.working_dir, cmd_path(&root).unwrap());
            assert!(plan.stdin_text.is_none());
            std::fs::remove_file(script).unwrap();
        }
    }

    #[cfg(windows)]
    #[test]
    fn cmd_receives_explicit_game_folder_and_propagates_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let port = dir.path().join("Sherex folder with spaces");
        let game_dir = dir.path().join("Game folder with spaces");
        fs::create_dir_all(&port).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        let root = port.canonicalize().unwrap();
        let game_dir = game_dir.canonicalize().unwrap();
        let game = game_dir.join("game_scarlett_master.exe");
        fs::write(&game, b"fixture").unwrap();
        fs::write(root.join("vodka.exe"), b"fixture").unwrap();

        for name in ["JOGAR-sem-launcher.cmd", "JOGAR-sem-launcher.bat"] {
            let script = root.join(name);
            fs::write(&script, b"@echo off\r\necho ARG=[%~1]\r\necho CWD=[%CD%]\r\nexit /b 17\r\n").unwrap();
            // A saved game directory must not take priority over the explicit argument.
            fs::write(root.join("jogo.txt"), b"C:\\old-game\r\n").unwrap();
            let record = ExternalEngineInstallation {
                project: HomeProjectCard::SherexAmd, gpu: Some(GpuVendor::Amd), version: "test".into(),
                path: root.clone(), executable: script, installed_at: String::new(),
                game_dir: None, game_executable: None, linked: false,
            };
            let context = LaunchContext { record: &record, game_executable: &game, game_dir: &game_dir,
                data_dir: &root, cache_dir: &root, logs_dir: &root, console: EngineConsoleMode::SeriesS,
                fps_limit: 60, upscaler: EngineUpscalerMode::Auto, frame_generation: EngineFrameGeneration::Off,
                window_mode: EngineWindowMode::Borderless, gpu: GpuVendor::Amd };
            let plan = build_wrapper_plan(&context).unwrap();
            let mut command = Command::new(&plan.program);
            configure_launch_args(&mut command, &plan);
            let output = command.current_dir(&plan.working_dir)
                .envs(plan.environment.iter().map(|(key, value)| (key, value)))
                .stdin(Stdio::null()).output().unwrap();
            assert_eq!(output.status.code(), Some(17), "{:?}", output);
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains(&format!("ARG=[{}]", cmd_path(&game_dir).unwrap().display())), "{stdout}");
            assert!(stdout.contains(&format!("CWD=[{}]", cmd_path(&root).unwrap().display())), "{stdout}");
        }
    }

}
