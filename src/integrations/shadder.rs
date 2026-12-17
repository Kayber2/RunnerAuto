use super::*;

pub struct ShadderAdapter;
impl PortAdapter for ShadderAdapter {
    fn project(&self) -> HomeProjectCard { HomeProjectCard::Shadder }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        // O runtime recebe o jogo diretamente. Os argumentos `run <exe> --execute`
        // são usados por integrações públicas do SHADDER; nunca chamamos Shadder.exe.
        let name = c.record.executable.file_name().unwrap_or_default().to_string_lossy();
        if !name.eq_ignore_ascii_case("shadder-v10-engine.exe") {
            bail!("A instalação SHADDER não contém o runtime shadder-v10-engine.exe. A GUI Shadder.exe não será aberta como alternativa.");
        }
        Ok(LaunchPlan {
            program: c.record.executable.clone(),
            args: vec!["run".into(), c.game_executable.as_os_str().to_os_string(), "--execute".into(), "--console".into(), console_name(c.console).into()],
            working_dir: c.record.path.clone(),
            environment: vec![env_pair("LARP_DATA_DIR", c.data_dir), env_pair("LARP_CACHE_DIR", c.cache_dir)],
            clear_environment: vec![],
            stdin_text: None, log_name: "runnerauto-shadder-launch.log", display_name: "SHADDER v10 runtime", create_new_console: true,
        })
    }
}
