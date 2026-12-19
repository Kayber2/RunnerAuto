//! Página de edição do `data\7952987A\settings.ini` de uma instalação.
//!
//! A lista de opções vem de `game_settings.rs` (gerada do código do jogo); chaves que o arquivo
//! tem e a tabela não conhece aparecem como texto. Salvar só escreve o que mudou e preserva
//! comentários e ordem do arquivo.

use super::*;
use crate::game_settings::{lookup, GameSetting, GAME_SETTINGS};
use crate::ini::IniFile;
use std::collections::HashMap;
use std::path::Path;

pub struct Row {
    key: String,
    section: String,
    label: String,
    about: String,
    choices: Vec<String>,
    known: bool,
}

pub struct SettingsEditor {
    pub id: String,
    path: PathBuf,
    exists: bool,
    ini: IniFile,
    rows: Vec<Row>,
    /// Valor no disco.
    base: HashMap<String, String>,
    /// Valor no formulário.
    edits: HashMap<String, String>,
    filter: String,
    active_group: String,
    notice: String,
    preset_action: String,
    locale: UiLocale,
}

/// Tradução local para o editor de configurações, espelhando `RunnerAutoApp::tr`.
fn t(locale: UiLocale, pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
    crate::i18n::tr(locale, pt, en, es)
}

fn default_value(row_choices_empty: bool) -> String {
    if row_choices_empty { String::new() } else { "default".to_string() }
}

/// Opções disponíveis tanto no LarpCity quanto no LarpCity Neo.
/// O código do Neo declara HUD placement/scale e NVAPI CVV no catálogo próprio.
const LARPCITY_FAMILY_SETTINGS: &[&str] = &["hud_placement", "hud_scale", "nvapi_cvv"];

/// Opções do catálogo atual do LarpCity principal que ainda não existem no Neo nem no LarpAMD.
const LARPCITY_ONLY_SETTINGS: &[&str] = &[
    "hdr", "hdr_paper_white", "hdr_peak_nits",
    "fov_third_on_foot", "fov_third_vehicle",
    "fov_first_on_foot", "fov_first_vehicle",
];

pub(crate) fn setting_supported_for_project(project: ProjectKind, key: &str) -> bool {
    if LARPCITY_FAMILY_SETTINGS.contains(&key) {
        return matches!(project, ProjectKind::LarpCity | ProjectKind::LarpNeo | ProjectKind::LarpZero);
    }
    if LARPCITY_ONLY_SETTINGS.contains(&key) {
        return matches!(project, ProjectKind::LarpCity | ProjectKind::LarpZero);
    }
    true
}

/// As chaves solicitadas ficam em menus flutuantes, inclusive quando só têm duas alternativas,
/// para manter a mesma apresentação dos demais campos avançados do settings.ini.
const FORCE_COMBO_SETTINGS: &[&str] = &[
    "hud_placement", "hud_scale", "hdr", "hdr_paper_white", "hdr_peak_nits",
    "nvapi_cvv", "fov_third_on_foot", "fov_third_vehicle",
    "fov_first_on_foot", "fov_first_vehicle",
];

fn uses_segmented_selector(key: &str, option_count: usize) -> bool {
    option_count <= 4 && !FORCE_COMBO_SETTINGS.contains(&key)
}

impl SettingsEditor {
    pub fn load(record: &Installation, locale: UiLocale) -> Self {
        let _ = crate::backup::snapshot(record);
        let path = ops::settings_ini_path(record);
        let (exists, ini) = match fs::read(&path) {
            Ok(bytes) => (true, IniFile::parse(&String::from_utf8_lossy(&bytes))),
            Err(_) => (false, IniFile::parse("")),
        };
        let mut rows = Vec::new();
        let mut base = HashMap::new();
        for setting in GAME_SETTINGS.iter().filter(|setting| setting_supported_for_project(record.project, setting.key)) {
            let current = ini.get_in_section(setting.key, setting.section);
            rows.push(Row {
                key: setting.key.to_string(),
                section: setting.section.to_string(),
                label: crate::i18n::translate_source(locale, setting.label).unwrap_or_else(|| setting.label.to_string()),
                about: crate::i18n::translate_description(locale, setting.about),
                choices: setting.choices.iter().map(|c| c.to_string()).collect(),
                known: true,
            });
            base.insert(setting.key.to_string(), current.unwrap_or_else(|| default_value(setting.choices.is_empty())));
        }
        for entry in ini.entries() {
            // Uma chave conhecida globalmente, mas ainda não suportada por este port,
            // permanece visível como campo livre caso já exista no INI do usuário.
            if !base.contains_key(&entry.key) {
                rows.push(Row {
                    key: entry.key.clone(),
                    section: entry.section.clone(),
                    label: entry.key.clone(),
                    about: t(locale, "Opção que o RunnerAuto não conhece. Editada como texto.", "Option RunnerAuto does not know. Edited as text.", "Opción que RunnerAuto no conoce. Se edita como texto.").to_string(),
                    choices: Vec::new(),
                    known: false,
                });
                base.insert(entry.key.clone(), ini.get_in_section(&entry.key, &entry.section).unwrap_or_default());
            }
        }
        let edits = base.clone();
        Self { id: record.id.clone(), path, exists, ini, rows, base, edits, filter: String::new(), active_group: "Tela".to_string(), notice: String::new(), preset_action: "Aplicar preset".to_string(), locale }
    }

    fn dirty_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| self.edits.get(&r.key).map(|v| v.trim()) != self.base.get(&r.key).map(|v| v.trim()))
            .count()
    }

    /// Grava só o que mudou. Mantém um `settings.ini.bak` com o conteúdo anterior.
    pub fn save(&mut self) -> Result<String> {
        let mut ini = self.ini.clone();
        let mut changed = 0usize;
        for row in &self.rows {
            let new = self.edits.get(&row.key).map(|v| v.trim().to_string()).unwrap_or_default();
            let old = self.base.get(&row.key).map(|v| v.trim().to_string()).unwrap_or_default();
            if new == old {
                continue;
            }
            changed += 1;
            if row.choices.is_empty() && new.is_empty() {
                ini.remove_in_section(&row.key, &row.section);
            } else if new == "default" {
                // Ausência representa o padrão original do jogo; não grava um override textual.
                ini.remove_in_section(&row.key, &row.section);
            } else {
                ini.set(&row.key, &new, &row.section);
            }
        }
        if changed == 0 {
            return Ok(t(self.locale, "Nenhuma alteração para salvar.", "Nothing to save.", "No hay cambios que guardar.").to_string());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.path.is_file() {
            let _ = fs::copy(&self.path, self.path.with_extension("ini.bak"));
        }
        fs::write(&self.path, ini.to_text()).with_context(|| format!("Não foi possível gravar {}", self.path.display()))?;
        self.ini = ini;
        self.exists = true;
        for value in self.edits.values_mut() {
            *value = value.trim().to_string();
        }
        self.base = self.edits.clone();
        Ok(t(self.locale, "{n} alteração(ões) salva(s) em {path}", "{n} change(s) saved to {path}", "{n} cambio(s) guardado(s) en {path}")
            .replace("{n}", &changed.to_string())
            .replace("{path}", &self.path.display().to_string()))
    }

    /// Todas as opções conhecidas voltam para `default` (texto livre, para vazio). Chaves desconhecidas ficam.
    pub fn reset_defaults(&mut self) -> Result<String> {
        for row in &self.rows {
            if row.known {
                self.edits.insert(row.key.clone(), default_value(row.choices.is_empty()));
            }
        }
        match self.save()? {
            m if m.starts_with(t(self.locale, "Nenhuma", "Nothing", "No hay")) =>
                Ok(t(self.locale, "As opções já estavam no padrão.", "The options were already at defaults.", "Las opciones ya estaban en los valores predeterminados.").to_string()),
            _ => Ok(t(self.locale, "Padrão restaurado no settings.ini (backup em settings.ini.bak).", "Defaults restored in settings.ini (backup in settings.ini.bak).", "Predeterminados restaurados en settings.ini (copia de seguridad en settings.ini.bak).").to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsPreset {
    Default,
    Low,
    Med,
    High,
    Ultra,
}

impl GraphicsPreset {
    pub fn label(self) -> &'static str {
        match self { Self::Default => "Default", Self::Low => "Low", Self::Med => "Med", Self::High => "High", Self::Ultra => "Ultra" }
    }
}

const SETTINGS_GROUPS: [&str; 9] = [
    "Tela", "Controles", "HUD e Estatísticas", "Memória", "Upscaling", "Quadros",
    "Qualidade", "Sombras", "Texturas",
];

/// Agrupa as chaves reais do projeto por função, independentemente da seção técnica do INI.
pub(crate) fn settings_group(key: &str, source_section: &str) -> &'static str {
    let k = key.to_ascii_lowercase();
    if ["control", "mouse", "keyboard", "gamepad", "controller", "deadzone", "sensitivity", "bind", "vibration"]
        .iter().any(|part| k.contains(*part)) { return "Controles"; }
    if ["hud", "overlay", "stat", "telemetry", "fps_display", "performance_display"]
        .iter().any(|part| k.contains(*part)) { return "HUD e Estatísticas"; }
    if ["memory", "cache", "pipeline", "heap", "budget", "async_compute", "transfer_queues"]
        .iter().any(|part| k.contains(*part)) { return "Memória"; }
    if ["water", "wave", "volumetric"].iter().any(|part| k.contains(*part)) { return "Qualidade"; }
    if k.contains("shadow") || k.contains("shadows") { return "Sombras"; }
    if ["texture", "tex_", "mip", "pom_quality"].iter().any(|part| k.contains(*part)) { return "Texturas"; }
    if ["frame", "fps", "reflex", "antilag", "sync_interval", "desired_fps", "vsync"]
        .iter().any(|part| k.contains(*part)) { return "Quadros"; }
    if ["upscal", "scaling", "taa", "sharpen", "antialias", "aa_"].iter().any(|part| k.contains(*part)) { return "Upscaling"; }
    if ["resolution", "language", "borderless", "exposure", "gamma", "window", "display", "monitor"]
        .iter().any(|part| k.contains(*part)) || source_section == "picture" { return "Tela"; }
    if source_section == "layer" && (k.contains("pipeline") || k.contains("cache")) { return "Memória"; }
    "Qualidade"
}

/// Rótulo de exibição de um grupo; as comparações de agrupamento usam o nome em português.
fn group_label(group: &str, locale: UiLocale) -> &'static str {
    match group {
        "Tela" => t(locale, "Tela", "Display", "Pantalla"),
        "Controles" => t(locale, "Controles", "Controls", "Controles"),
        "HUD e Estatísticas" => t(locale, "HUD e Estatísticas", "HUD & Statistics", "HUD y estadísticas"),
        "Memória" => t(locale, "Memória", "Memory", "Memoria"),
        "Upscaling" => t(locale, "Upscaling", "Upscaling", "Escalado"),
        "Quadros" => t(locale, "Quadros", "Frames", "Cuadros"),
        "Qualidade" => t(locale, "Qualidade", "Quality", "Calidad"),
        "Sombras" => t(locale, "Sombras", "Shadows", "Sombras"),
        "Texturas" => t(locale, "Texturas", "Textures", "Texturas"),
        _ => "Qualidade",
    }
}

fn preset_value(row: &Row, preset: GraphicsPreset) -> String {
    if preset == GraphicsPreset::Default {
        return default_value(row.choices.is_empty());
    }
    if row.choices.is_empty() { return String::new(); }
    let choices = &row.choices;
    let norm: Vec<String> = choices.iter().map(|v| v.to_ascii_lowercase()).collect();
    let direct = match preset { GraphicsPreset::Low => "low", GraphicsPreset::Med => "medium", GraphicsPreset::High => "high", GraphicsPreset::Ultra => "ultra", GraphicsPreset::Default => "default" };
    if let Some(index) = norm.iter().position(|v| v == direct) {
        return choices[index].clone();
    }
    if preset == GraphicsPreset::High && !norm.iter().any(|v| v == "high") {
        if let Some(index) = norm.iter().position(|v| v == "ultra") {
            return choices[index].clone();
        }
    }
    // Não ligar indiscriminadamente todos os toggles no preset médio/alto. Isso ativa caminhos
    // caros/experimentais (por exemplo RT shadows) e pode causar artefatos visuais.
    if norm.iter().all(|v| v == "off" || v == "on") {
        return if preset == GraphicsPreset::Low { "off".to_string() } else { "default".to_string() };
    }
    // Escolhas numéricas ordenadas: menor, mediana e maior.
    let index = match preset {
        GraphicsPreset::Low => 0,
        GraphicsPreset::Med => choices.len() / 2,
        GraphicsPreset::High | GraphicsPreset::Ultra => choices.len() - 1,
        GraphicsPreset::Default => 0,
    };
    choices[index].clone()
}

const PRESET_GROUPS: [&str; 3] = ["Qualidade", "Sombras", "Texturas"];

fn row_for(setting: &GameSetting) -> Row {
    Row {
        key: setting.key.to_string(),
        section: setting.section.to_string(),
        label: setting.label.to_string(),
        about: setting.about.to_string(),
        choices: setting.choices.iter().map(|v| v.to_string()).collect(),
        known: true,
    }
}

/// Aplica um preset às opções reais de qualidade, sombras e texturas em qualquer settings.ini.
/// Não grava graphics_quality_preset: o próprio motor declara essa chave sem leitor conhecido.
pub fn apply_preset_to_path(path: &Path, preset: GraphicsPreset) -> Result<usize> {
    let source = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error).with_context(|| format!("Não foi possível ler {}.", path.display())),
    };
    let mut ini = IniFile::parse(&source);
    let mut changed = 0usize;
    for setting in GAME_SETTINGS {
        if setting.key == "graphics_quality_preset" { continue; }
        let group = settings_group(setting.key, setting.section);
        if !PRESET_GROUPS.contains(&group) { continue; }
        let row = row_for(setting);
        let value = preset_value(&row, preset);
        let old = ini.get_in_section(setting.key, setting.section).unwrap_or_else(|| default_value(setting.choices.is_empty()));
        if value == old { continue; }
        changed += 1;
        if value == "default" || (setting.choices.is_empty() && value.is_empty()) {
            ini.remove_in_section(setting.key, setting.section);
        } else {
            ini.set(setting.key, &value, setting.section);
        }
    }
    if changed > 0 {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        if path.is_file() { fs::copy(path, path.with_extension("ini.bak")).context("Não foi possível preservar o backup do preset.")?; }
        crate::integrations::atomic_write(path, ini.to_text().as_bytes())?;
    }
    Ok(changed)
}

/// Aplica o preset gráfico do editor às categorias de qualidade; mantém o restante do INI.
pub fn apply_preset_to_record(record: &Installation, preset: GraphicsPreset, locale: UiLocale) -> Result<String> {
    if preset == GraphicsPreset::Default && crate::backup::restore(record)? {
        return Ok(t(locale, "Configurações originais restauradas do backup.", "Original settings restored from the backup.", "Configuración original restaurada desde la copia de seguridad.").to_string());
    }
    crate::backup::mark_preset(record)?;
    let path = ops::settings_ini_path(record);
    let changed = apply_preset_to_path(&path, preset)?;
    Ok(t(locale, "Preset {preset} aplicado ({count} opções).", "Preset {preset} applied ({count} options).", "Preset {preset} aplicado ({count} opciones).")
        .replace("{preset}", preset.label())
        .replace("{count}", &changed.to_string()))
}

/// Controle de uma opção, alinhado à direita da linha.
fn draw_control(ui: &mut egui::Ui, pal: &Palette, row: &Row, value: &mut String, locale: UiLocale) {
    // Chaves sem catálogo continuam sendo campos de texto (ex.: diretórios locais).
    // Toda chave conhecida usa o seletor mesmo quando o valor salvo é antigo/desconhecido:
    // esse valor continua visível até o usuário escolher uma opção válida.
    if row.choices.is_empty() {
        style::text_input(ui, pal, value, 260.0, t(locale, "vazio", "empty", "vacío"));
        return;
    }

    let options: Vec<&str> = std::iter::once("default")
        .chain(row.choices.iter().map(|choice| choice.as_str()))
        .collect();
    let current = options.iter().position(|option| option.eq_ignore_ascii_case(value.trim()));

    let display_options: Vec<String> = options.iter()
        .map(|option| crate::i18n::translate_option_value(locale, option))
        .collect();
    if let Some(index) = current.filter(|_| uses_segmented_selector(&row.key, options.len())) {
        let pairs: Vec<(usize, &str)> = display_options.iter().enumerate()
            .map(|(i, label)| (i, label.as_str())).collect();
        let mut selected = index;
        if style::segmented(ui, pal, &row.key, &mut selected, &pairs, None) {
            *value = options[selected].to_string();
        }
        return;
    }

    let selected_label = current.map(|index| display_options[index].clone())
        .unwrap_or_else(|| crate::i18n::translate_option_value(locale, value.trim()));
    let menu_options: Vec<style::SelectOption<String>> = options.iter().zip(display_options.iter())
        .map(|(option, label)| {
            let item = style::SelectOption::new((*option).to_string(), label.clone());
            if row.about.trim().is_empty() { item } else { item.description(row.about.clone()) }
        })
        .collect();
    let mut selected_value = value.clone();
    let (_, changed) = style::select_menu(
        ui,
        pal,
        ("game_option", row.section.as_str(), row.key.as_str()),
        &mut selected_value,
        &selected_label,
        &menu_options,
        style::SELECT_WIDTH,
    );
    if changed {
        *value = selected_value;
    }
}

impl RunnerAutoApp {
    pub fn open_game_settings(&mut self, id: &str) {
        if let Some(record) = self.config.installations.iter().find(|i| i.id == id) {
            self.settings_editor = Some(SettingsEditor::load(record, self.locale));
            self.screen = Screen::GameSettings;
        }
    }

    pub fn draw_game_settings(&mut self, ui: &mut egui::Ui) {
        // Uma única rota pública serve tanto os presets nativos quanto os perfis externos.
        // Isso mantém a página CONFIGURAÇÕES DO JOGO como ponto de entrada comum.
        if self.external_settings_record.is_some() {
            self.draw_external_project_settings(ui);
            return;
        }
        let pal = self.pal;
        style::glow::update_group(ui.ctx(), ui.max_rect(), ui.layer_id());
        style::card_frame(&pal)
            .fill(pal.surface_raised)
            .inner_margin(egui::Margin::same(style::SUPPORT_OUTER_MARGIN))
            .show(ui, |ui| self.draw_game_settings_content(ui));
    }

    fn draw_game_settings_content(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let Some(mut ed) = self.settings_editor.take() else {
            self.screen = Screen::Installed;
            return;
        };
        let Some(record) = self.config.installations.iter().find(|i| i.id == ed.id).cloned() else {
            self.screen = Screen::Installed;
            return;
        };
        let running = self.game_process.is_some();
        let dirty = ed.dirty_count();
        let (mut back, mut save, mut reset) = (false, false, false);

        ui.horizontal(|ui| {
            if style::icon_button(ui, &pal, Icon::Back, t(self.locale, "Voltar para Instalados", "Back to Installed", "Volver a Instalados"), true).clicked() {
                back = true;
            }
            ui.label(style::caps_accent(&pal, self.tr("Configurações do jogo", "Game settings", "Configuración del juego")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if style::button(ui, &pal, self.tr("Salvar", "Save", "Guardar"), BtnKind::Primary, Icon::None, dirty > 0 && !running).clicked() {
                    save = true;
                }
                if style::button(ui, &pal, self.tr("Restaurar padrão", "Restore defaults", "Restaurar valores"), BtnKind::Secondary, Icon::None, !running).clicked() {
                    reset = true;
                }
            });
        });
        ui.add_space(style::SP_MD);

        ui.label(RichText::new(record.project.label()).font(style::sans_medium(24.0)).color(pal.success));
        ui.add_space(style::SP_XS);
        let wide_header = ui.available_width() >= 600.0;
        if wide_header {
            ui.horizontal(|ui| {
                ui.horizontal(|ui| {
                    style::chip(ui, &record.id, pal.text_secondary);
                    style::chip(ui, &record.version, pal.text_secondary);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let preset_options = [
                        style::SelectOption::new("default".to_string(), crate::i18n::translate_option_value(self.locale, "default")).description(t(self.locale, "Valores padrão do jogo", "Game default values", "Valores predeterminados del juego")),
                        style::SelectOption::new("low".to_string(), crate::i18n::translate_option_value(self.locale, "low")).description(t(self.locale, "Prioriza desempenho e FPS", "Prioritizes performance and FPS", "Prioriza rendimiento y FPS")),
                        style::SelectOption::new("med".to_string(), crate::i18n::translate_option_value(self.locale, "medium")).description(t(self.locale, "Equilíbrio entre qualidade e desempenho", "Balanced image quality and performance", "Equilibrio entre calidad y rendimiento")),
                        style::SelectOption::new("high".to_string(), crate::i18n::translate_option_value(self.locale, "high")).description(t(self.locale, "Prioriza qualidade visual", "Prioritizes visual quality", "Prioriza la calidad visual")),
                    ];
                    let selected_label = if ed.preset_action == "Aplicar preset" { t(self.locale, "Aplicar preset", "Apply preset", "Aplicar preset").to_string() } else { ed.preset_action.clone() };
                    style::select_menu(ui, &pal, "graphics_preset_action", &mut ed.preset_action, &selected_label, &preset_options, style::SELECT_WIDTH);
                    ui.label(style::caps_accent(&pal, self.tr("Preset gráfico", "Graphics preset", "Preset gráfico")));
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                style::chip(ui, &record.id, pal.text_secondary);
                style::chip(ui, &record.version, pal.text_secondary);
            });
            ui.add_space(style::SP_SM);
            ui.horizontal(|ui| {
                ui.label(style::caps_accent(&pal, self.tr("Preset gráfico", "Graphics preset", "Preset gráfico")));
                let preset_options = [
                    style::SelectOption::new("default".to_string(), crate::i18n::translate_option_value(self.locale, "default")).description(t(self.locale, "Valores padrão do jogo", "Game default values", "Valores predeterminados del juego")),
                    style::SelectOption::new("low".to_string(), crate::i18n::translate_option_value(self.locale, "low")).description(t(self.locale, "Prioriza desempenho e FPS", "Prioritizes performance and FPS", "Prioriza rendimiento y FPS")),
                    style::SelectOption::new("med".to_string(), crate::i18n::translate_option_value(self.locale, "medium")).description(t(self.locale, "Equilíbrio entre qualidade e desempenho", "Balanced image quality and performance", "Equilibrio entre calidad y rendimiento")),
                    style::SelectOption::new("high".to_string(), crate::i18n::translate_option_value(self.locale, "high")).description(t(self.locale, "Prioriza qualidade visual", "Prioritizes visual quality", "Prioriza la calidad visual")),
                ];
                let selected_label = if ed.preset_action == "Aplicar preset" { t(self.locale, "Aplicar preset", "Apply preset", "Aplicar preset").to_string() } else { ed.preset_action.clone() };
                style::select_menu(ui, &pal, "graphics_preset_action_narrow", &mut ed.preset_action, &selected_label, &preset_options, style::SELECT_WIDTH);
            });
        }
        if ed.preset_action != "Aplicar preset" {
            let preset = match ed.preset_action.as_str() {
                "default" => GraphicsPreset::Default,
                "low" => GraphicsPreset::Low,
                "med" => GraphicsPreset::Med,
                _ => GraphicsPreset::High,
            };
            for row in &ed.rows {
                if row.known && PRESET_GROUPS.contains(&settings_group(&row.key, &row.section)) {
                    ed.edits.insert(row.key.clone(), preset_value(row, preset));
                }
            }
            ed.notice = t(self.locale, "Preset {preset} aplicado às categorias de qualidade. Toggles experimentais não são ligados automaticamente. Salve para gravar no settings.ini.", "Preset {preset} applied to the quality categories. Experimental toggles are not turned on automatically. Save to write settings.ini.", "Preset {preset} aplicado a las categorias de calidad. Los toggles experimentales no se activan automáticamente. Guarda para escribir settings.ini.").replace("{preset}", preset.label());
            ed.preset_action = "Aplicar preset".to_string();
        }
        ui.add_space(style::SP_SM);
        ui.label(RichText::new(ed.path.display().to_string()).font(style::mono(11.0)).color(pal.text_disabled));
        ui.add_space(style::SP_MD);

        let (notice, color) = if running {
            (t(self.locale, "[AVISO] Feche o jogo para salvar ou restaurar.", "[WARNING] Close the game to save or restore.", "[AVISO] Cierra el juego para guardar o restaurar.").to_string(), pal.warning)
        } else if !ed.exists {
            (t(self.locale, "O settings.ini ainda não existe. O jogo o cria na primeira execução; ao salvar, o RunnerAuto cria o arquivo só com o que você alterar.", "The settings.ini does not exist yet. The game creates it on the first run; when you save, RunnerAuto creates the file with only your changes.", "El settings.ini aún no existe. El juego lo crea en la primera ejecución; al guardar, RunnerAuto crea el archivo solo con tus cambios.").to_string(), pal.text_secondary)
        } else if dirty > 0 {
            (t(self.locale, "{count} alteração(ões) não salva(s)", "{count} unsaved change(s)", "{count} cambio(s) sin guardar").replace("{count}", &dirty.to_string()), pal.warning)
        } else if !ed.notice.is_empty() {
            (ed.notice.clone(), pal.text_secondary)
        } else {
            (t(self.locale, "Alterações valem na próxima vez que o jogo abrir. Opções em default usam o padrão do jogo.", "Changes take effect the next time the game opens. Options set to default use the game defaults.", "Los cambios se aplican la próxima vez que el juego se abra. Las opciones en default usan los valores del juego.").to_string(), pal.text_secondary)
        };
        ui.label(RichText::new(notice).font(style::sans(14.0)).color(color));
        ui.add_space(style::SP_MD);
        // Navegação por abas horizontais: uma categoria por vez, com rolagem lateral
        // para não comprimir os nomes em janelas menores.
        let group_counts: Vec<usize> = SETTINGS_GROUPS.iter().map(|group| {
            ed.rows.iter()
                .filter(|row| settings_group(&row.key, &row.section) == *group)
                .count()
        }).collect();
        egui::ScrollArea::horizontal()
            .id_salt("game-settings-category-tabs")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (group, count) in SETTINGS_GROUPS.iter().zip(group_counts.iter()) {
                        let label = format!("{} · {:02}", group_label(*group, self.locale), count);
                        if style::nav_tab_accent(ui, &pal, &label, style::Icon::None, ed.active_group == *group).clicked() {
                            ed.active_group = (*group).to_string();
                        }
                    }
                });
            });
        ui.add_space(style::SP_MD);
        style::text_input(ui, &pal, &mut ed.filter, 320.0, t(self.locale, "FILTRAR OPÇÕES NESTA ABA", "FILTER OPTIONS IN THIS TAB", "FILTRAR OPCIONES EN ESTA PESTAÑA"));
        ui.add_space(style::SP_LG);

        let active_group = ed.active_group.clone();
        let SettingsEditor { rows, edits, base, filter, .. } = &mut ed;
        let needle = filter.trim().to_lowercase();
        let visible = |row: &Row| needle.is_empty()
            || row.key.to_lowercase().contains(&needle)
            || row.label.to_lowercase().contains(&needle)
            || row.about.to_lowercase().contains(&needle);

        let indices: Vec<usize> = rows.iter().enumerate()
            .filter(|(_, row)| settings_group(&row.key, &row.section) == active_group && visible(row))
            .map(|(index, _)| index)
            .collect();
        let total_matches = indices.len();
        ui.horizontal(|ui| {
            ui.label(style::caps_accent(&pal, &format!("{} / {}", group_label(&active_group, self.locale), t(self.locale, "OPÇÕES", "OPTIONS", "OPCIONES"))));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{:02}", total_matches)).font(style::mono(11.0)).color(pal.text_disabled));
            });
        });
        ui.add_space(style::SP_SM);
        if total_matches == 0 {
            ui.add_space(style::SP_MD);
            ui.label(RichText::new(t(self.locale, "Nenhuma opção corresponde ao filtro nesta categoria.", "No option matches the filter in this category.", "Ninguna opción coincide con el filtro en esta categoría.")).font(style::sans(13.0)).color(pal.text_disabled));
        }
        for index in indices {
            let row = &rows[index];
            let changed = edits.get(&row.key).map(|v| v.trim()) != base.get(&row.key).map(|v| v.trim());
            let value = edits.entry(row.key.clone()).or_default();
            ui.add_space(style::SP_SM);
            style::row_card_frame(&pal).show(ui, |card_ui| {
                card_ui.set_width(card_ui.available_width());
                let row_width = card_ui.available_width();
                card_ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(row_width * 0.52);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if changed {
                                let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 18.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.0, pal.success);
                            }
                            ui.label(RichText::new(&row.label).font(style::sans(14.0)).color(pal.success));
                        });
                        ui.label(RichText::new(&row.key).font(style::mono(11.0)).color(pal.text_disabled));
                        ui.label(RichText::new(&row.about).font(style::sans(12.0)).color(pal.text_secondary));
                    });
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        draw_control(ui, &pal, row, value, self.locale);
                    });
                });
            });
            ui.add_space(style::SP_SM);
        }
        ui.add_space(style::SP_XL);

        if reset {
            self.reset_settings_dialog = true;
        }
        if save {
            match ed.save() {
                Ok(message) => {
                    performance_profiles::invalidate(ui.ctx());
                    ed.notice = message.clone();
                    self.status = message;
                }
                Err(error) => {
                    self.status = t(self.locale, "Não foi possível salvar o settings.ini.", "Could not save settings.ini.", "No se pudo guardar settings.ini.").to_string();
                    self.error_dialog = Some(format!("{:#}", error));
                }
            }
        }
        if back {
            self.screen = Screen::Installed;
        } else {
            self.settings_editor = Some(ed);
        }
    }

    /// Chamado pelo diálogo de confirmação.
    pub fn apply_settings_reset(&mut self) {
        let Some(ed) = self.settings_editor.as_mut() else { return };
        match ed.reset_defaults() {
            Ok(message) => {
                ed.notice = message.clone();
                self.status = message;
            }
            Err(error) => {
                self.status = t(self.locale, "Não foi possível restaurar o settings.ini.", "Could not restore settings.ini.", "No se pudo restaurar settings.ini.").to_string();
                self.error_dialog = Some(format!("{:#}", error));
            }
        }
    }
}


#[cfg(test)]
mod gpu_choice_tests {
    use super::*;

    #[test]
    fn editor_lists_every_frame_generation_value_the_port_has() {
        let values = lookup("frame_generation").unwrap().choices;
        assert_eq!(values, ["off", "2x", "3x", "4x", "5x", "6x", "8x"]);
        assert!(lookup("frame_generator").unwrap().choices.contains(&"dlss"));
        assert!(lookup("upscaler").unwrap().choices.contains(&"dlss"));
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn sherex_graphics_presets_write_real_options_and_preserve_unknown_keys() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.ini");
        fs::write(&path, "[picture]\nupscaler = fsr\n\n[untested]\ndirectional_shadow_quality = high\ncustom_unknown = keep\ngraphics_quality_preset = 3\n").unwrap();
        apply_preset_to_path(&path, GraphicsPreset::Low).unwrap();
        let ini = IniFile::parse(&fs::read_to_string(&path).unwrap());
        assert_eq!(ini.get_in_section("directional_shadow_quality", "untested").as_deref(), Some("low"));
        assert_eq!(ini.get_in_section("custom_unknown", "untested").as_deref(), Some("keep"));
        assert_eq!(ini.get_in_section("graphics_quality_preset", "untested").as_deref(), Some("3"));
        apply_preset_to_path(&path, GraphicsPreset::Ultra).unwrap();
        let ini = IniFile::parse(&fs::read_to_string(&path).unwrap());
        assert_eq!(ini.get_in_section("directional_shadow_quality", "untested").as_deref(), Some("ultra"));
    }

    #[test]
    fn boolean_options_are_not_all_enabled_by_medium_or_high_presets() {
        let row = Row { key: "rt_dynamic_shadows".into(), section: "untested".into(), label: String::new(), about: String::new(), choices: vec!["off".into(), "on".into()], known: true };
        assert_eq!(preset_value(&row, GraphicsPreset::Low), "off");
        assert_eq!(preset_value(&row, GraphicsPreset::Med), "default");
        assert_eq!(preset_value(&row, GraphicsPreset::High), "default");
    }
}

#[cfg(test)]
mod port_scoped_catalog_tests {
    use super::setting_supported_for_project;
    use crate::ProjectKind;

    #[test]
    fn advanced_settings_follow_each_port_catalog() {
        for key in ["hud_placement", "hud_scale", "nvapi_cvv"] {
            assert!(setting_supported_for_project(ProjectKind::LarpCity, key), "LarpCity: {key}");
            assert!(setting_supported_for_project(ProjectKind::LarpNeo, key), "LarpNeo: {key}");
            assert!(!setting_supported_for_project(ProjectKind::LarpAmd, key), "LarpAMD: {key}");
        }
        for key in [
            "hdr", "hdr_paper_white", "hdr_peak_nits", "fov_third_on_foot",
            "fov_third_vehicle", "fov_first_on_foot", "fov_first_vehicle",
        ] {
            assert!(setting_supported_for_project(ProjectKind::LarpCity, key), "LarpCity: {key}");
            assert!(!setting_supported_for_project(ProjectKind::LarpNeo, key), "LarpNeo: {key}");
            assert!(!setting_supported_for_project(ProjectKind::LarpAmd, key), "LarpAMD: {key}");
        }
        assert!(setting_supported_for_project(ProjectKind::LarpAmd, "resolution"));
        assert!(setting_supported_for_project(ProjectKind::LarpNeo, "resolution"));
    }

    #[test]
    fn advanced_select_fields_keep_the_dropdown_pattern_even_with_two_choices() {
        for key in ["hdr", "nvapi_cvv", "hud_placement"] {
            assert!(!super::uses_segmented_selector(key, 3), "{key} must remain a dropdown");
        }
        assert!(super::uses_segmented_selector("frame_rate", 4));
    }
}
