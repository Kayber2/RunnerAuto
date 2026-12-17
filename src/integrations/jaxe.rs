use super::*;

pub struct JaxeAdapter;
impl PortAdapter for JaxeAdapter {
    fn project(&self) -> HomeProjectCard { HomeProjectCard::Jaxe }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        Ok(LaunchPlan {
            program: cli_program(c.record, "jaxe.exe")?,
            args: vec!["run".into(), c.game_executable.as_os_str().to_os_string(), "--execute".into(), "--console".into(), console_name(c.console).into()],
            working_dir: c.record.executable.parent().unwrap_or(&c.record.path).to_path_buf(),
            environment: vec![env_pair("JAXE_GAME_DIR", c.game_dir), env_pair("JAXE_DATA_DIR", c.data_dir), env_pair("JAXE_CACHE_DIR", c.cache_dir)],
            clear_environment: vec![],
            stdin_text: None, log_name: "runnerauto-jaxe-launch.log", display_name: "JAXE CLI", create_new_console: true,
        })
    }
}
