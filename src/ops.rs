//! Operações sobre uma instalação: identificação, saves, cache, launcher e espaço em disco.
//! Tudo aqui é independente da interface; as telas só chamam estas funções.

use super::*;
use std::process::Stdio;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};


/// Copia uma árvore de diretórios sem seguir links simbólicos e mesclando arquivos existentes.
pub(super) fn copy_tree_merge(source: &Path, destination: &Path) -> Result<()> {
    if !source.exists() {
        return Ok(());
    }
    if !is_plain_layout_directory(source) { bail!("Origem não é um diretório comum: {}", source.display()); }
    fs::create_dir_all(destination)?;
    if !is_plain_layout_directory(destination) { bail!("Destino não é um diretório comum: {}", destination.display()); }
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let metadata = fs::symlink_metadata(&from)?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            copy_tree_merge(&from, &to)?;
        } else if metadata.is_file() {
            if fs::symlink_metadata(&to).is_ok_and(|m| !m.is_file() || m.file_type().is_symlink()) {
                bail!("Destino não é um arquivo comum: {}", to.display());
            }
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Normaliza um nome de arquivo externo para uso seguro em caminhos locais.
pub(super) fn safe_filename(input: &str) -> String {
    let sanitized: String = input
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' })
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "download.bin".to_string()
    } else {
        sanitized
    }
}

/// Subpastas do perfil que formam o save do jogo.
const SAVE_DIRS: [&str; 2] = ["saves", "storage"];

// ───────────────────────────── caminhos do perfil ─────────────────────────────

pub fn profile_dir(record: &Installation) -> PathBuf {
    profile_dir_impl(record, true)
}
/// For storage inspection, do not seed or copy a legacy data tree.
pub fn profile_dir_readonly(record: &Installation) -> PathBuf {
    profile_dir_impl(record, false)
}
fn profile_dir_impl(record: &Installation, seed_legacy: bool) -> PathBuf {
    if record.id.starts_with("pengvin-") {return record.path.join(SAVE_PROFILE)}
    // JAXE recebe JAXE_DATA_DIR=<RunnerAuto>/data/JAXE no lançamento; portanto o perfil
    // 7952987A fica diretamente dentro desse diretório, sem um segundo segmento `data`.
    if let Some(slug) = managed_data_project(record) {
        let target = storage_layout::release_dir(&record.install_root, "data", record.gpu, slug, &record.version);
        let legacy = record.install_root.join("Data").join(slug);
        if seed_legacy {
            if storage_layout::seed(&legacy, &target).is_err() { return legacy.join(SAVE_PROFILE); }
        } else if !target.exists() && legacy.is_dir() {
            return legacy.join(SAVE_PROFILE);
        }
        return target.join(SAVE_PROFILE);
    }

    if record.id.starts_with("cli-project-kovak-") {
        let executable = WalkDir::new(&record.path).max_depth(8).follow_links(false).into_iter()
            .filter_map(|e| e.ok()).find(|e| e.file_type().is_file() && e.file_name().to_string_lossy().eq_ignore_ascii_case("kovak.exe"));
        if let Some(data) = std::env::var_os("KOVAK_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from)
            .or_else(|| executable.as_ref().and_then(|e| e.path().parent()).map(|p| p.join("data")).filter(|p| p.join(SAVE_PROFILE).is_dir()))
            .or_else(|| std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|v| PathBuf::from(v).join("kovak/data"))) {
            return data.join(SAVE_PROFILE);
        }
    }

    // Sherex mantém os dados do motor em %LOCALAPPDATA%\sherex-amd. Procura primeiro
    // perfis já existentes (para não criar um segundo destino vazio) e usa data\7952987A
    // como destino padrão quando ainda não há saves.
    if record.id.starts_with("cli-sherex-amd-") {
        if let Some(base) = directories::BaseDirs::new() {
            let root = base.data_local_dir().join("sherex-amd");
            let candidates = [root.join("data").join(SAVE_PROFILE), root.join(SAVE_PROFILE)];
            if let Some(existing) = candidates.iter().find(|path| {
                path.join("saves").is_dir() || path.join("storage").is_dir()
            }) {
                return existing.clone();
            }
            // Compatibilidade com builds que criaram o perfil em subpastas de dados.
            if let Some(found) = WalkDir::new(&root).max_depth(5).into_iter().filter_map(|e| e.ok())
                .find(|entry| entry.file_type().is_dir()
                    && entry.file_name().to_string_lossy().eq_ignore_ascii_case(SAVE_PROFILE)
                    && (entry.path().join("saves").is_dir() || entry.path().join("storage").is_dir())) {
                return found.path().to_path_buf();
            }
            return root.join("data").join(SAVE_PROFILE);
        }
    }

    record.path.join("data").join(SAVE_PROFILE)
}

pub fn saves_dir(record: &Installation) -> PathBuf {
    profile_dir(record).join("saves")
}

pub fn settings_ini_path(record: &Installation) -> PathBuf {
    profile_dir(record).join("settings.ini")
}

pub(super) fn managed_data_project(record: &Installation) -> Option<&'static str> {
    let slug = save_project(record);
    if cfg!(target_os="linux") && record.platform==TargetOs::Linux && record.id.starts_with("cli-") && slug=="Project-Kovak" {return Some(slug)}
    (record.id.starts_with("cli-") && matches!(slug,"JAXE"|"MiniXS"|"VODKA"|"VODKA-RDNA"|"SHADDER"|"StivenLVDK"|"Clancy"|"RadeonCity")).then_some(slug)
}

pub(super) fn save_project(record: &Installation) -> &'static str {
    if record.id.starts_with("pengvin-"){return "PengVIn"}
    project_registry::EXTERNAL_PROJECTS.iter().filter(|port| {
        record.id.strip_prefix("cli-").and_then(|s|s.strip_prefix(&port.install_folder.to_ascii_lowercase())).is_some_and(|s|s.starts_with('-'))
    }).max_by_key(|port| port.install_folder.len()).map(|port|port.install_folder).unwrap_or_else(||record.project.slug())
}

pub fn has_saves(record: &Installation) -> bool {
    profile_has_save(&profile_dir_readonly(record)).unwrap_or(false)
}

/// Inspect the live profile only. Empty slots, settings and placeholder files
/// do not constitute a save. An unreadable tree must not silently bypass backup.
pub(super) fn profile_has_save(profile: &Path) -> Result<bool> {
    if !profile.try_exists()? { return Ok(false); }
    anyhow::ensure!(is_plain_layout_directory(profile), "RA-BACKUP-001 {}",profile.display());
    for name in SAVE_DIRS {
        let folder = profile.join(name);
        if !folder.try_exists()? { continue; }
        for item in WalkDir::new(&folder).follow_links(false).follow_root_links(false) {
            let item = item?;
            if item.file_type().is_dir() && is_plain_layout_directory(item.path()) { continue; }
            anyhow::ensure!(item.file_type().is_file(), "RA-BACKUP-001 {}",item.path().display());
            let leaf = item.file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(leaf.as_str(), "desktop.ini" | "thumbs.db" | ".ds_store" | ".gitkeep" | "settings.ini")
                || leaf.ends_with(".tmp") || leaf.ends_with(".lock") { continue; }
            if item.metadata()?.len() > 0 { return Ok(true); }
        }
    }
    Ok(false)
}

// ───────────────────────────── identificação ─────────────────────────────

/// ID estável da instalação: projeto + hash curto do caminho. Continua o mesmo após atualizações,
/// porque o destino não muda, e é único por pasta.
pub fn make_installation_id(project: ProjectKind, path: &Path) -> String {
    let digest = Sha256::digest(path.to_string_lossy().to_lowercase().as_bytes());
    format!("{}-{}", project.slug().to_ascii_lowercase(), &hex::encode(digest)[..8])
}

/// Grava `runnerauto.json` na pasta da instalação: quem olhar a pasta sabe de onde ela veio,
/// mesmo sem o `settings.json` do app.
pub fn write_marker(record: &Installation) {
    if !record.path.is_dir() {
        return;
    }
    let marker = serde_json::json!({
        "id": record.id,
        "project": record.project.label(),
        "repo": record.project.repo(),
        "version": record.version,
        "platform": record.platform.label(),
        "gpu": record.gpu.label(),
        "installed_at": record.installed_at,
        "install_root": record.install_root,
        "game_dir": record.game_dir,
        "applied_profile": record.applied_profile.map(|mode| mode.label()),
        "applied_profile_revision": record.applied_profile_revision,
        "managed_by": format!("RunnerAuto {}", env!("CARGO_PKG_VERSION")),
    });
    if let Ok(text) = serde_json::to_string_pretty(&marker) {
        let _ = integrations::atomic_write(&record.path.join("runnerauto.json"),text.as_bytes());
    }
}

/// Dá ID a registros antigos e migra a instalação ativa de caminho para ID.
pub fn ensure_ids(config: &mut UserConfig) {
    for record in config.installations.iter_mut() {
        if record.id.trim().is_empty() {
            record.id = make_installation_id(record.project, &record.path);
        }
    }
    if config.active_id.is_none() {
        if let Some(path) = config.active_installation.take() {
            config.active_id = config.installations.iter().find(|i| i.path == path).map(|i| i.id.clone());
        }
    }
    config.active_installation = None;
    for record in &config.installations {
        if record.path.is_dir() && !record.path.join("runnerauto.json").exists() {
            write_marker(record);
        }
    }
}

/// Recupera instalações gerenciadas que ainda têm `runnerauto.json`, mas não aparecem no settings.json.
/// Examina a raiz legada, `ports/` e as duas categorias de GPU, sem percorrer bibliotecas inteiras.
pub fn discover_installations(root: &Path) -> Vec<Installation> {
    let mut found = Vec::new();
    let mut candidate_dirs = Vec::new();
    for parent in [root.to_path_buf(), root.join("Ports"), root.join("Ports").join("AMD"), root.join("Ports").join("NVIDIA"),root.join("Ports/Intel"),root.join("Ports/Linux/AMD"),root.join("Ports/Linux/NVIDIA"),root.join("Ports/Linux/Intel"),root.join("Ports/Linux/Unknown")] {
        let Ok(entries) = fs::read_dir(&parent) else { continue; };
        candidate_dirs.extend(entries.flatten().map(|entry| entry.path()));
    }
    for path in candidate_dirs {
        if path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(".runnerauto-")) { continue; }
        if !path.is_dir() { continue; }
        let marker_path = path.join("runnerauto.json");
        let Ok(bytes) = fs::read(&marker_path) else { continue; };
        let Ok(marker) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue; };
        let project = match marker.get("project").and_then(|v| v.as_str()).unwrap_or("") {
            "Larp Zer0 AMD" => ProjectKind::LarpZero,
            "LARP AMD" | "Larp AMD" => ProjectKind::LarpAmd,
            "LarpCity" => ProjectKind::LarpCity,
            "LarpCity Neo" => ProjectKind::LarpNeo,
            _ => continue,
        };
        let platform = match marker.get("platform").and_then(|v| v.as_str()).unwrap_or("") {
            "Windows" => TargetOs::Windows,
            "Linux / Proton" => TargetOs::Linux,
            _ => continue,
        };
        let gpu = match marker.get("gpu").and_then(|v| v.as_str()).unwrap_or("") {
            "NVIDIA" => GpuVendor::Nvidia,
            "AMD Radeon" => GpuVendor::Amd,
            "Intel" => GpuVendor::Intel,
            _ => GpuVendor::Unknown,
        };
        let version = marker.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if version.is_empty() { continue; }
        let id = marker.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
            .map(str::to_string).unwrap_or_else(|| make_installation_id(project, &path));
        let installed_at = marker.get("installed_at").and_then(|v| v.as_str()).unwrap_or("Data não registrada").to_string();
        let install_root = marker.get("install_root").and_then(|v| v.as_str()).map(PathBuf::from).unwrap_or_else(|| root.to_path_buf());
        let game_dir = marker.get("game_dir").and_then(|v| v.as_str()).map(PathBuf::from);
        let applied_profile_revision = marker.get("applied_profile_revision").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let applied_profile = match marker.get("applied_profile").and_then(|v| v.as_str()).unwrap_or("") {
            "Normal" => Some(PerformanceMode::Normal),
            "Sport" => Some(PerformanceMode::Sport),
            "Quality" => Some(PerformanceMode::Quality),
            _ => None,
        };
        found.push(Installation { id, project, version, platform, gpu, path, install_root, installed_at, game_dir, applied_profile, applied_profile_revision });
    }
    found
}

/// Recupera motores CLI (MiniXS, VODKA, Sherex e JAXE) a partir de seus manifestos,
/// mesmo se o `settings.json` tiver sido removido ou restaurado de um backup antigo.
pub fn discover_external_engine_installations(root: &Path) -> Vec<ExternalEngineInstallation> {
    let mut found = Vec::new();
    for candidate in crate::project_registry::discovery_candidates(root) {
        let path = candidate.version_folder;
        let manifest_path = path.join("runnerauto-engine.json");
        let Ok(bytes) = fs::read(&manifest_path) else { continue; };
        let Ok(mut record) = serde_json::from_slice::<ExternalEngineInstallation>(&bytes) else { continue; };
        if record.project != candidate.project { continue; }

        // GPU e caminho são determinados pela árvore ports/<GPU>/<projeto>/<versão>,
        // nunca pelo conteúdo possivelmente antigo de settings.json/manifesto.
        record.path = path.clone();
        record.gpu = Some(candidate.gpu);
        let direct_executable = path.join(candidate.executable_name);
        record.executable = if direct_executable.is_file() {
            direct_executable
        } else {
            WalkDir::new(&path).max_depth(10).into_iter().filter_map(|item| item.ok())
                .find(|item| item.file_type().is_file()
                    && project_registry::runtime_matches(record.project,&item.file_name().to_string_lossy(),candidate.executable_name))
                .map(|item| item.path().to_path_buf()).unwrap_or(direct_executable)
        };
        if !record.executable.is_file() { continue; }

        // Migra manifestos legados para a localização real sem substituir preferências do usuário.
        if let Ok(serialized) = serde_json::to_vec_pretty(&record) {
            let _ = fs::write(&manifest_path, serialized);
        }
        if !found.iter().any(|existing: &ExternalEngineInstallation| existing.path == record.path) {
            found.push(record);
        }
    }
    found
}

// ───────────────────────────── saves ─────────────────────────────

mod save_import;
pub(crate) use save_import::{import_save,validate_save_import};

/// Exporta `saves` (e `storage`, se existir) para uma pasta escolhida, já na estrutura
/// `<destino>\<id>-saves-<data>\7952987A\...`, que o importar save reconhece de volta.
pub fn export_save(record: &Installation, destination: &Path) -> Result<String> {
    if !has_saves(record) {
        bail!("Esta instalação ainda não tem save em {}.", saves_dir(record).display());
    }
    if !destination.is_dir() {
        bail!("Selecione uma pasta de destino válida.");
    }
    let profile = profile_dir(record);
    let destination_path = fs::canonicalize(destination)?;
    if fs::canonicalize(&profile).is_ok_and(|active| destination_path.starts_with(active)) {
        bail!("Escolha um destino fora do perfil ativo para evitar cópia recursiva.");
    }
    let inventory=crate::session_backup::inventory(&profile)?;
    let stage=tempfile::tempdir_in(destination)?;
    let target=stage.path().join(SAVE_PROFILE);
    for name in SAVE_DIRS {
        let from=profile.join(name);
        if from.is_dir(){copy_tree_merge(&from,&target.join(name))?;}
    }
    save_import::label(record,&target)?;
    anyhow::ensure!(crate::session_backup::inventory(&target)?==inventory && crate::session_backup::inventory(&profile)?==inventory,"RA-SAVE-007");
    let path=destination.join(format!("{}-saves-{}",safe_filename(&record.id),Local::now().format("%Y%m%d-%H%M%S-%6f")));
    anyhow::ensure!(!path.try_exists()?,"RA-SAVE-008");
    fs::rename(stage.path(),&path)?;
    Ok(path.join(SAVE_PROFILE).display().to_string())
}

// ───────────────────────────── cache ─────────────────────────────

#[derive(Debug, Clone)]
pub struct CacheScan {
    pub label: String,
    pub path: PathBuf,
    pub system: bool,
    pub exists: bool,
    pub bytes: u64,
}

#[cfg(target_os = "linux")]
pub(super) fn cache_size(path: &Path) -> u64 { dir_size(path) }

fn dir_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Pastas de cache de uma instalação: as do projeto e as do driver da GPU (`%LOCALAPPDATA%`).
pub(super) fn cache_targets(record: &Installation) -> Vec<(String, PathBuf, bool)> {
    let mut targets = vec![
        ("Cache do projeto (pipelines e shaders)".to_string(), record.path.join("cache"), false),
        ("Cache de shaders do projeto".to_string(), record.path.join("shader_cache"), false),
    ];
    if let Some(slug) = managed_data_project(record) {
        let root = storage_layout::release_dir(&record.install_root, "cache", record.gpu, slug, &record.version);
        targets.push((format!("Cache {slug}"), root, false));
    } else if record.id.starts_with("cli-sherex-amd-") {
        if let Some(base) = directories::BaseDirs::new() {
            let root = base.data_local_dir().join("sherex-amd");
            targets.push(("Cache Sherex AMD".to_string(), root.join("cache"), false));
            targets.push(("Cache de shaders Sherex AMD".to_string(), root.join("shader_cache"), false));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        if matches!(record.gpu, GpuVendor::Amd | GpuVendor::Unknown) {
            targets.push(("Cache de shaders do driver AMD (DxCache)".to_string(), local.join("AMD").join("DxCache"), true));
        }
        if matches!(record.gpu, GpuVendor::Nvidia | GpuVendor::Unknown) {
            targets.push(("Cache de shaders do driver NVIDIA (DXCache)".to_string(), local.join("NVIDIA").join("DXCache"), true));
        }
    }
    targets
}

pub fn scan_cache(record: &Installation) -> Vec<CacheScan> {
    // Exibe apenas caches que realmente existem. Pastas opcionais ausentes (por exemplo,
    // `shader_cache` em builds que usam `cache\pipelines`) não devem aparecer como erro.
    cache_targets(record)
        .into_iter()
        .filter(|(_, path, _)| path.is_dir())
        .map(|(label, path, system)| {
            let bytes = dir_size(&path);
            CacheScan { label, path, system, exists: true, bytes }
        })
        .collect()
}

/// Arquivos play.log conhecidos do runtime LARP. Algumas builds escrevem em `logs/` e
/// outras em `bin/logs/`; o zip-logs oficial preserva os dois caminhos.
pub fn play_log_offsets(record: &Installation) -> Vec<(PathBuf, u64)> {
    runtime_play_log_paths(record)
    .into_iter()
    .map(|path| {
        let offset = fs::metadata(&path).map(|metadata| metadata.len()).unwrap_or(0);
        (path, offset)
    })
    .collect()
}

/// Confirma a conclusão das pipelines em qualquer `play.log`, lendo somente bytes acrescentados
/// depois do início da sessão. A leitura por arquivo é limitada a 256 KiB por consulta.
pub fn shader_pipelines_ready_after(record: &Installation, offsets: &mut Vec<(PathBuf, u64)>) -> bool {
    const MAX_SCAN_BYTES: u64 = 256 * 1024;
    const MARKERS: [&str; 3] = [
        "pipelines: every queued one is made",
        "every queued one is made, the title gets its input",
        "pipeline compilation complete",
    ];
    for path in runtime_play_log_paths(record) {
        let Ok(metadata) = fs::metadata(&path) else { continue; };
        let len = metadata.len();
        let slot_index = offsets.iter().position(|(saved, _)| saved == &path);
        let previous = slot_index.map(|index| offsets[index].1).unwrap_or(0);
        // Se o log foi truncado/rotacionado, reinicia a leitura no começo do arquivo novo.
        let base = if len < previous { 0 } else { previous };
        let start = base.max(len.saturating_sub(MAX_SCAN_BYTES));
        if start >= len {
            if let Some(index) = slot_index { offsets[index].1 = len; }
            else { offsets.push((path, len)); }
            continue;
        }

        let Ok(mut file) = File::open(&path) else { continue; };
        if file.seek(SeekFrom::Start(start)).is_err() { continue; }
        let mut bytes = Vec::with_capacity((len - start).min(MAX_SCAN_BYTES) as usize);
        if file.take(MAX_SCAN_BYTES).read_to_end(&mut bytes).is_err() { continue; }
        let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        if let Some(index) = slot_index { offsets[index].1 = len; }
        else { offsets.push((path, len)); }
        if MARKERS.iter().any(|marker| text.contains(marker)) { return true; }
    }
    false
}


/// Esvazia as pastas (o conteúdo, não a pasta). Retorna bytes liberados e quantos itens falharam
/// (arquivos em uso pelo driver ou pelo jogo, por exemplo).
pub fn clear_cache(paths: &[PathBuf]) -> (u64, usize) {
    let mut freed = 0u64;
    let mut failed = 0usize;
    for dir in paths {
        if !is_plain_layout_directory(dir) { failed += 1; continue; }
        let Ok(entries) = fs::read_dir(dir) else { failed += 1; continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let size = if is_dir { dir_size(&path) } else { entry.metadata().map(|m| m.len()).unwrap_or(0) };
            let result = if is_dir { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            match result {
                Ok(_) => freed += size,
                Err(_) => failed += 1,
            }
        }
    }
    (freed, failed)
}

// ───────────────────────────── launcher ─────────────────────────────

/// Modo de execução: cada um tem o seu launcher (`series-s` / `series-x`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XboxMode {
    SeriesS,
    SeriesX,
}

impl Default for XboxMode {
    fn default() -> Self { Self::SeriesS }
}

impl XboxMode {
    pub const ALL: [XboxMode; 2] = [XboxMode::SeriesS, XboxMode::SeriesX];

    pub fn label(self) -> &'static str {
        match self {
            Self::SeriesS => "Xbox Series S",
            Self::SeriesX => "Xbox Series X",
        }
    }

    pub fn stem(self) -> &'static str {
        match self {
            Self::SeriesS => "series-s",
            Self::SeriesX => "series-x",
        }
    }

}

/// Procura `series-s.bat` / `series-x.bat` (ou `.cmd`) na pasta da instalação e até 4 níveis abaixo.
pub fn find_launcher(record: &Installation, mode: XboxMode) -> Option<PathBuf> {
    if record.project == ProjectKind::LarpZero {
        let script = record.path.join("start.ps1");
        return (script.is_file() && record.path.join("bin/larp.exe").is_file()).then_some(script);
    }
    let names: Vec<String> = if cfg!(target_os = "windows") {
        vec![format!("{}.bat", mode.stem()), format!("{}.cmd", mode.stem())]
    } else {
        vec![format!("{}.sh", mode.stem())]
    };
    for name in &names {
        let path = record.path.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    let found = WalkDir::new(&record.path)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .find(|e| e.file_type().is_file() && names.iter().any(|n| *n == e.file_name().to_string_lossy().to_ascii_lowercase()))
        .map(|e| e.path().to_path_buf());
    if found.is_some() {
        return found;
    }
    if !cfg!(target_os = "windows") {
        for name in ["linux/run.sh", "run.sh", "launcher.sh"] {
            let path = record.path.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}


/// Últimas `count` linhas de um arquivo, lendo no máximo 2 MiB do final para evitar
/// alocar o log inteiro quando um runtime produz arquivos muito grandes.
pub fn tail_lines(path: &Path, count: usize) -> String {
    const MAX_TAIL_BYTES: u64 = 2 * 1024 * 1024;
    let Ok(mut file) = File::open(path) else { return String::new(); };
    let Ok(metadata) = file.metadata() else { return String::new(); };
    let start = metadata.len().saturating_sub(MAX_TAIL_BYTES);
    if file.seek(SeekFrom::Start(start)).is_err() { return String::new(); }
    let mut data = Vec::with_capacity((metadata.len() - start) as usize);
    if file.take(MAX_TAIL_BYTES).read_to_end(&mut data).is_err() { return String::new(); }
    let text = String::from_utf8_lossy(&data);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// Logs internos conhecidos do runtime LARP (as builds podem usar um dos dois caminhos).
pub fn runtime_play_log_paths(record: &Installation) -> [PathBuf; 2] {
    [
        record.path.join("logs").join("play.log"),
        record.path.join("bin").join("logs").join("play.log"),
    ]
}

/// Anexa um recorte dos logs internos ao diálogo/arquivo do diagnóstico, quando disponível.
pub fn runtime_play_log_excerpt(record: &Installation) -> String {
    let mut sections = Vec::new();
    for path in runtime_play_log_paths(record) {
        if path.is_file() {
            let excerpt = tail_lines(&path, 60);
            sections.push(format!("Runtime log: {}\n{}", path.display(), if excerpt.is_empty() { "(arquivo vazio ou ilegível)".to_string() } else { excerpt }));
        }
    }
    if sections.is_empty() {
        r"Nenhum play.log foi encontrado em logs\play.log ou bin\logs\play.log. O log de saída do launcher foi preservado separadamente.".to_string()
    } else {
        sections.join("\n\n")
    }
}

/// Lê um código explícito `exit <n>` escrito pelo próprio script/launcher. Algumas versões
/// retornam sucesso no cmd.exe mesmo quando registram o HRESULT real do jogo no stdout.
pub fn reported_launcher_exit_code(path: &Path) -> Option<i32> {
    let tail = tail_lines(path, 100);
    for line in tail.lines().rev() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("exit ") {
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(code) = token.trim_matches(|ch| ch == '"' || ch == '\'').parse::<i32>() {
                    return Some(code);
                }
            }
        }
    }
    None
}

/// Acrescenta diagnóstico estruturado sem apagar a saída original do launcher.
pub fn append_launch_diagnostic(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(contents.as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Remove variáveis de perfil herdadas do Windows/shell. Elas têm precedência sobre settings.ini
/// e poderiam manter FSR, escala, resolução ou Frame Generation de uma configuração antiga.
fn clear_profile_environment(command: &mut Command) {
    for name in [
        "LARP_RESOLUTION", "LARP_NATIVE_OUTPUT", "LARP_NATIVE_SIZE", "LARP_DISPLAY_MODE",
        "LARP_FRAME_RATE", "LARP_UPSCALER", "LARP_UPSCALER_SCALE", "LARP_SHARPENING",
        "LARP_FRAME_GENERATION", "LARP_FRAME_GENERATOR", "LARP_REFLEX", "LARP_TEXTURE_DETAIL",
        "LARP_KEEP_GAME_TAA",
    ] {
        command.env_remove(name);
    }
}

/// Mostra ou oculta o console de um processo filho sem usar CREATE_NO_WINDOW.
/// Alguns CLIs nativos precisam de um console válido para inicializar corretamente;
/// quando oculto, o RunnerAuto anexa temporariamente ao console do filho e esconde a janela.
pub fn apply_child_console_visibility(child: &Child, show_console: bool) {
    #[cfg(target_os = "windows")]
    if !show_console {
        use std::ffi::c_void;
        use std::thread;
        use std::time::Duration;
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(process_id: u32) -> i32;
            fn GetConsoleWindow() -> *mut c_void;
            fn FreeConsole() -> i32;
        }
        #[link(name = "user32")]
        extern "system" { fn ShowWindow(window: *mut c_void, command: i32) -> i32; }

        // CREATE_NEW_CONSOLE cria a console antes do ponto de entrada do CLI. A
        // repetição curta cobre a pequena janela entre CreateProcess e AttachConsole.
        for _ in 0..20 {
            if unsafe { AttachConsole(child.id()) } != 0 {
                let window = unsafe { GetConsoleWindow() };
                if !window.is_null() {
                    const SW_HIDE: i32 = 0;
                    let _ = unsafe { ShowWindow(window, SW_HIDE) };
                }
                let _ = unsafe { FreeConsole() };
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (child, show_console);
}

pub fn launch_project(record: &Installation, mode: XboxMode, log_path: &Path, show_console: bool, #[cfg(target_os="linux")] capture: Option<&crate::monitor::linux::Capture>) -> Result<(Child, String)> {
    if !record.path.is_dir() {
        bail!("O diretório da instalação não existe: {}", record.path.display());
    }
    if cfg!(target_os = "windows") && record.platform != TargetOs::Windows {
        bail!("Esta instalação é Linux / Proton. Execute o RunnerAuto no Linux para iniciá-la.");
    }
    if cfg!(target_os = "linux") && record.platform != TargetOs::Linux {
        bail!("Esta instalação é Windows. Execute o RunnerAuto no Windows para iniciá-la.");
    }
    let game_dir = record.game_dir.as_ref().context("A pasta do jogo ainda não foi configurada.")?;
    if !game_dir.join("game_scarlett_master.exe").is_file() {
        bail!("O executável game_scarlett_master.exe não foi encontrado na pasta configurada.");
    }
    let launcher = find_launcher(record, mode).with_context(|| {
        format!("Não encontrei {0}.bat nem {0}.cmd nesta instalação ({1}).", mode.stem(), record.path.display())
    })?;
    let launcher_name = launcher.file_name().unwrap_or_default().to_string_lossy().to_string();
    // O launcher roda a partir da própria pasta: scripts com caminhos relativos dependem disso.
    let work_dir = launcher.parent().unwrap_or(&record.path).to_path_buf();

    let line = if record.platform==TargetOs::Linux {format!("{}\n",game_dir.display())}else{format!("{}\r\n", game_dir.to_string_lossy())};
    let line = if record.project == ProjectKind::LarpZero && !line.is_ascii() { format!("\u{feff}{line}") } else { line };
    integrations::atomic_write(&record.path.join("game-dir.txt"),line.as_bytes())?;
    if work_dir != record.path {
        integrations::atomic_write(&work_dir.join("game-dir.txt"),line.as_bytes())?;
    }

    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)?;
    }
    rotate_log_file(log_path);
    let log = File::create(log_path).with_context(|| format!("Não foi possível criar o log {}", log_path.display()))?;
    writeln!(&log, "{}", crate::quick_settings::fg_log(&settings_ini_path(record)))?;
    let log_err = log.try_clone()?;

    #[cfg(target_os = "windows")]
    let child = {
        use std::os::windows::process::CommandExt;
        let binary = work_dir.join("bin/larp.exe");
        if binary.is_file() {
            integrations::runtimes::prepare(port_manager::native_card(record.project),&binary,record.gpu,
                &work_dir.join("logs"),&record.install_root,None)?;
        }
        let mut command = if record.project == ProjectKind::LarpZero {
            if !crate::cpu_supports_avx2() { bail!("Larp Zer0 AMD: AVX2"); }
            let system = std::env::var_os("SystemRoot").context("SystemRoot")?;
            let mut ps = Command::new(PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
            ps.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(crate::larp_zero::adapted(&work_dir, mode)?);
            ps
        } else {
            let mut cmd = Command::new("cmd.exe");
            cmd.raw_arg(format!("/D /S /C \"call \"{}\"\"", launcher.display()));
            cmd
        };
        clear_profile_environment(&mut command);
        command
            .current_dir(&work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .creation_flags(0x00000010);
        let child = command.spawn().with_context(|| format!("Falha ao iniciar {}", launcher.display()))?;
        apply_child_console_visibility(&child, show_console);
        child
    };
    #[cfg(target_os = "linux")]
    let child = {
        use std::os::unix::process::CommandExt;
        let mut command = Command::new("bash");
        clear_profile_environment(&mut command);
        if let Some(c)=capture {c.configure(&mut command);}
        if record.project==ProjectKind::LarpCity {
            crate::proton::configure(&mut command, HomeProjectCard::LarpCity, &log)?;
            command.env("LARP_DATA_DIR",crate::proton::wine_path(record.path.join("data").as_os_str())?);
        }
        crate::wine_console::configure(&mut command, show_console);
        command.arg(&launcher);
        if launcher.ends_with("linux/run.sh") {
            command.arg(game_dir.join("game_scarlett_master.exe"));
        }
        command
            .current_dir(&work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .process_group(0)
            .spawn()
            .with_context(|| format!("Falha ao iniciar {}", launcher_name))?
    };
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let child: Child = bail!("Sistema operacional não suportado para iniciar o jogo.");

    #[cfg(target_os = "linux")]
    crate::wine_console::minimize(child.id(), show_console);
    Ok((child, launcher_name))
}

// ───────────────────────────── disco ─────────────────────────────

/// Espaço livre e total do volume onde `path` está (sobe até a primeira pasta que existe).
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    let mut current = path;
    loop {
        if current.exists() {
            return Some((fs2::available_space(current).ok()?, fs2::total_space(current).ok()?));
        }
        current = current.parent()?;
    }
}

#[derive(Debug, Clone)]
pub struct DriveCandidate {
    pub label: String,
    pub install_root: PathBuf,
    pub free: u64,
    pub total: u64,
    pub writable: bool,
    pub media: &'static str,
}

/// Soma o tamanho real dos arquivos sob uma raiz (inclui projetos e caches locais).
pub fn directory_size(path: &Path) -> u64 {
    if !path.is_dir() { return 0; }
    WalkDir::new(path).follow_links(false).into_iter().filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok().map(|m| m.len()))
        .fold(0u64, u64::saturating_add)
}

fn is_under_root(root: &Path, path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        let root_text = root.to_string_lossy().trim_end_matches(|c| c == '\\' || c == '/').to_ascii_lowercase();
        let path_text = path.to_string_lossy().to_ascii_lowercase();
        path_text == root_text
            || path_text.starts_with(&format!("{}\\", root_text))
            || path_text.starts_with(&format!("{}/", root_text))
    }
    #[cfg(not(target_os = "windows"))]
    { path.starts_with(root) }
}

/// Retorna (uso total, cache) do RunnerAuto. Conta cada instalação uma única vez, mesmo
/// quando o caminho salvo em install_root foi alterado, e também recupera pastas com marcador.
pub fn runnerauto_usage_breakdown(root: &Path, installations: &[Installation]) -> (u64, u64) {
    let mut projects: HashSet<PathBuf> = HashSet::new();
    for installation in installations {
        if installation.path.is_dir() && is_under_root(root, &installation.path) {
            projects.insert(installation.path.clone());
        }
    }
    // Recupera uma instalação com runnerauto.json que ainda não esteja no registro local.
    for parent in [root.to_path_buf(), root.join("Ports"), root.join("Ports").join("AMD"), root.join("Ports").join("NVIDIA"),root.join("Ports/Intel"),root.join("Ports/Linux/AMD"),root.join("Ports/Linux/NVIDIA"),root.join("Ports/Linux/Intel"),root.join("Ports/Linux/Unknown")] {
        if let Ok(entries) = fs::read_dir(&parent) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("runnerauto.json").is_file() {
                    projects.insert(path);
                }
            }
        }
    }
    // A mesma lista declarativa que descobre instalações conta todos os runtimes gerenciados.
    for candidate in crate::project_registry::discovery_candidates(root) {
        let path = candidate.version_folder;
        if path.join("runnerauto-engine.json").is_file() {
            projects.insert(path);
        }
    }
    let mut total = 0u64;
    let mut cache = 0u64;
    for project in projects {
        total = total.saturating_add(directory_size(&project));
        cache = cache
            .saturating_add(directory_size(&project.join("cache")))
            .saturating_add(directory_size(&project.join("shader_cache")));
    }
    let shared_cache = directory_size(&root.join("Cache"));
    total = total.saturating_add(shared_cache);
    cache = cache.saturating_add(shared_cache);
    (total, cache)
}

/// Mantido como atalho para os relatórios e chamadas existentes.
pub fn runnerauto_usage(root: &Path, installations: &[Installation]) -> u64 {
    runnerauto_usage_breakdown(root, installations).0
}

fn rotate_log_file(path: &Path) {
    // Mantém o log atual e até três versões anteriores; falha de rotação não bloqueia o launcher.
    for index in (1..=3).rev() {
        let source = if index == 1 { path.to_path_buf() } else { path.with_extension(format!("log.{}", index - 1)) };
        let target = path.with_extension(format!("log.{}", index));
        if source.exists() {
            let _ = fs::remove_file(&target);
            let _ = fs::rename(&source, &target);
        }
    }
}

/// Lista volumes com espaço livre para o assistente de instalação.
/// Não inicia shells auxiliares; tipo de mídia permanece não identificado nesta versão.
pub fn available_drives(preferred: &Path) -> Vec<DriveCandidate> {
    let mut drives = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for letter in b'C'..=b'Z' {
            let drive = PathBuf::from(format!("{}:\\", letter as char));
            if !drive.is_dir() { continue; }
            let Some((free, total)) = disk_space(&drive) else { continue };
            let writable = fs::metadata(&drive).map(|m| !m.permissions().readonly()).unwrap_or(false);
            let install_root = if preferred.to_string_lossy().to_ascii_uppercase().starts_with(&(letter as char).to_string()) {
                preferred.to_path_buf()
            } else {
                drive.join("Games").join("RunnerAuto")
            };
            // Não inicia PowerShell nem comandos externos para classificar o disco.
            drives.push(DriveCandidate { label: format!("{}:", letter as char), install_root, free, total, writable, media: "Tipo não identificado" });
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home_root = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
        let candidates = [preferred.to_path_buf(), home_root.join("Games").join("RunnerAuto")];
        for (i, root) in candidates.iter().enumerate() {
            if drives.iter().any(|d: &DriveCandidate| d.install_root == *root) { continue; }
            let Some((free, total)) = disk_space(root) else { continue; };
            let parent = root.parent().unwrap_or(root);
            let writable = fs::metadata(parent).map(|m| !m.permissions().readonly()).unwrap_or(false);
            drives.push(DriveCandidate { label: if i == 0 { "Destino atual".into() } else { "Disco do usuário".into() }, install_root: root.clone(), free, total, writable, media: "Tipo não identificado" });
        }
    }
    if drives.is_empty() {
        if let Some((free, total)) = disk_space(preferred) {
            drives.push(DriveCandidate { label: "Destino atual".into(), install_root: preferred.to_path_buf(), free, total, writable: true, media: "Tipo não identificado" });
        }
    }
    drives.sort_by_key(|d| (d.writable, d.media == "SSD", d.free));
    drives.reverse();
    drives
}

/// Compara um executável com uma das pastas de jogo configuradas, sem shell externo.
fn executable_is_in_game_dir(executable: &Path, game_dirs: &[PathBuf]) -> bool {
    // Process ownership is used by STOP. Never mix a canonical path with an
    // unresolved path, and do not authorize a process when resolution fails.
    let Ok(image) = fs::canonicalize(executable) else { return false; };
    game_dirs.iter().any(|dir| {
        let Ok(base) = fs::canonicalize(dir) else { return false; };
        #[cfg(target_os = "windows")]
        {
            // Both paths now use the same canonical Windows namespace (including
            // UNC paths). Retain the original ASCII case-insensitive comparison.
            let image = image.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
            let base = base.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
            let base = base.trim_end_matches('\\');
            image.starts_with(&format!("{}\\", base))
        }
        #[cfg(not(target_os = "windows"))]
        { image != base && image.starts_with(&base) }
    })
}

#[cfg(target_os = "windows")]
fn windows_process_image_path(pid: u32) -> Option<PathBuf> {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
        fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() { return None; }
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) } != 0;
    unsafe { CloseHandle(process); }
    if !ok { return None; }
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
}

/// Retorna o caminho real do executável associado a um PID, quando o sistema permite consultá-lo.
pub fn process_executable_path(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    { windows_process_image_path(pid) }
    #[cfg(target_os = "linux")]
    { fs::read_link(PathBuf::from("/proc").join(pid.to_string()).join("exe")).ok() }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    { let _ = pid; None }
}

/// Informa se um executável está dentro de uma das pastas de um port.
pub fn executable_matches_any_dir(executable: &Path, dirs: &[PathBuf]) -> bool {
    executable_is_in_game_dir(executable, dirs)
}

/// Revalida um PID armazenado antes de usá-lo: um PID reciclado não pode autorizar o STOP.
pub fn process_matches_any_dir(pid: u32, dirs: &[PathBuf]) -> bool {
    process_executable_path(pid)
        .as_deref()
        .map(|image| executable_is_in_game_dir(image, dirs))
        .unwrap_or(false)
}

/// Localiza todos os processos pertencentes ao port ativo.
/// A identificação exige que o executável esteja dentro de uma das pastas autorizadas
/// ou que o PID seja um launcher criado diretamente pelo RunnerAuto. Descendentes desses
/// PIDs também pertencem à sessão, mesmo quando o launcher os inicia fora da pasta do port.
pub fn find_game_processes(game_dirs: &[PathBuf], known_roots: &[u32]) -> Vec<u32> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use std::mem::{size_of, zeroed};
        use std::os::raw::c_int;
        type Handle = *mut c_void;
        #[repr(C)]
        struct ProcessEntry32W {
            dw_size: u32,
            cnt_usage: u32,
            th32_process_id: u32,
            th32_default_heap_id: usize,
            th32_module_id: u32,
            cnt_threads: u32,
            th32_parent_process_id: u32,
            pc_pri_class_base: i32,
            dw_flags: u32,
            sz_exe_file: [u16; 260],
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
            fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry32W) -> c_int;
            fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry32W) -> c_int;
            fn CloseHandle(handle: Handle) -> c_int;
        }
        const TH32CS_SNAPPROCESS: u32 = 0x00000002;
        const INVALID_HANDLE_VALUE: isize = -1;
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot as isize == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return known_roots.iter().copied()
                .filter(|pid| process_is_alive(*pid) != Some(false))
                .collect();
        }

        let mut parents: Vec<(u32, u32)> = Vec::new();
        let mut targets: HashSet<u32> = known_roots.iter().copied()
            .filter(|pid| *pid != 0 && *pid != std::process::id())
            .collect();
        let mut entry: ProcessEntry32W = unsafe { zeroed() };
        entry.dw_size = size_of::<ProcessEntry32W>() as u32;
        let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while ok {
            let pid = entry.th32_process_id;
            let parent = entry.th32_parent_process_id;
            if pid != 0 && pid != 4 && pid != std::process::id() {
                parents.push((pid, parent));
                // Só o caminho completo autoriza associar um processo preexistente a um port.
                // Não encerre processos apenas porque compartilham nomes genéricos como larp.exe.
                if !game_dirs.is_empty() {
                    if let Some(image) = windows_process_image_path(pid) {
                        if executable_is_in_game_dir(&image, game_dirs) {
                            targets.insert(pid);
                        }
                    }
                }
            }
            ok = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }
        unsafe { CloseHandle(snapshot); }

        // Inclui a árvore de cada launcher conhecido e de cada executável identificado pelo caminho.
        // A repetição cobre níveis de descendência arbitrários (CLI -> wrapper -> jogo -> auxiliares).
        loop {
            let before = targets.len();
            for (pid, parent) in &parents {
                if targets.contains(parent) { targets.insert(*pid); }
            }
            if targets.len() == before { break; }
        }
        let alive: HashSet<u32> = targets.into_iter()
            .filter(|pid| process_is_alive(*pid) != Some(false))
            .collect();
        // Entrega primeiro os processos-raiz; PARAR tenta fechar a árvore a partir deles.
        let mut roots: Vec<u32> = alive.iter().copied()
            .filter(|pid| parents.iter().find(|(child, _)| child == pid)
                .map(|(_, parent)| !alive.contains(parent)).unwrap_or(true))
            .collect();
        let root_set: HashSet<u32> = roots.iter().copied().collect();
        let mut descendants: Vec<u32> = alive.difference(&root_set).copied().collect();
        roots.sort_unstable();
        descendants.sort_unstable();
        roots.extend(descendants);
        roots
    }
    #[cfg(target_os = "linux")]
    {
        let mut parents: Vec<(u32, u32)> = Vec::new();
        let mut targets: HashSet<u32> = known_roots.iter().copied()
            .filter(|pid| *pid != 0 && *pid != std::process::id())
            .collect();
        for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Ok(pid) = name.to_string_lossy().parse::<u32>() else { continue; };
            if pid == 0 || pid == std::process::id() { continue; }
            let stat = fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            if let Some(after_name) = stat.rsplit_once(')').map(|(_, tail)| tail.trim()) {
                if let Some(parent) = after_name.split_whitespace().nth(1).and_then(|v| v.parse::<u32>().ok()) {
                    parents.push((pid, parent));
                }
            }
            if !game_dirs.is_empty() {
                if let Ok(image) = fs::read_link(entry.path().join("exe")) {
                    if executable_is_in_game_dir(&image, game_dirs) { targets.insert(pid); }
                }
            }
        }
        loop {
            let before = targets.len();
            for (pid, parent) in &parents {
                if targets.contains(parent) { targets.insert(*pid); }
            }
            if targets.len() == before { break; }
        }
        let alive: HashSet<u32> = targets.into_iter()
            .filter(|pid| process_is_alive(*pid) != Some(false))
            .collect();
        // Entrega primeiro os processos-raiz; PARAR tenta fechar a árvore a partir deles.
        let mut roots: Vec<u32> = alive.iter().copied()
            .filter(|pid| parents.iter().find(|(child, _)| child == pid)
                .map(|(_, parent)| !alive.contains(parent)).unwrap_or(true))
            .collect();
        let root_set: HashSet<u32> = roots.iter().copied().collect();
        let mut descendants: Vec<u32> = alive.difference(&root_set).copied().collect();
        roots.sort_unstable();
        descendants.sort_unstable();
        roots.extend(descendants);
        roots
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = game_dirs;
        known_roots.iter().copied().collect()
    }
}

/// Atalho para os pontos que precisam apenas de um PID representativo da sessão.
pub fn find_game_process(game_dirs: &[PathBuf]) -> Option<u32> {
    find_game_processes(game_dirs, &[]).into_iter().next()
}

/// Verifica rapidamente se um PID conhecido continua vivo, sem enumerar todos os processos.
/// `None` significa que o sistema não permitiu confirmar e o chamador pode fazer uma varredura completa.
pub fn process_is_alive(pid: u32) -> Option<bool> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        type Handle = *mut c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
            fn GetExitCodeProcess(process: Handle, exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: Handle) -> i32;
            fn GetLastError() -> u32;
        }
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const ERROR_INVALID_PARAMETER: u32 = 87;
        const ERROR_ACCESS_DENIED: u32 = 5;
        const STILL_ACTIVE: u32 = 259;
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return match unsafe { GetLastError() } {
                ERROR_INVALID_PARAMETER => Some(false),
                // Um PID protegido/inacessível ainda deve ser tratado como ativo; não o marque
                // como encerrado só porque o RunnerAuto não recebeu permissão de consulta.
                ERROR_ACCESS_DENIED => Some(true),
                _ => None,
            };
        }
        let mut exit_code = 0u32;
        let ok = unsafe { GetExitCodeProcess(process, &mut exit_code) } != 0;
        unsafe { CloseHandle(process); }
        if ok { Some(exit_code == STILL_ACTIVE) } else { None }
    }
    #[cfg(target_os = "linux")]
    {
        let result = unsafe { libc::kill(pid as i32, 0) };
        if result == 0 { return Some(true); }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => Some(false),
            Some(libc::EPERM) => Some(true),
            _ => None,
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    { let _ = pid; None }
}

/// Aguarda o término de um PID e, no Windows, captura o código de saída antes de fechar o handle.
/// `None` significa que o SO confirmou o término, mas não permitiu recuperar o código.
pub fn wait_for_process_exit_code(pid: u32) -> std::result::Result<Option<i32>, ()> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        type Handle = *mut c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
            fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
            fn GetExitCodeProcess(process: Handle, exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: Handle) -> i32;
        }
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const INFINITE: u32 = 0xFFFF_FFFF;
        const WAIT_OBJECT_0: u32 = 0;
        let mut process = unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        // Alguns jogos restringem a consulta de informações, mas ainda permitem aguardar
        // a saída. Nesse caso, o watcher continua funcionando e o código fica como desconhecido.
        if process.is_null() {
            process = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        }
        if !process.is_null() {
            let waited = unsafe { WaitForSingleObject(process, INFINITE) };
            let mut exit_code = 0u32;
            let code_available = waited == WAIT_OBJECT_0
                && unsafe { GetExitCodeProcess(process, &mut exit_code) } != 0;
            unsafe { CloseHandle(process); }
            return if waited == WAIT_OBJECT_0 { Ok(if code_available { Some(exit_code as i32) } else { None }) } else { Err(()) };
        }
        // OpenProcess pode falhar por permissão ou corrida com o encerramento. Não deixa
        // thread eterna: confirma o término por sondagem, sem inventar um código de saída.
        for _ in 0..120 {
            match process_is_alive(pid) {
                Some(false) => return Ok(None),
                Some(true) => std::thread::sleep(std::time::Duration::from_millis(500)),
                None => return Err(()),
            }
        }
        Err(())
    }

    #[cfg(not(target_os = "windows"))]
    loop {
        match process_is_alive(pid) {
            Some(false) => return Ok(None),
            Some(true) => std::thread::sleep(std::time::Duration::from_secs(1)),
            None => return Err(()),
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn windows_system_dir() -> Result<PathBuf> {
    // Não depende do PATH herdado pelo RunnerAuto ou alterado por um launcher de jogo.
    // GetSystemDirectoryW também respeita o diretório de sistema da arquitetura do processo.
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    }

    let mut buffer = vec![0u16; 32_768];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if length == 0 || length as usize >= buffer.len() {
        anyhow::bail!("O Windows não informou um diretório System32 válido (GetSystemDirectoryW: {}).", length);
    }
    let directory = OsString::from_wide(&buffer[..length as usize]);
    Ok(PathBuf::from(directory))
}

#[cfg(windows)]
fn windows_taskkill_path() -> Result<PathBuf> {
    let executable = windows_system_dir()?.join("taskkill.exe");
    if !executable.is_file() {
        anyhow::bail!("O utilitário de encerramento do Windows não foi encontrado em {}.", executable.display());
    }
    Ok(executable)
}

#[cfg(target_os = "windows")]
fn windows_force_terminate(pid: u32) -> Result<()> {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
        fn TerminateProcess(process: Handle, exit_code: u32) -> i32;
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
    }
    const PROCESS_TERMINATE: u32 = 0x0001;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const ERROR_INVALID_PARAMETER: u32 = 87;
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;

    let process = unsafe { OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, 0, pid) };
    if process.is_null() {
        let code = unsafe { GetLastError() };
        if code == ERROR_INVALID_PARAMETER { return Ok(()); }
        anyhow::bail!("OpenProcess não conseguiu acessar o PID {} (erro Win32 {}). Execute o RunnerAuto com permissões iguais ou superiores às do jogo.", pid, code);
    }
    let terminated = unsafe { TerminateProcess(process, 1) } != 0;
    if !terminated {
        // Se o processo já terminou entre a enumeração e a chamada, a falha não é erro.
        let code = unsafe { GetLastError() };
        unsafe { CloseHandle(process); }
        if process_is_alive(pid) == Some(false) { return Ok(()); }
        anyhow::bail!("TerminateProcess falhou para o PID {} (erro Win32 {}).", pid, code);
    }
    let waited = unsafe { WaitForSingleObject(process, 5_000) };
    unsafe { CloseHandle(process); }
    if waited == WAIT_OBJECT_0 { return Ok(()); }
    if waited == WAIT_TIMEOUT {
        anyhow::bail!("O Windows aceitou encerrar o PID {}, mas ele não confirmou a saída em 5 segundos.", pid);
    }
    anyhow::bail!("Não foi possível confirmar a saída do PID {} após TerminateProcess (resultado {}).", pid, waited);
}

/// Encerra o processo encontrado externamente (e sua árvore no Windows).
pub fn stop_external_game(pid: u32) -> Result<()> {
    if process_is_alive(pid) == Some(false) { return Ok(()); }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let taskkill = match windows_taskkill_path() {
            Ok(path) => path,
            Err(error) => {
                windows_force_terminate(pid).with_context(|| format!(
                    "Não foi possível localizar taskkill.exe ({}); o encerramento nativo do PID também falhou.", error
                ))?;
                return Ok(());
            }
        };
        let pid_arg = pid.to_string();
        let output = match std::process::Command::new(&taskkill)
            .args(["/PID", pid_arg.as_str(), "/T", "/F"])
            .creation_flags(0x08000000)
            .output() {
            Ok(output) => output,
            Err(error) => {
                // Mesmo se taskkill.exe não puder ser iniciado, ainda tentamos encerrar o PID
                // identificado pelo escopo do port através da API nativa do Windows.
                windows_force_terminate(pid).with_context(|| format!(
                    "Não foi possível iniciar {} ({}) e o fallback nativo também falhou.",
                    taskkill.display(), error
                ))?;
                return Ok(());
            }
        };
        let mut taskkill_details = String::new();
        if !output.status.success() && process_is_alive(pid) != Some(false) {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            taskkill_details = [stdout, stderr].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" | ");
            // Fallback nativo: não depende do utilitário taskkill nem do PATH do launcher.
            if let Err(fallback) = windows_force_terminate(pid) {
                anyhow::bail!(
                    "O Windows não conseguiu encerrar o PID {}. taskkill ({}): {}. Fallback Win32: {:#}",
                    pid, output.status,
                    if taskkill_details.is_empty() { "sem detalhes do Windows" } else { &taskkill_details },
                    fallback
                );
            }
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while process_is_alive(pid) == Some(true) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if process_is_alive(pid) != Some(false) {
            windows_force_terminate(pid).with_context(|| format!(
                "O PID {} continuou ativo após {} /PID {} /T /F{}.",
                pid, taskkill.display(), pid,
                if taskkill_details.is_empty() { String::new() } else { format!(". Resposta do taskkill: {}", taskkill_details) }
            ))?;
        }
        if process_is_alive(pid) != Some(false) {
            anyhow::bail!("O encerramento do PID {} foi solicitado, mas o Windows ainda não confirmou sua saída.", pid);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if unsafe { libc::kill(pid as i32, libc::SIGTERM) } != 0 {
            let error = std::io::Error::last_os_error();
            if process_is_alive(pid) != Some(false) { return Err(error.into()); }
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while process_is_alive(pid) == Some(true) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if process_is_alive(pid) == Some(true) {
            unsafe { libc::kill(pid as i32, libc::SIGKILL); }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reported_launcher_exit_code_reads_explicit_signed_hresult() {
        let path = std::env::temp_dir().join(format!("runnerauto-exit-code-{}.log", std::process::id()));
        fs::write(&path, "Launching game...\nPressione qualquer tecla para continuar...\nexit -2005270523\n").unwrap();
        assert_eq!(reported_launcher_exit_code(&path), Some(-2005270523));
        let _ = fs::remove_file(path);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("runnerauto-test-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // Linux can transiently reject exec of a newly copied binary if a parallel
    // fork inherited its writable descriptor (rust-lang/rust#114554).
    // Retry only ETXTBSY, with a finite budget; all other errors remain fatal.
    #[cfg(target_os = "linux")]
    fn spawn_test_executable(path: &Path) -> std::io::Result<std::process::Child> {
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match Command::new(path).arg("30").stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                Err(error) if error.raw_os_error() == Some(libc::ETXTBSY) && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn find_game_process_does_not_match_same_name_outside_active_port_scope() {
        let root = temp_dir("larp-name-outside-scope");
        let fake = root.join("larp.exe");
        fs::copy("/bin/sleep", &fake).unwrap();
        let mut child = spawn_test_executable(&fake).expect("could not start temporary test executable");
        std::thread::sleep(std::time::Duration::from_millis(200));
        // Um nome genérico fora das pastas do port não autoriza associar nem encerrar o processo.
        let found = find_game_process(&[]);
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(root);
        assert_eq!(found, None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn find_game_process_matches_executable_inside_active_port_scope() {
        let root = temp_dir("game-process-in-scope");
        let game_dir = root.join("game");
        fs::create_dir_all(&game_dir).unwrap();
        let fake = game_dir.join("game_scarlett_master.exe");
        fs::copy("/bin/sleep", &fake).unwrap();
        let mut child = spawn_test_executable(&fake).expect("could not start temporary test executable");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let found = find_game_process(&[game_dir]);
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(root);
        assert_eq!(found, Some(child.id()));
    }

    #[test]
    fn executable_directory_match_requires_a_child_path() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("Grand Theft Auto VI");
        let game_dir = parent.join("game");
        let backup_dir = parent.join("game-backup");
        let nested_dir = game_dir.join("bin");
        fs::create_dir_all(&nested_dir).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();
        let exe = game_dir.join("game_scarlett_master.exe");
        let nested_exe = nested_dir.join("game_scarlett_master.exe");
        let outside_exe = backup_dir.join("game_scarlett_master.exe");
        // Real files are required: Windows canonicalize() can otherwise
        // resolve the directory but not the executable (e.g. a short TEMP path).
        for path in [&exe, &nested_exe, &outside_exe] {
            fs::write(path, b"test fixture; not executed").unwrap();
        }
        let dirs = [game_dir.clone()];
        assert!(executable_is_in_game_dir(&exe, &dirs));
        assert!(executable_is_in_game_dir(&nested_exe, &dirs));
        assert!(!executable_is_in_game_dir(&outside_exe, &dirs));
        assert!(!executable_is_in_game_dir(&game_dir, &dirs));
        assert!(!executable_is_in_game_dir(&exe, &[]));
    }

    #[test]
    fn executable_directory_match_rejects_unresolved_paths() {
        let root = tempfile::tempdir().unwrap();
        let game_dir = root.path().join("game");
        fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("game_scarlett_master.exe");
        assert!(!executable_is_in_game_dir(&exe, &[game_dir.clone()]));
        fs::write(&exe, b"test fixture; not executed").unwrap();
        assert!(!executable_is_in_game_dir(&exe, &[game_dir.join("missing")]));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn executable_directory_match_rejects_symlink_to_outside() {
        let root = tempfile::tempdir().unwrap();
        let game_dir = root.path().join("game");
        fs::create_dir_all(&game_dir).unwrap();
        let outside = root.path().join("outside.exe");
        fs::write(&outside, b"test fixture; not executed").unwrap();
        let linked = game_dir.join("game_scarlett_master.exe");
        std::os::unix::fs::symlink(&outside, &linked).unwrap();
        assert!(!executable_is_in_game_dir(&linked, &[game_dir]));
    }

    fn record(root: &Path) -> Installation {
        let path = root.join("LarpAMD-Windows-AMD");
        fs::create_dir_all(&path).unwrap();
        Installation {
            id: make_installation_id(ProjectKind::LarpAmd, &path),
            project: ProjectKind::LarpAmd,
            version: "amd-4.6.1".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            path,
            install_root: root.to_path_buf(),
            installed_at: "2026-12-08 13:00:00".into(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        }
    }

    #[test]
    fn shader_completion_is_detected_from_bin_logs_after_session_offset() {
        let root = temp_dir("pipeline-log");
        let rec = record(&root);
        let bin_logs = rec.path.join("bin").join("logs");
        fs::create_dir_all(&bin_logs).unwrap();
        let log = bin_logs.join("play.log");
        fs::write(&log, "previous session\n").unwrap();
        let mut offsets = play_log_offsets(&rec);
        assert!(!shader_pipelines_ready_after(&rec, &mut offsets));
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(file, "pipelines: every queued one is made, the title gets its input").unwrap();
        assert!(shader_pipelines_ready_after(&rec, &mut offsets));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn old_pipeline_marker_does_not_trigger_after_start_offset() {
        let root = temp_dir("pipeline-old-marker");
        let rec = record(&root);
        let logs = rec.path.join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("play.log"), "pipelines: every queued one is made").unwrap();
        let mut offsets = play_log_offsets(&rec);
        assert!(!shader_pipelines_ready_after(&rec, &mut offsets));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn pipeline_scanner_advances_cursor_and_ignores_old_log_content() {
        let root = temp_dir("pipeline-incremental");
        let rec = record(&root);
        let logs = rec.path.join("logs");
        fs::create_dir_all(&logs).unwrap();
        let log = logs.join("play.log");
        fs::write(&log, "old data without completion
").unwrap();
        let mut offsets = play_log_offsets(&rec);
        assert!(!shader_pipelines_ready_after(&rec, &mut offsets));
        let saved = offsets.iter().find(|(path, _)| path == &log).unwrap().1;
        assert_eq!(saved, fs::metadata(&log).unwrap().len());
        assert!(!shader_pipelines_ready_after(&rec, &mut offsets));
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(file, "pipeline compilation complete").unwrap();
        assert!(shader_pipelines_ready_after(&rec, &mut offsets));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn process_liveness_detects_current_process() {
        assert_eq!(process_is_alive(std::process::id()), Some(true));
    }

    #[test]
    fn usage_counts_registered_projects_and_shared_cache_only() {
        let root = temp_dir("usage");
        let rec = record(&root);
        fs::write(rec.path.join("game.bin"), vec![0u8; 10]).unwrap();
        fs::create_dir_all(rec.path.join("cache")).unwrap();
        fs::write(rec.path.join("cache").join("pipelines.bin"), vec![0u8; 3]).unwrap();
        fs::create_dir_all(rec.path.join("shader_cache")).unwrap();
        fs::write(rec.path.join("shader_cache").join("cache.bin"), vec![0u8; 2]).unwrap();
        fs::create_dir_all(root.join("Cache")).unwrap();
        fs::write(root.join("Cache").join("shared.bin"), vec![0u8; 5]).unwrap();
        fs::create_dir_all(root.join("Logs")).unwrap();
        fs::write(root.join("Logs").join("runnerauto.log"), vec![0u8; 100]).unwrap();
        fs::create_dir_all(root.join(".downloads")).unwrap();
        fs::write(root.join(".downloads").join("temporary.zip"), vec![0u8; 200]).unwrap();
        let breakdown = runnerauto_usage_breakdown(&root, &[rec.clone()]);
        assert_eq!(breakdown, (20, 10));
        assert_eq!(runnerauto_usage(&root, &[rec]), 20);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn usage_counts_cli_engine_ports_in_both_vodka_gpu_groups() {
        let root = temp_dir("usage-cli-ports");
        for (gpu, version, size) in [("NVIDIA", "v0.6.3", 37usize), ("AMD", "v0.7.0", 29usize)] {
            let engine = root.join("Ports").join(gpu).join("VODKA").join(version);
            fs::create_dir_all(&engine).unwrap();
            fs::write(engine.join("runnerauto-engine.json"), b"{} ").unwrap();
            fs::write(engine.join("vodka.exe"), vec![0u8; size]).unwrap();
        }
        // Inclui os dois manifestos de 3 bytes, pois são arquivos reais da instalação.
        assert_eq!(runnerauto_usage_breakdown(&root, &[]), (72, 0));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn discovers_supported_external_ports_in_their_gpu_groups() {
        let root = temp_dir("discover-cli-ports");
        for integration in crate::project_registry::EXTERNAL_PROJECTS {
            for gpu in integration.supported_gpus {
                let group = crate::project_registry::gpu_group(*gpu).unwrap();
                let project = integration.project;
                let exe = integration.executable;
                let path = root.join("Ports").join(group).join(integration.install_folder).join("installed");
            fs::create_dir_all(&path).unwrap();
            let record = ExternalEngineInstallation {
                project,
                gpu: Some(*gpu),
                version: "test-release".to_string(),
                path: path.clone(),
                executable: path.join(exe),
                installed_at: "test".to_string(),
                game_dir: None,
                game_executable: None,
                linked: false,
            };
                fs::write(&record.executable, b"test").unwrap();
                fs::write(path.join("runnerauto-engine.json"), serde_json::to_vec_pretty(&record).unwrap()).unwrap();
            }
        }
        let found = discover_external_engine_installations(&root);
        let expected = crate::project_registry::EXTERNAL_PROJECTS.iter().map(|entry| entry.supported_gpus.len()).sum::<usize>();
        assert_eq!(found.len(), expected);
        for integration in crate::project_registry::EXTERNAL_PROJECTS {
            assert!(found.iter().any(|item| item.project == integration.project), "{} was not rediscovered", integration.id);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn id_is_stable_and_unique_per_path() {
        let a = make_installation_id(ProjectKind::LarpAmd, Path::new("C:/Games/RunnerAuto/LarpAMD-Windows-AMD"));
        let b = make_installation_id(ProjectKind::LarpAmd, Path::new("c:/games/runnerauto/larpamd-windows-amd"));
        let c = make_installation_id(ProjectKind::LarpAmd, Path::new("D:/Other/LarpAMD-Windows-AMD"));
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with("larpamd-"));
    }

    fn sample_slot(src:&Path)->&'static str {
        let slot = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a/SARC0004~f3a9b8e1a0577362/v40";
        let path=src.join(slot);
        fs::create_dir_all(&path).unwrap();
        let mut bytes=vec![0u8;512];
        bytes[..4].copy_from_slice(b"ASAV");
        bytes[0x128..0x130].copy_from_slice(b"SARC0004");
        bytes[0x15c]=4;
        bytes[0x169]=2;
        let mut header=[0u8;296];
        header[8..16].copy_from_slice(&[72, 149, 236, 83, 4, 64, 249, 199]);
        header[0]=6;
        header[4..8].copy_from_slice(&512u32.to_le_bytes());
        let mut manifest=Vec::new();
        for word in ["SARC0004","SARC0004","Save Game Data","Save Game Header"] {
            manifest.extend_from_slice(&(word.len() as u32).to_le_bytes());
            manifest.extend_from_slice(word.as_bytes());
        }
        fs::write(path.join("manifest"),manifest).unwrap();
        fs::write(path.join("1"),header).unwrap();
        fs::write(path.join("0"),&bytes).unwrap();
        slot
    }
    #[test]
    #[cfg(target_os="linux")]
    fn audit_all_installations()->Result<()>{
        // Sherex resolves XDG_DATA_HOME and KOVAK reads process-wide variables.
        // Spawn a separate test process instead of mutating the parent environment.
        if std::env::var_os("RUNNERAUTO_ISOLATED_AUDIT").is_none(){
            let temp=tempfile::tempdir()?;
            let output=std::process::Command::new(std::env::current_exe()?)
                .args(["--exact","ops::tests::audit_all_installations","--nocapture"])
                .env("RUNNERAUTO_ISOLATED_AUDIT","1").env("XDG_DATA_HOME",temp.path()).env("XDG_CONFIG_HOME",temp.path())
                .env("KOVAK_DATA_DIR",temp.path().join("kovak")).output()?;
            println!("{}",String::from_utf8_lossy(&output.stdout));
            assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
            return Ok(());
        }
        let tmp=tempfile::tempdir()?;
        let root=tmp.path();
        let ctx=egui::Context::default();
        let mut config=UserConfig::default();
        config.install_root=root.to_owned();
        let mut app=RunnerAutoApp::new_with_config(&ctx,config,false);
        app.gpu.vendor=GpuVendor::Amd;
        let source=root.join("sample").join(SAVE_PROFILE);
        let slot=sample_slot(&source);
        let out=root.join("exports");
        fs::create_dir_all(&out)?;
        let mut previous:Option<(PresetDocument,String)>=None;
        let mut seen=std::collections::HashSet::new();
        for card in HomeProjectCard::ALL {
            let dir=root.join(card.memory_filter_id());
            fs::create_dir_all(&dir)?;
            let (install,target)=match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(project)=>{
                    let mut r=record(&dir);
                    r.project=project;
                    r.id=make_installation_id(project,&r.path);
                    app.config.installations.push(r.clone());
                    app.open_game_settings(&r.id);
                    (r.clone(),LibraryTarget::LarpInstallation(r.id))
                }
                port_manager::Adapter::External(port)=>{
                    let executable=dir.join(port.executable);
                    fs::write(&executable,[])?;
                    let r=ExternalEngineInstallation{project:card,gpu:Some(GpuVendor::Amd),version:"audit".into(),path:dir.clone(),executable,installed_at:String::new(),game_dir:None,game_executable:None,linked:false};
                    app.config.external_engine_installations.push(r.clone());
                    app.open_external_game_settings(&r,Screen::Installed);
                    (external_engine_as_installation(&r,root),LibraryTarget::ExternalEngine(r.path))
                }
            };
            let profile=profile_dir_readonly(&install);
            assert!(seen.insert(profile.clone()),"{card:?}");
            assert!(app.save_record(&install.id).is_some());
            assert!(validate_save_import(&install,&out).is_err());
            import_save(&install,&source)?;
            assert_eq!(session_backup::inventory(&profile)?,session_backup::inventory(&source)?,"first import {card:?}");
            let saved=export_save(&install,&out)?;
            fs::remove_file(profile.join(slot).join("0"))?;
            import_save(&install,Path::new(&saved))?;
            assert_eq!(fs::read(profile.join(slot).join("0"))?,fs::read(source.join(slot).join("0"))?);
            let advanced=matches!(card,HomeProjectCard::MiniXs|HomeProjectCard::Vodka|HomeProjectCard::Jaxe|HomeProjectCard::SherexAmd);
            if advanced{
                fs::write(profile.join("settings.ini"),"[picture]\nupscaler = fsr\ntexture_detail = full\n")?;
            }
            let doc=app.build_preset_document(&target)?;
            if advanced{
                assert_eq!(doc.payload["advanced"]["settings"]["upscaler"],"fsr");
                let mut legacy=doc.clone();
                legacy.payload.as_object_mut().unwrap().remove("advanced");
                app.validate_preset_payload(&target,&legacy)?;
                fs::write(profile.join("settings.ini"),"[picture]\nupscaler = off\n")?;
            }
            let doc=PresetDocument::decode(&doc.encode()?)?;
            app.validate_preset_payload(&target,&doc)?;
            if let Some((ref prev,ref old))=previous{
                assert!(app.validate_preset_payload(&target,prev).is_err());
                assert!(validate_save_import(&install,Path::new(old)).is_err());
            }
            let mut bad=doc.clone();
            bad.payload["unknown_field"]=serde_json::json!(true);
            assert!(app.validate_preset_payload(&target,&bad).is_err(),"{card:?}");
            app.apply_preset_document_with_persistence(&target,&doc,false)?;
            if advanced{assert_eq!(external_quick::read(&profile.join("settings.ini"))?.get("upscaler").as_deref(),Some("fsr"));}
            previous=Some((doc,saved));
            if let LibraryTarget::LarpInstallation(id) = &target { app.open_game_settings(id); }
            let original_locale=app.locale;
            for lang in [UiLocale::PtBr,UiLocale::En,UiLocale::Es] {
            app.locale=lang;
            for width in [1920.,1440.,1280.,1152.,1024.,820.,720.,600.,480.,390.,320.]{
                let mut used=0.;
                let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(width,860.))),..Default::default()};
                let _=ctx.run(input,|ctx|{egui::CentralPanel::default().show(ctx,|ui|{
                    egui::ScrollArea::vertical().show(ui,|ui|{app.draw_game_settings(ui);used=ui.min_rect().width();});
                });});
                println!("{card:?} {width} {used}");
                assert!(used.is_finite()&&used<=width+2.,"{card:?}: {width} {used}");
            }
            }
            app.locale=original_locale;
            // Drive the real editor, including the filter and discrete value controls.
            let ctx = egui::Context::default();
            style::install_fonts(&ctx);
            let custom = i18n::ui_text(app.locale, "profile.custom");
            let save = app.tr("Salvar", "Save", "Guardar");
            let mut time = 0.0;
            let mut frame = |events| {
                time += 0.25;
                let input = egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 1100.))),
                    events, ..Default::default()
                };
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| app.draw_game_settings(ui));
                    });
                })
            };
            frame(vec![]);
            frame(vec![egui::Event::Key { key:egui::Key::F, physical_key:None, pressed:true,
                repeat:false, modifiers:egui::Modifiers::COMMAND }]);
            frame(vec![egui::Event::Text("upscaler".into())]);
            let out = frame(vec![]);
            let path = profile.join("settings.ini");
            let before = fs::read_to_string(&path).unwrap_or_default();
            let mut controls = Vec::new();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    let pos=t.pos+t.galley.size()*0.5;
                    if matches!(t.galley.text(), "‹" | "›") && pos.y > 185. && pos.y < 1050. && s.clip_rect.contains(pos) {
                        controls.push(pos);
                    }
                }
            }
            for pos in controls {
                for pressed in [true, false] {
                    frame(vec![egui::Event::PointerMoved(pos),egui::Event::PointerButton {
                        pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
                    }]);
                }
                if fs::read_to_string(&path).unwrap_or_default()!=before { break; }
            }
            frame(vec![]);
            let updated = frame(vec![]);
            let visible = |label: &str| updated.shapes.iter().any(|shape| match &shape.shape {
                egui::Shape::Text(t) => t.galley.text() == label && shape.clip_rect.contains(t.pos + t.galley.size()*0.5),
                _ => false,
            });
            assert!(app.error_dialog.is_none(),"{card:?}: {:?}",app.error_dialog);
            assert!(visible(&custom), "Custom preset not visible on {card:?}");
            assert!(!visible(save), "Unexpected save button on {card:?}");
            assert_ne!(fs::read_to_string(&path).unwrap_or_default(),before,"manual click {card:?}");
            let meta:serde_json::Value = serde_json::from_slice(&fs::read(profile.join("runnerauto-graphics-profile.json"))?)?;
            assert!(meta["active"].is_null() && meta["custom"].is_object(), "{card:?}");
        }
        assert_eq!(seen.len(),HomeProjectCard::ALL.len());
        Ok(())
    }
    #[cfg(target_os="linux")]
    #[test]
    fn windows_to_bazzite_merges_both_trees_on_first_import()->Result<()>{
        let tmp=tempfile::tempdir()?;
        let source=tmp.path().join("Windows Port/data/7952987A");
        let slot=sample_slot(&source);
        let uuid=source.join(slot).parent().unwrap().parent().unwrap().to_owned();
        let selected=uuid.with_file_name(uuid.file_name().unwrap().to_str().unwrap().to_uppercase());
        fs::rename(&uuid,&selected)?;
        let mut r=record(tmp.path());
        r.platform=TargetOs::Linux;
        r.project=ProjectKind::LarpCity;
        r.id="larp-linux".into();
        r.path=tmp.path().join("Ports/Linux/AMD/LarpCity");
        let live=profile_dir(&r);
        for dir in [&live,&source]{fs::create_dir_all(dir.join("storage/account"))?;}
        fs::write(source.join("storage/account/index"),"Windows")?;
        fs::write(source.join("settings.ini"),"ignore")?;
        fs::write(live.join("settings.ini"),"Linux")?;
        fs::write(live.join("storage/account/index"),"original")?;
        fs::write(live.join("storage/local"),"preserve")?;
        let other=live.join(slot).parent().unwrap().with_file_name("SARC0004");
        fs::create_dir_all(&other)?;
        fs::write(other.join("old"),"stale")?;
        let original=crate::session_backup::inventory(&live)?;
        let link=source.join("storage/link");
        std::os::unix::fs::symlink(tmp.path(),&link)?;
        assert!(import_save(&r,&selected).is_err());
        assert_eq!(crate::session_backup::inventory(&live)?,original);
        fs::remove_file(link)?;
        import_save(&r,&selected)?;
        assert_eq!(fs::read_to_string(live.join("storage/account/index"))?,"Windows");
        assert_eq!(fs::read_to_string(live.join("storage/local"))?,"preserve");
        assert_eq!(fs::read_to_string(live.join("settings.ini"))?,"Linux");
        assert!(!other.exists());
        assert!(live.join(slot).join("0").is_file());
        let backup=storage_layout::release_dir(&r.install_root,storage_layout::SAVE_BACKUPS,r.gpu,save_project(&r),&r.version);
        assert_eq!(crate::session_backup::inventory(&fs::read_dir(backup)?.next().unwrap()?.path().join(SAVE_PROFILE))?,original);
        fs::remove_dir_all(source.join("storage"))?;
        import_save(&r,&source)?;
        assert_eq!(fs::read_to_string(live.join("storage/account/index"))?,"Windows");
        Ok(())
    }
    #[cfg(target_os="linux")]
    #[test]
    fn linux_first_import_after_restart()->Result<()> {
        let tmp=tempfile::tempdir()?;
        let source=tmp.path().join("origem com espaço/7952987A");
        let slot=sample_slot(&source);
        let mut r=record(tmp.path());
        r.platform=TargetOs::Linux;
        r.project=ProjectKind::LarpCity;
        for (id,folder) in [("larp-linux","Ports/Linux/AMD/LarpCity"),("pengvin-test","user/PengVIn/saves")]{
            r.id=id.into();
            r.path=tmp.path().join(folder);
            if !id.starts_with("pengvin-"){fs::create_dir_all(&r.path)?;}
            let saved=serde_json::to_vec(&r)?;
            validate_save_import(&r,&source)?;
            import_save(&r,&source)?;
            let reopened:Installation=serde_json::from_slice(&saved)?;
            assert_eq!(fs::read(profile_dir(&reopened).join(slot).join("0"))?,fs::read(source.join(slot).join("0"))?);
            assert!(has_saves(&reopened));
            let ini=settings_ini_path(&reopened);
            for mode in ["off","fsr"]{
                integrations::atomic_write(&ini,format!("[picture]\nupscaler = {mode}\n").as_bytes())?;
                assert_eq!(external_quick::read(&ini)?.get("upscaler").as_deref(),Some(mode));
            }
        }
        Ok(())
    }
    #[test]
    fn import_puts_saves_under_profile_saves_and_export_roundtrips() {
        let root = temp_dir("import");
        let rec = record(&root);
        assert!(!has_saves(&rec));

        let src = root.join("old").join(SAVE_PROFILE);
        let slot=sample_slot(&src);
        let path=src.join(slot);
        let mut bytes=fs::read(path.join("0")).unwrap();
        let mut header=fs::read(path.join("1")).unwrap();
        fs::write(src.join("settings.ini"),"ignore").unwrap();
        for dir in src.join(slot).ancestors().skip(2).take(5) {
            validate_save_import(&rec,dir).unwrap();
        }
        #[cfg(unix)] {
            let link=src.join("saves/0009000000000002");
            std::os::unix::fs::symlink(src.join("saves/0009000000000001"),&link).unwrap();
            assert!(validate_save_import(&rec,&src).is_err());
            fs::remove_file(link).unwrap();
        }
        fs::write(path.join("unrelated.txt"),"x").unwrap();
        assert!(import_save(&rec,&src).is_err());
        assert!(!profile_dir_readonly(&rec).exists());
        fs::remove_file(path.join("unrelated.txt")).unwrap();
        fs::create_dir_all(src.join("storage")).unwrap();
        fs::write(src.join("storage/unrelated.txt"),"do not import").unwrap();
        import_save(&rec,&root.join("old")).unwrap();
        assert!(!profile_dir(&rec).join("storage/unrelated.txt").exists());
        let active=profile_dir(&rec);
        assert!(!active.join("settings.ini").exists());
        assert!(import_save(&rec,&active).is_err());
        let live=active.join(slot).join("0");
        validate_save_import(&rec,&src).unwrap();
        fs::write(path.join("0"),vec![0;512]).unwrap();
        assert!(import_save(&rec,&src).is_err());
        assert_eq!(fs::read(&live).unwrap(),bytes);
        let folder=storage_layout::release_dir(&rec.install_root,storage_layout::SAVE_BACKUPS,rec.gpu,rec.project.slug(),&rec.version);
        assert!(!folder.exists());
        fs::create_dir_all(active.join("storage")).unwrap();
        fs::write(active.join("storage/local.bin"),"original").unwrap();
        bytes[511]=1;
        fs::write(path.join("0"),&bytes).unwrap();
        assert!(validate_save_import(&rec,&src).is_err());
        header[8..16].copy_from_slice(&[58, 200, 101, 109, 61, 124, 57, 84]);
        fs::write(path.join("1"),header).unwrap();
        fs::write(path.join("0"),&bytes).unwrap();
        import_save(&rec,&src).unwrap();
        let exported=fs::read_dir(folder).unwrap().next().unwrap().unwrap().path();
        assert_eq!(fs::read(exported.join(SAVE_PROFILE).join(slot).join("0")).unwrap()[511],0);
        assert_eq!(fs::read(live).unwrap(),bytes);
        assert_eq!(fs::read_to_string(active.join("storage/local.bin")).unwrap(),"original");
        let mut other=record(&root.join("other"));
        import_save(&other,&exported).unwrap();
        other.project=ProjectKind::LarpNeo;
        assert!(validate_save_import(&other,&exported).is_err());
        let _ = fs::remove_dir_all(&root);
    }


    #[test]
    fn storage_only_profile_is_detected_as_having_exportable_saves() {
        let root = temp_dir("storage-only");
        let rec = record(&root);
        let storage = profile_dir(&rec).join("storage");
        fs::create_dir_all(&storage).unwrap();
        fs::write(storage.join("profile.bin"), b"save-data").unwrap();
        assert!(has_saves(&rec), "storage-only saves must enable Export save");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn jaxe_save_profile_uses_the_configured_jaxe_data_root_without_duplicate_data_segment() {
        let root = temp_dir("jaxe-profile");
        let mut rec = record(&root);
        rec.id = "cli-jaxe-test".to_string();
        let expected = storage_layout::release_dir(&root, "data", rec.gpu, "JAXE", &rec.version).join(SAVE_PROFILE);
        assert_eq!(profile_dir(&rec), expected);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_loose_files_empty_slots_and_unrelated_folders() {
        let root = temp_dir("loose");
        let rec = record(&root);
        let src = root.join("meu-save");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("PROFILE0.sav"), "x").unwrap();
        assert!(import_save(&rec,&src).is_err());
        let empty=src.join(SAVE_PROFILE).join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a");
        fs::create_dir_all(&empty).unwrap();
        assert!(import_save(&rec,&src).is_err());
        fs::write(empty.join("test.txt"),"x").unwrap();
        assert!(import_save(&rec,&src).is_err());
        assert!(!profile_dir_readonly(&rec).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clear_cache_empties_contents_but_keeps_folder() {
        let root = temp_dir("cache");
        let rec = record(&root);
        let cache = rec.path.join("cache");
        fs::create_dir_all(cache.join("pipelines")).unwrap();
        fs::write(cache.join("pipelines").join("a.bin"), vec![0u8; 1000]).unwrap();
        fs::write(cache.join("b.bin"), vec![0u8; 500]).unwrap();
        let scan = scan_cache(&rec);
        assert!(scan.iter().any(|s| s.path == cache && s.exists && s.bytes == 1500));
        assert!(!scan.iter().any(|s| s.path == rec.path.join("shader_cache")), "pastas opcionais inexistentes não devem aparecer no painel");
        let (freed, failed) = clear_cache(&[cache.clone()]);
        assert_eq!((freed, failed), (1500, 0));
        assert!(cache.is_dir());
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn launcher_is_found_as_bat_or_cmd() {
        let root = temp_dir("launcher");
        let rec = record(&root);
        if cfg!(target_os = "windows") {
            fs::write(rec.path.join("series-s.bat"), "@echo off").unwrap();
            fs::create_dir_all(rec.path.join("sub")).unwrap();
            fs::write(rec.path.join("sub").join("SERIES-X.CMD"), "@echo off").unwrap();
            assert!(find_launcher(&rec, XboxMode::SeriesS).unwrap().ends_with("series-s.bat"));
            assert!(find_launcher(&rec, XboxMode::SeriesX).is_some());
        } else {
            fs::write(rec.path.join("series-s.sh"), "").unwrap();
            assert!(find_launcher(&rec, XboxMode::SeriesS).unwrap().ends_with("series-s.sh"));
            assert!(find_launcher(&rec, XboxMode::SeriesX).is_none());
        }
        let _ = fs::remove_dir_all(&root);
    }
}
