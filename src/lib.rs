//! Typed settings catalogs shared by the launcher and offline catalog tools.
//! These definitions are independent of the desktop UI and Windows runtime.
pub mod native_catalog;
pub mod kovak_catalog;
pub mod shadder_catalog;
pub mod sherex_catalog;
pub mod jaxe_catalog;
pub mod minixs_catalog;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_catalogs_export_valid_editor_rows() {
        for entries in [
            jaxe_catalog::entries(), minixs_catalog::entries(), kovak_catalog::entries(),
            sherex_catalog::entries(), shadder_catalog::entries(),
        ] {
            assert!(!entries.is_empty());
            let mut keys = std::collections::HashSet::new();
            for entry in entries {
                assert!(keys.insert((entry.section, entry.persistence_key)), "{}", entry.key);
                assert!(entry.tab < native_catalog::GROUPS.len());
                assert!(!entry.kind.is_empty() && !entry.apply_property.is_empty());
                assert!(!entry.key.is_empty() && !entry.label.is_empty());
                assert!(entry.step.is_none_or(|step| step > 0.0));
                if let (Some(min), Some(max)) = (entry.min, entry.max) {
                    assert!(min <= max);
                }
            }
        }
    }
}
