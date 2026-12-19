//! Regras e opções do filtro inteligente de projetos.
//!
//! A capacidade selecionada pelo usuário é comparada apenas com medições reportadas; ela não é
//! transformada em requisito mínimo. Ausência de dados mantém o projeto visível. Somente uma
//! incompatibilidade de GPU explicitamente publicada ou pressão potencial reportada pode ocultar
//! um item dos resultados principais.

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HardwarePreset {
    pub label: &'static str,
    pub vram_gb: u8,
    pub ram_gb: u8,
}

pub(crate) const HARDWARE_PRESETS: [HardwarePreset; 4] = [
    HardwarePreset { label: "Entrada", vram_gb: 4, ram_gb: 8 },
    HardwarePreset { label: "Intermediário", vram_gb: 8, ram_gb: 16 },
    HardwarePreset { label: "Avançado", vram_gb: 12, ram_gb: 32 },
    HardwarePreset { label: "Topo", vram_gb: 16, ram_gb: 32 },
];

pub(crate) const VRAM_OPTIONS_GB: [u8; 5] = [4, 6, 8, 12, 16];
pub(crate) const RAM_OPTIONS_GB: [u8; 3] = [8, 16, 32];

#[derive(Debug, Deserialize, Default)]
struct ProjectMemoryFilterData {
    #[serde(default)]
    projects: Vec<ProjectMemoryFilterEntry>,
}

#[derive(Debug, Deserialize, Default)]
struct ProjectMemoryFilterEntry {
    id: String,
    /// `unsupported` explícito é incompatibilidade; ausência de informação não é.
    #[serde(default)]
    gpu_compatibility: HashMap<String, String>,
    /// Perfis por capacidade publicados pelo upstream, não consumo medido.
    #[serde(default)]
    declared_vram_profiles_gb: Vec<f64>,
    #[serde(default)]
    declared_ram_profiles_gb: Vec<f64>,
    /// Medições reportadas, sem validação independente.
    #[serde(default)]
    vram_used_gb: Option<f64>,
    #[serde(default)]
    process_ram_gb: Option<f64>,
    #[serde(default)]
    evidence_status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectMemoryStatus {
    Unverified,
    ReportedUnverified,
    DocumentedProfile,
    PotentialPressure,
}

fn data() -> &'static ProjectMemoryFilterData {
    static DATA: std::sync::OnceLock<ProjectMemoryFilterData> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/gta6_pc_port_memory_filters.json"))
            .unwrap_or_default()
    })
}

fn entry(project_id: &str) -> Option<&'static ProjectMemoryFilterEntry> {
    data().projects.iter().find(|item| item.id == project_id)
}

pub(crate) fn gpu_matches(project_id: &str, filter: u8) -> bool {
    let vendor = match filter {
        1 => "amd",
        2 => "nvidia",
        _ => return true,
    };
    let Some(item) = entry(project_id) else {
        return true;
    };
    !matches!(
        item.gpu_compatibility
            .get(vendor)
            .map(|value| value.trim().to_ascii_lowercase())
            .as_deref(),
        Some("unsupported" | "not_supported" | "incompatible")
    )
}

pub(crate) fn has_documented_memory_profile(project_id: &str) -> bool {
    entry(project_id)
        .map(|item| {
            !item.declared_vram_profiles_gb.is_empty()
                || !item.declared_ram_profiles_gb.is_empty()
        })
        .unwrap_or(false)
}

pub(crate) fn memory_status(
    project_id: &str,
    ram_capacity: Option<u8>,
    vram_capacity: Option<u8>,
) -> ProjectMemoryStatus {
    let Some(item) = entry(project_id) else {
        return ProjectMemoryStatus::Unverified;
    };

    // Somente dados marcados como reportados podem gerar alerta de pressão potencial.
    let reported = item.evidence_status == "reported_unverified";
    if reported {
        let vram_over = vram_capacity
            .zip(item.vram_used_gb)
            .map(|(capacity, used)| used > capacity as f64)
            .unwrap_or(false);
        let ram_over = ram_capacity
            .zip(item.process_ram_gb)
            .map(|(capacity, used)| used > capacity as f64)
            .unwrap_or(false);
        if vram_over || ram_over {
            return ProjectMemoryStatus::PotentialPressure;
        }
    }

    let documented_vram = vram_capacity.is_some_and(|capacity| {
        item.declared_vram_profiles_gb
            .iter()
            .any(|profile| *profile <= capacity as f64)
    });
    let documented_ram = ram_capacity.is_some_and(|capacity| {
        item.declared_ram_profiles_gb
            .iter()
            .any(|profile| *profile <= capacity as f64)
    });
    if documented_vram || documented_ram {
        return ProjectMemoryStatus::DocumentedProfile;
    }

    let has_reported_measurements = item.vram_used_gb.is_some() || item.process_ram_gb.is_some();
    if reported && has_reported_measurements {
        ProjectMemoryStatus::ReportedUnverified
    } else {
        ProjectMemoryStatus::Unverified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_ordered_from_entry_to_high_end() {
        assert_eq!(HARDWARE_PRESETS[0].vram_gb, 4);
        assert_eq!(HARDWARE_PRESETS[1].ram_gb, 16);
        assert_eq!(HARDWARE_PRESETS[2].vram_gb, 12);
        assert_eq!(HARDWARE_PRESETS[3].vram_gb, 16);
    }

    #[test]
    fn missing_memory_data_is_not_treated_as_incompatible() {
        assert!(gpu_matches("larpcity_neo", 1));
        assert_eq!(
            memory_status("larpcity_neo", None, None),
            ProjectMemoryStatus::Unverified
        );
    }

    #[test]
    fn only_published_memory_profiles_pass_the_documented_profile_filter() {
        assert!(has_documented_memory_profile("shadder"));
        assert!(has_documented_memory_profile("larpcity"));
        assert!(!has_documented_memory_profile("project_kovak"));
        assert!(!has_documented_memory_profile("vodka"));
    }

    #[test]
    fn documented_vram_profiles_cover_projects_with_upstream_guidance() {
        for project in ["larpcity", "larpcity_neo", "larp_amd", "larp_zer0_amd", "minixs", "jaxe", "shadder"] {
            assert!(has_documented_memory_profile(project), "missing documented profile for {project}");
        }
        // Não cria requisitos por inferência quando o upstream não publica perfil de memória.
        for project in ["vodka", "sherex_amd", "project_kovak"] {
            assert!(!has_documented_memory_profile(project), "unexpected fabricated profile for {project}");
        }
    }

    #[test]
    fn documented_vram_profiles_are_matched_to_the_selected_capacity() {
        assert_eq!(
            memory_status("larpcity_neo", None, Some(4)),
            ProjectMemoryStatus::DocumentedProfile
        );
        assert_eq!(
            memory_status("larp_amd", None, Some(4)),
            ProjectMemoryStatus::Unverified
        );
        assert_eq!(
            memory_status("larp_amd", None, Some(6)),
            ProjectMemoryStatus::DocumentedProfile
        );
        // Nenhum projeto recebeu um perfil de RAM inventado.
        assert_eq!(
            memory_status("larpcity_neo", Some(8), None),
            ProjectMemoryStatus::Unverified
        );
    }

    #[test]
    fn explicit_gpu_incompatibility_is_filtered() {
        assert!(!gpu_matches("jaxe", 2));
        assert!(gpu_matches("jaxe", 1));
        assert!(gpu_matches("jaxe", 0));
    }
}
