//! As três colunas da Home: VERSÕES, PERFIL e HARDWARE.
//!
//! Visual: design system Nothing do app (`src/style/`), com o verde-turquesa (`pal.success`) como único
//! acento. As referências da coluna HARDWARE são lidas de `data/benchmarks.json`; não são telemetria local.

use super::*;
#[path="version_panel.rs"]
mod version_panel;
use crate::benchmarks;
use crate::quick_settings::{self, QuickChange, QuickSettings, UPSCALE_OPTIONS};
use eframe::egui::{Color32, Rect, Sense, Shape, Vec2};

const HOME_PANEL_HEADER_HEIGHT: f32 = 28.0;
const HOME_PANEL_HEADER_ICON_SIZE: f32 = 22.0;
const HOME_PANEL_BODY_SIZE: f32 = style::FS_12;
const HOME_PANEL_META_SIZE: f32 = style::FS_10_5;

const CONSOLE_PRESETS: [EngineConsoleMode; 2] = [EngineConsoleMode::SeriesS, EngineConsoleMode::SeriesX];

fn tint(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars.max(2) {
        return text.to_string();
    }
    format!("{}…", chars.iter().take(max_chars.max(2) - 1).collect::<String>())
}

// ───────────────────────────── glifos ─────────────────────────────
#[derive(Clone, Copy)]
enum Glyph {
    Cube,
    Monitor,
    Chip,
    Bolt,
    Check,
    Bars,
    Diamond,
    Gamepad,
}

fn paint_glyph(p: &egui::Painter, glyph: Glyph, area: Rect, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    let c = area.center();
    let r = area.width().min(area.height()) * 0.5;
    match glyph {
        Glyph::Bars => {
            for (k, h) in [(-0.65_f32, 0.8_f32), (0.0, 1.6), (0.65, 1.2)] {
                let bar = Rect::from_min_max(Pos2::new(c.x + (k - 0.18) * r, c.y + (0.8 - h) * r), Pos2::new(c.x + (k + 0.18) * r, c.y + 0.8 * r));
                p.rect_filled(bar, Rounding::same(1.0), color);
            }
        }
        Glyph::Diamond => {
            let at = |x: f32, y: f32| c + Vec2::new(x * r, y * r);
            p.add(Shape::closed_line(vec![at(-0.5, -0.7), at(0.5, -0.7), at(0.95, -0.15), at(0.0, 0.85), at(-0.95, -0.15)], s));
            p.line_segment([at(-0.95, -0.15), at(0.95, -0.15)], s);
        }
        Glyph::Gamepad => {
            let at = |x: f32, y: f32| c + Vec2::new(x * r, y * r);
            p.rect_stroke(Rect::from_min_max(at(-1.0, -0.6), at(1.0, 0.6)), Rounding::same(r * 0.55), s);
            p.line_segment([at(-0.68, 0.0), at(-0.24, 0.0)], s);
            p.line_segment([at(-0.46, -0.22), at(-0.46, 0.22)], s);
            p.circle_filled(at(0.34, 0.12), r * 0.13, color);
            p.circle_filled(at(0.64, -0.14), r * 0.13, color);
        }
        Glyph::Cube => {
            let pts: Vec<Pos2> = (0..6)
                .map(|k| {
                    let a = (-90.0_f32 + 60.0 * k as f32).to_radians();
                    c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(Shape::closed_line(pts.clone(), s));
            for k in [1usize, 3, 5] {
                p.line_segment([c, pts[k]], s);
            }
        }
        Glyph::Monitor => {
            let screen = Rect::from_center_size(c - Vec2::new(0.0, r * 0.12), Vec2::new(r * 1.9, r * 1.3));
            p.rect_stroke(screen, Rounding::same(2.0), s);
            p.line_segment([Pos2::new(c.x, screen.bottom()), Pos2::new(c.x, screen.bottom() + r * 0.45)], s);
            p.line_segment([Pos2::new(c.x - r * 0.5, screen.bottom() + r * 0.45), Pos2::new(c.x + r * 0.5, screen.bottom() + r * 0.45)], s);
        }
        Glyph::Chip => {
            let body = Rect::from_center_size(c, Vec2::splat(r * 1.25));
            p.rect_stroke(body, Rounding::same(2.0), s);
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(r * 0.5)), Rounding::ZERO, Stroke::new(1.0_f32, color));
            for k in [-0.4_f32, 0.4] {
                p.line_segment([Pos2::new(c.x + k * r, body.top()), Pos2::new(c.x + k * r, body.top() - r * 0.35)], s);
                p.line_segment([Pos2::new(c.x + k * r, body.bottom()), Pos2::new(c.x + k * r, body.bottom() + r * 0.35)], s);
                p.line_segment([Pos2::new(body.left(), c.y + k * r), Pos2::new(body.left() - r * 0.35, c.y + k * r)], s);
                p.line_segment([Pos2::new(body.right(), c.y + k * r), Pos2::new(body.right() + r * 0.35, c.y + k * r)], s);
            }
        }
        Glyph::Bolt => {
            let pts = vec![
                Pos2::new(c.x + r * 0.2, c.y - r),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.1),
                Pos2::new(c.x + r * 0.05, c.y + r * 0.1),
                Pos2::new(c.x - r * 0.2, c.y + r),
                Pos2::new(c.x + r * 0.5, c.y - r * 0.2),
                Pos2::new(c.x, c.y - r * 0.2),
            ];
            p.add(Shape::closed_line(pts, s));
        }
        Glyph::Check => {
            p.circle_stroke(c, r, s);
            let a = Pos2::new(c.x - r * 0.45, c.y + r * 0.02);
            let b = Pos2::new(c.x - r * 0.1, c.y + r * 0.38);
            let d = Pos2::new(c.x + r * 0.5, c.y - r * 0.32);
            p.line_segment([a, b], s);
            p.line_segment([b, d], s);
        }
    }
}

// Verificação SHA-256 em formato discreto: a confirmação permanece legível,
// mas não compete visualmente com o nome do projeto nem com os estados principais.
pub(crate) fn integrity_hint(ui: &mut egui::Ui, pal: &Palette, label: &'static str, tooltip: &'static str) {
    let response = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        paint_glyph(ui.painter(), Glyph::Check, rect.shrink(1.0), tint(pal.success, 190));
        ui.label(RichText::new(label).font(style::mono(style::FS_9)).color(pal.text_disabled));
    }).response;
    response.on_hover_text(tooltip);
}

// Os títulos das três colunas usam o mesmo card_header/caps_accent e, portanto,
// compartilham família, tamanho, espaçamento e verde semântico do tema.
// ───────────────────────────── blocos de interface ─────────────────────────────
fn card_header(ui: &mut egui::Ui, pal: &Palette, glyph: Glyph, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(Vec2::new(width, HOME_PANEL_HEADER_HEIGHT), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(Vec2::new(width, HOME_PANEL_HEADER_HEIGHT));
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(HOME_PANEL_HEADER_ICON_SIZE), Sense::hover());
        paint_glyph(ui.painter(), glyph, rect.shrink(1.0), pal.success);
        ui.add_space(6.0);
        ui.label(style::caps_accent(pal, title));
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    ui.add_space(style::SP_SM);
}

fn finish_home_height(ui: &mut egui::Ui, top: f32, target: f32) -> f32 {
    let natural = (ui.min_rect().bottom() - top).max(0.0);
    if target > natural + 0.5 {
        ui.allocate_space(Vec2::new(0.0, target - natural));
    }
    natural
}

fn measured_profile_card(frame: style::CardFrame, ui: &mut egui::Ui, target: f32, content: impl FnOnce(&mut egui::Ui)) -> f32 {
    frame.show(ui, |ui| {
        let top = ui.cursor().top();
        let width = ui.available_width().max(1.0);
        ui.set_width(width);
        ui.set_max_width(width);
        content(ui);
        finish_home_height(ui, top, target)
    }).inner
}

/// Label with a bounded line layout even for long URL/error tokens.
fn bounded_label(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat { font_id: font, color, ..Default::default() });
    job.wrap.max_width = ui.available_width().max(1.0);
    job.wrap.break_anywhere = true;
    ui.add(egui::Label::new(job).wrap()).on_hover_text(text);
}

/// Destaque da coluna Versões: número em Doto, descrição curta e autor (repositório) com selo.
fn version_hero(ui: &mut egui::Ui, pal: &Palette, version: &str, about: &str, repo: &str, badge: &str, badge_color: Color32) {
    let width = ui.available_width();
    style::hero(ui, pal, version, 36.0, width);
    ui.add_space(style::SP_SM);
    let top=ui.cursor().top();
    ui.add(egui::Label::new(RichText::new(about).font(style::sans(HOME_PANEL_BODY_SIZE)).color(pal.text_secondary)).wrap());
    let height=ui.fonts(|f|f.row_height(&style::sans(HOME_PANEL_BODY_SIZE)))*3.;
    ui.add_space((height-(ui.cursor().top()-top)).max(0.));
    ui.add_space(style::SP_XS);
    bounded_label(ui, repo, style::mono(style::FS_10_5), pal.text_disabled);
    style::badge(ui, badge, badge_color);
    ui.add_space(style::SP_MD);
}

/// Distribui links dentro da coluna e quebra a linha quando necessário.
fn centered_action_row(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    // A altura é natural e os botões nunca impõem uma largura mínima maior que a coluna.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        add_contents(ui);
    });
}

/// Linha responsiva "rótulo à esquerda, controle à direita". O seletor recebe apenas a largura
/// reservada ao controle; o rótulo pode quebrar linha e nunca empurra a borda do cartão.
fn setting_row(ui: &mut egui::Ui, pal: &Palette, label: &str, controls: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().max(1.0);
    if width < 160.0 {
        ui.vertical(|ui| {
            bounded_label(ui, label, style::sans(HOME_PANEL_BODY_SIZE), pal.text_primary);
            controls(ui);
        });
        return;
    }
    let height = 30.0;
    let control_width = style::SELECT_WIDTH.min(width * 0.56);
    let label_width = (width - control_width - 8.0).max(1.0);
    ui.allocate_ui_with_layout(Vec2::new(width, height), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(Vec2::new(width, height));
        ui.allocate_ui_with_layout(Vec2::new(label_width, height), Layout::left_to_right(Align::Center), |label_ui| {
            label_ui.add(egui::Label::new(
                RichText::new(label).font(style::sans(HOME_PANEL_BODY_SIZE)).color(pal.text_primary),
            ).wrap());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.set_max_width(control_width);
            controls(ui);
        });
    });
}

/// Linha compacta de dado (rótulo e valor em mono), usada no bloco de armazenamento.
pub(super) fn kv_line(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui.set_min_height(20.0);
        ui.label(RichText::new(label.to_uppercase()).font(style::mono(style::FS_10)).extra_letter_spacing(0.6).color(pal.text_disabled));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).font(style::mono(style::FS_11)).color(value_color));
        });
    });
}

/// Faixa de estado: ícone + texto numa caixa de contorno fino. `color` define o tom (sucesso/aviso).
fn status_banner(ui: &mut egui::Ui, glyph: Glyph, color: Color32, text: &str) {
    Frame {
        fill: tint(color, 22),
        stroke: Stroke::new(1.0_f32, tint(color, 70)),
        rounding: Rounding::same(10.0),
        inner_margin: Margin::symmetric(12.0, 10.0),
        ..Default::default()
    }
    .show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            paint_glyph(ui.painter(), glyph, rect.shrink(1.0), color);
            bounded_label(ui, text, style::sans(HOME_PANEL_BODY_SIZE), color);
        });
    });
}

/// Limite exibido quando o `settings.ini` não grava `frame_rate` (padrão do jogo).
const DEFAULT_FPS: u32 = 60;

struct ListItem {
    label: String,
    tooltip: String,
    selected: bool,
}

/// Lista de opções (OUTRAS VERSÕES, PRESET GRÁFICO) com o seletor flutuante global.
/// Devolve o índice clicado.
fn choice_list(ui: &mut egui::Ui, pal: &Palette, id: &str, title: &str, items: &[ListItem], enabled: bool) -> Option<usize> {
    let mut picked = None;
    let selected_index = items.iter().position(|item| item.selected).unwrap_or(0);
    let selected_text = items
        .get(selected_index)
        .map(|item| ellipsize(&item.label, 22))
        .unwrap_or_else(|| "--".to_string());
    let options: Vec<style::SelectOption<usize>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let option = style::SelectOption::new(index, item.label.clone());
            if item.tooltip.trim().is_empty() { option } else { option.description(item.tooltip.clone()) }
        })
        .collect();
    ui.add_enabled_ui(enabled, |ui| {
        setting_row(ui, pal, &title.to_uppercase(), |ui| {
            let mut selected = selected_index;
            let (_, changed) = style::select_menu(ui, pal, id, &mut selected, &selected_text, &options, style::SELECT_WIDTH);
            if changed {
                picked = Some(selected);
            }
        });
    });
    picked
}

/// Dígitos em Doto; vírgula e ponto em Space Mono, porque em Doto eles se parecem com "+".
fn value_job(text: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for ch in text.chars() {
        let font = if ch == ',' || ch == '.' { style::mono(size * 0.8) } else { style::doto(size) };
        job.append(&ch.to_string(), 0.0, egui::TextFormat::simple(font, color));
    }
    job
}

#[allow(clippy::too_many_arguments)]
fn metric_tile(ui: &mut egui::Ui, pal: &Palette, size: Vec2, glyph: Glyph, title: &str, value: Option<&str>, unit: &str, color: Color32, tooltip: &str) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::focusable_noninteractive());
    let p = ui.painter();
    let border = if resp.has_focus() { pal.success } else if resp.hovered() { tint(color, 140) } else { pal.border };
    p.rect(rect, Rounding::same(14.0), pal.surface_raised, Stroke::new(1.0_f32, border));
    let pad = 12.0;

    paint_glyph(p, glyph, Rect::from_min_size(rect.min + Vec2::new(pad, 11.0), Vec2::splat(16.0)), color);
    let title_w = rect.width() - pad * 2.0 - 22.0;
    let mut title_galley = ui.fonts(|f| f.layout_no_wrap(title.to_string(), style::sans(style::FS_12), pal.text_primary));
    if title_galley.size().x > title_w {
        title_galley = ui.fonts(|f| f.layout_no_wrap(title.to_string(), style::sans(style::FS_10), pal.text_primary));
    }
    let title_pos = Pos2::new(rect.left() + pad + 22.0, rect.top() + 19.0 - title_galley.size().y * 0.5);
    p.galley(title_pos, title_galley, pal.text_primary);

    // Valor em Doto (matriz de pontos), na cor do indicador.
    let value_color = if value.is_some() { color } else { pal.text_disabled };
    let unit_galley = ui.fonts(|f| f.layout_no_wrap(unit.to_string(), style::mono(style::FS_14), pal.text_primary));
    let shown = value.unwrap_or("--");
    let mut value_size = 24.0;
    let mut value_galley = ui.fonts(|f| f.layout_job(value_job(shown, value_size, value_color)));
    while value_galley.size().x + unit_galley.size().x + 5.0 > rect.width() - pad * 2.0 && value_size > 22.0 {
        value_size -= 2.0;
        value_galley = ui.fonts(|f| f.layout_job(value_job(shown, value_size, value_color)));
    }
    let value_pos = Pos2::new(rect.left() + pad, rect.top() + 33.0);
    let value_end = Pos2::new(value_pos.x + value_galley.size().x, value_pos.y + value_galley.size().y);
    p.galley(value_pos, value_galley, value_color);
    if value.is_some() && !unit.is_empty() {
        let unit_pos = Pos2::new(value_end.x + 5.0, value_end.y - unit_galley.size().y - 7.0);
        p.galley(unit_pos, unit_galley, pal.text_secondary);
    }

    let accessible_value = value.unwrap_or("sem dados");
    resp.widget_info(|| egui::WidgetInfo::labeled(
        egui::WidgetType::Label,
        true,
        format!("{title}: {accessible_value} {unit}. {tooltip}"),
    ));
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip);
    }
}


fn reference_memory_tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    value: &str,
    color: Color32,
    glyph: Glyph,
    tooltip: &str,
) {
    style::card_frame(pal)
    .inner_margin(Margin::symmetric(10.0, 9.0))
    .show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(62.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (glyph_rect, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                paint_glyph(ui.painter(), glyph, glyph_rect, color);
                ui.label(RichText::new(title.to_uppercase())
                    .font(style::mono(style::FS_10))
                    .extra_letter_spacing(0.65)
                    .color(pal.text_primary));
            });
            ui.add_space(5.0);
            let number_color = if value == "N/A" { pal.text_disabled } else { color };
            ui.add(egui::Label::new(
                RichText::new(value)
                    .font(style::sans_medium(style::FS_13_5))
                    .color(number_color),
            ).truncate())
            .on_hover_text(tooltip);
        });
    });
}

impl RunnerAutoApp {
    pub(super) fn project_links(&self, ui: &mut egui::Ui, project: HomeProjectCard,
        notes_url: Option<&str>, inline_notes: Option<&mut bool>) -> Option<String> {
        let repo = project.repository_url();
        if repo.is_empty() { return None; }
        let releases = project.release_page_url();
        let mut link = None;
        centered_action_row(ui, |ui| {
            if style::button(ui, &self.pal, self.tr("NOTAS", "NOTES", "NOTAS"), BtnKind::Ghost, Icon::None, true).clicked() {
                if let Some(toggle) = inline_notes { *toggle = true; }
                else { link = Some(notes_url.filter(|s| !s.is_empty()).unwrap_or(releases).to_owned()); }
            }
            let label = if repo.starts_with("https://github.com/") { "GITHUB" } else { "GTAHUB" };
            for (title, url) in [
                (label, Some(repo)),
                (self.tr("RELEASES", "RELEASES", "VERSIONES"), Some(releases)),
                (self.tr("FONTE ALTERNATIVA", "ALTERNATIVE SOURCE", "FUENTE ALTERNATIVA"), project.alternative_releases_url()),
            ] {
                if let Some(url) = url {
                    if style::button(ui, &self.pal, title, BtnKind::Ghost, Icon::None, true).on_hover_text(url).clicked() {
                        link = Some(url.to_owned());
                    }
                }
            }
        });
        link
    }

    pub(super) fn installed_record_for_selection(&self) -> Option<Installation> {
        let port_manager::Adapter::Native(project) = port_manager::port(self.selected_home_project)?.adapter else { return None; };
        let eligible = |record: &&Installation| record.project == project
            && record.platform == self.config.platform
            && record.gpu == self.gpu.vendor
            && record.path.is_dir();
        self.config.installations.iter().filter(eligible)
            .find(|record| self.config.active_id.as_ref() == Some(&record.id))
            .or_else(|| self.config.installations.iter().find(eligible))
            .cloned()
    }

    fn quick_for(&mut self, record: &Option<Installation>) -> QuickSettings {
        let Some(record) = record else {
            self.quick = None;
            return QuickSettings::default();
        };
        let stale = match &self.quick {
            Some((id, _, at)) => id != &record.id || at.elapsed() > Duration::from_secs(2),
            None => true,
        };
        if stale {
            self.quick = Some((record.id.clone(), quick_settings::read(record), Instant::now()));
        }
        self.quick.as_ref().map(|(_, q, _)| q.clone()).unwrap_or_default()
    }

    fn card(&self) -> style::CardFrame {
        style::card_frame(&self.pal)
            .inner_margin(Margin::same(self.home_layout.col_pad.clamp(8.0, 12.0)))
    }

    fn localized_upscale_label(&self, label: &str) -> String {
        match label {
            "Desligado" | "Off" => self.tr("Desligado", "Off", "Desactivado").to_string(),
            "FSR (Qualidade)" => self.tr("FSR (Qualidade)", "FSR (Quality)", "FSR (Calidad)").to_string(),
            "FSR (Balanceado)" => self.tr("FSR (Balanceado)", "FSR (Balanced)", "FSR (Equilibrado)").to_string(),
            "FSR (Desempenho)" => self.tr("FSR (Desempenho)", "FSR (Performance)", "FSR (Rendimiento)").to_string(),
            "FSR (Ultra desempenho)" => self.tr("FSR (Ultra desempenho)", "FSR (Ultra Performance)", "FSR (Ultra rendimiento)").to_string(),
            "DLSS (Qualidade)" => self.tr("DLSS (Qualidade)", "DLSS (Quality)", "DLSS (Calidad)").to_string(),
            "DLSS (Balanceado)" => self.tr("DLSS (Balanceado)", "DLSS (Balanced)", "DLSS (Equilibrado)").to_string(),
            "DLSS (Desempenho)" => self.tr("DLSS (Desempenho)", "DLSS (Performance)", "DLSS (Rendimiento)").to_string(),
            other => other.to_string(),
        }
    }

    // ───────────────────────────── coluna 2 ─────────────────────────────
    pub(crate) fn draw_project_hud(&mut self, ui: &mut egui::Ui) {
        if self.selected_home_project.is_external_engine() {
            self.draw_engine_profile_card(ui);
            return;
        }
        let pal = self.pal;
        let record = self.installed_record_for_selection();
        let quick = self.quick_for(&record);
        let enabled = record.is_some() && !self.working && !self.game_workload_active();
        let preset_title = self.tr("Preset gráfico", "Graphics preset", "Preset gráfico").to_string();
        let window_label = self.tr("Modo janela", "Window mode", "Modo de ventana").to_string();
        let fullscreen_text = self.tr("Tela cheia", "Fullscreen", "Pantalla completa").to_string();
        let windowed_text = self.tr("Janela", "Windowed", "Ventana").to_string();
                let hint = self.tr("[INSTALE O PROJETO PARA AJUSTAR]", "[INSTALL THE PROJECT TO ADJUST]", "[INSTALE EL PROYECTO PARA AJUSTAR]").to_string();
        let caps = self.gpu.caps();
        let initial_launcher = self.config.launcher_mode;
        let mut launcher_mode = initial_launcher;
        let mut changes: Vec<QuickChange> = Vec::new();
        let mut fps_value = quick.frame_rate;
        let mut fps_pending = self.quick_fps_pending;
        let mut fps_commit = false;

        let open_editor = self.profile_card(ui, enabled, |app,ui| {
            // O preset do motor vem primeiro e mostra apenas a plataforma selecionada.
            setting_row(ui, &pal, app.tr("Preset do motor", "Engine preset", "Preset del motor"), |ui| {
                let current_label = launcher_mode.label().replace("Xbox ", "");
                let options: Vec<style::SelectOption<XboxMode>> = XboxMode::ALL.iter().copied()
                    .map(|mode| {
                        let description = match mode {
                            XboxMode::SeriesS => app.tr("Preset de desempenho para o perfil Series S", "Performance preset for the Series S profile", "Preset de rendimiento para el perfil Series S"),
                            XboxMode::SeriesX => app.tr("Preset de qualidade para o perfil Series X", "Quality preset for the Series X profile", "Preset de calidad para el perfil Series X"),
                        };
                        style::SelectOption::new(mode, mode.label().replace("Xbox ", "")).description(description)
                    })
                    .collect();
                style::select_menu(ui, &pal, "project_launcher_mode", &mut launcher_mode, &current_label, &options, style::SELECT_WIDTH);
            });
            ui.add_space(style::SP_SM);

            // Preset gráfico fica logo depois do preset do motor.
            let profile_target = record.as_ref().map(|r| performance_profiles::Target::native(r, app.caps_for(r.gpu)));
            ui.add_enabled_ui(enabled, |ui| {
                setting_row(ui, &pal, &preset_title.to_uppercase(), |ui| {
                    app.draw_smart_profile(ui, "native_profile_selector", profile_target, style::SELECT_WIDTH);
                });
            });
            ui.add_space(style::SP_SM);

            ui.add_enabled_ui(enabled, |ui| {
                setting_row(ui, &pal, &window_label, |ui| {
                    let current = if quick.borderless { fullscreen_text.clone() } else { windowed_text.clone() };
                    let options = [
                        style::SelectOption::new(true, fullscreen_text.clone()).description(app.tr("Ocupa toda a tela sem bordas", "Borderless full-screen window", "Ventana completa sin bordes")),
                        style::SelectOption::new(false, windowed_text.clone()).description(app.tr("Executa em uma janela redimensionável", "Runs in a resizable window", "Se ejecuta en una ventana redimensionable")),
                    ];
                    let mut next = quick.borderless;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_window_mode", &mut next, &current, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::Fullscreen(next)); }
                });
                setting_row(ui, &pal, app.tr("Upscaling", "Upscaling", "Reescalado"), |ui| {
                    let current = quick_settings::upscale_label(&quick);
                    let current_index = UPSCALE_OPTIONS.iter().position(|(label, _, _)| *label == current).unwrap_or(0);
                    let options: Vec<style::SelectOption<usize>> = UPSCALE_OPTIONS.iter().enumerate()
                        .filter(|(index, _)| quick_settings::upscale_option_available(*index, caps))
                        .map(|(index, (label, _, mode))| {
                            let description = match *mode {
                                "quality" => app.tr("Prioriza nitidez e fidelidade visual", "Prioritizes sharpness and visual fidelity", "Prioriza nitidez y fidelidad visual"),
                                "balanced" => app.tr("Equilibra qualidade de imagem e FPS", "Balances image quality and FPS", "Equilibra calidad de imagen y FPS"),
                                "performance" => app.tr("Prioriza FPS com maior fator de escala", "Prioritizes FPS with a higher scaling factor", "Prioriza FPS con un factor de escala mayor"),
                                _ => app.tr("Desativa o upscaling", "Disables upscaling", "Desactiva el reescalado"),
                            };
                            style::SelectOption::new(index, app.localized_upscale_label(label)).description(description)
                        })
                        .collect();
                    let selected_label = app.localized_upscale_label(&current);
                    let mut selected = current_index;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_upscaling", &mut selected, &selected_label, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::Upscaling(selected)); }
                });
                let generator = quick.frame_generator.as_str();
                let allowed = |v: &str| record.as_ref().is_some_and(|r| quick_settings::generator_allowed(r.project,caps,v));
                let ready = allowed(generator);
                setting_row(ui, &pal, app.tr("Gerador de quadros", "Frame generator", "Generador de cuadros"), |ui| {
                    let mut options = vec![style::SelectOption::new("default", app.tr("Automático", "Automatic", "Automático"))];
                    for (value, label) in [("xess", "XeSS"), ("fsr", "FSR"), ("dlss", "DLSS"), ("mvfg", "MVFG"), ("ditto", "DittoSR")] {
                        if allowed(value) {
                            options.push(style::SelectOption::new(value, label));
                        }
                    }
                    let index = options.iter().position(|o| o.value == generator).unwrap_or(0);
                    let mut selected = options[index].value;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_generator", &mut selected, &options[index].title, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::Generator(selected)); }
                });
                setting_row(ui, &pal, app.tr("Geração de quadros", "Frame Generation", "Generación de fotogramas"), |ui| {
                    let mut selected = quick.frame_generation;
                    let options: Vec<_> = std::iter::once(0).chain(caps.frame_multipliers().iter().copied().filter(|&n| generator!="xess" || n==2))
                        .map(|n| if n == 0 {
                            style::SelectOption::new(n, app.tr("Desligado", "Off", "Desactivado"))
                        } else {
                            style::SelectOption::new(n, format!("{n}x")).description(app.fg_hint())
                        }).collect();
                    let label = if ready { app.localized_upscale_label(&quick_settings::frame_generation_label(&quick, caps)) }
                        else { app.tr("Automático", "Automatic", "Automático").to_string() };
                    let (_, changed) = ui.add_enabled_ui(ready, |ui| {
                        style::select_menu(ui, &pal, "quick_frame_generation", &mut selected, &label, &options, style::SELECT_WIDTH)
                    }).inner;
                    if ready && changed { changes.push(QuickChange::FrameGeneration(selected)); }
                });
                setting_row(ui, &pal, app.tr("Limite de FPS", "FPS limit", "Límite de FPS"), |ui| {
                    let response = ui.add(
                        egui::DragValue::new(&mut fps_value)
                            .range(0..=240)
                            .speed(0.5)
                            .custom_formatter(move |v, _| if v < 1.0 { DEFAULT_FPS.to_string() } else { format!("{:.0}", v) })
                            .custom_parser(|text| text.trim().parse::<f64>().ok()),
                    );
                    if response.changed() {
                        fps_pending = true;
                    }
                    if fps_pending && (response.drag_stopped() || response.lost_focus()) {
                        fps_commit = true;
                    }
                });
            });
            if record.is_none() {
                ui.add_space(style::SP_SM);
                ui.label(RichText::new(&hint).font(style::mono(style::FS_9_5)).extra_letter_spacing(0.5).color(pal.text_disabled));
            }
        });
        if self.game_workload_active() { return; }
        if launcher_mode != initial_launcher {
            self.config.launcher_mode = launcher_mode;
            save_config(&self.config);
        }
        self.quick_fps_pending = fps_pending && !fps_commit;
        if fps_pending {
            // Mantém o valor digitado/arrastado na tela até ser gravado.
            if let Some((_, q, at)) = self.quick.as_mut() {
                q.frame_rate = fps_value;
                *at = Instant::now();
            }
        }
        if fps_commit {
            changes.push(QuickChange::FrameRate(fps_value));
        }
        if open_editor {
            if let Some(record) = &record {
                self.open_game_settings(&record.id);
            }
        }
        if let Some(record) = record.as_ref() {
            for change in changes {
                match quick_settings::apply(record, caps, change, self.locale) {
                    Ok(note) => {
                        self.quick = None;
                        performance_profiles::invalidate(ui.ctx());
                        if let Some(note) = note {
                            self.status = note;
                        }
                    }
                    Err(err) => self.status = self.tr(
                        "Não foi possível gravar a configuração do jogo: {err}",
                        "Could not write the game settings: {err}",
                        "No se pudo guardar la configuración del juego: {err}",
                    ).replace("{err}", &err.to_string()),
                }
            }
        }
    }
    fn unavailable_profile_row(&self, ui: &mut egui::Ui, id: &str, label: &str) {
        let pal = self.pal;
        let text = self.tr("Indisponível", "Unavailable", "No disponible");
        ui.add_enabled_ui(false, |ui| {
            setting_row(ui, &pal, label, |ui| {
                let mut value = 0u8;
                let options = [style::SelectOption::new(0u8, text)];
                style::select_menu(ui, &pal, id, &mut value, text, &options, style::SELECT_WIDTH);
            });
        });
    }

    fn fg_hint(&self) -> &'static str {
        self.tr("O jogo pode limitar o multiplicador conforme o gerador e a GPU.", "The game may limit the multiplier depending on the generator and GPU.", "El juego puede limitar el multiplicador según el generador y la GPU.")
    }

    fn unavailable_graphics_rows(&self, ui: &mut egui::Ui) {
        self.unavailable_profile_row(ui, "na_graphics", self.tr("PRESET GRÁFICO", "GRAPHICS PRESET", "PRESET GRÁFICO"));
        self.unavailable_profile_row(ui, "na_window", self.tr("Modo janela", "Window mode", "Modo de ventana"));
        self.unavailable_profile_row(ui, "na_upscale", "Upscaling");
        self.unavailable_profile_row(ui, "na_generator", self.tr("Gerador de quadros", "Frame generator", "Generador de cuadros"));
        self.unavailable_profile_row(ui, "na_fg", "Frame Generation");
        self.unavailable_profile_row(ui, "na_fps", self.tr("Limite de FPS", "FPS limit", "Límite de FPS"));
    }

    fn profile_height_target(&self) -> f32 {
        if self.home_layout.columns >= 2 && (self.home_col_slot as u8) < self.home_layout.columns {
            self.home_eq_height
        } else { 0.0 }
    }

    fn profile_card(&mut self, ui: &mut egui::Ui, enabled: bool, controls: impl FnOnce(&mut Self, &mut egui::Ui)) -> bool {
        let pal = self.pal;
        let slot = self.home_col_slot;
        let mut edit = false;
        let natural = measured_profile_card(self.card(), ui, self.profile_height_target(), |ui| {
            card_header(ui, &pal, Glyph::Monitor, self.tr("Perfil", "Profile", "Perfil"), |ui| {
                edit = style::icon_button(ui, &pal, Icon::Gear, if self.game_workload_active() {self.game_lock_hint()} else {self.tr("Editar presets", "Edit presets", "Editar presets")}, enabled).clicked();
            });
            if self.game_workload_active() {
                let area = ui.add_enabled_ui(false, |ui| controls(self, ui)).response;
                if area.contains_pointer() {
                    egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), area.id.with("session"), |ui| { ui.label(self.game_lock_hint()); });
                }
            } else { controls(self, ui); }
        });
        if slot < self.home_nat.len() { self.home_nat[slot] = natural; }
        edit
    }

    fn draw_engine_profile_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let project = self.selected_home_project;
        let installed = self.external_engine_installation(project);
        let enabled = installed.as_ref().is_some_and(|r| r.executable.is_file() && project_registry::supports_gpu(project, external_engine_record_gpu(r).unwrap_or(self.gpu.vendor))) && self.external_engine_supported(project) && !self.working && !self.game_workload_active();
        let edit = self.profile_card(ui, enabled, |app,ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut next = app.config.engine_console(project);
                setting_row(ui, &pal, app.tr("Preset do motor", "Engine preset", "Preset del motor"), |ui| {
                    let options = CONSOLE_PRESETS.map(|v| style::SelectOption::new(v, v.label()));
                    let label = next.label();
                    style::select_menu(ui, &pal, (project, "engine_home_console"), &mut next, label, &options, style::SELECT_WIDTH);
                });
                if next != app.config.engine_console(project) {
                    app.config.set_engine_console(project, next);
                    save_config(&app.config);
                }
                if let Some(record) = installed.as_ref() {
                    app.draw_external_native_quick(ui, record);
                } else {
                    app.unavailable_graphics_rows(ui);
                }
            });
        });
        if edit { if let Some(record) = installed.as_ref() { self.open_external_game_settings(record, Screen::Home); } }
    }

    pub(crate) fn draw_external_native_quick(&mut self, ui: &mut egui::Ui, record: &ExternalEngineInstallation) {
        use crate::external_quick as native;
        let project = record.project;
        let gpu = external_engine_record_gpu(record).unwrap_or(self.gpu.vendor);
        let caps = self.caps_for(gpu);
        let pal = self.pal;
        let path = match native::settings_path(&self.config.install_root, record, gpu) {
            Ok(p) => p, Err(e) => { ui.label(format!("{e:#}")); return; }
        };
        let profile_target = performance_profiles::Target::external(&self.config.install_root, record, caps).ok();
        let profile_title = self.tr("PRESET GRÁFICO", "GRAPHICS PRESET", "PRESET GRÁFICO").to_string();
        setting_row(ui, &pal, &profile_title, |ui| {
            self.draw_smart_profile(ui, (project, "native_preset"), profile_target, style::SELECT_WIDTH);
        });
        let mut ini = match native::read(&path) { Ok(i) => i, Err(e) => { ui.label(format!("{e:#}")); return; } };
        let menu_path = path.with_file_name("menu_style.ini");
        let mut menu = if project == HomeProjectCard::MiniXs {
            match native::read(&menu_path) { Ok(i) => i, Err(e) => { ui.label(format!("{e:#}")); return; } }
        } else { ini::IniFile::parse("") };
        let mut changed = false;
        let mut menu_changed = false;
        for (key, title) in [
            ("display_mode", self.tr("Modo janela", "Window mode", "Modo de ventana")),
            ("upscaler", self.tr("Upscaling", "Upscaling", "Reescalado")),
            ("upscaler_mode", self.tr("Modo de upscaling", "Upscaling mode", "Modo de reescalado")),
            ("frame_generator", self.tr("Gerador de quadros", "Frame generator", "Generador de cuadros")),
            ("frame_generation", self.tr("Geração de quadros", "Frame Generation", "Generación de fotogramas")),
            ("frame_rate", self.tr("Limite de FPS", "FPS limit", "Límite de FPS")),
        ] {
            let key = if project == HomeProjectCard::Clancy && key == "display_mode" { "borderless" } else { key };
            let Some(field) = native::fields(project).iter().find(|f| f.key == key) else { continue; };
            let in_menu = project == HomeProjectCard::MiniXs && key == "display_mode";
            let separate = xess::switch(project).is_some();
            let active_xess = xess::selected(project, &ini);
            let current = if active_xess && key=="frame_generator" { Some("xess".into()) }
                else if active_xess && key=="frame_generation" { Some("2x".into()) }
                else if in_menu { menu.get(key) } else { ini.get(key) }.unwrap_or_else(|| "default".into());
            let mut next = current.clone();
            let generator = if active_xess { "xess".into() } else { ini.get("frame_generator").unwrap_or_else(|| "default".into()) };
            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr("Automático", "Automatic", "Automático"))];
            let fg = key == "frame_generation";
            let enabled = !fg || active_xess || native::profile_fg_enabled(project, &generator, caps);
            let values: &[&str] = if fg && !matches!(project, HomeProjectCard::Clancy | HomeProjectCard::RadeonCity) { &["off", "2x", "3x", "4x"] } else { field.values };
            if separate && key=="frame_generator" {
                options.push(style::SelectOption::new("xess".to_string(),"XeSS"));
            }
            let values = if active_xess && fg { &["off","2x"][..] } else { values };
            for &v in values {
                let allowed = native::allows(project, key, v, &generator, caps);
                if !allowed && (!fg || matches!(project,HomeProjectCard::Clancy | HomeProjectCard::RadeonCity)) { continue; }
                let label = match (key, v) {
                    ("borderless", "on") => self.tr("Tela sem bordas","Borderless","Sin bordes").to_owned(),
                    ("borderless", "off") => self.tr("Janela","Windowed","Ventana").to_owned(),
                    ("display_mode", "borderless") => self.tr("Tela sem bordas", "Borderless", "Sin bordes").to_string(),
                    ("display_mode", "borderless-windowed") => self.tr("Janela sem bordas", "Borderless window", "Ventana sin bordes").to_string(),
                    ("display_mode", "windowed") => self.tr("Janela", "Windowed", "Ventana").to_string(),
                    ("display_mode", "fullscreen") => self.tr("Tela cheia", "Fullscreen", "Pantalla completa").to_string(),
                    ("frame_generation", "off") => self.tr("Desativado", "Disabled", "Desactivado").to_string(),
                    ("upscaler", "off") => "TAAU".to_string(),
                    ("frame_rate", "0") => self.tr("Sem limite", "Unlimited", "Sin límite").to_string(),
                    ("frame_rate", _) => format!("{v} FPS"),
                    ("upscaler", "fsr") | ("frame_generator", "fsr") => "FSR".to_string(),
                    ("upscaler", "dlss") | ("frame_generator", "dlss") => "DLSS".to_string(),
                    ("upscaler", "xess") | ("frame_generator", "xess") => "XeSS".to_string(),
                    _ => i18n::translate_option_value(self.locale, v),
                };
                let mut option = style::SelectOption::new(v.to_string(), label);
                if native::needs_mfg_runtime(project, key, v, &generator, caps) {
                    option = option.description(i18n::ui_text(self.locale, "profile.mfg_runtime"));
                } else if native::experimental_cap(project, key, v) {
                    option = option.description(i18n::ui_text(self.locale, "profile.experimental_cap"));
                }
                if fg && !allowed { option = option.description(self.fg_hint()); }
                options.push(option);
            }
            let title_value = if !enabled { options[0].title.clone() } else { options.iter().find(|o| o.value == current).map(|o| o.title.clone()).unwrap_or_else(|| current.clone()) };
            setting_row(ui, &pal, title, |ui| {
                let (response, _) = ui.add_enabled_ui(enabled, |ui| {
                    style::select_menu(ui, &pal, (project, key), &mut next, &title_value, &options, style::SELECT_WIDTH)
                }).inner;
                let override_var = field.env.filter(|var| std::env::var_os(var).is_some());
                if project == HomeProjectCard::SherexAmd && matches!(key, "frame_generator" | "frame_generation") {
                    response.on_hover_text(i18n::ui_text(self.locale, "The saved Frame Generation choice is passed to Sherex at the next launch. Automatic uses the engine default."));
                } else if let Some(var) = override_var {
                    response.on_hover_text(format!("{var} {}", self.tr("está definido; o motor pode priorizar o ambiente.", "is set; the engine may prioritize the environment.", "está definida; el motor puede priorizar el entorno.")));
                } else if fg {
                    response.on_hover_text(self.fg_hint());
                }
            });
            if enabled && next != current {
                if separate && key=="frame_generator" && next=="xess" {
                    xess::set_switch(project,&mut ini,true);
                    changed=true;
                } else if in_menu {
                    native::set(&mut menu, key, &next, "");
                    menu_changed = true;
                } else {
                    if project == HomeProjectCard::Jaxe && key == "display_mode" { ini.remove("borderless"); }
                    native::set(&mut ini, key, &next, "picture");
                    native::normalize(&mut ini, project, key, &next, caps);
                    changed = true;
                }
            }
        }
        if changed || menu_changed {
            let result = (|| -> anyhow::Result<()> {
                if changed {
                    integrations::atomic_write(&path, ini.to_text().as_bytes())?;
                    if matches!(project, HomeProjectCard::VodkaRdna | HomeProjectCard::Vodka | HomeProjectCard::MiniXs) {
                        integrations::atomic_write(&path.with_file_name("runnerauto-native-settings"), b"native")?;
                    }
                }
                if menu_changed { integrations::atomic_write(&menu_path, menu.to_text().as_bytes())?; }
                Ok(())
            })();
            match result { Ok(()) => { self.status = i18n::ui_text(self.locale, "profile.native_saved"); performance_profiles::invalidate(ui.ctx()); }, Err(e) => self.error_dialog = Some(format!("{e:#}")) }
        }
    }

    // ───────────────────────────── coluna 3 ─────────────────────────────
    /// Mede disco e cache em segundo plano, no máximo uma varredura por vez.
    pub(crate) fn draw_col_info(&mut self, ui: &mut egui::Ui) {
        self.ensure_disk_scan();
        let pal = self.pal;
        let (benchmark, benchmark_error) = match benchmarks::find(self.selected_home_project.label()) {
            Ok(entry) => (entry, None),
            Err(error) => (None, Some(error.to_string())),
        };
        let title = self.tr("Hardware", "Hardware", "Hardware").to_string();
        let gpu_name = self
            .gpu
            .names
            .first()
            .cloned()
            .unwrap_or_else(|| self.tr("GPU não identificada", "GPU not identified", "GPU no identificada").to_string());
        let updates = self.pending_updates();
        let (_,compatible) = self.package_requirements();
        let source_line = if let Some(error) = &benchmark_error {
            format!("{} · {}", self.tr("ERRO AO LER benchmarks.json", "COULD NOT READ benchmarks.json", "ERROR AL LEER benchmarks.json"), ellipsize(error, 52))
        } else if benchmark.and_then(|entry| entry.metric_evidence.as_deref()) == Some("user_reported_unverified") {
            self.tr(
                "FONTE: RELATO DO USUÁRIO · NÃO VERIFICADO",
                "SOURCE: USER-REPORTED · UNVERIFIED",
                "FUENTE: INFORMADO POR EL USUARIO · NO VERIFICADO",
            ).to_string()
        } else if self.selected_home_project == HomeProjectCard::VodkaRdna {
            "VGLALALA · RX 7900 XTX · 1080p · Series X · RT ON · FG OFF".to_owned()
        } else if benchmark.is_some() {
            self.tr(
                "FONTE: data/benchmarks.json · DADOS MANTIDOS MANUALMENTE",
                "SOURCE: data/benchmarks.json · MANUALLY MAINTAINED DATA",
                "FUENTE: data/benchmarks.json · DATOS MANTENIDOS MANUALMENTE",
            ).to_string()
        } else {
            self.tr(
                "SEM REFERÊNCIA CADASTRADA EM data/benchmarks.json",
                "NO REFERENCE ENTRY IN data/benchmarks.json",
                "SIN REFERENCIA REGISTRADA EN data/benchmarks.json",
            ).to_string()
        };
        let source_tip = self.tr(
            "As referências exibidas vêm do arquivo data/benchmarks.json, incluído no código-fonte e embutido no aplicativo durante a compilação. Para atualizar manualmente, edite esse arquivo e gere uma nova build. Os campos aceitam números ou textos como N/A e faixas. Uma futura API poderá fornecer o mesmo formato JSON sem alterar esta interface. Estes valores não são medições em tempo real deste computador.",
            "The displayed references come from data/benchmarks.json, included in the source and embedded into the app at build time. To update manually, edit this file and rebuild the app. Fields accept numbers or text such as N/A and ranges. A future API can provide the same JSON format without changing this interface. These values are not real-time measurements from this computer.",
            "Las referencias mostradas provienen de data/benchmarks.json, incluido en el código fuente e integrado en la aplicación durante la compilación. Para actualizar manualmente, edite este archivo y genere una nueva compilación. Los campos aceptan números o textos como N/A y rangos. Una futura API podrá proporcionar el mismo formato JSON sin cambiar esta interfaz. Estos valores no son mediciones en tiempo real de este equipo.",
        ).to_string();
        let status_text = if !compatible {
            Some(self.tr("GPU ou plataforma sem build compatível para este projeto.", "No compatible build for this GPU or platform.", "Sin build compatible para esta GPU o plataforma.").to_string())
        } else if updates > 0 {
            Some(format!("{} {}", updates, self.tr("atualização(ões) disponível(is).", "update(s) available.", "actualización(es) disponible(s).")))
        } else { None };
        let slot = self.home_col_slot;
        let eq_h = if self.home_layout.columns >= 2 && (slot as u8) < self.home_layout.columns { self.home_eq_height } else { 0.0 };
        let mut natural_h = 0.0_f32;
        self.card().show(ui, |ui| {
            // A igualdade de altura é aplicada DEPOIS do conteúdo (veja o fim do bloco). Aplicar
            // `set_min_height(eq_h)` antes expandia o espaço vertical disponível e qualquer widget que
            // consome "o restante da altura" (ScrollArea, linhas centralizadas) crescia junto com ele,
            // realimentando a medição a cada quadro e fazendo as colunas crescerem em loop.
            let top = ui.cursor().top();
            (|ui: &mut egui::Ui| {
            ui.set_width(ui.available_width());
            card_header(ui, &pal, Glyph::Chip, &title, |ui| {
                style::chip(ui, self.gpu.vendor.label(), if compatible { pal.success } else { pal.warning });
            });
            ui.label(style::caps(&pal, self.tr("GPU DETECTADA NESTE PC", "GPU DETECTED ON THIS PC", "GPU DETECTADA EN ESTE PC")));
            ui.add(egui::Label::new(RichText::new(&gpu_name).font(style::mono(style::FS_10_5)).color(pal.text_primary)).truncate()).on_hover_text(&gpu_name);
            ui.add_space(style::SP_SM);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(style::caps(&pal, self.tr("REFERÊNCIAS DO PROJETO", "PROJECT REFERENCES", "REFERENCIAS DEL PROYECTO")));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(self.selected_home_project.label()).font(style::mono(style::FS_9)).color(pal.text_disabled));
                });
            });
            ui.add(egui::Label::new(RichText::new(self.tr(
                "Referências cadastradas no código-fonte — não são medições ao vivo deste PC.",
                "References maintained in source code — not live measurements from this PC.",
                "Referencias mantenidas en el código fuente — no son mediciones en vivo de este PC.",
            )).font(style::sans(HOME_PANEL_META_SIZE)).color(pal.text_disabled)).wrap());
            ui.add_space(style::SP_SM);

            // Quatro indicadores editoriais em 2 × 2, lidos do JSON embutido.
            let gap = 8.0;
            let tile_w = ((ui.available_width() - gap) / 2.0).max(96.0);
            let size = Vec2::new(tile_w, 64.0);
            let fps = benchmark.map(|b| b.avg_fps.display());
            let stability = benchmark.map(|b| b.stability.display());
            let graphics = benchmark.map(|b| b.graphics.display());
            let story = benchmark.map(|b| b.story.display());
            let fps_unit = if benchmark.map(|b| b.avg_fps.is_numeric()).unwrap_or(false) { "FPS" } else { "" };
            // O JSON não define unidades para estabilidade, gráficos e história; exiba os números sem inferir "%".
            let stability_unit = "";
            let graphics_unit = "";
            let story_unit = "";
            let hue = |dark: [u8; 3], light: [u8; 3]| {
                let [r, g, b] = if pal.dark { dark } else { light };
                Color32::from_rgb(r, g, b)
            };
            let green = hue([61, 220, 110], [18, 135, 62]);
            let blue = hue([55, 160, 255], [20, 100, 200]);
            let purple = hue([165, 115, 255], [112, 62, 205]);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                metric_tile(ui, &pal, size, Glyph::Bars,
                    self.tr("FPS médio", "Average FPS", "FPS promedio"),
                    fps.as_deref(), fps_unit, green,
                    self.tr("Média de FPS informada no benchmarks.json. Não é FPS em tempo real neste computador.", "Average FPS recorded in benchmarks.json. Not real-time FPS on this computer.", "FPS promedio informado en benchmarks.json. No es FPS en tiempo real en este equipo."));
                metric_tile(ui, &pal, size, Glyph::Diamond,
                    self.tr("Estabilidade", "Stability", "Estabilidad"),
                    stability.as_deref(), stability_unit, blue,
                    self.tr("Pontuação de estabilidade como cadastrada no benchmarks.json; nenhuma unidade adicional é presumida.", "Stability score as recorded in benchmarks.json; no additional unit is assumed.", "Puntuación de estabilidad tal como aparece en benchmarks.json; no se presupone una unidad adicional."));
            });
            ui.add_space(gap);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                metric_tile(ui, &pal, size, Glyph::Chip,
                    self.tr("Gráficos", "Graphics", "Gráficos"),
                    graphics.as_deref(), graphics_unit, purple,
                    self.tr("Pontuação gráfica como cadastrada no benchmarks.json; nenhuma unidade adicional é presumida.", "Graphics score as recorded in benchmarks.json; no additional unit is assumed.", "Puntuación gráfica tal como aparece en benchmarks.json; no se presupone una unidad adicional."));
                metric_tile(ui, &pal, size, Glyph::Gamepad,
                    self.tr("História", "Story", "Historia"),
                    story.as_deref(), story_unit, green,
                    self.tr("Valor de história como cadastrado no benchmarks.json. N/A significa que não há dado disponível.", "Story value as recorded in benchmarks.json. N/A means no data is available.", "Valor de historia tal como aparece en benchmarks.json. N/A significa que no hay datos disponibles."));
            });
            ui.add_space(gap);
            // Memória em cartões lado a lado: VRAM e RAM têm áreas próprias,
            // números destacados e alinhamento consistente em vez de linhas concatenadas.
            ui.columns(2, |columns| {
                reference_memory_tile(
                    &mut columns[0], &pal,
                    self.tr("VRAM", "VRAM", "VRAM"),
                    benchmark.map(|b| b.memory.vram.as_str()).unwrap_or("N/A"),
                    purple,
                    Glyph::Chip,
                    self.tr("Referência de memória de vídeo cadastrada em benchmarks.json; não é leitura ao vivo.", "Video memory reference recorded in benchmarks.json; not a live reading.", "Referencia de memoria de vídeo registrada en benchmarks.json; no es lectura en vivo."),
                );
                reference_memory_tile(
                    &mut columns[1], &pal,
                    self.tr("RAM", "RAM", "RAM"),
                    benchmark.map(|b| b.memory.ram.as_str()).unwrap_or("N/A"),
                    blue,
                    Glyph::Diamond,
                    self.tr("Referência de memória do sistema cadastrada em benchmarks.json; não é leitura ao vivo.", "System memory reference recorded in benchmarks.json; not a live reading.", "Referencia de memoria del sistema registrada en benchmarks.json; no es lectura en vivo."),
                );
            });
            ui.add_space(style::SP_SM);
            ui.add(egui::Label::new(
                RichText::new(source_line.to_uppercase())
                    .font(style::mono(style::FS_9))
                    .extra_letter_spacing(0.35)
                    .color(pal.text_secondary),
            ).wrap()).on_hover_text(source_tip);

            // Armazenamento.
            ui.add_space(style::SP_SM);
            self.draw_project_usage(ui);
            if !self.storage_open && compatible { return; }
            ui.add_space(style::SP_SM);
            if let Some(status_text) = &status_text { status_banner(ui, Glyph::Bolt, if compatible { pal.success } else { pal.warning }, status_text); }
        })(ui);
            // Altura natural = só o conteúdo (independente de `eq_h`); depois completa até a coluna mais alta.
            natural_h = finish_home_height(ui, top, eq_h);
        });
        if slot < 3 { self.home_nat[slot] = natural_h; }
    }
}
