//! Shared presentation model; native definitions remain independent.
pub const GROUPS: [&str; 6] = ["Display", "Upscaling and frames", "Quality and world", "Effects and camera", "Advanced", "Experimental"];
pub struct Entry {
    pub tab: usize,
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub kind: String,
    pub default: Option<&'static str>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub options: Vec<&'static str>,
    pub persistence_key: &'static str,
    pub section: &'static str,
    pub apply_property: String,
    pub environment: Option<&'static str>,
}
pub fn group(key: &str, experimental: bool) -> usize {
    if experimental { 5 }
    else if key.starts_with("upscaler") || key.starts_with("frame_gen") || matches!(key, "reflex" | "fsr_version" | "anti_lag") { 1 }
    else if key.contains("texture") { 2 }
    else if key.contains("first_person") || key.contains("exposure") || key.starts_with("fov_") { 3 }
    else if matches!(key, "resolution" | "ultrawide" | "frame_rate" | "borderless") { 0 }
    else { 4 }
}
