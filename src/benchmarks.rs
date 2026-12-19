//! Referências históricas mantidas em classificação separada das sessões locais.
//!
//! Fonte atual: `data/benchmarks.json`, embutido no executável durante a compilação.
//! O parser aceita o mesmo JSON vindo de uma futura API (`parse_catalog`), mantendo o
//! formato estável e separado da interface. Atualizações manuais exigem editar o JSON
//! e reconstruir o aplicativo.

use serde::Deserialize;
use std::sync::OnceLock;

const EMBEDDED_BENCHMARKS: &str = include_str!("../data/benchmarks.json");

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum BenchmarkValue {
    Number(f64),
    Text(String),
}

impl BenchmarkValue {
    /// Formata o valor sem alterar textos de origem como `N/A` e faixas de memória.
    pub fn display(&self) -> String {
        match self {
            Self::Number(value) if (value.fract()).abs() < 0.000_001 => format!("{value:.0}"),
            Self::Number(value) => format!("{value:.1}"),
            Self::Text(value) => value.clone(),
        }
    }

}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BenchmarkMemory {
    pub vram: String,
    pub ram: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProjectBenchmark {
    pub name: String,
    #[serde(rename = "avgFps")]
    pub avg_fps: BenchmarkValue,
    pub stability: BenchmarkValue,
    pub graphics: BenchmarkValue,
    pub story: BenchmarkValue,
    #[serde(default)]
    pub playability: Option<BenchmarkValue>,
    #[serde(default)]
    pub version: Option<String>,
    pub memory: BenchmarkMemory,
    /// Procedência do conjunto de métricas; relatos não verificados nunca são apresentados como dados oficiais.
    #[serde(default, rename = "metricEvidence")]
    pub metric_evidence: Option<String>,
    /// Nota sobre a origem e a confiabilidade das métricas, quando fornecida.
    #[serde(default, rename = "metricNote")]
    pub metric_note: Option<String>,
}

/// Parser comum para o JSON embutido hoje e para uma resposta de API no futuro.
pub fn parse_catalog(json: &str) -> Result<Vec<ProjectBenchmark>, serde_json::Error> {
    serde_json::from_str(json)
}

static EMBEDDED_CATALOG: OnceLock<Result<Vec<ProjectBenchmark>, String>> = OnceLock::new();

pub fn catalog() -> Result<&'static [ProjectBenchmark], &'static str> {
    match EMBEDDED_CATALOG.get_or_init(|| {
        parse_catalog(EMBEDDED_BENCHMARKS).map_err(|error| error.to_string())
    }) {
        Ok(entries) => Ok(entries.as_slice()),
        Err(error) => Err(error.as_str()),
    }
}

pub fn find(name: &str) -> Result<Option<&'static ProjectBenchmark>, &'static str> {
    Ok(catalog()?.iter().find(|entry| entry.name.eq_ignore_ascii_case(name)))
}

#[cfg(test)]
mod tests {
    use super::{catalog, find, parse_catalog, BenchmarkValue};

    #[test]
    fn embedded_catalog_contains_all_registered_projects() {
        let entries = catalog().expect("benchmarks.json deve ser válido");
        assert_eq!(entries.len(), crate::HomeProjectCard::ALL.len());
        for expected in [
            "LarpCity",
            "LarpCity Neo",
            "Larp AMD",
            "Larp Zer0 AMD",
            "MiniXS",
            "VODKA",
            "VODKA RDNA",
            "Sherex AMD",
            "Jaxe",
            "Project-Kovak",
            "Radeon City", "Clancy",
            "SHADDER",
        ] {
            assert!(entries.iter().any(|entry| entry.name.eq_ignore_ascii_case(expected)), "projeto ausente: {expected}");
        }
    }

    #[test]
    fn mixed_numeric_and_text_values_are_preserved() {
        let entries = catalog().expect("benchmarks.json deve ser válido");
        let neo = entries.iter().find(|entry| entry.name == "LarpCity Neo").unwrap();
        assert_eq!(neo.avg_fps, BenchmarkValue::Number(28.0));
        assert_eq!(neo.stability, BenchmarkValue::Text("N/A".to_string()));
        let jaxe = entries.iter().find(|entry| entry.name == "Jaxe").unwrap();
        assert_eq!(jaxe.avg_fps.display(), "51");
        assert_eq!(jaxe.memory.vram, "10.2 GB");
    }

    #[test]
    fn supplied_metrics_and_optional_fields_are_preserved() {
        let kovak = find("Project-Kovak").unwrap().unwrap();
        assert_eq!(kovak.avg_fps.display(), "50");
        assert_eq!(kovak.graphics.display(), "93");
        assert_eq!(kovak.story.display(), "95");
        let shadder = find("SHADDER").unwrap().unwrap();
        assert_eq!(shadder.version.as_deref(), Some("v10.0"));
        assert_eq!(shadder.playability.as_ref().unwrap().display(), "93");
        assert_eq!(shadder.memory.ram, "12 GB");
    }

    #[test]
    fn project_lookup_is_case_insensitive() {
        assert_eq!(find("jAxE").unwrap().unwrap().name, "Jaxe");
        assert_eq!(find("projeto inexistente").unwrap(), None);
    }

    #[test]
    fn parser_can_accept_future_api_json_with_the_same_schema() {
        let json = r#"[{"name":"Port Demo","avgFps":31.5,"stability":90,"graphics":"N/A","story":100,"memory":{"vram":"8 GB","ram":"16 GB"}}]"#;
        let parsed = parse_catalog(json).unwrap();
        assert_eq!(parsed[0].avg_fps.display(), "31.5");
        assert_eq!(parsed[0].graphics.display(), "N/A");
    }
}

// Keep the original catalog intact, including entries without a numeric FPS.
pub(crate) fn historical_rank() -> &'static [(String, f64)] {
    static ROWS: OnceLock<Vec<(String, f64)>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut rows = Vec::new();
        if let Ok(entries) = catalog() {
            for entry in entries {
                if let Ok(fps) = entry.avg_fps.display().trim().parse::<f64>() {
                    if fps.is_finite() && fps > 0.0 {
                        rows.push((entry.name.clone(), fps));
                    }
                }
            }
        }
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows
    })
}

#[test]
fn historical_rows_are_ordered_and_numeric() {
    let rows = historical_rank();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.1.is_finite() && r.1 > 0.0));
    assert!(rows.windows(2).all(|pair| pair[0].1 >= pair[1].1));
}
