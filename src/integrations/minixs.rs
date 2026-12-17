use super::*;

pub struct MiniXsAdapter;
impl PortAdapter for MiniXsAdapter {
    fn project(&self) -> HomeProjectCard { HomeProjectCard::MiniXs }

    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        let mut args = vec![OsString::from("play"), c.game_executable.as_os_str().to_os_string()];
        args.push(OsString::from(match c.console {
            EngineConsoleMode::SeriesS => "--series-s",
            EngineConsoleMode::SeriesX => "--series-x",
        }));
        let path = c.data_dir.join(crate::SAVE_PROFILE).join("settings.ini");
        let native = crate::external_quick::read(&path)?;
        let native_owned = path.is_file() || path.with_file_name("runnerauto-native-settings").is_file();
        if !native_owned && native.get("frame_rate").is_none() {
            args.push(OsString::from("--fps"));
            args.push(OsString::from(c.fps_limit.to_string()));
        }

        // Legacy CLI presets are used only before native settings exist.
        // Window mode is read from the upstream menu_style.ini; the documented
        // environment variable also covers windowed mode at startup.
        let mut environment = vec![
            env_pair("LARP_DATA_DIR", c.data_dir),
            env_pair("LARP_CACHE_DIR", c.cache_dir),
        ];
        let menu = crate::external_quick::read(&path.with_file_name("menu_style.ini"))?;
        if let Some(mode) = menu.get("display_mode") {
            if ["windowed", "borderless-windowed", "borderless"].contains(&mode.as_str()) {
                environment.push(("LARP_DISPLAY_MODE".into(), mode.into()));
            }
        }
        let clear_environment = Vec::new();
        if c.gpu == GpuVendor::Nvidia && !native_owned && native.get("upscaler").is_none() && native.get("upscaler_mode").is_none() {
            match c.upscaler {
                EngineUpscalerMode::Quality => args.extend([OsString::from("--dlss"), OsString::from("quality")]),
                EngineUpscalerMode::Balanced => args.extend([OsString::from("--dlss"), OsString::from("balanced")]),
                EngineUpscalerMode::Performance => args.extend([OsString::from("--dlss"), OsString::from("performance")]),
                EngineUpscalerMode::Auto | EngineUpscalerMode::Native => {}
            }
        }

        Ok(LaunchPlan {
            program: cli_program(c.record, "MiniXS.exe")?,
            args,
            working_dir: c.record.executable.parent().unwrap_or(&c.record.path).to_path_buf(),
            environment,
            clear_environment,
            stdin_text: None,
            log_name: "runnerauto-minixs-launch.log",
            display_name: "MiniXS CLI",
            create_new_console: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_xs_uses_documented_cli_flags_without_invented_environment_overrides() {
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs, gpu: Some(GpuVendor::Nvidia), version: "test".into(),
            path: PathBuf::from("C:/ports/MiniXS"), executable: PathBuf::from("C:/ports/MiniXS/MiniXS.exe"),
            installed_at: String::new(), game_dir: None, game_executable: None, linked: false,
        };
        let game = PathBuf::from("C:/Game/game_scarlett_master.exe");
        let game_dir = PathBuf::from("C:/Game");
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path().join("data");
        let cache_dir = PathBuf::from("C:/Games/RunnerAuto/cache/minixs");
        let logs_dir = PathBuf::from("C:/Games/RunnerAuto/logs/minixs");
        let context = LaunchContext { record: &record, game_executable: &game, game_dir: &game_dir, data_dir: &data_dir, cache_dir: &cache_dir, logs_dir: &logs_dir, console: EngineConsoleMode::SeriesX, fps_limit: 120, upscaler: EngineUpscalerMode::Balanced, frame_generation: EngineFrameGeneration::TwoX, window_mode: EngineWindowMode::Borderless, gpu: GpuVendor::Nvidia };
        let plan = MiniXsAdapter.build_launch_plan(&context).unwrap();
        let env: std::collections::HashMap<String, String> = plan.environment.iter().map(|(k,v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned())).collect();
        assert_eq!(env.get("LARP_DATA_DIR").map(String::as_str), data_dir.to_str());
        assert_eq!(env.get("LARP_CACHE_DIR").map(String::as_str), Some("C:/Games/RunnerAuto/cache/minixs"));
        assert!(plan.args.iter().any(|arg| arg == "--series-x"));
        assert!(plan.args.iter().any(|arg| arg == "120"));
        assert!(plan.args.iter().any(|arg| arg == "--dlss"));
        assert!(plan.args.iter().any(|arg| arg == "balanced"));
        assert!(!env.contains_key("LARP_DISPLAY_MODE"));
        assert!(!env.contains_key("LARP_FRAME_GENERATION"));
        let settings = data_dir.join(crate::SAVE_PROFILE).join("settings.ini");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        fs::write(&settings, "[picture]\nframe_rate = 40\nupscaler = fsr\n").unwrap();
        fs::write(settings.with_file_name("menu_style.ini"), "display_mode = windowed\n").unwrap();
        let native_plan = MiniXsAdapter.build_launch_plan(&context).unwrap();
        assert!(!native_plan.args.iter().any(|arg| arg == "--fps" || arg == "--dlss"));
        assert!(native_plan.environment.iter().any(|(key, value)| key == "LARP_DISPLAY_MODE" && value == "windowed"));
    }
}
