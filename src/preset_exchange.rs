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
        anyhow::ensure!(
            self.payload.as_object().is_some_and(|m| !m.is_empty()),
            "RA-PRESET-DATA-001"
        );
        if self.format != FORMAT_ID {
            bail!("Identificador de formato inválido no preset.");
        }
        // O formato 2 acrescenta metadados de categoria aos presets LARP. Os campos novos
        // têm defaults no payload, portanto documentos v1 continuam importáveis.
        if !(1..=SCHEMA_VERSION).contains(&self.schema_version) {
            bail!(
                "Versão de formato incompatível: {}. Versões aceitas: 1 a {}.",
                self.schema_version,
                SCHEMA_VERSION
            );
        }
        if self.runnerauto_version.trim().is_empty()
            || self.runnerauto_version.len() > 64
            || self.exported_at.trim().is_empty()
            || chrono::DateTime::parse_from_rfc3339(&self.exported_at).is_err()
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
        let bytes =
            serde_json::to_vec_pretty(self).context("Não foi possível serializar o preset JSON")?;
        if bytes.len() > MAX_DOCUMENT_BYTES {
            bail!("O preset excede o limite de 2 MB.");
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_DOCUMENT_BYTES {
            bail!("O arquivo está vazio ou excede o limite de 2 MB.");
        }
        unique_keys(bytes)?;
        let document: Self = serde_json::from_slice(bytes)
            .context("O arquivo não contém um preset JSON válido do RunnerAuto")?;
        document.validate_metadata()?;
        Ok(document)
    }

    pub fn validate_target(
        &self,
        port_id: &str,
        port_name: &str,
        release_version: &str,
    ) -> Result<()> {
        self.validate_metadata()?;
        if self.port.id != port_id {
            bail!(
                "O ID do projeto não corresponde. Arquivo: '{}'; instalado: '{}'.",
                self.port.id,
                port_id
            );
        }
        if self.port.name != port_name {
            bail!(
                "O nome do projeto não corresponde. Arquivo: '{}'; instalado: '{}'.",
                self.port.name,
                port_name
            );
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

    #[test]
    fn rejects_duplicate_nested_keys_empty_payload_and_disguised_files() {
        assert!(unique_keys(br#"{"a":[{"key":1,"ke\u0079":2}]}"#).is_err());
        for value in [json!({}), json!(null), json!([]), json!("fake")] {
            let mut doc = sample();
            doc.payload = value;
            assert!(PresetDocument::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
        }
        let dir = tempfile::tempdir().unwrap();
        for ext in ["txt", "JSON"] {
            let path = dir.path().join(format!("preset.{ext}"));
            std::fs::write(&path, sample().encode().unwrap()).unwrap();
            assert_eq!(read_json(&path).is_ok(), ext == "JSON");
        }
    }

    fn sample() -> PresetDocument {
        PresetDocument::new(
            "larpcity/larp",
            "LarpCity",
            "v1.2.4",
            json!({"kind":"test"}),
        )
    }

    #[test]
    fn round_trip_and_identity_validation() {
        let document = sample();
        let encoded = document.encode().unwrap();
        let decoded = PresetDocument::decode(&encoded).unwrap();
        assert!(decoded
            .validate_target("larpcity/larp", "LarpCity", "v1.2.4")
            .is_ok());
    }

    #[test]
    fn rejects_other_port_name_or_release() {
        let document = sample();
        assert!(document
            .validate_target("larpcity/larp", "LarpCity Neo", "v1.2.4")
            .is_err());
        assert!(document
            .validate_target("larpcity/larp", "LarpCity", "v1.2.5")
            .is_err());
        assert!(document
            .validate_target("iceboerg00/larp-amd", "LarpCity", "v1.2.4")
            .is_err());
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
        assert!(document
            .validate_target("larpcity/larp", "larpcity", "v1.2.4")
            .is_err());
        assert!(document
            .validate_target("larpcity/larp", "LarpCity", "V1.2.4")
            .is_err());
    }
}

// serde_json::Value normally keeps the last occurrence of a repeated key.
// Check the input stream before building any dynamic payload, including bundles.
pub(super) fn unique_keys(bytes: &[u8]) -> Result<()> {
    use serde::de::{self, MapAccess, SeqAccess, Visitor};
    struct Checked;
    impl<'de> Deserialize<'de> for Checked {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_any(Checked)
        }
    }
    impl<'de> Visitor<'de> for Checked {
        type Value = Checked;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("JSON")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Checked, M::Error> {
            let mut keys = std::collections::HashSet::new();
            while let Some(key) = map.next_key::<String>()? {
                if !keys.insert(key) {
                    return Err(de::Error::custom("RA-PRESET-KEY-001"));
                }
                map.next_value::<Checked>()?;
            }
            Ok(self)
        }
        fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Checked, S::Error> {
            while seq.next_element::<Checked>()?.is_some() {}
            Ok(self)
        }
        fn visit_unit<E>(self) -> Result<Checked, E> {
            Ok(self)
        }
        fn visit_bool<E>(self, _: bool) -> Result<Checked, E> {
            Ok(self)
        }
        fn visit_i64<E>(self, _: i64) -> Result<Checked, E> {
            Ok(self)
        }
        fn visit_u64<E>(self, _: u64) -> Result<Checked, E> {
            Ok(self)
        }
        fn visit_f64<E>(self, _: f64) -> Result<Checked, E> {
            Ok(self)
        }
        fn visit_str<E>(self, _: &str) -> Result<Checked, E> {
            Ok(self)
        }
    }
    serde_json::from_slice::<Checked>(bytes)?;
    Ok(())
}

pub(super) fn read_json(path: &std::path::Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(path)?;
    anyhow::ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            && meta.is_file()
            && (1..=MAX_DOCUMENT_BYTES as u64).contains(&meta.len()),
        "RA-PRESET-FILE-001"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        anyhow::ensure!(meta.file_attributes() & 0x400 == 0, "RA-PRESET-FILE-001");
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_DOCUMENT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 == meta.len(), "RA-PRESET-FILE-001");
    Ok(bytes)
}
