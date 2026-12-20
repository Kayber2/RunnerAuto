//! Página de edição do `data\7952987A\settings.ini` de uma instalação.
//!
//! A lista de opções vem de `game_settings.rs` (gerada do código do jogo); chaves que o arquivo
//! tem e a tabela não conhece aparecem como texto. Salvar só escreve o que mudou e preserva
//! comentários e ordem do arquivo.

use super::*;
use crate::game_settings::GAME_SETTINGS;
#[cfg(test)]
use crate::game_settings::{lookup, GameSetting};
use crate::ini::IniFile;
use std::collections::HashMap;
#[cfg(test)]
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
                choices: setting.for_project(record.project).iter().map(|c| c.to_string()).collect(),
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
        Self { id: record.id.clone(), path, exists, ini, rows, base, edits, filter: String::new(), active_group: String::new(), notice: String::new(), locale }
    }

    fn dirty_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| self.edits.get(&r.key).map(|v| v.trim()) != self.base.get(&r.key).map(|v| v.trim()))
            .count()
    }

    // Only commit preset fields. Unrelated unsaved changes stay in the form.
    fn apply_quality(&mut self, record: &Installation, preset: GraphicsPreset) -> Result<()> {
        let original = performance_profiles::read_source(&self.path, self.locale)?;
        let mut ini = IniFile::parse(original.as_deref().unwrap_or_default());
        if original.is_some() != self.exists || ini.to_text() != self.ini.to_text() {
            bail!("{}", i18n::ui_text(self.locale, "profile.concurrent_edit"));
        }
        let mut updates = Vec::new();
        for row in &self.rows {
            if !row.known || row.choices.is_empty() || row.key == "graphics_quality_preset"
                || !PRESET_GROUPS.contains(&settings_group(&row.key, &row.section)) {
                continue;
            }
            let value = preset_value(row, preset);
            if value == "default" {
                ini.remove_in_section(&row.key, &row.section);
            } else if ini.get_in_section(&row.key, &row.section).as_ref() != Some(&value) {
                ini.set(&row.key, &value, &row.section);
            }
            updates.push((row.key.clone(), value));
        }
        let text = ini.to_text();
        if text != self.ini.to_text() {
            performance_profiles::commit(
                &[(self.path.clone(), original, text)],
                &backup::dir_for(record),
                self.locale,
            )?;
            self.exists = true;
        }
        self.ini = ini;
        for (key, value) in updates {
            self.base.insert(key.clone(), value.clone());
            self.edits.insert(key, value);
        }
        Ok(())
    }

    fn save_manual(&mut self, target: &performance_profiles::Target, reset: bool, console: EngineConsoleMode) -> Result<()> {
        let source = performance_profiles::read_source(&self.path, self.locale)?;
        if self.path != target.path || source.is_some() != self.exists ||
            IniFile::parse(source.as_deref().unwrap_or_default()).to_text() != self.ini.to_text() {
            bail!("{}", i18n::ui_text(self.locale, "profile.concurrent_edit"));
        }
        let mut ini = self.ini.clone();
        for row in &self.rows {
            let new = self.edits.get(&row.key).map(|v| v.trim().to_string()).unwrap_or_default();
            let old = self.base.get(&row.key).map(|v| v.trim().to_string()).unwrap_or_default();
            if new == old {
                continue;
            }
            if new.contains(['\n', '\r', '\0']) {
                bail!("{}", i18n::ui_text(self.locale, "profile.read_error"));
            }
            if row.choices.is_empty() && new.is_empty() {
                ini.remove_in_section(&row.key, &row.section);
            } else if new == "default" {
                // Ausência representa o padrão original do jogo; não grava um override textual.
                ini.remove_in_section(&row.key, &row.section);
            } else {
                ini.set(&row.key, &new, &row.section);
            }
        }
        target.save_manual_with_console(source, &ini, None, reset, console, self.locale)?;
        self.ini = ini;
        self.exists = self.path.is_file();
        self.base.clone_from(&self.edits);
        Ok(())
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsPreset {
    Default,
    Low,
    Med,
    High,
#[cfg(test)]
    Ultra,
}

const QUALITY_PRESETS: [(GraphicsPreset, &str); 4] = [
    (GraphicsPreset::Default, "default"),
    (GraphicsPreset::Low, "low"),
    (GraphicsPreset::Med, "medium"),
    (GraphicsPreset::High, "high"),
];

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
        "Upscaling" => t(locale, "Upscaling", "Upscaling", "Reescalado"),
        "Quadros" => t(locale, "Quadros", "Frames", "Cuadros"),
        "Qualidade" => t(locale, "Qualidade", "Quality", "Calidad"),
        "Sombras" => t(locale, "Sombras", "Shadows", "Sombras"),
        "Texturas" => t(locale, "Texturas", "Textures", "Texturas"),
        _ => t(locale,"TODOS","ALL","TODOS"),
    }
}

fn preset_value(row: &Row, preset: GraphicsPreset) -> String {
    if preset == GraphicsPreset::Default {
        return default_value(row.choices.is_empty());
    }
    if row.choices.is_empty() { return String::new(); }
    // The texture catalog lists full detail first, unlike ascending quality scales.
    if row.key == "texture_detail" {
        let level = match preset {
            GraphicsPreset::Low => 1,
            GraphicsPreset::Med => 2,
            _ => 3,
        };
        if let Some(value) = performance_profiles::native_value(&row.key, level) {
            if row.choices.iter().any(|v| v == value) { return value.to_owned(); }
        }
    }
    let choices = &row.choices;
    let norm: Vec<String> = choices.iter().map(|v| v.to_ascii_lowercase()).collect();
    let direct = match preset { GraphicsPreset::Low => "low", GraphicsPreset::Med => "medium", GraphicsPreset::High => "high", #[cfg(test)] GraphicsPreset::Ultra => "ultra", GraphicsPreset::Default => "default" };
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
        #[cfg(test)] GraphicsPreset::Ultra => choices.len() - 1,
        GraphicsPreset::High => choices.len() - 1,
        GraphicsPreset::Default => 0,
    };
    choices[index].clone()
}

const PRESET_GROUPS: [&str; 3] = ["Qualidade", "Sombras", "Texturas"];

/// Um preset de qualidade só é habilitado se o projeto expõe campos conhecidos e editáveis
/// nas categorias que ele modifica. Padrão também exige ao menos um desses campos: sem eles,
/// o botão seria apenas decorativo e não teria nada para restaurar.
fn quality_preset_supported(editor: &SettingsEditor, preset: GraphicsPreset) -> bool {
    editor.rows.iter().any(|row| {
        row.known
            && !row.choices.is_empty()
            && PRESET_GROUPS.contains(&settings_group(&row.key, &row.section))
            && (preset == GraphicsPreset::Default || preset_value(row, preset) != "default")
    })
}

#[cfg(test)]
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
#[cfg(test)]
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
    if let Some(index) = current.filter(|_| uses_segmented_selector(&row.key, options.len()) && display_options.iter().map(|s|s.chars().count()*8+36).sum::<usize>() as f32 <= ui.available_width()) {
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
    inspector::control(ui,pal,&row.key,value,&selected_label,&menu_options);
}

impl RunnerAutoApp {
    pub fn open_game_settings(&mut self, id: &str) {
        if let Some(record) = self.config.installations.iter().find(|i| i.id == id) {
            self.external_settings_record=None;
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
        style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
        egui::Frame::none()
            .fill(pal.bg)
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
        let running = self.game_workload_active() || self.working;
        let (mut back, mut reset) = (false, false);

        ui.horizontal(|ui| {
            if style::icon_button(ui, &pal, Icon::Back, t(self.locale, "Voltar para Instalados", "Back to Installed", "Volver a Instalados"), true).clicked() {
                back = true;
            }
            ui.label(style::caps_accent(&pal, self.tr("Configurações do jogo", "Game settings", "Configuración del juego")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if style::button(ui, &pal, self.tr("Restaurar padrões", "Restore defaults", "Restaurar valores predeterminados"), BtnKind::Secondary, Icon::None, !running).clicked() {
                    reset = true;
                }
            });
        });
        ui.add_space(style::SP_SM);

        // Nome e metadados compartilham uma linha compacta para evitar uma faixa central vazia.
        ui.horizontal(|ui| {
            ui.label(RichText::new(record.project.label()).font(style::sans_medium(20.0)).color(pal.success));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} · {}", record.version, record.gpu.label()))
                    .font(style::mono(10.5)).color(pal.text_secondary));
            });
        });
        ui.add_space(2.0);
        let target=performance_profiles::Target::native(&record,self.caps_for(record.gpu));
        let quality=QUALITY_PRESETS.map(|(preset,v)|(
            format!("{} · {}",group_label("Qualidade",self.locale),i18n::translate_option_value(self.locale,v)),
            quality_preset_supported(&ed,preset),
        ));
        let quality_labels: Vec<String> = quality.iter().map(|(label,_)|label.clone()).collect();
        let (reload,extra)=self.settings_strip(ui,&target,&quality);
        if reload {
            let mut fresh=SettingsEditor::load(&record,self.locale);
            fresh.filter=ed.filter;
            fresh.active_group=ed.active_group;
            ed=fresh;
        }
        if let Some(i) = extra {
            match ed.apply_quality(&record, QUALITY_PRESETS[i].0) {
                Ok(()) => {
                    performance_profiles::invalidate(ui.ctx());
                    self.quick = None;
                    self.quick_fps_pending = false;
                    ed.notice = i18n::ui_message(self.locale, "Preset {preset} applied and saved.", &[("preset", &quality_labels[i])]);
                    self.status = ed.notice.clone();
                }
                Err(error) => {
                    ed.notice.clear();
                    self.status = t(self.locale, "Não foi possível salvar o settings.ini.", "Could not save settings.ini.", "No se pudo guardar settings.ini.").to_string();
                    self.error_dialog = Some(format!("{:#}", error));
                }
            }
        }
        if running {
            ui.label(RichText::new(t(self.locale, "[AVISO] Feche o jogo para salvar ou restaurar.", "[WARNING] Close the game to save or restore.", "[AVISO] Cierra el juego para guardar o restaurar.")).font(style::sans(12.0)).color(pal.warning));
        } else if !ed.notice.is_empty() {
            ui.label(RichText::new(&ed.notice).font(style::sans(12.0)).color(pal.text_secondary));
        }
        ui.add_space(style::SP_MD);
        // Navegação por abas horizontais: uma categoria por vez, com rolagem lateral
        // para não comprimir os nomes em janelas menores.
        let group_counts: Vec<usize> = SETTINGS_GROUPS.iter().map(|group| {
            ed.rows.iter()
                .filter(|row| settings_group(&row.key, &row.section) == *group)
                .count()
        }).collect();
        let groups=SETTINGS_GROUPS.map(|g|group_label(g,self.locale).to_owned());
        let mut tab=SETTINGS_GROUPS.iter().position(|g|*g==ed.active_group).unwrap_or(groups.len());
        inspector::tabs(ui,&pal,&record.id,&groups,&group_counts,&mut tab,&mut ed.filter,self.locale);
        ed.active_group=SETTINGS_GROUPS.get(tab).copied().unwrap_or("").to_owned();
        let changes: Vec<inspector::ChangeItem> = ed.rows.iter().filter_map(|row| {
            if !row.known { return None; }
            let current = ed.edits.get(&row.key).map(String::as_str).unwrap_or("");
            let default = default_value(row.choices.is_empty());
            if current.trim() == default.trim() { return None; }
            Some(inspector::ChangeItem {
                label: row.label.clone(),
                key: format!("{}::{}", row.section, row.key),
                from: self.tr("Padrão", "Default", "Predeterminado").to_string(),
                to: i18n::translate_option_value(self.locale, current),
            })
        }).collect();
        let count = changes.len();
        let mut reset_requested = false;
        ui.scope(|ui|{
        let actions=self.inspector_side(ui,&target,&record.version,count,tab,!running,&changes);
        if actions.reset || actions.reset_all {
            reset_requested = true;
            for row in &ed.rows {
                if row.known && (actions.reset_all || ed.active_group.is_empty() || ed.active_group==settings_group(&row.key,&row.section)) {
                    ed.edits.insert(row.key.clone(),default_value(row.choices.is_empty()));
                }
            }
        }
        let active_group = ed.active_group.clone();
        let SettingsEditor { rows, edits, base, filter, .. } = &mut ed;
        let indices: Vec<usize> = rows.iter().enumerate()
            .filter(|(_, row)| (active_group.is_empty()||settings_group(&row.key,&row.section)==active_group)
                && inspector::matches(filter,&[&row.key,&row.label,&row.about]))
            .map(|(index, _)| index).collect();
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
            let marked=changed||(!value.is_empty()&&value!="default");
            inspector::card(&pal,marked).show(ui, |card_ui| {
                card_ui.set_width(card_ui.available_width());
                let row_width = card_ui.available_width();
                card_ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(row_width * 0.52);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if marked {
                                let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 18.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.0, pal.success);
                            }
                            ui.label(RichText::new(&row.label).font(style::sans_medium(14.0)).color(pal.success));
                        });
                        ui.label(RichText::new(&row.key).font(style::mono(11.0)).color(pal.text_disabled));
                        ui.label(RichText::new(&row.about).font(style::sans(12.0)).color(pal.text_secondary));
                    });
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        ui.add_enabled_ui(!running,|ui|draw_control(ui, &pal, row, value, self.locale));
                    });
                });
            });
            ui.add_space(style::SP_SM);
        }
        ui.add_space(style::SP_XL);

        });
        if reset {
            self.reset_settings_dialog = true;
        }
        if !running && ed.dirty_count() > 0 {
            ed.notice.clear();
            match ed.save_manual(&target, false, target.console(&self.config)) {
                Ok(()) => {
                    self.manual_saved(ui.ctx());
                    if reset_requested {
                        self.notifications.push(NotificationKind::Success, self.tr("Seção restaurada para os valores padrão.", "Section restored to defaults.", "Sección restaurada a los valores predeterminados."));
                    }
                }
                Err(error) => {
                    ed.edits.clone_from(&ed.base);
                    self.status = t(self.locale, "Não foi possível salvar o settings.ini.", "Could not save settings.ini.", "No se pudo guardar settings.ini.").to_string();
                    self.error_dialog = Some(format!("{error:#}"));
                }
            }
        } else if reset_requested {
            self.notifications.push(NotificationKind::Info, self.tr("Esta seção já está nos valores padrão.", "This section is already at its defaults.", "Esta sección ya está en sus valores predeterminados."));
        }
        if back {
            self.screen = Screen::Installed;
        } else {
            self.settings_editor = Some(ed);
        }
    }

    /// Chamado pelo diálogo de confirmação.
    pub fn apply_settings_reset(&mut self, ctx: &egui::Context) {
        if self.working || self.game_workload_active() { return; }
        let Some(id) = self.settings_editor.as_ref().map(|e| &e.id) else { return };
        let Some(record) = self.config.installations.iter().find(|r| &r.id == id) else { return };
        let target = performance_profiles::Target::native(record, self.caps_for(record.gpu));
        let Some(ed) = self.settings_editor.as_mut() else { return };
        for row in &ed.rows {
            if row.known {
                ed.edits.insert(row.key.clone(), default_value(row.choices.is_empty()));
            }
        }
        ed.notice.clear();
        match ed.save_manual(&target, true, target.console(&self.config)) {
            Ok(()) => {
                self.manual_saved(ctx);
                self.notifications.push(NotificationKind::Success, self.tr("Configurações restauradas para os valores padrão.", "Settings restored to defaults.", "Configuración restaurada a los valores predeterminados."));
            }
            Err(error) => {
                ed.edits.clone_from(&ed.base);
                self.status = t(self.locale, "Não foi possível restaurar o settings.ini.", "Could not restore settings.ini.", "No se pudo restaurar settings.ini.").to_string();
                self.error_dialog = Some(format!("{error:#}"));
            }
        }
    }
}


#[cfg(test)]
mod gpu_choice_tests {
    use super::*;

    #[test]
    fn larp_carousel_click_writes_high_quality() -> Result<()> {
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig::default(), false);
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("game");
        fs::create_dir_all(&path)?;
        let record = Installation {
            id: ops::make_installation_id(ProjectKind::LarpNeo, &path),
            project: ProjectKind::LarpNeo, path, install_root: tmp.path().to_owned(),
            version: "audit".into(), platform: TargetOs::Windows, gpu: GpuVendor::Amd,
            installed_at: String::new(), game_dir: None, applied_profile: None,
            applied_profile_revision: 0,
        };
        app.config.installations.push(record.clone());
        app.open_game_settings(&record.id);
        let high = format!("{} · {}", group_label("Qualidade", app.locale),
            i18n::translate_option_value(app.locale, "high"));
        let mut clock = 0.;
        let mut frame = |events| {
            clock += 0.3;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.))),
                time: Some(clock), events, ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| app.draw_game_settings(ui));
                });
            })
        };
        for _ in 0..16 {
            frame(vec![]);
            let out = frame(vec![]);
            let find = |label: &str| out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.text() == label =>
                    Some(text.pos + text.galley.size() * 0.5),
                _ => None,
            });
            let target = find(&high);
            let pos = target.or_else(|| find("›")).expect("carousel control");
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }]);
            }
            if target.is_some() { break; }
        }
        assert!(app.error_dialog.is_none(), "{:?}", app.error_dialog);
        assert_eq!(app.settings_editor.as_ref().unwrap().dirty_count(), 0);
        let ini = external_quick::read(&ops::settings_ini_path(&record))?;
        assert_eq!(ini.get("directional_shadow_quality").as_deref(), Some("high"));
        assert_eq!(ini.get("texture_detail").as_deref(), Some("full"));
        Ok(())
    }

    #[test]
    fn quality_presets_are_disabled_when_the_project_has_no_quality_catalog() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("game");
        fs::create_dir_all(&path)?;
        let record = Installation {
            id: ops::make_installation_id(ProjectKind::LarpCity, &path),
            project: ProjectKind::LarpCity,
            path,
            install_root: tmp.path().to_owned(),
            version: "audit".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            installed_at: String::new(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        };
        let mut editor = SettingsEditor::load(&record, UiLocale::PtBr);
        assert!(quality_preset_supported(&editor, GraphicsPreset::Default));
        assert!(quality_preset_supported(&editor, GraphicsPreset::Low));
        editor.rows.retain(|row| !PRESET_GROUPS.contains(&settings_group(&row.key, &row.section)));
        assert!(!quality_preset_supported(&editor, GraphicsPreset::Default));
        assert!(!quality_preset_supported(&editor, GraphicsPreset::High));
        Ok(())
    }

    #[test]
    fn quality_presets_persist_without_manual_save() -> Result<()> {
        for project in [ProjectKind::LarpCity, ProjectKind::LarpNeo, ProjectKind::LarpAmd, ProjectKind::LarpZero] {
            let tmp = tempfile::tempdir()?;
            let path = tmp.path().join("game");
            fs::create_dir_all(&path)?;
            let record = Installation {
                id: ops::make_installation_id(project, &path), project, path,
                install_root: tmp.path().to_owned(), version: "audit".into(),
                platform: TargetOs::Windows, gpu: GpuVendor::Amd, installed_at: String::new(),
                game_dir: None, applied_profile: None, applied_profile_revision: 0,
            };
            let mut editor = SettingsEditor::load(&record, UiLocale::PtBr);
            editor.edits.insert("upscaler".into(), "fsr".into());
            for (preset, shadow, texture) in [
                (GraphicsPreset::Low, Some("low"), Some("2 levels down")),
                (GraphicsPreset::Med, Some("medium"), Some("1 level down")),
                (GraphicsPreset::High, Some("high"), Some("full")),
                (GraphicsPreset::Default, None, None),
            ] {
                editor.apply_quality(&record, preset)?;
                let reopened = SettingsEditor::load(&record, UiLocale::PtBr);
                assert_eq!(reopened.ini.get("directional_shadow_quality").as_deref(), shadow);
                assert_eq!(reopened.ini.get("texture_detail").as_deref(), texture);
                assert_eq!(editor.base, reopened.base);
                assert_eq!(editor.dirty_count(), 1);
                assert_eq!(editor.edits["upscaler"], "fsr");
                assert!(reopened.ini.get("upscaler").is_none());
            }
            let previous = editor.edits.clone();
            fs::write(&editor.path, "[picture]\nupscaler = off\n")?;
            assert!(editor.apply_quality(&record, GraphicsPreset::High).is_err());
            assert_eq!(editor.edits, previous);
            assert_eq!(fs::read_to_string(&editor.path)?, "[picture]\nupscaler = off\n");
        }
        Ok(())
    }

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
