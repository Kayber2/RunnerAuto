//! Quick-profile choices transcribed independently from each supplied engine.
use super::*;
pub struct Field { pub key: &'static str, pub values: &'static [&'static str], pub env: Option<&'static str> }

/// One common selector across every port in the Home Profile panel. These four values are
/// present in the native game catalogs and the managed external engine catalogs.
pub const PROFILE_RESOLUTIONS: &[&str] = &["1280x720", "1664x936", "1920x1080", "2560x1440"];

pub fn resolution_value(project: HomeProjectCard, path: &Path, ini: &ini::IniFile) -> String {
    let value = match project {
        HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna => {
            fs::read_to_string(path.with_file_name("runnerauto-resolution")).ok()
        }
        HomeProjectCard::RadeonCity => ini.get_in_section("rc_resolution", "runnerauto"),
        _ => ini.get("resolution"),
    };
    value.map(|v| v.trim().to_owned())
        .filter(|v| profile_resolution_supported(project, v))
        .unwrap_or_else(|| "default".to_owned())
}

pub fn profile_resolution_supported(project: HomeProjectCard, value: &str) -> bool {
    match project {
        HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna => crate::vodka_catalog::RESOLUTIONS.contains(&value),
        HomeProjectCard::RadeonCity => PROFILE_RESOLUTIONS.contains(&value),
        _ => crate::quick_settings::is_valid_output_resolution(value),
    }
}

/// Persist the universal Profile resolution using each port's existing native storage contract.
/// VODKA/RDNA use their already-supported sidecar; RadeonCity stores launch overrides in [runnerauto].
pub fn set_resolution(project: HomeProjectCard, path: &Path, ini: &mut ini::IniFile, value: &str) -> anyhow::Result<()> {
    anyhow::ensure!(value == "default" || profile_resolution_supported(project, value), "Resolução não suportada pelo projeto.");
    match project {
        HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna => {
            let sidecar = path.with_file_name("runnerauto-resolution");
            if value == "default" {
                match fs::remove_file(&sidecar) {
                    Ok(()) => {},
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                    Err(e) => return Err(e.into()),
                }
            } else {
                integrations::atomic_write(&sidecar, value.as_bytes())?;
            }
        }
        HomeProjectCard::RadeonCity => set(ini, "rc_resolution", value, "runnerauto"),
        _ => set(ini, "resolution", value, "picture"),
    }
    Ok(())
}

// engines/jaxe/crates/jaxe-game/src/settings.rs
const JAXE: &[Field] = &[
    // line 438
    Field { key: "display_mode", values: &["windowed", "borderless", "fullscreen"], env: None },
    // line 344
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "xess"], env: Some("JAXE_UPSCALER") },
    // line 354
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("JAXE_UPSCALER_SCALE") },
    // line 474
    Field { key: "frame_generator", values: &["dlss", "fsr"], env: Some("JAXE_FRAME_GENERATOR") },
    // line 464
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x"], env: Some("JAXE_FRAME_GENERATION") },
    // line 317
    Field { key: "frame_rate", values: &["0", "30", "40", "45", "60", "70", "75", "90", "120", "240"], env: Some("JAXE_FRAME_RATE") },
    // line 504
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("JAXE_TEXTURE_DETAIL") },
];

// engines/androtim--minivi/crates/larp-game/src/settings.rs
const MINIXS: &[Field] = &[
    // line 320
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "dittosr"], env: Some("LARP_UPSCALER") },
    // line 330
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("LARP_UPSCALER_SCALE") },
    // line 403
    Field { key: "frame_generator", values: &["dlss", "fsr", "mvfg", "ditto"], env: Some("LARP_FRAME_GENERATOR") },
    // line 393
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x", "5x", "6x"], env: Some("LARP_FRAME_GENERATION") },
    // line 299
    Field { key: "frame_rate", values: &["30", "40", "60", "90", "120", "144", "1000"], env: Some("LARP_FRAME_RATE") },
    // line 423
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("LARP_TEXTURE_DETAIL") },
    // crates/larp-hle/src/settings/extra.rs:181–188; stored in menu_style.ini.
    Field { key: "display_mode", values: &["windowed", "borderless-windowed", "borderless"], env: Some("LARP_DISPLAY_MODE") },
];

// engines/wagnur--project-kovak/engine/title/src/settings.rs
const PROJECTKOVAK: &[Field] = &[
    // line 411
    Field { key: "display_mode", values: &["borderless", "windowed"], env: Some("KOVAK_DISPLAY_MODE") },
    // line 444
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "xess"], env: Some("KOVAK_UPSCALER") },
    // line 454
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("KOVAK_UPSCALER_SCALE") },
    // line 523
    Field { key: "frame_generator", values: &["dlss", "fsr", "xess"], env: Some("KOVAK_FRAME_GENERATOR") },
    // line 513
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x"], env: Some("KOVAK_FRAME_GENERATION") },
    // line 431
    Field { key: "frame_rate", values: &["20", "30", "40", "60", "120"], env: Some("KOVAK_FRAME_RATE") },
    // line 553
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("KOVAK_TEXTURE_DETAIL") },
    // line 639
    Field { key: "draw_scale", values: &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"], env: Some("KOVAK_DRAW_SCALE") },
    // line 649
    Field { key: "crowd_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("KOVAK_CROWD_DENSITY") },
    // line 659
    Field { key: "traffic_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("KOVAK_TRAFFIC_DENSITY") },
];

// engines/SHADDER-10.0/crates/larp-game/src/settings.rs
const SHADDER: &[Field] = &[
    // line 411
    Field { key: "display_mode", values: &["borderless", "windowed"], env: Some("LARP_DISPLAY_MODE") },
    // line 444
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "xess"], env: Some("LARP_UPSCALER") },
    // line 454
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("LARP_UPSCALER_SCALE") },
    // line 523
    Field { key: "frame_generator", values: &["dlss", "fsr", "xess"], env: Some("LARP_FRAME_GENERATOR") },
    // line 513
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x"], env: Some("LARP_FRAME_GENERATION") },
    // line 431
    Field { key: "frame_rate", values: &["20", "30", "40", "60", "120"], env: Some("LARP_FRAME_RATE") },
    // line 553
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("LARP_TEXTURE_DETAIL") },
    // line 639
    Field { key: "draw_scale", values: &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"], env: Some("LARP_DRAW_SCALE") },
    // line 649
    Field { key: "crowd_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_CROWD_DENSITY") },
    // line 659
    Field { key: "traffic_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_TRAFFIC_DENSITY") },
];

// sherex/Sherex-AMD-2.4.28/crates/larp-game/src/settings.rs
const SHEREXAMD: &[Field] = &[
    // line 411
    Field { key: "display_mode", values: &["borderless", "windowed"], env: Some("LARP_DISPLAY_MODE") },
    // line 444
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "xess"], env: Some("LARP_UPSCALER") },
    // line 454
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("LARP_UPSCALER_SCALE") },
    // line 523
    Field { key: "frame_generator", values: &["dlss", "fsr", "xess"], env: Some("LARP_FRAME_GENERATOR") },
    // line 513
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x"], env: Some("LARP_FRAME_GENERATION") },
    // line 431
    Field { key: "frame_rate", values: &["20", "30", "40", "60", "120"], env: Some("LARP_FRAME_RATE") },
    // line 553
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("LARP_TEXTURE_DETAIL") },
    // line 639
    Field { key: "draw_scale", values: &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"], env: Some("LARP_DRAW_SCALE") },
    // line 649
    Field { key: "crowd_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_CROWD_DENSITY") },
    // line 659
    Field { key: "traffic_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_TRAFFIC_DENSITY") },
];

const VODKA: &[Field] = &[
    Field { key: "display_mode", values: &["borderless", "windowed"], env: Some("LARP_DISPLAY_MODE") },
    Field { key: "upscaler", values: &["off", "dlss", "fsr", "xess"], env: Some("LARP_UPSCALER") },
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("LARP_UPSCALER_SCALE") },
    Field { key: "frame_generator", values: &["dlss", "fsr", "xess"], env: Some("LARP_FRAME_GENERATOR") },
    Field { key: "frame_generation", values: &["off", "2x", "3x", "4x"], env: Some("LARP_FRAME_GENERATION") },
    Field { key: "frame_rate", values: &["20", "30", "40", "60", "120"], env: Some("LARP_FRAME_RATE") },
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("LARP_TEXTURE_DETAIL") },
    Field { key: "draw_scale", values: &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"], env: Some("LARP_DRAW_SCALE") },
    Field { key: "crowd_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_CROWD_DENSITY") },
    Field { key: "traffic_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_TRAFFIC_DENSITY") },
];
const RDNA: &[Field] = &[
    Field { key: "display_mode", values: &["borderless", "windowed"], env: Some("LARP_DISPLAY_MODE") },
    Field { key: "upscaler", values: &["off", "fsr"], env: Some("LARP_UPSCALER") },
    Field { key: "upscaler_mode", values: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], env: Some("LARP_UPSCALER_SCALE") },
    Field { key: "frame_generator", values: &["fsr", "xess"], env: Some("LARP_FRAME_GENERATOR") },
    Field { key: "frame_generation", values: &["off", "2x"], env: Some("LARP_FRAME_GENERATION") },
    Field { key: "frame_rate", values: &["20","25","30","35","40","45","50","55","60"], env: Some("LARP_FRAME_RATE") },
    Field { key: "texture_detail", values: &["full", "1 level down", "2 levels down"], env: Some("LARP_TEXTURE_DETAIL") },
    Field { key: "draw_scale", values: &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%"], env: Some("LARP_DRAW_SCALE") },
    Field { key: "crowd_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_CROWD_DENSITY") },
    Field { key: "traffic_density", values: &["0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%"], env: Some("LARP_TRAFFIC_DENSITY") },
];
pub fn needs_mfg_runtime(project: HomeProjectCard, key: &str, value: &str, generator: &str, caps: gpu_caps::GpuCaps) -> bool {
    if key != "frame_generation" || !matches!(generator, "dlss" | "default") || caps.vendor != GpuVendor::Nvidia { return false; }
    match project {
        HomeProjectCard::MiniXs => matches!(value, "5x" | "6x"),
        HomeProjectCard::Vodka | HomeProjectCard::Shadder => matches!(value, "3x" | "4x")
            || (value == "2x" && !caps.dlss_frame_generation()),
        _ => false,
    }
}
pub fn experimental_cap(project: HomeProjectCard, key: &str, value: &str) -> bool {
    key == "frame_rate" && value == "120" && matches!(project, HomeProjectCard::SherexAmd
        | HomeProjectCard::Vodka | HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder)
}
pub fn fields(project: HomeProjectCard) -> &'static [Field] {
    match project {
        HomeProjectCard::Jaxe => JAXE, HomeProjectCard::MiniXs => MINIXS,
        HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity | HomeProjectCard::Clancy => new_ports::quick(project),
        HomeProjectCard::ProjectKovak => PROJECTKOVAK, HomeProjectCard::Shadder => SHADDER,
        HomeProjectCard::SherexAmd => SHEREXAMD, HomeProjectCard::Vodka => VODKA, HomeProjectCard::VodkaRdna => RDNA,
        _ => &[],
    }
}
pub fn allows(project: HomeProjectCard, key: &str, value: &str, generator: &str, caps: gpu_caps::GpuCaps) -> bool {
    if matches!(project,HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity|HomeProjectCard::Clancy) && !new_ports::allowed(project,key,value,generator,caps) {return false;}
    if project == HomeProjectCard::VodkaRdna && value != "default" {
        if let Some(field) = RDNA.iter().find(|f| f.key == key) { return field.values.contains(&value); }
    }
    if project==HomeProjectCard::StivenLvdk && key=="frame_generation" && matches!(value,"3x"|"4x"|"5x"|"6x") {
        return generator=="mvfg" || (generator=="dlss" && caps.dlss_upscaling());
    }
    if project == HomeProjectCard::Clancy && key=="frame_generation" && generator=="mvfg" { return matches!(value,"default"|"off"|"2x"|"3x"|"4x"|"5x"|"6x"); }
    if key=="frame_generation" && matches!(value,"3x"|"4x"|"5x"|"6x") {
        if project==HomeProjectCard::VictoryBogdy {return generator=="bogdy" && caps.vendor==GpuVendor::Amd;}
        if project==HomeProjectCard::LarpMoreBetter {return generator=="mvfg" || (generator=="dlss" && caps.nvidia==Some(gpu_caps::NvidiaClass::Rtx50OrNewer));}
    }
    let bundled_mfg = matches!(project, HomeProjectCard::StivenLvdk | HomeProjectCard::Vodka | HomeProjectCard::Shadder)
        && caps.vendor == GpuVendor::Nvidia && caps.dlss_upscaling();
    if key == "frame_generation" && matches!(value, "5x" | "6x") {
        return matches!(project, HomeProjectCard::MiniXs | HomeProjectCard::Clancy) && matches!(generator, "default" | "dlss")
            && caps.nvidia == Some(gpu_caps::NvidiaClass::Rtx50OrNewer);
    }
    if key == "frame_generation"
        && !matches!(value, "default" | "off" | "2x" | "3x" | "4x") {
        return false;
    }
    if value == "dlss" && (!project_registry::supports_gpu(project, GpuVendor::Nvidia) || caps.vendor != GpuVendor::Nvidia
        || (key == "frame_generator" && !caps.dlss_frame_generation() && !bundled_mfg)
        || (key == "upscaler" && !caps.dlss_upscaling())) { return false; }
    if key == "frame_generation" && matches!(value, "3x" | "4x") {
        return match generator {
            "fsr" => matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::RadeonCity) && caps.vendor == GpuVendor::Amd,
            "mvfg" => matches!(project, HomeProjectCard::Clancy | HomeProjectCard::MiniXs),
            "dlss" => bundled_mfg || caps.nvidia == Some(gpu_caps::NvidiaClass::Rtx50OrNewer),
            "xess" => caps.vendor == GpuVendor::Intel,
            "default" => (project == HomeProjectCard::SherexAmd && caps.vendor == GpuVendor::Amd)
                || (caps.vendor == GpuVendor::Intel && fields(project).iter().any(|f| f.key == "frame_generator" && f.values.contains(&"xess")))
                || caps.nvidia == Some(gpu_caps::NvidiaClass::Rtx50OrNewer),
            _ => false,
        };
    }
    true
}
/// Show VODKA's real choices even when the current graphics configuration cannot use them.
pub fn vodka_fg_unavailable_reason(generator: &str, caps: gpu_caps::GpuCaps, locale: UiLocale) -> String {
    let key = if generator == "fsr" { "profile.fsr_limit" }
        else if caps.vendor == GpuVendor::Amd { "profile.amd_fg_limit" }
        else if generator == "xess" { "profile.xess_limit" }
        else { "profile.multiframe_limit" };
    i18n::ui_text(locale, key)
}
pub fn profile_fg_enabled(project: HomeProjectCard, generator: &str, caps: gpu_caps::GpuCaps) -> bool {
    fields(project).iter().any(|field| field.key == "frame_generator" && field.values.contains(&generator))
        && allows(project, "frame_generator", generator, generator, caps)
}

pub fn normalize(ini: &mut ini::IniFile, project: HomeProjectCard, key: &str, value: &str, caps: gpu_caps::GpuCaps) {
    if matches!(key,"frame_generator"|"frame_generation") || (key=="upscaler" && value=="off") {
        crate::xess::set_switch(project,ini,false);
    }
    if project==HomeProjectCard::Clancy && key=="CLANCY_XESS_FG" {
        crate::xess::set_switch(project,ini,value=="2");
    }
    if project==HomeProjectCard::Jaxe && key=="frame_gen" && value=="xess 2x" {
        crate::xess::set_switch(project,ini,true);
    }
    if project==HomeProjectCard::RadeonCity && value!="default" {
        match key { "draw_scale"=>{ini.remove("rc_draw_scale");}, "rc_draw_scale"=>{ini.remove("draw_scale");}, _=>{} }
    }
    if key == "frame_generator" && value == "default" {
        ini.remove("frame_generation");
        return;
    }
    if key == "upscaler" && value == "off" { set(ini, "frame_generation", "off", "picture"); }
    if key == "frame_generation" && matches!(value, "2x" | "3x" | "4x" | "5x" | "6x") {
        if matches!(ini.get("upscaler").as_deref(), None | Some("default" | "off")) {
            let provider = if caps.dlss_upscaling() { "dlss" } else if caps.vendor == GpuVendor::Intel && fields(project).iter().any(|f| f.key == "upscaler" && f.values.contains(&"xess")) { "xess" } else { "fsr" };
            set(ini, "upscaler", provider, "picture");
        }
        if matches!(ini.get("frame_generator").as_deref(), None | Some("default")) {
            let provider = if caps.vendor == GpuVendor::Intel && fields(project).iter().any(|f| f.key == "frame_generator" && f.values.contains(&"xess")) { "xess" }
                else if caps.dlss_frame_generation() { "dlss" } else { "fsr" };
            if fields(project).iter().any(|f| f.key == "frame_generator" && f.values.contains(&provider)) { set(ini, "frame_generator", provider, "picture"); }
        }
    }
    if key == "frame_generator" {
        if let Some(multiplier) = ini.get("frame_generation") {
            let valid = match project {
                HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => allows(project, "frame_generation", &multiplier, value, caps),
                _ => matches!(multiplier.as_str(), "default" | "off" | "2x" | "3x" | "4x"),
            };
            if !valid {
                set(ini, "frame_generation", "off", "picture");
            }
        }
    }
}
pub fn read(path: &Path) -> anyhow::Result<ini::IniFile> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(ini::IniFile::parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ini::IniFile::parse("")),
        Err(e) => Err(e.into()),
    }
}
pub fn settings_path(root: &Path, record: &ExternalEngineInstallation, gpu: GpuVendor) -> anyhow::Result<PathBuf> {
    if record.project == HomeProjectCard::SherexAmd { return sherex_profile::settings_path(); }
    if record.project == HomeProjectCard::ProjectKovak && !cfg!(target_os="linux") {
        // KOVAK foundation/config.rs:28–29,66–74. Keep the existing native data location.
        let data = std::env::var_os("KOVAK_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from)
            .or_else(|| record.executable.parent().map(|p| p.join("data")).filter(|p| p.join(SAVE_PROFILE).is_dir()))
            .or_else(|| std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|v| PathBuf::from(v).join("kovak").join("data")))
            .ok_or_else(|| anyhow::anyhow!("KOVAK_DATA_DIR / LOCALAPPDATA indisponível"))?;
        return Ok(data.join(SAVE_PROFILE).join("settings.ini"));
    }
    Ok(storage_layout::engine_data(root, record, gpu).join(SAVE_PROFILE).join("settings.ini"))
}
pub fn set(ini: &mut ini::IniFile, key: &str, value: &str, section: &str) {
    // All title readers use the last value regardless of section.
    ini.remove(key);
    if value != "default" { ini.set(key, value, section); }
}
pub fn preset_value(project: HomeProjectCard, key: &str, index: usize) -> Option<&'static str> {
    // RunnerAuto-defined quality presets; only documented native choices.
    match key {
        "texture_detail" => Some(["default", "2 levels down", "1 level down", "full"][index.min(3)]),
        "draw_scale" => Some(["default", "50%", "90%", "100%"][index.min(3)]),
        "crowd_density" if project == HomeProjectCard::Clancy => Some(["default", "25%", "75%", "100%"][index.min(3)]),
        "crowd_density" => Some(["default", "25%", "85%", "100%"][index.min(3)]),
        "traffic_density" => Some(["default", "25%", "75%", "100%"][index.min(3)]),
        _ => None,
    }
}
#[cfg(test)]
pub fn preset_index(ini: &ini::IniFile, project: HomeProjectCard) -> Option<usize> {
    (0..4).find(|&index| fields(project).iter().filter_map(|f| preset_value(project, f.key, index).map(|v| (f.key,v)))
        .all(|(key,v)| ini.get(key).as_deref().unwrap_or("default") == v))
}
#[cfg(test)]
pub fn apply_preset(ini: &mut ini::IniFile, project: HomeProjectCard, index: usize) {
    for f in fields(project) {
        if let Some(v) = preset_value(project, f.key, index) {
            if v == "default" || f.values.contains(&v) { set(ini, f.key, v, "picture"); }
        }
    }
}
#[cfg(test)]
#[test]
fn all_quick_presets_use_native_values() {
    for project in [HomeProjectCard::Clancy, HomeProjectCard::RadeonCity, HomeProjectCard::Jaxe, HomeProjectCard::MiniXs, HomeProjectCard::Vodka, HomeProjectCard::SherexAmd, HomeProjectCard::ProjectKovak, HomeProjectCard::Shadder] {
        for index in 0..4 {
            for f in fields(project) {
                if let Some(v) = preset_value(project, f.key, index) { assert!(v == "default" || f.values.contains(&v), "{:?}: {} = {}", project, f.key, v); }
            }
        }
        let mut ini = ini::IniFile::parse("[picture]\nunknown = keep\n");
        apply_preset(&mut ini, project, 1);
        assert_eq!(preset_index(&ini, project), Some(1));
        assert_eq!(ini.get("unknown").as_deref(), Some("keep"));
    }
}


#[cfg(test)]
#[test]
fn gpu_and_generator_restrictions_follow_native_choices() {
    use gpu_caps::{GpuCaps, NvidiaClass};
    let amd = GpuCaps { vendor: GpuVendor::Amd, nvidia: None };
    let intel = GpuCaps { vendor: GpuVendor::Intel, nvidia: None };
    let rtx40 = GpuCaps { vendor: GpuVendor::Nvidia, nvidia: Some(NvidiaClass::Rtx40) };
    let rtx50 = GpuCaps { vendor: GpuVendor::Nvidia, nvidia: Some(NvidiaClass::Rtx50OrNewer) };
    for port in [HomeProjectCard::SherexAmd, HomeProjectCard::MiniXs, HomeProjectCard::Jaxe, HomeProjectCard::Vodka, HomeProjectCard::Shadder, HomeProjectCard::ProjectKovak] {
        assert!(fields(port).iter().any(|f| f.key == "frame_rate" && f.values.contains(&"120")));
        assert_eq!(allows(port, "upscaler", "dlss", "default", rtx40), !matches!(port, HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe));
        assert!(!profile_fg_enabled(port, "default", amd));
        assert!(!profile_fg_enabled(port, "dlss", amd));
        assert!(profile_fg_enabled(port, "fsr", amd));
        for multiplier in ["2x", "3x", "4x"] {
            let mut ini = ini::IniFile::parse("[picture]\nframe_generator = fsr\nupscaler = fsr\n");
            set(&mut ini, "frame_generation", multiplier, "picture");
            normalize(&mut ini, port, "frame_generation", multiplier, amd);
            assert_eq!(ini.get("frame_generator").as_deref(), Some("fsr"));
            assert_eq!(ini.get("frame_generation").as_deref(), Some(multiplier));
            set(&mut ini, "frame_generator", "default", "picture");
            normalize(&mut ini, port, "frame_generator", "default", amd);
            assert!(ini.get("frame_generation").is_none());
        }
        assert!(!allows(port, "frame_generation", "8x", "fsr", amd));
        assert_eq!(allows(port, "frame_generation", "4x", "fsr", amd), port == HomeProjectCard::SherexAmd);
    }
    let mut sherex = ini::IniFile::parse("[picture]\nframe_generation = 4x\n");
    normalize(&mut sherex, HomeProjectCard::SherexAmd, "frame_generation", "4x", amd);
    assert_eq!(sherex.get("frame_generator").as_deref(), Some("fsr"));
    set(&mut sherex, "frame_generator", "xess", "picture");
    normalize(&mut sherex, HomeProjectCard::SherexAmd, "frame_generator", "xess", amd);
    assert_eq!(sherex.get("frame_generation").as_deref(), Some("4x"));
    normalize(&mut sherex, HomeProjectCard::SherexAmd, "frame_generator", "default", amd);
    assert!(sherex.get("frame_generation").is_none());
    let p = HomeProjectCard::Vodka;
    assert!(!allows(p, "upscaler", "dlss", "default", amd));
    for caps in [amd, intel, rtx40, rtx50] {
        for multiplier in ["5x", "6x", "7x", "8x"] {
            assert!(!allows(p, "frame_generation", multiplier, "default", caps));
        }
        assert!(allows(p, "frame_generation", "2x", "fsr", caps));
    }
    assert!(!allows(p, "frame_generation", "3x", "default", amd));
    assert!(!allows(p, "frame_generation", "4x", "fsr", rtx50));
    assert!(allows(p, "frame_generation", "4x", "dlss", rtx40));
    assert!(allows(HomeProjectCard::Shadder, "frame_generation", "4x", "dlss", rtx40));
    assert!(allows(HomeProjectCard::MiniXs, "frame_generation", "6x", "dlss", rtx50));
    assert!(!allows(HomeProjectCard::MiniXs, "frame_generation", "6x", "mvfg", amd));
    assert!(!allows(HomeProjectCard::MiniXs, "frame_generation", "8x", "dlss", rtx50));
    assert!(allows(p, "frame_generation", "4x", "dlss", rtx50));
    assert!(allows(p, "frame_generation", "4x", "xess", intel));
    assert!(!allows(p, "frame_generation", "4x", "xess", amd));
    assert!(allows(HomeProjectCard::MiniXs, "frame_generation", "4x", "mvfg", amd));
    let mut ini = ini::IniFile::parse("");
    set(&mut ini, "frame_generation", "4x", "picture");
    normalize(&mut ini, p, "frame_generation", "4x", intel);
    assert_eq!(ini.get("upscaler").as_deref(), Some("xess"));
    assert_eq!(ini.get("frame_generator").as_deref(), Some("xess"));
    set(&mut ini, "frame_generator", "fsr", "picture");
    normalize(&mut ini, p, "frame_generator", "fsr", intel);
    assert_eq!(ini.get("frame_generation").as_deref(), Some("4x"));
}
