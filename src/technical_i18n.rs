//! Small technical vocabulary fallback for metadata labels that are kept in English upstream.
//! Full sentence descriptions are only shown when the selected locale has a complete entry.

use super::{catalog_translation, UiLocale};

pub(super) fn translate(locale: UiLocale, source: &str) -> Option<String> {
    let code = super::locale_code(locale);
    if locale == UiLocale::En { return None; }

    if let Some(value) = catalog_translation(code, source) {
        return Some(value.to_owned());
    }

    let mut result = String::with_capacity(source.len() + 16);
    let mut word = String::new();
    let mut changed = false;
    let flush = |word: &mut String, result: &mut String, changed: &mut bool| {
        if word.is_empty() { return; }
        append_word(code, word, result, changed);
        word.clear();
    };
    for ch in source.chars() {
        if ch.is_alphanumeric() || (ch == '-' && !word.is_empty()) {
            word.push(ch);
        } else if ch == '\'' || ch == '’' {
            // English possessives do not belong in the translated display label.
            flush(&mut word, &mut result, &mut changed);
        } else {
            flush(&mut word, &mut result, &mut changed);
            result.push(ch);
        }
    }
    flush(&mut word, &mut result, &mut changed);
    if changed {
        Some(result)
    } else {
        None
    }
}

fn append_word(code: &str, word: &str, result: &mut String, changed: &mut bool) {
    let token = word.to_lowercase();
    // These grammatical connectors are omitted in compact technical labels.
    // Full sentences are never token-translated; they require an exact catalog entry.
    if matches!(token.as_str(), "and" | "a" | "an" | "the" | "of" | "to" | "on" | "through" | "as" | "while" | "for" | "in" | "s") {
        *changed = true;
        return;
    }
    if word.chars().all(|c| c.is_ascii_digit()) {
        result.push_str(word);
        return;
    }
    if let Some(value) = catalog_translation(code, word) {
        result.push_str(value);
        *changed = true;
        return;
    }
    // Some upstream labels use hyphenated compounds that have no exact dictionary entry.
    if word.contains('-') {
        let mut all_parts_known = true;
        let mut translated = String::new();
        for (index, part) in word.split('-').enumerate() {
            if index > 0 { translated.push('-'); }
            if part.is_empty() { continue; }
            if matches!(part.to_lowercase().as_str(), "and" | "a" | "the" | "of" | "to" | "on") {
                continue;
            }
            if let Some(value) = catalog_translation(code, part) {
                translated.push_str(value);
            } else {
                all_parts_known = false;
                break;
            }
        }
        if all_parts_known {
            result.push_str(&translated);
            *changed = true;
            return;
        }
    }
    // Preserve product names/acronyms when upstream has no localized equivalent.
    if matches!(token.as_str(), "dlss" | "fsr" | "xess" | "amd" | "nvidia" | "nvapi" | "cpu" | "vram" | "cvv" | "hdr" | "hdr10" | "hud" | "ps5" | "gpu" | "d3d12" | "rtx" | "mfg" | "darner" | "taa" | "taa2" | "f9" | "f7" | "r2" | "dualsense" | "reflex" | "fps" | "bvh" | "lod" | "mip" | "msaa" | "pom" | "rt" | "slod1" | "slod2" | "slod3" | "slod4" | "ssr" | "ssro" | "vrs" | "deepsurface" | "raymarch" | "alpha" | "async") {
        result.push_str(word);
        *changed = true;
    } else {
        // An unrecognized word is left intact; the source remains discoverable by its INI key.
        result.push_str(word);
    }
}
