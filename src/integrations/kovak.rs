use super::*;

pub struct KovakAdapter;
impl PortAdapter for KovakAdapter {
    fn project(&self) -> HomeProjectCard { HomeProjectCard::ProjectKovak }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        Ok(LaunchPlan {
            program: cli_program(c.record, "kovak.exe")?,
            args: vec!["run".into(), c.game_executable.as_os_str().to_os_string(), "--execute".into(), "--console".into(), console_name(c.console).into()],
            working_dir: c.record.executable.parent().unwrap_or(&c.record.path).to_path_buf(),
            environment: vec![#[cfg(target_os="linux")] env_pair("KOVAK_DATA_DIR",c.data_dir),("KOVAK_GAME_DIR".into(), c.game_dir.as_os_str().to_os_string())],
            clear_environment: vec![],
            stdin_text: None, log_name: "runnerauto-kovak-launch.log", display_name: "Project-Kovak runtime CLI", create_new_console: true,
        })
    }
}
