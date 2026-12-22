//! Portable snapshots of the settings exposed by the native INI editors.
//! A missing local override is represented by "default", never written literally.
use super::*;
use anyhow::ensure;
use serde_json::Value;
use std::collections::BTreeMap;
use HomeProjectCard::{Jaxe, MiniXs, ProjectKovak, Shadder, SherexAmd, Vodka};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    kind: String,
    console: EngineConsoleMode,
    settings: BTreeMap<String, String>,
}

fn catalog(project: HomeProjectCard) -> Result<Vec<native_catalog::Entry>> {
    match project {
        ProjectKovak => Ok(kovak_catalog::entries()),
        Shadder => Ok(shadder_catalog::entries()),
        MiniXs => Ok(minixs_catalog::entries()),
        Jaxe => Ok(jaxe_catalog::entries()),
        SherexAmd => Ok(sherex_catalog::entries()),
        Vodka => Ok(vodka_catalog::options(false, false)
            .into_iter()
            .map(|(key, section, values)| native_catalog::Entry {
                key,
                persistence_key: key,
                section,
                options: values.to_vec(),
                tab: native_catalog::group(key, section == "untested"),
                label: key,
                description: "",
                kind: "Choice".into(),
                default: None,
                min: None,
                max: None,
                step: None,
                apply_property: String::new(),
                environment: None,
            })
            .collect()),
        _ => bail!("RA-PRESET-PROJECT"),
    }
}

impl Portable {
    fn validate(&self, project: HomeProjectCard, caps: GpuCaps) -> Result<()> {
        let entries = catalog(project)?;
        ensure!(
            self.kind
                == project_registry::get(project)
                    .context("RA-PRESET-PROJECT")?
                    .upstream_id,
            "RA-PRESET-PROJECT"
        );
        ensure!(
            project_registry::supports_gpu(project, caps.vendor),
            "RA-PRESET-GPU"
        );
        ensure!(self.settings.len() == entries.len(), "RA-PRESET-DATA-002");
        let get = |key: &str| {
            self.settings
                .get(key)
                .map(String::as_str)
                .context("RA-PRESET-DATA-002")
        };
        let generator = get("frame_generator")?;
        for entry in entries {
            let key = entry.persistence_key;
            let value = get(key)?;
            if value == "default" {
                continue;
            }
            ensure!(entry.options.contains(&value), "RA-PRESET-KEY-002 · {key}");
            ensure!(
                external_quick::allows(project, key, value, generator, caps),
                "RA-PRESET-GPU · {key}"
            );
            if matches!(key, "reflex" | "frame_warp" | "ray_reconstruction") && value != "off" {
                ensure!(caps.vendor == GpuVendor::Nvidia, "RA-PRESET-GPU · {key}");
            }
        }
        if !matches!(get("frame_generation")?, "default" | "off") {
            ensure!(
                !matches!(get("upscaler")?, "off" | "default"),
                "RA-PRESET · frame_generation / upscaler"
            );
        }
        if self
            .settings
            .get("ray_reconstruction")
            .is_some_and(|v| v == "on")
        {
            ensure!(
                get("upscaler")? == "dlss",
                "RA-PRESET · ray_reconstruction / upscaler"
            );
        }
        Ok(())
    }
}

impl RunnerAutoApp {
    fn ini_target(&self, record: &ExternalEngineInstallation, write: bool) -> Result<Target> {
        ensure!(
            matches!(
                record.project,
                ProjectKovak | Shadder | MiniXs | Vodka | SherexAmd | Jaxe
            ) && external_engine_installation_files_exist(record),
            "RA-PRESET-PROJECT"
        );
        let caps = self.caps_for(external_engine_record_gpu(record).unwrap_or(self.gpu.vendor));
        let t = Target::external_mode(&self.config.install_root, record, caps, true)?;
        if write {
            if let Some(key) = t.blocked {
                bail!("{}", i18n::ui_text(self.locale, key));
            }
        }
        for parent in t.path.ancestors().skip(1).take(3) {
            if fs::symlink_metadata(parent).is_ok() {
                ensure!(is_plain_layout_directory(parent), "RA-PRESET-FILE-001");
            }
        }
        Ok(t)
    }

    pub(crate) fn capture_native_preset(
        &self,
        record: &ExternalEngineInstallation,
    ) -> Result<Value> {
        let t = self.ini_target(record, false)?;
        let source = read_source(&t.path, self.locale)?.unwrap_or_default();
        let ini = IniFile::parse(&source);
        let settings = catalog(t.project)?
            .into_iter()
            .map(|entry| {
                let key = entry.persistence_key;
                (
                    key.to_string(),
                    ini.get(key).unwrap_or_else(|| "default".to_owned()),
                )
            })
            .collect();
        let doc = Portable {
            kind: project_registry::get(t.project)
                .context("RA-PRESET-PROJECT")?
                .upstream_id
                .to_owned(),
            console: self.config.engine_console(t.project),
            settings,
        };
        doc.validate(t.project, t.caps)?;
        Ok(serde_json::to_value(doc)?)
    }

    fn checked_native(
        &self,
        record: &ExternalEngineInstallation,
        value: &Value,
    ) -> Result<(Target, Portable)> {
        let doc: Portable = serde_json::from_value(value.clone())?;
        let t = self.ini_target(record, true)?;
        doc.validate(t.project, t.caps)?;
        read_source(&t.path, self.locale)?;
        Ok((t, doc))
    }

    pub(crate) fn validate_native_preset(
        &self,
        record: &ExternalEngineInstallation,
        value: &Value,
    ) -> Result<PathBuf> {
        Ok(self.checked_native(record, value)?.0.path)
    }

    pub(crate) fn apply_native_preset(
        &mut self,
        record: &ExternalEngineInstallation,
        value: &Value,
        persist: Option<fn(&UserConfig) -> Result<()>>,
    ) -> Result<()> {
        let (t, doc) = self.checked_native(record, value)?;
        let before = read_source(&t.path, self.locale)?;
        let mut ini = IniFile::parse(before.as_deref().unwrap_or_default());
        let mut changed = false;
        for entry in catalog(t.project)? {
            let key = entry.persistence_key;
            let value = &doc.settings[key];
            if ini.get(key).as_deref() != (value != "default").then_some(value.as_str()) {
                external_quick::set(&mut ini, key, value, entry.section);
                changed = true;
            }
        }
        let next = ini.to_text();
        let mut writes = Vec::new();
        if changed {
            writes.push((t.path.clone(), before, next));
        }
        if matches!(t.project, MiniXs | Vodka) && changed {
            let marker = t.path.with_file_name("runnerauto-native-settings");
            let old = read_source(&marker, self.locale)?;
            writes.push((marker, old, "native".to_string()));
        }
        commit(&writes, &t.backup_dir, self.locale)?;
        let prior_console = self.config.engine_console(t.project);
        self.config.set_engine_console(t.project, doc.console);
        if let Some(save) = persist {
            if let Err(error) = save(&self.config) {
                self.config.set_engine_console(t.project, prior_console);
                for (path, old, new) in writes.into_iter().rev() {
                    if let Some(original) = old {
                        commit(&[(path, Some(new), original)], &t.backup_dir, self.locale)
                            .with_context(|| format!("RA-PRESET-ROLLBACK · {error}"))?;
                    } else {
                        ensure!(
                            read_source(&path, self.locale)? == Some(new),
                            "RA-PRESET-ROLLBACK · {error}"
                        );
                        fs::remove_file(path).context("RA-PRESET-ROLLBACK")?;
                    }
                }
                return Err(error);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn install(
        app: &mut RunnerAutoApp,
        project: HomeProjectCard,
        version: &str,
    ) -> Result<(LibraryTarget, PathBuf)> {
        let root = &app.config.install_root;
        let integration = project_registry::get(project).unwrap();
        let path = root
            .join("Ports/AMD")
            .join(integration.install_folder)
            .join(version);
        fs::create_dir_all(path.join("data").join(SAVE_PROFILE))?;
        let executable = path.join(integration.executable);
        fs::write(&executable, [])?;
        let r = ExternalEngineInstallation {
            project,
            gpu: Some(GpuVendor::Amd),
            path: path.clone(),
            executable,
            version: version.into(),
            linked: false,
            game_executable: None,
            game_dir: None,
            installed_at: String::new(),
        };
        let ini = external_quick::settings_path(root, &r, GpuVendor::Amd)?;
        ensure!(
            ini.starts_with(root),
            "Tests require an isolated KOVAK_DATA_DIR"
        );
        fs::create_dir_all(ini.parent().unwrap())?;
        fs::write(&ini,"[picture]\nframe_rate = 60\nupscaler = fsr\nframe_generator = fsr\nframe_generation = 2x\n[untested]\nrt_dynamic_shadows = on\n")?;
        app.config.external_engine_installations.push(r);
        app.config
            .set_engine_console(project, EngineConsoleMode::SeriesX);
        Ok((LibraryTarget::ExternalEngine(path), ini))
    }

    #[test]
    fn native_export_import_and_rejection() -> Result<()> {
        let temp = tempfile::tempdir()?;
        // Discovery runs during construction, even with bootstrap disabled.
        let config = UserConfig {
            install_root: temp.path().into(),
            ..UserConfig::default()
        };
        let mut app = RunnerAutoApp::new_with_config(&egui::Context::default(), config, false);
        assert!(app.config.external_engine_installations.is_empty());
        let mut bundle = vec![];
        for project in [ProjectKovak, Shadder] {
            let (target, path) = install(&mut app, project, "test-release")?;
            let document = app.build_preset_document(&target)?;
            let doc = PresetDocument::decode(&document.encode()?)?;
            let fields = doc.payload["settings"].as_object().unwrap();
            eprintln!("{project:?} {} keys", fields.len());
            assert_eq!(fields.len(), catalog(project)?.len());
            assert!(!fields.contains_key("resolution"));
            assert_eq!(fields["rt_dynamic_shadows"], "on");
            assert_eq!(fields["frame_rate"], "60");
            let entry = app.port_bundle_entry_for_target(&target)?;
            assert!(entry.preset.is_some());
            bundle.push(entry);
            let original="[picture]\n; keep\nframe_rate = 30\nresolution = 3840x2160\nprivate_option = keep\ndraw_scale = 50%\n";
            fs::write(&path, original)?;
            app.config
                .set_engine_console(project, EngineConsoleMode::SeriesS);
            for (key, value) in [
                ("frame_rate", json!("999")),
                ("frame_rate", json!(60)),
                ("frame_rate", json!("60\nextra = 1")),
                ("upscaler", json!("dlss")),
                ("upscaler", json!("off")),
                ("frame_generation", json!("4x")),
                ("reflex", json!("boost")),
                ("texture_detail", json!(null)),
            ] {
                let mut bad = doc.clone();
                bad.payload["settings"][key] = value;
                assert!(
                    app.apply_preset_document_with_persistence(&target, &bad, false)
                        .is_err(),
                    "{key}"
                );
                assert_eq!(fs::read_to_string(&path)?, original);
            }
            for key in ["console", "settings", "kind"] {
                let mut bad = doc.clone();
                bad.payload.as_object_mut().unwrap().remove(key);
                assert!(app.validate_preset_payload(&target, &bad).is_err());
            }
            let mut bad = doc.clone();
            bad.payload["settings"]
                .as_object_mut()
                .unwrap()
                .remove("frame_rate");
            bad.payload["settings"]["resolution"] = json!("1920x1080");
            assert!(app.validate_preset_payload(&target, &bad).is_err());
            let mut bad = doc.clone();
            bad.port.release_version = "other".into();
            assert!(app.validate_preset_payload(&target, &bad).is_err());
            assert_eq!(
                app.config.engine_console(project),
                EngineConsoleMode::SeriesS
            );
            let record = app
                .config
                .external_engine_installations
                .last()
                .unwrap()
                .clone();
            assert!(app
                .apply_native_preset(
                    &record,
                    &doc.payload,
                    Some(|_| bail!("test: persistence failed"))
                )
                .is_err());
            assert_eq!(fs::read_to_string(&path)?, original);
            assert_eq!(
                app.config.engine_console(project),
                EngineConsoleMode::SeriesS
            );
            app.apply_preset_document_with_persistence(&target, &doc, false)?;
            let after = fs::read_to_string(&path)?;
            assert!(
                after.contains("; keep")
                    && after.contains("private_option = keep")
                    && after.contains("resolution = 3840x2160")
            );
            assert!(!after.contains("draw_scale"));
            assert_eq!(app.build_preset_document(&target)?.payload, doc.payload);
            assert_eq!(
                app.config.engine_console(project),
                EngineConsoleMode::SeriesX
            );
            let backups = WalkDir::new(temp.path().join(storage_layout::PRESET_BACKUPS))
                .into_iter()
                .filter_map(Result::ok)
                .filter_map(|e| fs::read(e.path()).ok())
                .filter_map(|b| PresetDocument::decode(&b).ok())
                .collect::<Vec<_>>();
            assert!(backups
                .iter()
                .any(|b| b.port.id == doc.port.id && b.payload["settings"]["frame_rate"] == "30"));
        }
        let decoded = PortBundle::decode(&PortBundle::new(bundle).encode()?)?;
        for (index, entry) in decoded.ports.iter().enumerate() {
            let target = app.resolve_port_bundle_target(entry)?.unwrap();
            let mut other = entry.preset.clone().unwrap();
            app.validate_preset_payload(&target, &other)?;
            other.payload = decoded.ports[1 - index]
                .preset
                .as_ref()
                .unwrap()
                .payload
                .clone();
            assert!(app.validate_preset_payload(&target, &other).is_err());
        }
        Ok(())
    }
    #[test]
    fn every_native_option_matches_its_catalog() -> Result<()> {
        let rtx = GpuCaps::detect(GpuVendor::Nvidia, &["NVIDIA GeForce RTX 5090".into()]);
        for project in [ProjectKovak, Shadder] {
            let entries = catalog(project)?;
            let mut doc = Portable {
                kind: project_registry::get(project).unwrap().upstream_id.into(),
                console: EngineConsoleMode::SeriesS,
                settings: entries
                    .iter()
                    .map(|e| (e.persistence_key.to_owned(), "default".to_owned()))
                    .collect(),
            };
            assert_eq!(doc.settings.len(), entries.len());
            doc.validate(project, rtx)?;
            assert!(doc
                .validate(project, GpuCaps::detect(GpuVendor::Intel, &[]))
                .is_err());
            for entry in entries {
                let key = entry.persistence_key;
                assert!(!entry.options.is_empty(), "{key}");
                if matches!(key, "frame_generation" | "ray_reconstruction") {
                    doc.settings.insert("upscaler".into(), "dlss".into());
                    doc.settings.insert("frame_generator".into(), "dlss".into());
                }
                for value in &entry.options {
                    doc.settings.insert(key.into(), value.to_string());
                    doc.validate(project, rtx)
                        .with_context(|| format!("{project:?} {key} {value}"))?;
                }
                doc.settings.insert(key.into(), "not-an-option".into());
                assert!(doc.validate(project, rtx).is_err(), "{key}");
                for k in [key, "upscaler", "frame_generator"] {
                    doc.settings.insert(k.into(), "default".into());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn bundle_restores_first_ini_when_second_backup_fails() -> Result<()> {
        let temp = tempfile::tempdir()?;
        // Discovery runs during construction, even with bootstrap disabled.
        let config = UserConfig {
            install_root: temp.path().into(),
            ..UserConfig::default()
        };
        let mut app = RunnerAutoApp::new_with_config(&egui::Context::default(), config, false);
        assert!(app.config.external_engine_installations.is_empty());
        let mut matched = vec![];
        let mut paths = vec![];
        let initial = "[picture]\nframe_rate = 30\n";
        for project in [ProjectKovak, Shadder] {
            let (target, path) = install(&mut app, project, "test-release")?;
            matched.push((app.port_bundle_entry_for_target(&target)?, target));
            fs::write(&path, initial)?;
            paths.push(path);
            app.config
                .set_engine_console(project, EngineConsoleMode::SeriesS);
        }
        let last = app.config.external_engine_installations.iter()
            .find(|r| r.project == Shadder && r.path.starts_with(temp.path()))
            .context("missing temporary Shadder installation")?;
        let blocked = app.ini_target(last, true)?.backup_dir;
        fs::create_dir_all(blocked.parent().unwrap())?;
        fs::write(blocked, b"blocked")?;
        let pending = PendingPortBundleImport {
            pengvin: None,
            source: temp.path().join("bundle.json"),
            bundle: PortBundle::new(matched.iter().map(|v| v.0.clone()).collect()),
            matched,
            unmatched: vec![],
        };
        assert!(app.apply_port_bundle_import(&pending).is_err());
        let first = app.config.external_engine_installations.iter()
            .find(|r| r.project == ProjectKovak && r.path.starts_with(temp.path()))
            .context("missing temporary ProjectKovak installation")?;
        assert!(app
            .ini_target(first, true)?
            .backup_dir
            .join("RunnerAuto-Auto")
            .is_dir());
        for path in paths {
            assert_eq!(fs::read_to_string(path)?, initial);
        }
        assert_eq!(
            app.config.engine_console(ProjectKovak),
            EngineConsoleMode::SeriesS
        );
        Ok(())
    }
}
