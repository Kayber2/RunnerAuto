//! Registro declarativo dos projetos externos integrados ao RunnerAuto.
//!
//! Para incluir um novo projeto, adicione uma entrada em `EXTERNAL_PROJECTS` e implemente
//! somente o adaptador correspondente. A Biblioteca Local, a descoberta de instalações,
//! as ações disponíveis e a página de configurações consultam este registro.

use crate::{GpuVendor, HomeProjectCard};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePathMode {
    /// O projeto recebe a pasta que contém `game_scarlett_master.exe`.
    Directory,
    /// O projeto recebe o executável principal do jogo.
    Executable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAdapter {
    /// Opções de execução por CLI; controles avançados permanecem no próprio runtime/jogo.
    MiniXsCli,
    /// Configuração no `data/7952987A/settings.ini` do próprio VODKA.
    VodkaIni,
    /// Perfil gerenciado pelo adaptador Sherex.
    SherexProfile,
    /// Execução direta via jaxe.exe; apenas o perfil Series S/X é enviado pela CLI.
    JaxeCli,
    /// Execução direta via kovak.exe; sem controles não documentados.
    KovakCli,
    /// Execução direta via shadder-v10-engine.exe; os presets são ajustados no menu F10.
    ShadderRuntime,
    StivenIni,
    ClancyIni,
    RadeonCityIni,
    /// Perfil e editor nativos, com execução direta.
    DirectIni,
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectIntegration {
    /// ID interno estável usado pela Biblioteca Local e pela organização de presets.
    pub id: &'static str,
    /// Identidade upstream estável preservada nos arquivos JSON de preset/bundle.
    pub upstream_id: &'static str,
    pub project: HomeProjectCard,
    pub install_folder: &'static str,
    pub executable: &'static str,
    pub repository: &'static str,
    pub repository_url: &'static str,
    pub releases_url: &'static str,
    pub alternative_releases_url: Option<&'static str>,
    pub forgejo_sources: &'static [&'static str],
    pub supported_gpus: &'static [GpuVendor],
    pub game_path_mode: GamePathMode,
    pub settings_adapter: SettingsAdapter,
    pub supports_save_management: bool,
    pub supports_cache_management: bool,
    pub supports_preset_exchange: bool,
}

const AMD_NVIDIA: &[GpuVendor] = &[GpuVendor::Amd, GpuVendor::Nvidia];
const AMD_ONLY: &[GpuVendor] = &[GpuVendor::Amd];
const AMD_NVIDIA_INTEL: &[GpuVendor] = &[GpuVendor::Amd, GpuVendor::Nvidia, GpuVendor::Intel];

/// Registro central de integrações externas.
/// Intel Arc só deve ser incluída quando o projeto upstream confirmar suporte utilizável,
/// não apenas por possuir algum backend XeSS disponível.
pub const EXTERNAL_PROJECTS: &[ProjectIntegration] = &[
    ProjectIntegration {
        id:"stivenlvdk", upstream_id:"Stiven0101/StivenLVDK", project:HomeProjectCard::StivenLvdk,
        install_folder:"StivenLVDK", executable:"vodka.exe",
        repository:"Stiven0101/StivenLVDK", repository_url:"https://github.com/Stiven0101/StivenLVDK",
        releases_url:"https://github.com/Stiven0101/StivenLVDK/releases",
        alternative_releases_url:None, forgejo_sources:&[], supported_gpus:AMD_NVIDIA,
        game_path_mode:GamePathMode::Directory, settings_adapter:SettingsAdapter::StivenIni,
        supports_save_management:true, supports_cache_management:true, supports_preset_exchange:true,
    },
    ProjectIntegration {
        id: "clancy", upstream_id: "ka1qux/clancy-larp", project: HomeProjectCard::Clancy,
        install_folder: "Clancy", executable: "clancy.exe",
        repository: "ka1qux/clancy-larp", repository_url: "https://github.com/ka1qux/clancy-larp",
        releases_url: "https://github.com/ka1qux/clancy-larp/releases",
        alternative_releases_url: None, forgejo_sources: &[],
        supported_gpus: &[GpuVendor::Amd, GpuVendor::Nvidia, GpuVendor::Intel], game_path_mode: GamePathMode::Executable,
        settings_adapter: SettingsAdapter::ClancyIni,
        supports_save_management: true, supports_cache_management: true, supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "radeon-city", upstream_id: "motatech2009/radeoncity", project: HomeProjectCard::RadeonCity,
        install_folder: "RadeonCity", executable: "vodka-radeoncity-0.6.1.exe",
        repository: "Motatech2009/RadeonCity", repository_url: "https://github.com/Motatech2009/RadeonCity",
        releases_url: "https://github.com/Motatech2009/RadeonCity/releases",
        alternative_releases_url: None, forgejo_sources: &[],
        supported_gpus: AMD_ONLY, game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::RadeonCityIni,
        supports_save_management: true, supports_cache_management: true, supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "minixs",
        upstream_id: "androtim/minixs",
        project: HomeProjectCard::MiniXs,
        install_folder: "MiniXS",
        executable: "MiniXS.exe",
        repository: "Androtim/MiniXS",
        repository_url: "https://git.gtahub.st/github/Androtim--MiniVI",
        releases_url: "https://git.gtahub.st/github/Androtim--MiniVI/releases",
        alternative_releases_url: Some("https://github.com/Androtim/MiniXS/releases"),
        forgejo_sources: &["https://git.gtahub.st/api/v1/repos/github/Androtim--MiniVI/releases?limit=50"],
        supported_gpus: AMD_NVIDIA,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::MiniXsCli,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "vodka",
        upstream_id: "skuza-oss/vodka",
        project: HomeProjectCard::Vodka,
        install_folder: "VODKA",
        executable: "vodka.exe",
        repository: "skuza-oss/vodka",
        repository_url: "https://github.com/skuza-oss/vodka",
        releases_url: "https://github.com/skuza-oss/vodka/releases",
        alternative_releases_url: Some("https://git.gtahub.st/skuza/vodka/releases"),
        forgejo_sources: &["https://git.gtahub.st/api/v1/repos/skuza/vodka/releases?limit=50", "https://git.gtahub.st/api/v1/repos/github/skuza-oss--vodka/releases?limit=50"],
        supported_gpus: &[GpuVendor::Amd, GpuVendor::Nvidia, GpuVendor::Intel],
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::VodkaIni,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "vodka-rdna",
        upstream_id: "VGLALALA/vodka-rdna",
        project: HomeProjectCard::VodkaRdna,
        install_folder: "VODKA-RDNA",
        executable: "vodka.exe",
        repository: "VGLALALA/vodka-rdna",
        repository_url: "https://git.gtahub.st/github/VGLALALA--vodka-rdna",
        releases_url: "https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases",
        alternative_releases_url: None,
        forgejo_sources: &["https://git.gtahub.st/api/v1/repos/github/VGLALALA--vodka-rdna/releases?limit=50"],
        supported_gpus: AMD_ONLY,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::VodkaIni,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "sherex-amd",
        upstream_id: "lyrio4148-code/sherex-amd",
        project: HomeProjectCard::SherexAmd,
        install_folder: "Sherex-AMD",
        executable: "JOGAR-sem-launcher.cmd",
        repository: "lyrio4148-code/Sherex-AMD",
        repository_url: "https://github.com/lyrio4148-code/Sherex-AMD",
        releases_url: "https://github.com/lyrio4148-code/Sherex-AMD/releases",
        alternative_releases_url: None,
        forgejo_sources: &[],
        supported_gpus: AMD_ONLY,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::SherexProfile,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "jaxe",
        upstream_id: "mreikka/jaxe",
        project: HomeProjectCard::Jaxe,
        install_folder: "JAXE",
        executable: "jaxe.exe",
        repository: "MrEikka/jaxe",
        repository_url: "https://git.gtahub.st/MrEikka/jaxe",
        releases_url: "https://git.gtahub.st/MrEikka/jaxe/releases",
        alternative_releases_url: None,
        forgejo_sources: &["https://git.gtahub.st/api/v1/repos/MrEikka/jaxe/releases?limit=50"],
        supported_gpus: AMD_ONLY,
        game_path_mode: GamePathMode::Executable,
        settings_adapter: SettingsAdapter::JaxeCli,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "project-kovak",
        upstream_id: "wagnur/project-kovak",
        project: HomeProjectCard::ProjectKovak,
        install_folder: "Project-Kovak",
        executable: "kovak.exe",
        repository: "wagnur/Project-Kovak",
        repository_url: "https://git.gtahub.st/github/wagnur--Project-Kovak",
        releases_url: "https://git.gtahub.st/github/wagnur--Project-Kovak/releases",
        alternative_releases_url: Some("https://github.com/wagnur/Project-Kovak/releases"),
        forgejo_sources: &["https://git.gtahub.st/api/v1/repos/github/wagnur--Project-Kovak/releases?limit=50"],
        supported_gpus: AMD_NVIDIA,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::KovakCli,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "shadder",
        upstream_id: "shadder6/shadder",
        project: HomeProjectCard::Shadder,
        install_folder: "SHADDER",
        executable: "shadder-v11-engine.exe",
        repository: "shadder6/SHADDER",
        repository_url: "https://github.com/shadder6/SHADDER",
        releases_url: "https://github.com/shadder6/SHADDER/releases",
        alternative_releases_url: None,
        forgejo_sources: &[],
        supported_gpus: AMD_NVIDIA,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::ShadderRuntime,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "larp-more-better",
        upstream_id: "larp-more-better/larp-more-better",
        project: HomeProjectCard::LarpMoreBetter,
        install_folder: "LarpMoreBetter",
        executable: "larp.exe",
        repository: "larp-more-better/larp-more-better",
        repository_url: "https://github.com/larp-more-better/larp-more-better",
        releases_url: "https://github.com/larp-more-better/larp-more-better/releases",
        alternative_releases_url: None,
        forgejo_sources: &[],
        supported_gpus: AMD_NVIDIA_INTEL,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::DirectIni,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
    ProjectIntegration {
        id: "victory-bogdy",
        upstream_id: "rad:zAcnoYcDAjaT2pVwiEwrtdHZ2DRk",
        project: HomeProjectCard::VictoryBogdy,
        install_folder: "Victory-Bogdy",
        executable: "victory-amd.exe",
        repository: "victory-bogdy/victory-bogdy",
        repository_url: "https://radicle.network/nodes/oak.radicle.garden/rad%3AzAcnoYcDAjaT2pVwiEwrtdHZ2DRk",
        releases_url: "https://git.victorybogdy.com/victory-bogdy/victory-bogdy/releases",
        alternative_releases_url: None,
        forgejo_sources: &["https://git.victorybogdy.com/api/v1/repos/victory-bogdy/victory-bogdy/releases?limit=50"],
        supported_gpus: AMD_ONLY,
        game_path_mode: GamePathMode::Directory,
        settings_adapter: SettingsAdapter::DirectIni,
        supports_save_management: true,
        supports_cache_management: true,
        supports_preset_exchange: true,
    },
];

/// Official runtime package names. Do not confuse a GUI launcher or source archive with the runtime.
pub fn runtime_matches(project: HomeProjectCard, name: &str, expected: &str) -> bool {
    if project == HomeProjectCard::Shadder {
        return ["shadder-v10-engine.exe","shadder-v11-engine.exe"].iter().any(|v|name.eq_ignore_ascii_case(v));
    }
    name.eq_ignore_ascii_case(expected)
}

pub fn package_name_matches(project: HomeProjectCard, name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    match project {
        HomeProjectCard::RadeonCity => name == "radeoncity_0.6.0_rx7600.zip",
        HomeProjectCard::StivenLvdk => name.strip_prefix("stivenlvdk-v").and_then(|s|s.strip_suffix(".zip"))
            .is_some_and(|v| (2..=3).contains(&v.split('.').count()) && v.split('.').all(|n| !n.is_empty() && n.bytes().all(|b|b.is_ascii_digit()))),
        HomeProjectCard::Clancy => name.strip_prefix("clancy-").and_then(|s| s.strip_suffix(".zip")).is_some_and(|v| v.split('.').count()==3 && v.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))),
        HomeProjectCard::MiniXs => name == "minixs.exe",
        HomeProjectCard::VodkaRdna => name == "vodka-rdna-win64.zip",
        HomeProjectCard::Vodka => name == "vodka-win64.zip",
        HomeProjectCard::SherexAmd => name.starts_with("sherex-amd-") && name.ends_with("-win64.zip") && !name.contains("-nvidia"),
        HomeProjectCard::Jaxe => name.starts_with("jaxe-v") && name.ends_with(".zip") && !name.contains("source"),
        HomeProjectCard::ProjectKovak => name == "kovak-win64.zip",
        HomeProjectCard::Shadder => matches!(name.as_str(),"shadder-v10.0-windows.zip"|"shadder-v11.5-windows.zip"),
        HomeProjectCard::LarpMoreBetter => name == "larpmorebetter-0.8.1.zip",
        HomeProjectCard::VictoryBogdy => name == crate::direct_ports::VICTORY,
        _ => false,
    }
}

pub fn get(project: HomeProjectCard) -> Option<&'static ProjectIntegration> {
    EXTERNAL_PROJECTS.iter().find(|entry| entry.project == project)
}

#[cfg(test)]
pub fn by_id(id: &str) -> Option<&'static ProjectIntegration> {
    EXTERNAL_PROJECTS.iter().find(|entry| entry.id.eq_ignore_ascii_case(id))
}

#[cfg(test)]
pub fn by_upstream_id(id: &str) -> Option<&'static ProjectIntegration> {
    EXTERNAL_PROJECTS.iter().find(|entry| entry.upstream_id.eq_ignore_ascii_case(id))
}

pub fn supports_gpu(project: HomeProjectCard, gpu: GpuVendor) -> bool {
    get(project).is_some_and(|entry| entry.supported_gpus.contains(&gpu))
}

pub fn gpu_group(gpu: GpuVendor) -> Option<&'static str> {
    match gpu {
        GpuVendor::Amd => Some("AMD"),
        GpuVendor::Nvidia => Some("NVIDIA"),
        GpuVendor::Intel => Some("Intel"),
        GpuVendor::Unknown => None,
    }
}

#[derive(Debug, Clone)]
pub struct DiscoveryCandidate {
    pub project: HomeProjectCard,
    pub gpu: GpuVendor,
    pub version_folder: PathBuf,
    pub executable_name: &'static str,
}

/// Retorna somente pastas de versão imediatamente abaixo de `ports/<GPU>/<projeto>`.
/// A descoberta não varre diretórios arbitrários nem segue links simbólicos.
pub fn discovery_candidates(root: &Path) -> Vec<DiscoveryCandidate> {
    let mut candidates = Vec::new();
    for integration in EXTERNAL_PROJECTS {
        for gpu in integration.supported_gpus {
            let Some(group) = gpu_group(*gpu) else { continue; };
            for project_root in [root.join("Ports").join(group).join(integration.install_folder),root.join("Ports/Linux").join(group).join(integration.install_folder)] {
            if project_root.starts_with(root.join("Ports/Linux")) && (!cfg!(target_os="linux") || !crate::PROTON_PORTS.contains(&integration.project)){continue;}
            let Ok(entries) = std::fs::read_dir(&project_root) else { continue; };
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with(".runnerauto-") { continue; }
                let path = entry.path();
                let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue; };
                if metadata.is_dir() && !metadata.file_type().is_symlink() {
                    candidates.push(DiscoveryCandidate {
                        project: integration.project,
                        gpu: *gpu,
                        version_folder: path,
                        executable_name: integration.executable,
                    });
                }
            }
        }
    }}
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_external_projects_have_unique_stable_ids_and_executables() {
        let mut ids = std::collections::HashSet::new();
        for entry in EXTERNAL_PROJECTS {
            assert!(ids.insert(entry.id), "duplicate project id: {}", entry.id);
            assert!(!entry.upstream_id.is_empty());
            assert!(!entry.install_folder.is_empty());
            assert!(!entry.executable.is_empty());
            assert!(!entry.supported_gpus.is_empty());
        }
        let mut upstream_ids = std::collections::HashSet::new();
        for entry in EXTERNAL_PROJECTS {
            assert!(upstream_ids.insert(entry.upstream_id), "duplicate upstream id: {}", entry.upstream_id);
            assert_eq!(by_id(entry.id).map(|found| found.project), Some(entry.project));
            assert_eq!(by_upstream_id(entry.upstream_id).map(|found| found.project), Some(entry.project));
        }
        for project in [
            HomeProjectCard::MiniXs,
            HomeProjectCard::Vodka,
            HomeProjectCard::SherexAmd,
            HomeProjectCard::Jaxe,
            HomeProjectCard::ProjectKovak,
            HomeProjectCard::Shadder,
            HomeProjectCard::LarpMoreBetter,
            HomeProjectCard::VictoryBogdy,
        ] {
            assert!(get(project).is_some(), "missing registry entry for {project:?}");
        }
    }

    #[test]
    fn gpu_matrix_does_not_treat_xess_as_proof_of_intel_arc_support() {
        assert!(supports_gpu(HomeProjectCard::MiniXs, GpuVendor::Amd));
        assert!(supports_gpu(HomeProjectCard::MiniXs, GpuVendor::Nvidia));
        assert!(supports_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia));
        assert!(supports_gpu(HomeProjectCard::Vodka, GpuVendor::Amd));
        assert!(supports_gpu(HomeProjectCard::Jaxe, GpuVendor::Amd));
        assert!(!supports_gpu(HomeProjectCard::Jaxe, GpuVendor::Nvidia));
        assert!(supports_gpu(HomeProjectCard::Shadder, GpuVendor::Nvidia));
        assert!(!supports_gpu(HomeProjectCard::Shadder, GpuVendor::Intel));
        assert!(supports_gpu(HomeProjectCard::Vodka, GpuVendor::Intel));
        for project in [HomeProjectCard::MiniXs, HomeProjectCard::SherexAmd, HomeProjectCard::Jaxe, HomeProjectCard::ProjectKovak] {
            assert!(!supports_gpu(project, GpuVendor::Intel), "Intel Arc support must not be inferred for {project:?}");
        }
        assert_eq!(get(HomeProjectCard::SherexAmd).unwrap().executable, "JOGAR-sem-launcher.cmd");
    }

    #[test]
    fn kovak_and_shadder_are_registered_as_direct_runtime_projects() {
        let kovak = get(HomeProjectCard::ProjectKovak).expect("Kovak must be registered");
        assert_eq!(kovak.executable, "kovak.exe");
        assert_eq!(kovak.game_path_mode, GamePathMode::Directory);
        assert_eq!(kovak.settings_adapter, SettingsAdapter::KovakCli);
        let shadder = get(HomeProjectCard::Shadder).expect("SHADDER must be registered");
        assert_eq!(shadder.executable, "shadder-v11-engine.exe");
        assert!(runtime_matches(shadder.project,"SHADDER-v10-engine.exe",shadder.executable));
        assert!(!runtime_matches(shadder.project,"Shadder.exe",shadder.executable));
        assert!(package_name_matches(shadder.project,"SHADDER-v11.5-Windows.zip"));
        assert_eq!(shadder.game_path_mode, GamePathMode::Directory);
        assert_eq!(shadder.settings_adapter, SettingsAdapter::ShadderRuntime);
        assert!(kovak.supports_preset_exchange && shadder.supports_preset_exchange);

        let lmb = get(HomeProjectCard::LarpMoreBetter).expect("Larp More Better must be registered");
        assert_eq!(lmb.game_path_mode, GamePathMode::Directory);
        assert_eq!(lmb.settings_adapter, SettingsAdapter::DirectIni);
        assert!(lmb.supported_gpus.contains(&GpuVendor::Intel));
        assert!(package_name_matches(lmb.project, "LarpMoreBetter-0.8.1.zip"));

        let victory = get(HomeProjectCard::VictoryBogdy).expect("Victory Bogdy must be registered");
        assert_eq!(victory.game_path_mode, GamePathMode::Directory);
        assert_eq!(victory.settings_adapter, SettingsAdapter::DirectIni);
        assert_eq!(victory.supported_gpus, AMD_ONLY);
        assert!(!package_name_matches(victory.project, "VIctory-Bogdy-Launcher.exe"));
    }

    #[test]
    fn discovery_finds_every_project_manifest_folder() {
        let root = std::env::temp_dir().join(format!("runnerauto-registry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for entry in EXTERNAL_PROJECTS {
            for gpu in entry.supported_gpus {
                let group = gpu_group(*gpu).unwrap();
                std::fs::create_dir_all(root.join("Ports").join(group).join(entry.install_folder).join("v-test")).unwrap();
            }
        }
        let candidates = discovery_candidates(&root);
        assert_eq!(candidates.len(), EXTERNAL_PROJECTS.iter().map(|entry| entry.supported_gpus.len()).sum::<usize>());
        let found: std::collections::HashSet<_> = candidates.iter().map(|candidate| candidate.project).collect();
        assert_eq!(found.len(), EXTERNAL_PROJECTS.len());
        let _ = std::fs::remove_dir_all(root);
    }
}

pub(crate) fn author(project:HomeProjectCard)->&'static str{
 if project==HomeProjectCard::PengVIn{return "Equipe PengVIn";}
 crate::port_manager::port(project).and_then(|p|p.repository.split_once('/')).map(|p|p.0).unwrap_or("—")
}
