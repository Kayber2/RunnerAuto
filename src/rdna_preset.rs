//! Portable RDNA presets only carry supported keys, never paths or unrelated INI fields.
use super::*;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Portable {
    kind: String,
    pub settings: EnginePreset,
    values: BTreeMap<String, String>,
    resolution: Option<String>,
}

impl Portable {
    pub fn capture(path: &Path, settings: EnginePreset, neural: bool) -> Result<Self> {
        let ini = external_quick::read(path)?;
        let mut values = BTreeMap::new();
        for (key, _, allowed) in vodka_catalog::options(true, neural) {
            match ini.get(key) {
                Some(v) if allowed.contains(&v.as_str()) => {
                    values.insert(key.to_string(), v);
                }
                None => {
                    values.insert(key.to_string(), "default".into());
                }
                _ => {} // Leave unknown values from newer engines untouched.
            }
        }
        let resolution = match fs::read_to_string(path.with_file_name("runnerauto-resolution")) {
            Ok(v) if vodka_catalog::RESOLUTIONS.contains(&v.as_str()) => Some(v),
            Ok(_) => None,
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            kind: "vodka-rdna".into(),
            settings,
            values,
            resolution,
        })
    }
    pub fn validate(&self, neural: bool) -> Result<()> {
        let catalog = vodka_catalog::options(true, neural);
        anyhow::ensure!(
            self.kind == "vodka-rdna"
                && (30..=60).contains(&self.settings.fps_limit)
                && self.settings.fps_limit % 5 == 0
                && self.settings.upscaler != EngineUpscalerMode::Native
                && self
                    .resolution
                    .as_ref()
                    .is_none_or(|v| vodka_catalog::RESOLUTIONS.contains(&v.as_str()))
                && self
                    .values
                    .iter()
                    .all(|(k, v)| catalog.iter().any(|(key, _, choices)| k == key
                        && (v == "default" || choices.contains(&v.as_str())))),
            "RA-RDNA-PRESET"
        );
        Ok(())
    }
    pub fn apply(&self, path: &Path, neural: bool) -> Result<()> {
        self.validate(neural)?;
        let mut ini = external_quick::read(path)?;
        for (key, section, _) in vodka_catalog::options(true, neural) {
            if let Some(v) = self.values.get(key) {
                external_quick::set(&mut ini, key, v, section);
            }
        }
        let resolution = path.with_file_name("runnerauto-resolution");
        let old = match fs::read(&resolution) {
            Ok(v) => Some(v),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        integrations::atomic_write(
            &resolution,
            self.resolution.as_deref().unwrap_or("").as_bytes(),
        )?;
        if let Err(e) = integrations::atomic_write(path, ini.to_text().as_bytes()) {
            if let Some(v) = old {
                integrations::atomic_write(&resolution, &v)?;
            } else {
                fs::remove_file(resolution)?;
            }
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn preset_round_trip_and_validation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.ini");
    fs::write(
        &path,
        "[picture]\nupscaler=fsr\nframe_rate=45\nprivate_key_example=ignored\n",
    )?;
    fs::write(dir.path().join("runnerauto-resolution"), "1920x1080")?;
    let p = Portable::capture(&path, EnginePreset::default(), false)?;
    let text = serde_json::to_string(&p)?;
    assert!(!text.contains("private_key_example"));
    let mut p: Portable = serde_json::from_str(&text)?;
    fs::write(&path, "[picture]\nextra=preserved\n")?;
    p.apply(&path, false)?;
    let ini = external_quick::read(&path)?;
    assert_eq!(ini.get("frame_rate").as_deref(), Some("45"));
    assert_eq!(ini.get("extra").as_deref(), Some("preserved"));
    p.values.insert("upscaler".into(), "dlss".into());
    assert!(p.apply(&path, false).is_err());
    Ok(())
}
