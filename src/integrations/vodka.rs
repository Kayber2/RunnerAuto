use super::*;

pub struct VodkaAdapter(pub HomeProjectCard);
impl PortAdapter for VodkaAdapter {
    fn project(&self) -> HomeProjectCard { self.0 }
    fn apply_settings(&self, c: &LaunchContext<'_>) -> Result<()> { apply_vodka_ini(c) }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        let mut environment = vec![env_pair("LARP_DATA_DIR", c.data_dir), env_pair("LARP_CACHE_DIR", c.cache_dir)];
        let resolution_path = c.data_dir.join("7952987A").join("runnerauto-resolution");
        let mut clear_environment = vec!["LARP_FRAME_RATE".into()];
        if let Ok(value) = std::fs::read_to_string(resolution_path) {
            if crate::vodka_catalog::RESOLUTIONS.contains(&value.as_str()) {
                environment.push(("LARP_RESOLUTION".into(), value.into()));
            } else { clear_environment.push("LARP_RESOLUTION".into()); }
        }
        Ok(LaunchPlan {
            program: cli_program(c.record, "vodka.exe")?,
            args: vec!["run".into(), c.game_executable.as_os_str().to_os_string(), "--execute".into(), "--console".into(), console_name(c.console).into()],
            working_dir: c.record.executable.parent().unwrap_or(&c.record.path).to_path_buf(), environment, clear_environment, stdin_text: None,
            log_name: "runnerauto-vodka-launch.log", display_name: self.0.label(), create_new_console: true,
        })
    }
}
