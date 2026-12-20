//! PengVIn 0.3.0. Data provenance and native import limitations in docs/PENGVIN.md.
use super::*;
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    executable: Option<PathBuf>,
    payload: Value,
}

pub(super) fn bases() -> &'static [Value; 4] {
    static DATA: std::sync::OnceLock<[Value; 4]> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        [
            include_str!("../data/pengvin/PengVIn-series_s.json"),
            include_str!("../data/pengvin/PengVIn-series_x.json"),
            include_str!("../data/pengvin/PengVIn-ps5.json"),
            include_str!("../data/pengvin/PengVIn-ps5_pro.json"),
        ]
        .map(|s| serde_json::from_str::<Value>(s).expect("PengVIn JSON")["payload"]["graphics"].clone())
    })
}

pub(super) fn mapped(i: usize, key: &str) -> Option<&'static str> {
    let g = bases().get(i)?;
    match key {
        "texture_detail" => match g["texture_quality"].as_str()? {
            "medium" => Some("1 level down"),
            "high" => Some("full"),
            _ => None,
        },
        "draw_scale" if g["lod_scale"].as_f64() == Some(1.0) => Some("100%"),
        "directional_shadow_quality" => g["sun_shadow_quality"].as_str(),
        "global_illumination_quality"
        | "lighting_quality"
        | "local_shadow_quality"
        | "mirror_quality"
        | "particle_quality"
        | "reflection_quality"
        | "subsurface_scatter_quality"
        | "tessellation"
        | "decal_quality" => g[key].as_str(),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", test))]
mod editor {
    use super::*;
    use crate::preset_exchange::PresetDocument;
    use serde_json::json;

    const SCALE: [&str; 6] = [
        "native",
        "ultra_quality",
        "quality",
        "balanced",
        "performance",
        "ultra_performance",
    ];
    const NAMES: [&str; 4] = ["Series S", "Series X", "PS5", "PS5 Pro"];

    fn valid(data: &Value) -> bool {
        let Some(obj) = data.as_object() else { return false };
        if obj.is_empty() || obj.keys().any(|k| k != "graphics" && k != "display") {
            return false;
        }
        if let Some(g) = obj.get("graphics") {
            let Some(fields) = g.as_object() else { return false };
            if fields.len() != 69
                || !fields
                    .iter()
                    .all(|(k, v)| bases().iter().any(|b| b.get(k) == Some(v)))
            {
                return false;
            }
        }
        if let Some(d) = obj.get("display") {
            if !SCALE.iter().any(|s| *d == json!({"upscaler_quality":s})) {
                return false;
            }
        }
        true
    }

    fn native(data: &Value) -> Result<String> {
        anyhow::ensure!(valid(data), "RA-PENG-001");
        let mut out = String::from("settings = \"pengvin\"\n");
        for section in ["graphics", "display"] {
            if let Some(fields) = data[section].as_object() {
                out.push_str(&format!("\n[{section}]\n"));
                // Only fixed ASCII identifiers and scalar values from the bundled tables.
                for (key, v) in fields {
                    out.push_str(&format!("{key} = {v}\n"));
                }
            }
        }
        Ok(out)
    }

    fn decode(bytes: &[u8]) -> Result<Value> {
        let doc = PresetDocument::decode(bytes)?;
        doc.validate_target("pengvin", "PengVIn", "0.3.0")?;
        anyhow::ensure!(valid(&doc.payload), "RA-PENG-001");
        Ok(doc.payload)
    }

    #[cfg(target_os = "linux")]
    mod linux {
        use super::*;
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        const URL: &str =
            "https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b";

        fn executable(path: &Path) -> Result<PathBuf> {
            let path = path.canonicalize()?;
            let m = path.metadata()?;
            anyhow::ensure!(m.is_file() && m.permissions().mode() & 0o111 != 0, "RA-PENG-002");
            let mut head = [0; 20];
            std::fs::File::open(&path)?.read_exact(&mut head)?;
            anyhow::ensure!(
                &head[..6] == b"\x7fELF\x02\x01" && matches!(head[16], 2 | 3) && head[17..20] == [0, 62, 0],
                "RA-PENG-002"
            );
            Ok(path)
        }

        fn transfer(data: &mut Value, ext: &str, import: bool) -> Result<bool> {
            let dialog = rfd::FileDialog::new().add_filter(ext, &[ext]);
            if import {
                let Some(path) = dialog.pick_file() else {
                    return Ok(false);
                };
                let bytes=crate::preset_exchange::read_json(&path)?;
                let incoming = decode(&bytes)?;
                for (key, v) in incoming.as_object().unwrap() {
                    data[key] = v.clone();
                }
            } else {
                let Some(path) = dialog.set_file_name(format!("PengVIn-preset.{ext}")).save_file() else {
                    return Ok(false);
                };
                anyhow::ensure!(
                    valid(data)
                        && path.extension().and_then(|s| s.to_str()) == Some(ext)
                        && !path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .eq_ignore_ascii_case("config.toml"),
                    "RA-PENG-003"
                );
                let bytes = if ext == "json" {
                    PresetDocument::new("pengvin", "PengVIn", "0.3.0", data.clone()).encode()?
                } else {
                    native(data)?.into_bytes()
                };
                let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                tmp.write_all(&bytes)?;
                tmp.as_file().sync_all()?;
                tmp.persist_noclobber(path)?;
            }
            Ok(true)
        }

        impl RunnerAutoApp {
            pub(crate) fn poll_pengvin(&mut self, ctx: &egui::Context) {
                if let Some(child) = self.pengvin_child.as_mut() {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            self.pengvin_child = None;
                            if !status.success() {
                                self.error_dialog = Some(format!("PengVIn · {status}"));
                            }
                        }
                        Ok(None) => ctx.request_repaint_after(std::time::Duration::from_secs(1)),
                        Err(e) => {
                            self.pengvin_child = None;
                            self.error_dialog = Some(e.to_string());
                        }
                    }
                }
            }

            pub(crate) fn draw_pengvin(&mut self, ui: &mut egui::Ui) {
                let locale = self.locale;
                let pal = self.pal;
                let t = |key: &str| i18n::ui_message(locale, key, &[]);
                let busy = self.working || self.game_workload_active();
                let id = ui.make_persistent_id("pengvin-editor");
                let mut show = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                let mut cfg = self.config.pengvin.clone();
                let mut save = false;
                ui.horizontal_wrapped(|ui| {
                    ui.strong("PengVIn · Linux x86_64");
                    if style::button_dense(ui, &pal, &t("peng.editor"), BtnKind::Secondary, Icon::Gear, true)
                        .clicked()
                    {
                        show = true;
                    }
                    if style::button_dense(ui, &pal, &t("peng.source"), BtnKind::Ghost, Icon::Link, true)
                        .clicked()
                    {
                        if let Err(e) = open_url(URL) {
                            self.error_dialog = Some(e.to_string());
                        }
                    }
                    ui.add_enabled_ui(!busy, |ui| {
                        if style::button_dense(
                            ui,
                            &pal,
                            &t("peng.link"),
                            BtnKind::Secondary,
                            Icon::Folder,
                            true,
                        )
                        .clicked()
                        {
                            if let Some(file) = rfd::FileDialog::new().pick_file() {
                                match executable(&file) {
                                    Ok(path) => {
                                        cfg.executable = Some(path);
                                        save = true;
                                    }
                                    Err(_) => self.error_dialog = Some(t("peng.invalid")),
                                }
                            }
                        }
                    });
                    if let Some(path) = cfg.executable.clone() {
                        if style::button_dense(
                            ui,
                            &pal,
                            &t("peng.folder"),
                            BtnKind::Ghost,
                            Icon::Folder,
                            true,
                        )
                        .on_hover_text(path.display().to_string())
                        .clicked()
                        {
                            if let Some(dir) = path.parent() {
                                if let Err(e) = open_folder(dir) {
                                    self.error_dialog = Some(e.to_string());
                                }
                            }
                        }
                        if style::button_dense(ui, &pal, &t("peng.play"), BtnKind::Success, Icon::Play, !busy)
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            match executable(&path).and_then(|p| {
                                Ok(std::process::Command::new(&p)
                                    .current_dir(p.parent().unwrap())
                                    .spawn()?)
                            }) {
                                Ok(child) => {
                                    self.pengvin_child = Some(child);
                                    ui.ctx().request_repaint();
                                }
                                Err(e) => self.error_dialog = Some(format!("{}\n{e}", t("peng.invalid"))),
                            }
                        }
                        if style::button_dense(
                            ui,
                            &pal,
                            &t("peng.unlink"),
                            BtnKind::Ghost,
                            Icon::Close,
                            !busy,
                        )
                        .clicked()
                        {
                            cfg.executable = None;
                            save = true;
                        }
                    }
                    if self.pengvin_child.is_some() {
                        ui.colored_label(self.pal.success, t("peng.running"));
                    }
                });
                if show {
                    let draft = id.with("draft");
                    let mut data = ui
                        .data(|d| d.get_temp::<Value>(draft))
                        .unwrap_or_else(|| cfg.payload.clone());
                    if !valid(&data) {
                        data = json!({"graphics":bases()[0]});
                    }
                    egui::Window::new(format!("PengVIn 0.3.0 · {}", t("peng.editor")))
                        .id(id.with("window"))
                        .open(&mut show)
                        .default_width(540.0)
                        .vscroll(true)
                        .show(ui.ctx(), |ui| {
                            ui.colored_label(pal.warning, t("peng.warning"));
                            ui.small("PengVIn · GPL-3.0-or-later");
                            ui.separator();
                            ui.strong(t("peng.graphics"));
                            ui.horizontal_wrapped(|ui| {
                                for (i, name) in NAMES.iter().enumerate() {
                                    if ui
                                        .selectable_label(data["graphics"] == bases()[i], *name)
                                        .clicked()
                                    {
                                        data["graphics"] = bases()[i].clone();
                                    }
                                }
                                if ui.button(t("peng.reset")).clicked() {
                                    data = if valid(&cfg.payload) {
                                        cfg.payload.clone()
                                    } else {
                                        json!({"graphics":bases()[0]})
                                    };
                                }
                            });
                            ui.label(t("peng.scale"));
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .selectable_label(data.get("display").is_none(), t("peng.omit"))
                                    .clicked()
                                {
                                    data.as_object_mut().unwrap().remove("display");
                                }
                                for s in SCALE {
                                    if ui
                                        .selectable_label(
                                            data["display"]["upscaler_quality"] == s,
                                            t(&format!("peng.{s}")),
                                        )
                                        .clicked()
                                    {
                                        data["display"] = json!({"upscaler_quality":s});
                                    }
                                }
                            });
                            ui.label(t("peng.scale_note"));
                            if let Some(g) = data.get_mut("graphics").and_then(Value::as_object_mut) {
                                ui.collapsing(t("peng.fields"), |ui| {
                                    egui::Grid::new("peng-fields").striped(true).show(ui, |ui| {
                                        for (key, value) in g.iter_mut() {
                                            ui.monospace(key.as_str());
                                            ui.horizontal_wrapped(|ui| {
                                                for (i, b) in bases().iter().enumerate() {
                                                    let x = &b[key.as_str()];
                                                    if key == "preset"
                                                        || bases()[..i]
                                                            .iter()
                                                            .any(|prev| prev[key.as_str()] == *x)
                                                    {
                                                        continue;
                                                    }
                                                    if ui
                                                        .selectable_label(value == x, x.to_string())
                                                        .clicked()
                                                    {
                                                        *value = x.clone();
                                                    }
                                                }
                                                if key == "preset" {
                                                    ui.monospace(value.to_string());
                                                }
                                            });
                                            ui.end_row();
                                        }
                                    });
                                });
                            }
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                if style::button_dense(
                                    ui,
                                    &pal,
                                    &t("peng.save"),
                                    BtnKind::Success,
                                    Icon::Save,
                                    !busy,
                                )
                                .clicked()
                                {
                                    cfg.payload = data.clone();
                                    save = true;
                                }
                                for (label, ext, import) in [
                                    ("peng.import", "json", true),
                                    ("peng.export", "json", false),
                                    ("peng.toml", "toml", false),
                                ] {
                                    if style::button_dense(
                                        ui,
                                        &pal,
                                        &t(label),
                                        BtnKind::Secondary,
                                        Icon::None,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        match transfer(&mut data, ext, import) {
                                            Ok(true) => {
                                                self.status =
                                                    t(if import { "peng.loaded" } else { "peng.written" })
                                            }
                                            Ok(false) => {}
                                            Err(_) => {
                                                self.error_dialog =
                                                    Some(t(if import { "peng.bad" } else { "peng.output" }))
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    ui.data_mut(|d| {
                        if show {
                            d.insert_temp(draft, data)
                        } else {
                            d.remove::<Value>(draft)
                        }
                    });
                }
                ui.data_mut(|d| d.insert_temp(id, show));
                if save {
                    let old = std::mem::replace(&mut self.config.pengvin, cfg);
                    if let Err(e) = save_config_checked(&self.config) {
                        self.config.pengvin = old;
                        self.error_dialog = Some(e.to_string());
                    } else {
                        self.status = t("peng.saved");
                    }
                }
            }
        }
    }

    #[test]
    fn original_presets_and_scales_are_accepted() {
        for name in ["series_s", "series_x", "ps5", "ps5_pro"]
            .into_iter()
            .map(String::from)
            .chain(SCALE.map(|s| format!("escala_{s}")))
        {
            let file =
                Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("data/pengvin/PengVIn-{name}.json"));
            let payload = decode(&std::fs::read(file).unwrap()).unwrap();
            assert!(native(&payload).unwrap().starts_with("settings = \"pengvin\""));
            let other = PresetDocument::new("pengvin", "PengVIn", "0.3.1", payload)
                .encode()
                .unwrap();
            assert!(decode(&other).is_err());
        }
    }

    #[test]
    fn roundtrip_and_boundaries() {
        for g in bases() {
            for s in SCALE {
                let mut p = json!({"graphics":g,"display":{"upscaler_quality":s}});
                let bytes = PresetDocument::new("pengvin", "PengVIn", "0.3.0", p.clone())
                    .encode()
                    .unwrap();
                assert_eq!(decode(&bytes).unwrap(), p);
                assert!(native(&p).unwrap().contains("[display]"));
                p["graphics"]["lod_scale"] = json!(999);
                assert!(!valid(&p));
            }
        }
        assert!(!valid(&json!({"title":{"console":"series_s"}})));
    }
}
