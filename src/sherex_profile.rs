//! Controles rápidos do Sherex AMD. Usa apenas opções documentadas pelo upstream.
use crate::ini::IniFile;
use serde::{Deserialize, Serialize};
use anyhow::{Context, Result};
use std::{fs, path::PathBuf};

const SECTION: &str = "picture";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SherexSettings {
    pub borderless: bool,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub frame_generator: String,
    pub frame_generation: String,
    pub frame_rate: u32,
}

impl Default for SherexSettings {
    fn default() -> Self {
        Self {
            borderless: true,
            upscaler: "fsr".into(),
            upscaler_mode: "quality".into(),
            frame_generator: "fsr".into(),
            frame_generation: "off".into(),
            frame_rate: 60,
        }
    }
}

pub fn settings_path() -> Result<PathBuf> {
    let base = directories::BaseDirs::new().context("Não foi possível localizar a pasta LocalAppData do Windows.")?;
    Ok(base.data_local_dir().join("sherex-amd").join("data").join("7952987A").join("settings.ini"))
}

fn load(path: &PathBuf) -> Result<IniFile> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(IniFile::parse(&text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(IniFile::parse("")),
        Err(error) => Err(error).with_context(|| format!("Não foi possível ler {}.", path.display())),
    }
}

pub fn read() -> Result<SherexSettings> {
    let path = settings_path()?;
    let ini = load(&path)?;
    let get = |key: &str| ini.get_in_section(key, SECTION);
    let borderless = ini.get("display_mode").map(|v| v != "windowed").unwrap_or(true);
    Ok(SherexSettings {
        borderless,
        upscaler: get("upscaler").unwrap_or_else(|| "default".into()),
        upscaler_mode: get("upscaler_mode").unwrap_or_else(|| "default".into()),
        frame_generator: get("frame_generator").unwrap_or_else(|| "default".into()),
        frame_generation: get("frame_generation").unwrap_or_else(|| "off".into()),
        frame_rate: get("frame_rate").and_then(|v| v.trim().parse().ok()).unwrap_or(60),
    })
}

pub fn save(settings: &SherexSettings) -> Result<()> {
    let path = settings_path()?;
    let mut ini = load(&path)?;
    ini.remove("display_mode");
    ini.set("display_mode", if settings.borderless { "borderless" } else { "windowed" }, SECTION);
    ini.set("upscaler", &settings.upscaler, SECTION);
    if settings.upscaler.eq_ignore_ascii_case("off") {
        ini.set("frame_generation", "off", SECTION);
    } else {
        if matches!(settings.upscaler.as_str(), "fsr" | "xess") {
            ini.set("upscaler_mode", &settings.upscaler_mode, SECTION);
        }
        let fg = if settings.frame_generation.trim().is_empty() { "off" } else { settings.frame_generation.as_str() };
        ini.set("frame_generation", fg, SECTION);
    }
    crate::external_quick::set(&mut ini, "frame_generator", &settings.frame_generator, SECTION);
    ini.set("frame_rate", &settings.frame_rate.clamp(20, 240).to_string(), SECTION);
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    if path.is_file() {
        let backup = path.with_file_name("settings.ini.bak");
        fs::copy(&path, &backup).context("Não foi possível criar o backup de settings.ini")?;
    }
    crate::integrations::atomic_write(&path, ini.to_text().as_bytes())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_ini_is_empty_but_invalid_utf8_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.ini");
        assert!(load(&path).is_ok());
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), vec![0xff, 0xfe]);
    }
}
