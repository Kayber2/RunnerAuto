//! Formato portável de presets do RunnerAuto.
//!
//! O documento contém somente configurações do port. Nunca inclui caminhos locais, saves,
//! executáveis ou dados pessoais. A identidade (ID, nome e release) é validada antes da leitura
//! do payload específico de cada port.

use anyhow::{bail, Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FORMAT_ID: &str = "runnerauto.port-preset";
pub const SCHEMA_VERSION: u32 = 2;
pub const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortIdentity {
    pub id: String,
    pub name: String,
    pub release_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetDocument {
    pub format: String,
    pub schema_version: u32,
    pub port: PortIdentity,
    pub exported_at: String,
    pub runnerauto_version: String,
    pub payload: Value,
}

impl PresetDocument {
    pub fn new(port_id: &str, port_name: &str, release_version: &str, payload: Value) -> Self {
        Self {
            format: FORMAT_ID.to_string(),
            schema_version: SCHEMA_VERSION,
            port: PortIdentity {
                id: port_id.to_string(),
                name: port_name.to_string(),
                release_version: release_version.to_string(),
            },
            exported_at: Local::now().to_rfc3339(),
            runnerauto_version: env!("CARGO_PKG_VERSION").to_string(),
            payload,
        }
    }

    fn validate_metadata(&self) -> Result<()> {
        if self.format != FORMAT_ID {
            bail!("Identificador de formato inválido no preset.");
        }
        // O formato 2 acrescenta metadados de categoria aos presets LARP. Os campos novos
        // têm defaults no payload, portanto documentos v1 continuam importáveis.
        if !(1..=SCHEMA_VERSION).contains(&self.schema_version) {
            bail!("Versão de formato incompatível: {}. Versões aceitas: 1 a {}.", self.schema_version, SCHEMA_VERSION);
        }
        if self.runnerauto_version.trim().is_empty() || self.runnerauto_version.len() > 64
            || self.exported_at.trim().is_empty() || chrono::DateTime::parse_from_rfc3339(&self.exported_at).is_err()
        {
            bail!("Metadados de exportação inválidos no preset.");
        }
        for (label, value) in [
            ("ID", self.port.id.as_str()),
            ("nome", self.port.name.as_str()),
            ("release", self.port.release_version.as_str()),
        ] {
            if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
                bail!("Metadado de {label} inválido no preset.");
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate_metadata()?;
        let bytes = serde_json::to_vec_pretty(self).context("Não foi possível serializar o preset JSON")?;
        if bytes.len() > MAX_DOCUMENT_BYTES {
            bail!("O preset excede o limite de 2 MB.");
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_DOCUMENT_BYTES {
            bail!("O arquivo está vazio ou excede o limite de 2 MB.");
        }
        let document: Self = serde_json::from_slice(bytes).context("O arquivo não contém um preset JSON válido do RunnerAuto")?;
        document.validate_metadata()?;
        Ok(document)
    }

    pub fn validate_target(&self, port_id: &str, port_name: &str, release_version: &str) -> Result<()> {
        if self.port.id != port_id {
            bail!("O ID do projeto não corresponde. Arquivo: '{}'; instalado: '{}'.", self.port.id, port_id);
        }
        if self.port.name != port_name {
            bail!("O nome do projeto não corresponde. Arquivo: '{}'; instalado: '{}'.", self.port.name, port_name);
        }
        if self.port.release_version != release_version {
            bail!("A versão da release não corresponde. Arquivo: '{}'; instalada: '{}'. Atualize o projeto ou use um preset da mesma release.", self.port.release_version, release_version);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> PresetDocument {
        PresetDocument::new("larpcity/larp", "LarpCity", "v1.2.4", json!({"kind":"test"}))
    }

    #[test]
    fn round_trip_and_identity_validation() {
        let document = sample();
        let encoded = document.encode().unwrap();
        let decoded = PresetDocument::decode(&encoded).unwrap();
        assert!(decoded.validate_target("larpcity/larp", "LarpCity", "v1.2.4").is_ok());
    }

    #[test]
    fn rejects_other_port_name_or_release() {
        let document = sample();
        assert!(document.validate_target("larpcity/larp", "LarpCity Neo", "v1.2.4").is_err());
        assert!(document.validate_target("larpcity/larp", "LarpCity", "v1.2.5").is_err());
        assert!(document.validate_target("iceboerg00/larp-amd", "LarpCity", "v1.2.4").is_err());
    }

    #[test]
    fn rejects_wrong_format_and_oversized_data() {
        assert!(PresetDocument::decode(br#"{"format":"other","schema_version":1}"#).is_err());
        assert!(PresetDocument::decode(&vec![b' '; MAX_DOCUMENT_BYTES + 1]).is_err());
    }

    #[test]
    fn rejects_unknown_envelope_fields_and_invalid_export_metadata() {
        let document = sample();
        let mut value = serde_json::to_value(document).unwrap();
        value["unexpected"] = json!(true);
        assert!(PresetDocument::decode(&serde_json::to_vec(&value).unwrap()).is_err());

        let mut document = sample();
        document.exported_at = "not-a-date".to_string();
        let raw = serde_json::to_vec(&document).unwrap();
        assert!(PresetDocument::decode(&raw).is_err());
        assert!(document.encode().is_err());
    }

    #[test]
    fn accepts_legacy_schema_v1_and_current_schema_v2() {
        let document = sample();
        let mut legacy = serde_json::to_value(&document).unwrap();
        legacy["schema_version"] = json!(1);
        assert!(PresetDocument::decode(&serde_json::to_vec(&legacy).unwrap()).is_ok());

        let mut unsupported = serde_json::to_value(&document).unwrap();
        unsupported["schema_version"] = json!(SCHEMA_VERSION + 1);
        assert!(PresetDocument::decode(&serde_json::to_vec(&unsupported).unwrap()).is_err());
    }

    #[test]
    fn port_identity_is_exact_and_case_sensitive() {
        let document = sample();
        assert!(document.validate_target("larpcity/larp", "larpcity", "v1.2.4").is_err());
        assert!(document.validate_target("larpcity/larp", "LarpCity", "V1.2.4").is_err());
    }
}
