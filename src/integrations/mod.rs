//! Adaptadores isolados para integrar ports externos ao RunnerAuto.
//!
//! Cada projeto define como montar sua execução e, quando existe formato documentado,
//! como aplicar seu preset. O módulo comum cuida de validação, logs e criação do processo.

pub(crate) mod stiven;
mod jaxe;
pub(crate) mod runtimes;
mod graphics_paths;
mod kovak;
mod city_clancy;
mod minixs;
mod shadder;
mod sherex;
mod vodka;

use crate::{
    ini::IniFile, EngineConsoleMode, EngineFrameGeneration, EnginePreset, EngineUpscalerMode, EngineWindowMode,
    ExternalEngineInstallation, GpuVendor, HomeProjectCard,
};
use anyhow::{bail, Context, Result};
use chrono::Local;
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

pub struct LaunchContext<'a> {
    pub record: &'a ExternalEngineInstallation,
    pub game_executable: &'a Path,
    pub game_dir: &'a Path,
    pub data_dir: &'a Path,
    pub cache_dir: &'a Path,
    pub logs_dir: &'a Path,
    pub console: EngineConsoleMode,
    pub fps_limit: u32,
    pub upscaler: EngineUpscalerMode,
    pub frame_generation: EngineFrameGeneration,
    pub window_mode: EngineWindowMode,
    pub gpu: GpuVendor,
}

pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub working_dir: PathBuf,
    pub environment: Vec<(OsString, OsString)>,
    pub clear_environment: Vec<OsString>,
    pub stdin_text: Option<String>,
    pub log_name: &'static str,
    pub display_name: &'static str,
}


fn apply_profile_resolution(
    plan: &mut LaunchPlan,
    record: &ExternalEngineInstallation,
    root: &Path,
    gpu: GpuVendor,
) -> Result<()> {
    let variable = match record.project {
        HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd | HomeProjectCard::Shadder
        | HomeProjectCard::RadeonCity | HomeProjectCard::LarpMoreBetter => "LARP_RESOLUTION",
        HomeProjectCard::VictoryBogdy => "BOGDY_RESOLUTION",
        HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna => "LARP_RESOLUTION",
        HomeProjectCard::Jaxe => "JAXE_RESOLUTION",
        HomeProjectCard::ProjectKovak => "KOVAK_RESOLUTION",
        HomeProjectCard::Clancy => "CLANCY_RESOLUTION",
        HomeProjectCard::StivenLvdk => "STIVENLVDK_RESOLUTION",
        _ => return Ok(()),
    };
    let path = crate::external_quick::settings_path(root, record, gpu)?;
    let ini = crate::external_quick::read(&path)?;
    let stored = crate::external_quick::resolution_value(record.project, &path, &ini);
    let value = (stored != "default").then_some(stored);
    let key = OsString::from(variable);
    plan.environment.retain(|(name, _)| name != &key);
    plan.clear_environment.retain(|name| name != &key);
    if let Some(value) = value {
        plan.environment.push((key, value.into()));
    } else {
        plan.clear_environment.push(key);
    }
    Ok(())
}

pub trait PortAdapter: Sync {
    fn project(&self) -> HomeProjectCard;
    fn build_launch_plan(&self, context: &LaunchContext<'_>) -> Result<LaunchPlan>;
    fn apply_settings(&self, _context: &LaunchContext<'_>) -> Result<()> { Ok(()) }
}

static MINIXS: minixs::MiniXsAdapter = minixs::MiniXsAdapter;
static VODKA: vodka::VodkaAdapter = vodka::VodkaAdapter(HomeProjectCard::Vodka);
static RDNA: vodka::VodkaAdapter = vodka::VodkaAdapter(HomeProjectCard::VodkaRdna);
static SHEREX: sherex::SherexAdapter = sherex::SherexAdapter;
static JAXE: jaxe::JaxeAdapter = jaxe::JaxeAdapter;
static KOVAK: kovak::KovakAdapter = kovak::KovakAdapter;
static SHADDER: shadder::ShadderAdapter = shadder::ShadderAdapter;
static LARP_MORE_BETTER: DirectAdapter = DirectAdapter(HomeProjectCard::LarpMoreBetter);
static VICTORY_BOGDY: DirectAdapter = DirectAdapter(HomeProjectCard::VictoryBogdy);
struct DirectAdapter(HomeProjectCard);
impl PortAdapter for DirectAdapter {
    fn project(&self) -> HomeProjectCard {self.0}
    fn build_launch_plan(&self,c:&LaunchContext<'_>)->Result<LaunchPlan>{
        let program=crate::direct_ports::runtime(self.0,&c.record.path)?;
        anyhow::ensure!(program==c.record.executable && crate::new_ports::game_file(c.game_executable),"RA-PORT-CLI");
        let working_dir=program.parent().context("RA-PORT-CLI")?.to_owned();
        let victory=self.0==HomeProjectCard::VictoryBogdy;
        let prefix=if victory {"BOGDY"}else{"LARP"};
        let mut environment=vec![
            env_pair(&format!("{prefix}_DATA_DIR"),c.data_dir),
            env_pair(&format!("{prefix}_CACHE_DIR"),c.cache_dir),
        ];
        if victory {environment.push(env_pair("BOGDY_GAME_DIR",c.game_dir));}
        else {
            let ini=crate::external_quick::read(&c.data_dir.join(crate::SAVE_PROFILE).join("settings.ini"))?;
            if let Some(mode)=ini.get("display_mode").filter(|v| matches!(v.as_str(),"windowed"|"borderless")){
                environment.push(("LARP_DISPLAY_MODE".into(),mode.into()));
            }
        }
        Ok(LaunchPlan{
            program,working_dir,environment,clear_environment:vec![],
            args:vec!["run".into(),c.game_executable.as_os_str().to_owned(),"--execute".into(),"--console".into(),console_name(c.console).into(),"--".into()],
            stdin_text:None,log_name:if victory {"runnerauto-victory.log"}else{"runnerauto-lmb.log"},
            display_name:self.0.label(),
        })
    }
}

pub fn adapter_for(project: HomeProjectCard) -> Option<&'static dyn PortAdapter> {
    Some(match project {
        HomeProjectCard::MiniXs => &MINIXS,
        HomeProjectCard::Vodka => &VODKA,
        HomeProjectCard::VodkaRdna => &RDNA,
        HomeProjectCard::SherexAmd => &SHEREX,
        HomeProjectCard::RadeonCity => &city_clancy::Direct(HomeProjectCard::RadeonCity),
        HomeProjectCard::StivenLvdk => &stiven::Adapter,
        HomeProjectCard::Clancy => &city_clancy::Direct(HomeProjectCard::Clancy),
        HomeProjectCard::Jaxe => &JAXE,
        HomeProjectCard::ProjectKovak => &KOVAK,
        HomeProjectCard::Shadder => &SHADDER,
        HomeProjectCard::LarpMoreBetter => &LARP_MORE_BETTER,
        HomeProjectCard::VictoryBogdy => &VICTORY_BOGDY,
        _ => return None,
    })
}

pub fn launch(
    record: &ExternalEngineInstallation,
    game_executable: &Path,
    root: &Path,
    preset: EnginePreset,
    gpu: GpuVendor,
    show_console: bool,
    #[cfg(target_os="linux")] capture: Option<&Path>,
) -> Result<(Child, PathBuf, String)> {
    if !record.path.is_dir() { bail!("A pasta da instalação não existe: {}", record.path.display()); }
    if !record.executable.is_file() { bail!("O executável do projeto não existe: {}", record.executable.display()); }
    if !record.executable.starts_with(&record.path) { bail!("O executável do projeto está fora da instalação gerenciada."); }
    if !game_executable.is_file() { bail!("O executável informado não existe: {}", game_executable.display()); }
    if matches!(record.project,HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy|HomeProjectCard::RadeonCity) {
        anyhow::ensure!(crate::new_ports::game_file(game_executable),"RA-PORT-GAME-002 · game_scarlett_master.exe");
    }
    let game_dir = game_executable.parent().context("RA-PORT-GAME-002")?;

    let data_dir = crate::storage_layout::engine_data(root, record, gpu);
    let cache_dir = crate::storage_layout::engine_dir(root, "cache", record, gpu);
    let logs_dir = crate::storage_layout::engine_dir(root, "logs", record, gpu);
    fs::create_dir_all(&data_dir)?;
    fs::create_dir_all(&cache_dir)?;
    fs::create_dir_all(&logs_dir)?;

    let context = LaunchContext {
        record,
        game_executable,
        game_dir,
        data_dir: &data_dir,
        cache_dir: &cache_dir,
        logs_dir: &logs_dir,
        console: preset.console,
        fps_limit: preset.fps_limit.clamp(30, 240),
        upscaler: preset.upscaler,
        frame_generation: preset.frame_generation,
        window_mode: preset.window_mode,
        gpu,
    };
    let adapter = adapter_for(record.project).context("Não existe adaptador de execução para este projeto.")?;
    adapter.apply_settings(&context)?;
    runtimes::prepare(record.project, &record.executable, gpu, &logs_dir, root, None)?;
    let mut plan = adapter.build_launch_plan(&context)?;
    apply_profile_resolution(&mut plan, record, root, gpu)?;
    if let Some((_,_,_,var))=crate::xess::switch(record.project) {
        let ini=crate::external_quick::read(&context.data_dir.join(crate::SAVE_PROFILE).join("settings.ini"))?;
        if crate::xess::selected(record.project,&ini) {
            let folder=record.executable.parent().context("RA-XESS-PATH")?;
            anyhow::ensure!(crate::xess::libraries(folder),"RA-XESS · libxess_fg.dll / libxell.dll");
            plan.environment.push((var.into(),"2".into()));
            if record.project==HomeProjectCard::Jaxe {
                plan.environment.push(("JAXE_FRAME_GENERATION".into(),"off".into()));
            }
        }
    }
    // Some forks expose numeric FPS overrides separately from their fixed menu.
    // Pass 120 only on an explicit request. Never mutate the parent environment.
    if crate::external_quick::experimental_cap(record.project, "frame_rate", "120") {
        let path = crate::external_quick::settings_path(root, record, gpu)?;
        if crate::external_quick::read(&path)?.get("frame_rate").as_deref() == Some("120") {
            if let Some(var) = crate::external_quick::fields(record.project).iter()
                .find(|field| field.key == "frame_rate").and_then(|field| field.env) {
                plan.clear_environment.retain(|name| name.as_os_str() != std::ffi::OsStr::new(var));
                plan.environment.push((var.into(), "120".into()));
            }
        }
    }
    if !plan.program.is_file() && !plan.program.to_string_lossy().eq_ignore_ascii_case("cmd.exe") {
        bail!("O executável configurado pelo adaptador não foi encontrado: {}", plan.program.display());
    }
    if !plan.working_dir.is_dir() { bail!("A pasta de trabalho não existe: {}", plan.working_dir.display()); }

    let log_path = context.logs_dir.join(plan.log_name);
    let mut log = OpenOptions::new().create(true).append(true).open(&log_path)
        .with_context(|| format!("Não foi possível abrir o log {}.", log_path.display()))?;
    writeln!(log, "\n=== RUNNERAUTO SESSION START === {} ===", Local::now().format("%Y-%m-%d %H:%M:%S"))?;
    writeln!(log, "[RunnerAuto] Project: {:?}", record.project)?;
    writeln!(log, "[RunnerAuto] Requested window mode: {:?}", context.window_mode)?;
    if let Some(project) = crate::project_registry::get(record.project) {
        writeln!(log, "[RunnerAuto] Settings adapter: {:?}", project.settings_adapter)?;
    }
    if let Ok(path) = crate::external_quick::settings_path(root, record, gpu) {
        writeln!(log, "{}", crate::quick_settings::fg_log(&path))?;
    }
    writeln!(log, "[RunnerAuto] Program: {}", plan.program.display())?;
    writeln!(log, "[RunnerAuto] Args: {:?}", plan.args)?;
    writeln!(log, "[RunnerAuto] Working directory: {}", plan.working_dir.display())?;
    writeln!(log, "[RunnerAuto] Game: {}", game_executable.display())?;
    graphics_paths::configure(record.project, &record.executable, &mut plan.environment, &mut log)?;
    for (key, value) in &plan.environment {
        if matches!(key.to_str(), Some("LARP_FRAME_RATE" | "KOVAK_FRAME_RATE" | "JAXE_XESS_FG" | "CLANCY_XESS_FG")) {
            writeln!(log, "[RunnerAuto] {}={}", key.to_string_lossy(), value.to_string_lossy())?;
        }
    }
    if record.project == HomeProjectCard::SherexAmd {
        for (key, value) in &plan.environment {
            if matches!(key.to_str(), Some("LARP_FRAME_GENERATOR" | "LARP_FRAME_GENERATION" | "LARP_UPSCALER_SCALE")) {
                writeln!(log, "[RunnerAuto] {}={}", key.to_string_lossy(), value.to_string_lossy())?;
            }
        }
    }

    let stdin = if let Some(contents) = plan.stdin_text.as_ref() {
        let input_path = logs_dir.join("runnerauto-launch-stdin.txt");
        fs::write(&input_path, contents).with_context(|| format!("Não foi possível preparar {}.", input_path.display()))?;
        Stdio::from(File::open(&input_path)?)
    } else {
        Stdio::null()
    };
    let stdout = log.try_clone()?;
    let stderr = log.try_clone()?;
    #[cfg(not(target_os="linux"))]
    let mut command = Command::new(&plan.program);
    #[cfg(target_os="linux")]
    let mut command = {
        for arg in &mut plan.args { *arg=crate::proton::wine_path(arg)?; }
        for (_,value) in &mut plan.environment { *value=crate::proton::wine_path(value)?; }
        // A unix path makes Proton start the port through its umu.exe shim, which
        // opens a console window. A Windows path runs it under Wine directly, and
        // with output redirected to the log no console window is created.
        let program = if show_console { plan.program.clone() } else { PathBuf::from(crate::proton::wine_path(plan.program.as_os_str())?) };
        let mut cmd=crate::proton::command(record.project,&program)?;
        crate::proton::record(&cmd, &log)?;
        if let Some(dir)=capture {crate::monitor::linux::configure_proton(&mut cmd,dir,record.project);}
        // Exit code 3 alone says nothing: keep Proton's own log (missing DLLs, crashes).
        cmd.env("PROTON_LOG","1").env("PROTON_LOG_DIR",&context.logs_dir);
        cmd
    };
    configure_launch_args(&mut command, &plan);
    command.current_dir(&plan.working_dir)
        .envs(plan.environment.iter().map(|(key, value)| (key, value)))
        .stdin(stdin);
    for key in &plan.clear_environment { command.env_remove(key); }
    command
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    #[cfg(target_os = "windows")]
    crate::ops::configure_project_console(&mut command, show_console);
    #[cfg(target_os="linux")]
    let console = crate::wine_console::configure(&mut command, show_console);
    let child = command.spawn().with_context(|| format!("Não foi possível iniciar {} diretamente pelo RunnerAuto.", plan.display_name))?;
    writeln!(log, "[RunnerAuto] PID iniciado: {}", child.id())?;
    #[cfg(target_os="linux")]
    crate::wine_console::hide(child.id(), console);
    Ok((child, log_path, plan.display_name.to_string()))
}

// cmd.exe has its own quoting rules; Rust's normal argv escaping produces
// literal backslash-quote sequences in a /C command. Only the fixed Sherex
// command text uses raw arguments. Game paths travel via the child environment.
fn configure_launch_args(command: &mut Command, plan: &LaunchPlan) {
    #[cfg(windows)]
    if plan.program == Path::new("cmd.exe") && plan.display_name == "Sherex JOGAR-sem-launcher" {
        use std::os::windows::process::CommandExt;
        for arg in &plan.args { command.raw_arg(arg); }
        return;
    }
    command.args(&plan.args);
}

fn cli_program(record: &ExternalEngineInstallation, expected: &str) -> Result<PathBuf> {
    if !record.executable.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(expected)) {
        bail!("O executável registrado para {:?} não é {}.", record.project, expected);
    }
    Ok(record.executable.clone())
}

fn env_pair(key: &str, value: &Path) -> (OsString, OsString) {
    (OsString::from(key), value.as_os_str().to_os_string())
}

fn console_name(console: EngineConsoleMode) -> &'static str {
    match console { EngineConsoleMode::SeriesS => "series-s", EngineConsoleMode::SeriesX => "series-x" }
}

#[cfg(target_os="linux")]
pub(crate) fn atomic_write(path:&Path,bytes:&[u8])->Result<()> {
    let parent=path.parent().context("RA-WRITE-PATH")?;
    fs::create_dir_all(parent)?;
    if let Ok(meta)=fs::symlink_metadata(path){
        anyhow::ensure!(meta.is_file(),"RA-WRITE-PATH {}",path.display());
        if fs::read(path)?==bytes {return Ok(())}
    }
    let mut tmp=tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    fs::File::open(parent)?.sync_all()?;
    anyhow::ensure!(fs::read(path)?==bytes,"RA-WRITE-VERIFY {}",path.display());
    Ok(())
}

#[cfg(not(target_os="linux"))]
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("Arquivo sem diretório-pai.")?;
    fs::create_dir_all(parent)?;
    let temp = path.with_extension("runnerauto.tmp");
    let backup = path.with_extension("runnerauto.bak");
    fs::write(&temp, bytes).with_context(|| format!("Não foi possível gravar {}.", temp.display()))?;
    if path.exists() {
        if backup.exists() { fs::remove_file(&backup)?; }
        fs::rename(path, &backup).with_context(|| format!("Não foi possível preservar {} antes da atualização.", path.display()))?;
    }
    match fs::rename(&temp, path) {
        Ok(()) => {
            if backup.exists() { let _ = fs::remove_file(backup); }
            Ok(())
        }
        Err(error) => {
            if backup.exists() { let _ = fs::rename(&backup, path); }
            let _ = fs::remove_file(&temp);
            Err(error).with_context(|| format!("Não foi possível publicar o arquivo {}.", path.display()))
        }
    }
}

fn configure_vodka_ini(
    ini: &mut IniFile,
    fps_limit: u32,
    gpu: GpuVendor,
    upscaler: EngineUpscalerMode,
    frame_generation: EngineFrameGeneration,
) -> Result<()> {
    // O upstream oferece DLSS para NVIDIA e FSR também para Radeon. Em AMD, o suporte
    // geral do VODKA é experimental (RDNA 2+); a verificação de geração da GPU acontece
    // antes da instalação/execução no fluxo principal do RunnerAuto.
    let provider = match gpu {
        GpuVendor::Nvidia => "dlss",
        GpuVendor::Amd => "fsr",
        GpuVendor::Intel => "xess",
        _ => bail!("VODKA requer GPU NVIDIA ou AMD Radeon RDNA 2+ experimental. Nenhuma configuração foi alterada."),
    };
    // Valida a combinação antes de modificar o INI. Se um preset incompatível for
    // carregado de um perfil antigo, não deixa nem mesmo o FPS parcialmente alterado.
    if gpu != GpuVendor::Nvidia && upscaler == EngineUpscalerMode::Auto
        && ini.get_in_section("upscaler", "picture").is_some_and(|value| value.eq_ignore_ascii_case("dlss"))
    {
        // Evita carregar um DLSS antigo para o runtime Radeon ao escolher "Automático".
        ini.set("upscaler", provider, "picture");
    }
    let (upscaler_name, mode_name) = match upscaler {
        EngineUpscalerMode::Auto => (None, None),
        EngineUpscalerMode::Native if gpu == GpuVendor::Nvidia => (Some(provider), Some("native")),
        EngineUpscalerMode::Native => bail!("DLSS Native requer NVIDIA. Selecione Automático ou um preset FSR."),
        EngineUpscalerMode::Quality => (Some(provider), Some("quality")),
        EngineUpscalerMode::Balanced => (Some(provider), Some("balanced")),
        EngineUpscalerMode::Performance => (Some(provider), Some("performance")),
    };
    ini.set("frame_rate", &fps_limit.clamp(30, 240).to_string(), "picture");
    if let (Some(provider), Some(mode)) = (upscaler_name, mode_name) {
        ini.set("upscaler", provider, "picture");
        ini.set("upscaler_mode", mode, "picture");
    }

    {
        match frame_generation {
            EngineFrameGeneration::Off => ini.set("frame_generation", "off", "picture"),
            EngineFrameGeneration::TwoX => {
                if upscaler == EngineUpscalerMode::Auto {
                    // O FG NVIDIA exige um upscaler. Preserva o existente e usa Quality se ausente.
                    ini.set("upscaler", provider, "picture");
                    if ini.get_in_section("upscaler_mode", "picture").is_none() {
                        ini.set("upscaler_mode", "quality", "picture");
                    }
                }
                ini.set("frame_generator", provider, "picture");
                ini.set("frame_generation", "2x", "picture");
            }
        }
    }
    Ok(())
}

fn apply_vodka_ini(context: &LaunchContext<'_>) -> Result<()> {
    let settings_path = context.data_dir.join("7952987A").join("settings.ini");
    let backup_path = settings_path.with_extension("runnerauto.bak");
    if !settings_path.exists() && backup_path.exists() {
        fs::rename(&backup_path, &settings_path)
            .with_context(|| "Foi encontrado um backup de settings.ini interrompido; não foi possível restaurá-lo.".to_string())?;
    }
    let current = match fs::read_to_string(&settings_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(error).with_context(|| {
                format!("Não foi possível ler o settings.ini existente em {}. O arquivo não será substituído.", settings_path.display())
            });
        }
    };
    if settings_path.is_file() || settings_path.with_file_name("runnerauto-native-settings").is_file() { return Ok(()); }
    let mut ini = IniFile::parse(&current);
    configure_vodka_ini(
        &mut ini,
        context.fps_limit,
        context.gpu,
        context.upscaler,
        context.frame_generation,
    )?;
    atomic_write(&settings_path, ini.to_text().as_bytes())
        .with_context(|| "Não foi possível atualizar settings.ini do VODKA preservando as demais opções.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vodka_applies_vendor_specific_upscalers_and_frame_generation() {
        let mut nvidia = IniFile::parse("[picture]\nresolution = 3840x2160\n");
        configure_vodka_ini(&mut nvidia, 60, GpuVendor::Nvidia, EngineUpscalerMode::Quality, EngineFrameGeneration::TwoX).unwrap();
        assert_eq!(nvidia.get_in_section("upscaler", "picture").as_deref(), Some("dlss"));
        assert_eq!(nvidia.get_in_section("upscaler_mode", "picture").as_deref(), Some("quality"));
        assert_eq!(nvidia.get_in_section("frame_generator", "picture").as_deref(), Some("dlss"));
        assert_eq!(nvidia.get_in_section("frame_generation", "picture").as_deref(), Some("2x"));
        assert_eq!(nvidia.get_in_section("frame_rate", "picture").as_deref(), Some("60"));

        let mut amd = IniFile::parse("[picture]\nresolution = 2560x1440\n");
        configure_vodka_ini(&mut amd, 75, GpuVendor::Amd, EngineUpscalerMode::Balanced, EngineFrameGeneration::Off).unwrap();
        assert_eq!(amd.get_in_section("upscaler", "picture").as_deref(), Some("fsr"));
        assert_eq!(amd.get_in_section("upscaler_mode", "picture").as_deref(), Some("balanced"));
        assert_eq!(amd.get_in_section("frame_generation", "picture").as_deref(), Some("off"));
        assert_eq!(amd.get_in_section("frame_rate", "picture").as_deref(), Some("75"));

        let mut amd_fg = IniFile::parse("[picture]\nresolution = 2560x1440\nupscaler = dlss\nframe_generator = fsr\nframe_generation = 2x\n");
        configure_vodka_ini(&mut amd_fg, 60, GpuVendor::Amd, EngineUpscalerMode::Auto, EngineFrameGeneration::TwoX).unwrap();
        assert_eq!(amd_fg.get_in_section("upscaler", "picture").as_deref(), Some("fsr"));
        assert_eq!(amd_fg.get_in_section("frame_generator", "picture").as_deref(), Some("fsr"));
        assert_eq!(amd_fg.get_in_section("frame_generation", "picture").as_deref(), Some("2x"));
    }

    #[test]
    fn vodka_accepts_intel_and_rejects_amd_dlss_native() {
        let mut intel = IniFile::parse("[picture]\nresolution = 3840x2160\n");
        configure_vodka_ini(&mut intel, 60, GpuVendor::Intel, EngineUpscalerMode::Quality, EngineFrameGeneration::Off).unwrap();
        assert_eq!(intel.get_in_section("upscaler", "picture").as_deref(), Some("xess"));

        let mut amd_native = IniFile::parse("[picture]\nresolution = 2560x1440\n");
        let before_amd = amd_native.to_text();
        assert!(configure_vodka_ini(&mut amd_native, 60, GpuVendor::Amd, EngineUpscalerMode::Native, EngineFrameGeneration::Off).is_err());
        assert_eq!(amd_native.to_text(), before_amd);
    }

}

