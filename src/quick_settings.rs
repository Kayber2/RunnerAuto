//! Opções rápidas da coluna PERFIL / HUD: modo de janela, upscaling, frame generation e limite de FPS.
//!
//! Gravam as mesmas chaves do editor completo (`game_settings.rs`) em `settings.ini`, mexendo só no
//! que mudou, preservando comentários/ordem do arquivo e mantendo `settings.ini.bak`.

use crate::gpu_caps::GpuCaps;
use crate::i18n::{self, UiLocale};
use crate::ini::IniFile;
use crate::{ops, Installation};
use anyhow::{Context, Result};
use std::fs;

const SECTION: &str = "picture";

/// Combinações exibidas no seletor de upscaling: (rótulo, valor de `upscaler`, valor de `upscaler_mode`).
pub const UPSCALE_OPTIONS: &[(&str, &str, &str)] = &[
    ("Desligado", "off", ""),
    ("DLSS (Qualidade)", "dlss", "quality"),
    ("DLSS (Balanceado)", "dlss", "balanced"),
    ("DLSS (Desempenho)", "dlss", "performance"),
    ("FSR (Qualidade)", "fsr", "quality"),
    ("FSR (Balanceado)", "fsr", "balanced"),
    ("FSR (Desempenho)", "fsr", "performance"),
];

/// Interseção segura de resoluções de saída suportadas pelos projetos gerenciados.
/// Mantida idêntica no seletor Perfil para que a opção seja previsível em qualquer port.
pub const RESOLUTION_OPTIONS: &[&str] = &[
    "1280x720",
    "1664x936",
    "1920x1080",
    "2560x1440",
];

/// Accept a previously saved custom output size while keeping the selector's shared defaults finite.
pub fn is_valid_output_resolution(value: &str) -> bool {
    let Some((width, height)) = value.trim().split_once('x') else { return false; };
    let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else { return false; };
    (320..=16_384).contains(&width) && (200..=16_384).contains(&height)
}

pub fn resolution_label(value: &str, locale: UiLocale) -> String {
    if value == "default" || value.is_empty() {
        i18n::tr(locale, "Automático", "Automatic", "Automático").to_owned()
    } else {
        value.to_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuickSettings {
    pub borderless: bool,
    pub upscaler: String,
    pub upscaler_mode: String,
    /// Multiplicador gravado (2 = "2x"); 0 = desligado.
    pub frame_generation: u8,
    /// Valor de `frame_generator` (dlss, fsr…), vazio quando ausente.
    pub frame_generator: String,
    /// 0 = sem valor gravado (o jogo usa o padrão dele).
    pub frame_rate: u32,
    /// Resolução de saída solicitada; vazio = automático / padrão do projeto.
    pub resolution: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum QuickChange {
    Fullscreen(bool),
    /// Índice em `UPSCALE_OPTIONS`.
    Upscaling(usize),
    /// Multiplicador; 0 desliga.
    FrameGeneration(u8),
    Generator(&'static str),
    FrameRate(u32),
    /// Resolução de saída comum aos projetos; "default" devolve ao jogo a escolha automática.
    Resolution(String),
}

/// Toda opção da lista é oferecida: o app não limita por GPU, o port decide o que executa.
pub fn upscale_option_available(index: usize, _caps: GpuCaps) -> bool {
    index < UPSCALE_OPTIONS.len()
}

fn parse_multiplier(value: &str) -> u8 {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "off" | "default" | "0" => 0,
        other => other.trim_end_matches('x').parse().unwrap_or(2),
    }
}

/// Rótulo do Frame Generation atual.
pub fn frame_generation_label(q: &QuickSettings, _caps: GpuCaps) -> String {
    let multiplier = q.frame_generation;
    if multiplier == 0 {
        return "Desligado".to_string();
    }
    let generator = q.frame_generator.trim().to_ascii_uppercase();
    if generator.is_empty() { format!("{multiplier}x") } else { format!("{multiplier}x ({generator})") }
}

/// Rótulo do estado atual; combinações fora da lista aparecem como "DLSS" / "FSR" / valor cru.
pub fn upscale_label(q: &QuickSettings) -> String {
    let upscaler = q.upscaler.trim().to_ascii_lowercase();
    let mode = q.upscaler_mode.trim().to_ascii_lowercase();
    if upscaler.is_empty() || upscaler == "off" || upscaler == "default" {
        return UPSCALE_OPTIONS[0].0.to_string();
    }
    if let Some((label, _, _)) = UPSCALE_OPTIONS.iter().find(|(_, u, m)| *u == upscaler && *m == mode) {
        return label.to_string();
    }
    let name = match upscaler.as_str() {
        "dlss" => "DLSS".to_string(),
        "fsr" => "FSR".to_string(),
        other => other.to_uppercase(),
    };
    if mode.is_empty() || mode == "default" { name } else { format!("{name} ({mode})") }
}

fn load_ini(record: &Installation) -> IniFile {
    fs::read_to_string(ops::settings_ini_path(record))
        .map(|text| IniFile::parse(&text))
        .unwrap_or_else(|_| IniFile::parse(""))
}

fn is_on(value: Option<String>) -> bool {
    matches!(value.as_deref().map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("on" | "true" | "1"))
}

pub fn read(record: &Installation) -> QuickSettings {
    let ini = load_ini(record);
    let get = |key: &str| ini.get_in_section(key, SECTION);
    QuickSettings {
        borderless: is_on(get("borderless")),
        upscaler: get("upscaler").unwrap_or_default(),
        upscaler_mode: get("upscaler_mode").unwrap_or_default(),
        frame_generation: parse_multiplier(&get("frame_generation").unwrap_or_default()),
        frame_generator: get("frame_generator").unwrap_or_default(),
        frame_rate: get("frame_rate").and_then(|v| v.trim().parse().ok()).unwrap_or(0),
        resolution: get("resolution").filter(|v| is_valid_output_resolution(v)).unwrap_or_else(|| "default".into()),
    }
}

/// Grava uma alteração. Devolve um aviso curto quando precisou ajustar uma opção dependente.
pub fn generator_allowed(project: crate::ProjectKind, caps: GpuCaps, generator: &str) -> bool {
    if generator == "xess" { crate::xess::supported(crate::port_manager::native_card(project)) }
    else { caps.profile_generator_allowed(generator) }
}

pub fn apply(record: &Installation, caps: GpuCaps, change: QuickChange, locale: UiLocale) -> Result<Option<String>> {
    let path = ops::settings_ini_path(record);
    let _ = crate::backup::snapshot(record);
    let mut ini = load_ini(record);
    let mut note: Option<String> = None;

    match change {
        QuickChange::Fullscreen(on) => {
            ini.set("borderless", if on { "on" } else { "off" }, SECTION);
        }
        QuickChange::Upscaling(index) => {
            let (_, upscaler, mode) = *UPSCALE_OPTIONS.get(index).context("Opção de upscaling desconhecida.")?;
            if !upscale_option_available(index, caps) {
                anyhow::bail!("DLSS exige uma GPU NVIDIA RTX.");
            }
            ini.set("upscaler", upscaler, SECTION);
            if mode.is_empty() {
                // Sem upscaler o frame generation não funciona; desliga para não ficar inconsistente.
                if is_frame_generation_on(&ini) {
                    ini.set("frame_generation", "off", SECTION);
                    note = Some(i18n::tr(
                        locale,
                        "Upscaling desligado: Frame Generation também foi desligado (ele exige DLSS ou FSR).",
                        "Upscaling disabled: Frame Generation was also disabled (it requires DLSS or FSR).",
                        "Se desactivó el escalado: también se desactivó la generación de fotogramas (requiere DLSS o FSR).",
                    ).to_string());
                }
            } else {
                ini.set("upscaler_mode", mode, SECTION);
            }
        }
        QuickChange::Generator(generator) => {
            if generator == "default" {
                ini.remove_in_section("frame_generator", SECTION);
                ini.remove_in_section("frame_generation", SECTION);
            } else if generator_allowed(record.project,caps,generator) {
                ini.set("frame_generator", generator, SECTION);
                let existing = parse_multiplier(&ini.get_in_section("frame_generation", SECTION).unwrap_or_default());
                if !caps.frame_multipliers().contains(&existing) || (generator=="xess" && existing!=2) {
                    ini.set("frame_generation", "off", SECTION);
                }
            }
        }
        QuickChange::FrameGeneration(0) => {
            ini.set("frame_generation", "off", SECTION);
        }
        QuickChange::FrameGeneration(multiplier) => {
            let current = ini.get_in_section("frame_generator", SECTION).unwrap_or_default();
            if !generator_allowed(record.project,caps,&current) || (current=="xess" && multiplier!=2) || !caps.frame_multipliers().contains(&multiplier) {
                anyhow::bail!("{}", i18n::tr(locale, "Confira o gerador e o multiplicador.", "Check the generator and multiplier.", "Comprueba el generador y el multiplicador."));
            }
            ini.set("frame_generation", &format!("{multiplier}x"), SECTION);

            let upscaler = ini.get_in_section("upscaler", SECTION).unwrap_or_default().trim().to_ascii_lowercase();
            if upscaler.is_empty() || upscaler == "off" || upscaler == "default" {
                let preferred = caps.preferred_upscaler();
                ini.set("upscaler", preferred, SECTION);
                ini.set("upscaler_mode", "quality", SECTION);
                note = Some(i18n::tr(
                    locale,
                    "Frame Generation ligado: {upscaler} (Qualidade) foi ativado, pois ele exige upscaling.",
                    "Frame Generation enabled: {upscaler} (Quality) was enabled because it requires upscaling.",
                    "Se activó la generación de fotogramas: se habilitó {upscaler} (Calidad) porque requiere escalado.",
                ).replace("{upscaler}", &preferred.to_uppercase()));
            }
        }
        QuickChange::FrameRate(value) => {
            if value == 0 {
                ini.remove_in_section("frame_rate", SECTION);
            } else {
                ini.set("frame_rate", &value.to_string(), SECTION);
            }
        }
        QuickChange::Resolution(value) => {
            if value == "default" || value.is_empty() {
                ini.remove_in_section("resolution", SECTION);
            } else if is_valid_output_resolution(&value) {
                ini.set("resolution", &value, SECTION);
            } else {
                anyhow::bail!("Resolução não suportada pelo seletor Perfil.");
            }
        }
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if path.is_file() {
        let _ = fs::copy(&path, path.with_extension("ini.bak"));
    }
    crate::integrations::atomic_write(&path,ini.to_text().as_bytes()).with_context(|| format!("Não foi possível gravar {}", path.display()))?;
    Ok(note)
}

/// Report requested INI values only. Never copy arbitrary user text into the log.
pub fn fg_log(path: &std::path::Path) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return "[RunnerAuto] FG settings.ini unavailable".into();
    };
    let ini = IniFile::parse(&text);
    if crate::xess::selected(crate::HomeProjectCard::Jaxe,&ini) || crate::xess::selected(crate::HomeProjectCard::Clancy,&ini) {
        return "[RunnerAuto] FG requested (settings.ini): frame_generator=xess frame_generation=2x".into();
    }
    let field = |key: &str, allowed: &[&str]| match ini.get(key) {
        None => "default".to_string(),
        Some(value) if allowed.contains(&value.as_str()) => value,
        _ => "unknown".to_string(),
    };
    format!("[RunnerAuto] FG requested (settings.ini): frame_generator={} frame_generation={}",
        field("frame_generator", &["default", "fsr", "dlss", "xess", "mvfg", "ditto"]),
        field("frame_generation", &["default", "off", "2x", "3x", "4x", "5x", "6x", "8x"]))
}

fn is_frame_generation_on(ini: &IniFile) -> bool {
    ini.get_in_section("frame_generation", SECTION)
        .map(|v| {
            let v = v.trim().to_ascii_lowercase();
            !(v.is_empty() || v == "off" || v == "default" || v == "0")
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GpuVendor;

    #[test]
    fn labels_cover_known_combinations_and_fallbacks() {
        let q = |u: &str, m: &str| QuickSettings { upscaler: u.into(), upscaler_mode: m.into(), ..Default::default() };
        assert_eq!(upscale_label(&q("fsr", "quality")), "FSR (Qualidade)");
        assert_eq!(upscale_label(&q("", "")), "Desligado");
        assert_eq!(upscale_label(&q("dlss", "ultra performance")), "DLSS (ultra performance)");
        assert_eq!(upscale_label(&q("fsr", "")), "FSR");
    }

    #[test]
    fn every_upscale_option_is_offered_on_any_gpu() {
        let caps = |vendor, name: &str| GpuCaps::detect(vendor, &[name.to_string()]);
        for index in 0..UPSCALE_OPTIONS.len() {
            assert!(upscale_option_available(index, caps(GpuVendor::Amd, "Radeon RX 7800 XT")));
            assert!(upscale_option_available(index, caps(GpuVendor::Nvidia, "GeForce GTX 1660")));
        }
        assert!(!upscale_option_available(UPSCALE_OPTIONS.len(), caps(GpuVendor::Amd, "Radeon")));
    }

    #[test]
    fn frame_generation_label_shows_multiplier_and_generator() {
        let q = QuickSettings { frame_generation: 4, frame_generator: "dlss".into(), ..Default::default() };
        let caps = |name: &str| GpuCaps::detect(GpuVendor::Nvidia, &[name.to_string()]);
        assert_eq!(frame_generation_label(&q, caps("GeForce RTX 5080")), "4x (DLSS)");
        assert_eq!(frame_generation_label(&q, caps("GeForce RTX 4080")), "4x (DLSS)");
        assert_eq!(parse_multiplier("6x"), 6);
        assert_eq!(parse_multiplier("off"), 0);
    }
}

#[cfg(test)]
mod resolution_profile_tests {
    use super::*;

    #[test]
    fn resolution_choices_are_a_common_supported_intersection() {
        assert_eq!(RESOLUTION_OPTIONS, &["1280x720", "1664x936", "1920x1080", "2560x1440"]);
        assert_eq!(resolution_label("default", UiLocale::PtBr), "Automático");
        assert_eq!(resolution_label("1920x1080", UiLocale::PtBr), "1920x1080");
        assert!(is_valid_output_resolution("3840x2160"));
        assert!(is_valid_output_resolution("1280x720"));
        assert!(!is_valid_output_resolution("auto"));
        assert!(!is_valid_output_resolution("16385x1080"));
        assert!(!is_valid_output_resolution("1920x0"));
    }
}
