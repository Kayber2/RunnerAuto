//! RunnerAuto: three supported locales, offline. Catalogs are validated at build time.
use std::collections::HashMap;
use std::sync::OnceLock;
#[path = "technical_i18n.rs"]
mod technical_i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiLocale { PtBr, En, Es }

fn locale_code(locale: UiLocale) -> &'static str {
    match locale { UiLocale::PtBr => "pt-BR", UiLocale::En => "en-US", UiLocale::Es => "es-ES" }
}

type Catalog = HashMap<String, String>;
static PT: OnceLock<Catalog> = OnceLock::new();
static EN: OnceLock<Catalog> = OnceLock::new();
static ES: OnceLock<Catalog> = OnceLock::new();

fn embedded_translation(code: &str, key: &str) -> Option<&'static str> {
    let (slot, json) = match code {
        "pt-BR" => (&PT, include_str!(concat!(env!("OUT_DIR"), "/i18n-pt-BR.json"))),
        "en-US" => (&EN, include_str!(concat!(env!("OUT_DIR"), "/i18n-en-US.json"))),
        "es-ES" => (&ES, include_str!(concat!(env!("OUT_DIR"), "/i18n-es-ES.json"))),
        _ => return None,
    };
    let entries = slot.get_or_init(|| serde_json::from_str(json).expect("validated locale catalog"));
    entries.get(key).map(String::as_str).or_else(|| entries.iter().find_map(|(source, value)| {
        source.eq_ignore_ascii_case(key).then_some(value.as_str())
    }))
}

fn catalog_translation(locale: &str, key: &str) -> Option<&'static str> { embedded_translation(locale, key) }

pub(crate) fn installation_text(locale: UiLocale, key: &'static str) -> &'static str {
    embedded_translation(locale_code(locale), key).unwrap_or(key)
}

fn exact_source(locale: UiLocale, source: &str) -> Option<String> {
    if let Some(value) = catalog_translation(locale_code(locale), source) {
        return Some(value.to_owned());
    }
    None
}

pub(crate) fn ui_text(locale: UiLocale, source: &str) -> String {
    exact_source(locale, source).unwrap_or_else(|| source.to_owned())
}

/// Format a localized sentence using named parameters. Never translate identifiers or paths.
pub(crate) fn ui_message(locale: UiLocale, source: &str, args: &[(&str, &str)]) -> String {
    let template = catalog_translation(locale_code(locale), source).unwrap_or(source);
    let mut text = template.to_owned();
    for (name, value) in args { text = text.replace(&format!("{{{name}}}"), value); }
    text
}

pub(crate) fn translate_source(locale: UiLocale, source: &str) -> Option<String> {
    exact_source(locale, source).or_else(|| technical_i18n::translate(locale, source))
}

/// Never splice word-by-word translations into a sentence. Keep the full original
/// visible until a human-readable translation of the entire sentence is available.
pub(crate) fn translate_description(locale: UiLocale, source: &'static str) -> String {
    if locale == UiLocale::En { return source.to_owned(); }
    exact_source(locale, source).unwrap_or_else(|| source.to_owned())
}

/// Translate human-readable enum values while keeping the original INI/CLI value unchanged.
/// Values such as `off` and `on` are deliberately mapped to complete concepts (Disabled/Enabled)
/// instead of their ambiguous prepositional dictionary entries.
pub(crate) fn translate_option_value(locale: UiLocale, source: &str) -> String {
    let canonical = match source.trim().to_ascii_lowercase().as_str() {
        "off" => "Disabled",
        "on" => "Enabled",
        "default" => "Default",
        "auto" => "Automatic",
        "balanced" => "Balanced",
        "native" => "Native",
        "centered" => "Centered",
        "screen edges" => "Screen edges",
        "1 level down" => "One level lower",
        "2 levels down" => "Two levels lower",
        "full" => "Full detail",
        "always" => "Always",
        "boost" => "Boost",
        "ultra quality" => "Ultra quality",
        "ultra performance" => "Ultra performance",
        "dittosr" => return "DittoSR".into(),
        "ditto" => return "Ditto".into(),
        "mvfg" => return "MVFG".into(),
        "xess" => return "XeSS".into(),
        "fsr"|"dlss"|"cas"|"rcas" => return source.to_ascii_uppercase(),
        _ => source,
    };
    translate_source(locale, canonical).unwrap_or_else(|| source.to_owned())
}

// Existing call sites use explicit contextual translations in all three languages.
pub(crate) fn tr(locale: UiLocale, pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
    match locale { UiLocale::PtBr => pt, UiLocale::En => en, UiLocale::Es => es }
}

#[cfg(test)]
mod requested_localization_tests {
    use super::*;

    #[test]
    fn hardware_storage_and_new_messages_have_exact_translations() {
        let locales = [UiLocale::PtBr, UiLocale::En, UiLocale::Es];
        for locale in locales {
            for key in ["Project + cache", "Project caches", "Free on drive", "Required (≈)",
                "Uses the title's HDR10 output when Windows HDR is enabled. Takes effect on the next start."] {
                let value = embedded_translation(locale_code(locale), key).expect("missing exact translation");
                assert!(!value.is_empty());
                if locale != UiLocale::En { assert_ne!(value, key); }
            }
            let path = r"C:\Games\RunnerAuto\ports\AMD";
            let message = ui_message(locale, "Game folder configured for {project}: {path}", &[("project", "MiniXS"), ("path", path)]);
            assert!(message.contains("MiniXS"));
            assert!(message.contains(path));
            assert!(!message.contains("{project}") && !message.contains("{path}"));
        }
    }
}

pub(crate) fn localized_detail(locale: UiLocale, detail: &str) -> Option<String> {
    let code = locale_code(locale);
    if let Some(text) = embedded_translation(code, detail) {
        return Some(text.to_owned());
    }
    let entries = match locale { UiLocale::PtBr => PT.get(), UiLocale::En => EN.get(), UiLocale::Es => ES.get() }?;
    entries.values().any(|s| s == detail).then(|| detail.to_owned())
}

#[test]
fn localized_operation_messages_preserve_paths_and_context() {
    let path = r"C:\Jogos\São Paulo";
    for (locale, tab, saved) in [(UiLocale::PtBr,"Instalados","Pasta do jogo"),(UiLocale::En,"Installed","Game folder"),(UiLocale::Es,"Instalados","Carpeta del juego")] {
        assert_eq!(ui_text(locale,"navigation.installed"),tab);
        let msg = ui_message(locale,"Game folder set to {path}.",&[("path",path)]);
        assert!(msg.starts_with(saved) && msg.contains(path));
        assert_ne!(ui_text(locale,"bundle.no_applicable_settings"),"bundle.no_applicable_settings");
    }
}
