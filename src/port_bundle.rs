//! Pacotes JSON de múltiplos ports instalados.
//!
//! O bundle transporta identidade, GPU, versão e presets portáveis. Não inclui executáveis,
//! saves, caminhos absolutos, diretórios de instalação nem arquivos do jogo. A aplicação dos
//! presets é feita pelo chamador somente depois da validação de todos os itens.

use crate::{preset_exchange::PresetDocument, GpuVendor};
use anyhow::{bail, Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const FORMAT_ID: &str = "runnerauto.installed-ports";
pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_BUNDLE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_PORTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigurationSource {
    /// O preset é gerenciado pelo RunnerAuto e pode ser validado/aplicado por um adaptador.
    RunnerAuto,
    /// As opções pertencem ao runtime/port e não têm formato de preset portátil validado.
    #[serde(alias = "official_launcher")]
    RuntimeNative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortBundleEntry {
    /// Identificador estável do projeto/upstream, não depende do nome da pasta local.
    pub id: String,
    pub name: String,
    pub release_version: String,
    pub gpu: GpuVendor,
    pub configuration_source: ConfigurationSource,
    /// Ausente somente quando as opções são mantidas pelo runtime/port.
    pub preset: Option<PresetDocument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortBundle {
    pub format: String,
    pub schema_version: u32,
    pub exported_at: String,
    pub runnerauto_version: String,
    pub ports: Vec<PortBundleEntry>,
}

impl PortBundle {
    pub fn new(ports: Vec<PortBundleEntry>) -> Self {
        Self {
            format: FORMAT_ID.to_string(),
            schema_version: SCHEMA_VERSION,
            exported_at: Local::now().to_rfc3339(),
            runnerauto_version: env!("CARGO_PKG_VERSION").to_string(),
            ports,
        }
    }

    fn validate(&self) -> Result<()> {
        if self.format != FORMAT_ID {
            bail!("Identificador de formato do pacote de projetos inválido.");
        }
        if self.schema_version != SCHEMA_VERSION {
            bail!("Versão de pacote não suportada: {}. Versão aceita: {}.", self.schema_version, SCHEMA_VERSION);
        }
        if self.runnerauto_version.trim().is_empty()
            || self.runnerauto_version.len() > 64
            || self.runnerauto_version.chars().any(char::is_control)
            || chrono::DateTime::parse_from_rfc3339(&self.exported_at).is_err()
        {
            bail!("Metadados de exportação do pacote são inválidos.");
        }
        if self.ports.is_empty() || self.ports.len() > MAX_PORTS {
            bail!("O pacote deve conter entre 1 e {} projetos.", MAX_PORTS);
        }

        let mut identities = HashSet::with_capacity(self.ports.len());
        for (index, entry) in self.ports.iter().enumerate() {
            for (label, value) in [
                ("ID", entry.id.as_str()),
                ("nome", entry.name.as_str()),
                ("versão", entry.release_version.as_str()),
            ] {
                if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
                    bail!("O item {} contém metadado de {} inválido.", index + 1, label);
                }
            }
            let identity_key = format!("{}::{}::{:?}", entry.id.to_ascii_lowercase(), entry.release_version.to_ascii_lowercase(), entry.gpu);
            if !identities.insert(identity_key) {
                bail!("O pacote contém o mesmo projeto/release/GPU mais de uma vez: {}.", entry.name);
            }

            match (entry.configuration_source, entry.preset.as_ref()) {
                (ConfigurationSource::RunnerAuto, Some(preset)) => {
                    if preset.port.id != entry.id
                        || preset.port.name != entry.name
                        || preset.port.release_version != entry.release_version
                    {
                        bail!("A identidade do preset no item '{}' não corresponde ao manifesto do pacote.", entry.name);
                    }
                    // Reaproveita o envelope validado dos presets individuais e seu limite próprio.
                    preset.encode().with_context(|| format!("Preset inválido no item '{}'.", entry.name))?;
                }
                (ConfigurationSource::RunnerAuto, None) => {
                    bail!("O item '{}' declara configuração RunnerAuto, mas não contém preset.", entry.name);
                }
                (ConfigurationSource::RuntimeNative, Some(_)) => {
                    bail!("O item '{}' pertence à configuração nativa do runtime e não pode carregar um preset externo.", entry.name);
                }
                (ConfigurationSource::RuntimeNative, None) => {}
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self).context("Não foi possível serializar o pacote JSON de projetos")?;
        if bytes.len() > MAX_BUNDLE_BYTES {
            bail!("O pacote excede o limite de {} MB.", MAX_BUNDLE_BYTES / 1024 / 1024);
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_BUNDLE_BYTES {
            bail!("O arquivo está vazio ou excede o limite de {} MB.", MAX_BUNDLE_BYTES / 1024 / 1024);
        }
        crate::preset_exchange::unique_keys(bytes)?;
        let bundle: Self = serde_json::from_slice(bytes)
            .context("O arquivo não contém um pacote JSON válido de projetos do RunnerAuto")?;
        bundle.validate()?;
        Ok(bundle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset_exchange::PresetDocument;
    use serde_json::json;

    fn sample() -> PortBundle {
        PortBundle::new(vec![PortBundleEntry {
            id: "androtim/minixs".into(),
            name: "MiniXS".into(),
            release_version: "v1.0.0".into(),
            gpu: GpuVendor::Amd,
            configuration_source: ConfigurationSource::RunnerAuto,
            preset: Some(PresetDocument::new(
                "androtim/minixs", "MiniXS", "v1.0.0", json!({"kind":"engine-config"}),
            )),
        }])
    }

    #[test]
    fn bundle_round_trip_preserves_port_identity_and_preset() {
        let encoded = sample().encode().unwrap();
        let decoded = PortBundle::decode(&encoded).unwrap();
        assert_eq!(decoded.ports.len(), 1);
        assert_eq!(decoded.ports[0].id, "androtim/minixs");
        assert_eq!(decoded.ports[0].gpu, GpuVendor::Amd);
    }

    #[test]
    fn rejects_duplicate_project_release_gpu_pairs() {
        let mut bundle = sample();
        let duplicate = bundle.ports[0].clone();
        bundle.ports.push(duplicate);
        assert!(bundle.encode().is_err());
    }

    #[test]
    fn allows_same_project_gpu_when_releases_differ() {
        let mut bundle = sample();
        let mut second_release = bundle.ports[0].clone();
        second_release.release_version = "v2.0.0".into();
        second_release.preset.as_mut().unwrap().port.release_version = "v2.0.0".into();
        bundle.ports.push(second_release);
        assert!(bundle.encode().is_ok());
    }

    #[test]
    fn runtime_native_configuration_cannot_smuggle_a_preset() {
        let mut bundle = sample();
        bundle.ports[0].configuration_source = ConfigurationSource::RuntimeNative;
        assert!(bundle.encode().is_err());
    }

    #[test]
    fn legacy_official_launcher_bundle_value_is_still_readable() {
        let value = r#"{"format":"runnerauto.installed-ports","schema_version":1,"exported_at":"2026-01-01T00:00:00Z","runnerauto_version":"1.0.0","ports":[{"id":"x","name":"X","release_version":"v1","gpu":"Nvidia","configuration_source":"official_launcher","preset":null}]}"#;
        assert!(PortBundle::decode(value.as_bytes()).is_ok());
    }

    #[test]
    fn rejects_unknown_envelope_fields_invalid_schema_and_oversized_files() {
        let mut value = serde_json::to_value(sample()).unwrap();
        value["unexpected"] = json!(true);
        assert!(PortBundle::decode(&serde_json::to_vec(&value).unwrap()).is_err());

        let mut value = serde_json::to_value(sample()).unwrap();
        value["schema_version"] = json!(SCHEMA_VERSION + 1);
        assert!(PortBundle::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        assert!(PortBundle::decode(&vec![b' '; MAX_BUNDLE_BYTES + 1]).is_err());
    }

    #[test]
    fn launcher_owned_projects_are_exportable_as_identity_only_entries() {
        let bundle = PortBundle::new(vec![PortBundleEntry {
            id: "shadder6/shadder".into(),
            name: "SHADDER".into(),
            release_version: "v1".into(),
            gpu: GpuVendor::Nvidia,
            configuration_source: ConfigurationSource::RuntimeNative,
            preset: None,
        }]);
        assert!(PortBundle::decode(&bundle.encode().unwrap()).is_ok());
    }
}
