//! As três colunas da Home: VERSÕES, PERFIL e HARDWARE.
//!
//! Visual: design system Nothing do app (`src/style/`), com o verde-turquesa (`pal.success`) como único
//! acento. As referências da coluna HARDWARE são lidas de `data/benchmarks.json`; não são telemetria local.

use super::*;
use crate::benchmarks;
use crate::quick_settings::{self, QuickChange, QuickSettings, UPSCALE_OPTIONS};
use eframe::egui::{Color32, Rect, Sense, Shape, Vec2};

const HOME_PANEL_HEADER_HEIGHT: f32 = 28.0;
const HOME_PANEL_HEADER_ICON_SIZE: f32 = 22.0;
const HOME_PANEL_BODY_SIZE: f32 = style::FS_12;
const HOME_PANEL_META_SIZE: f32 = style::FS_10_5;
const HOME_PANEL_FINE_SIZE: f32 = style::FS_9_5;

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
    ui.add(egui::Label::new(RichText::new(about).font(style::sans(HOME_PANEL_BODY_SIZE)).color(pal.text_secondary)).wrap());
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
fn kv_line(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str, value_color: Color32) {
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

    // ───────────────────────────── coluna 1 ─────────────────────────────
    pub(crate) fn draw_col_version(&mut self, ui: &mut egui::Ui) {
        if self.selected_home_project.is_external_engine() {
            self.draw_engine_version_card(ui);
            return;
        }
        let pal = self.pal;
        let title = self.tr("Versões", "Versions", "Versiones").to_string();
        let working = self.working;
        let updates_pending = self.config.installations.iter().filter(|i| self.latest_for_install(i).map(|r| r.version() != i.version).unwrap_or(false)).count();
        let refresh_tip = if updates_pending > 0 {
            format!("{}  ·  {}", self.tr("Verificar updates", "Check updates", "Buscar actualizaciones"), updates_pending)
        } else {
            self.tr("Verificar updates", "Check updates", "Buscar actualizaciones").to_string()
        };
        let st = self.catalog_state();
        let releases = self.current_releases();
        let selected = self.selected_release();
        let list_items: Vec<ListItem> = releases
            .iter()
            .map(|item| ListItem {
                label: item.display_name().replace("  ·  ", " · "),
                tooltip: item.display_name(),
                selected: st.option.as_ref().map(|o| o.release.tag_name == item.release.tag_name).unwrap_or(false),
            })
            .collect();
        let installed_version = self
            .config
            .installations
            .iter()
            .find(|i| i.project == self.selected_project && i.platform == self.config.platform && i.gpu == self.gpu.vendor)
            .map(|i| i.version.clone());
        let list_title = self.tr("Outras versões", "Other versions", "Otras versiones").to_string();
        let loading_text = self.tr("[LOADING] CONSULTANDO RELEASES", "[LOADING] CHECKING RELEASES", "[LOADING] BUSCANDO RELEASES").to_string();
        let no_release = compatible_message(self.selected_project, self.config.platform, self.gpu.vendor).to_string();
        let loaded = self.catalog_loaded;
        let mut refresh = false;
        let mut picked: Option<usize> = None;
        let mut install: Option<(ReleaseOption, bool)> = None;
        let mut toggle_notes = false;
        let mut open_releases = false;
        let mut open_alternative_releases = false;
        let mut open_github: Option<String> = None;

        let card = self.selected_home_project;
        let about = match card {
            HomeProjectCard::LarpNeo => self.tr("Edição C++ experimental. Apenas versões de pré-lançamento.", "Experimental C++ edition. Pre-release builds only.", "Edición experimental en C++. Solo versiones preliminares."),
            HomeProjectCard::LarpAmd => self.tr("Pacotes para placas AMD Radeon.", "Packages for AMD Radeon cards.", "Paquetes para tarjetas AMD Radeon."),
            _ => self.tr("Pacotes para NVIDIA, AMD e Linux / Proton.", "Packages for NVIDIA, AMD and Linux / Proton.", "Paquetes para NVIDIA, AMD y Linux / Proton."),
        }
        .to_string();
        let channel = self.selected_project.channel();
        let badge_color = channel.color(&pal);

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
            card_header(ui, &pal, Glyph::Cube, &title, |ui| {
                if style::icon_button(ui, &pal, Icon::Refresh, &refresh_tip, !working).clicked() {
                    refresh = true;
                }
                if installed_version.is_some() && style::icon_button(ui, &pal, Icon::History, &self.tr_source("Version history"), !working && !self.game_workload_active()).clicked() {
                    self.open_rollback();
                }
            });
            if !loaded {
                ui.add_space(style::SP_SM);
                let game_running = self.game_is_running();
                let label = if game_running && !self.catalog_fetching {
                    self.tr("CATÁLOGO PAUSADO DURANTE O JOGO", "CATALOG PAUSED WHILE PLAYING", "CATÁLOGO EN PAUSA DURANTE EL JUEGO")
                } else { &loading_text };
                ui.label(RichText::new(label).font(style::mono(style::FS_9_5)).extra_letter_spacing(0.5).color(pal.text_secondary));
                if self.catalog_fetching && !game_running {
                    ui.add_space(style::SP_SM);
                    let bar = ui.available_width().min(240.0);
                    // Anima somente enquanto existe uma consulta remota ativa.
                    style::segment_bar(ui, &pal, None, bar, 7.0, pal.success);
                }
                return;
            }

            let version = st.option.as_ref().map(|o| o.version()).unwrap_or("--");
            version_hero(ui, &pal, version, &about, card.repository(), channel.label(self.locale), badge_color);
            picked = choice_list(ui, &pal, "release_list", &list_title, &list_items, !working);
            ui.add_space(style::SP_SM);

            let Some(option) = st.option.as_ref() else {
                ui.add_space(style::SP_SM);
                if let Some(error) = self.catalog_release_errors.get(&self.selected_project) {
                    status_banner(ui, Glyph::Bolt, pal.warning, &format!("{}: {}", self.tr("Não foi possível carregar as versões oficiais", "Could not load official releases", "No se pudieron cargar las versiones oficiales"), error));
                } else {
                    ui.add(egui::Label::new(RichText::new(&no_release).font(style::sans(style::FS_12)).color(pal.warning)).wrap());
                }
                ui.add_space(style::SP_SM);
                centered_action_row(ui, |ui| {
                    if card == HomeProjectCard::LarpAmd {

                        if style::button(ui, &pal, "GTAHUB", BtnKind::Ghost, Icon::None, true).on_hover_text(card.repository_url()).clicked() {

                            open_github = Some(card.repository_url().to_string());

                        }

                    } else {
                    if style::button(ui, &pal, self.tr("NOTAS", "NOTES", "NOTAS"), BtnKind::Ghost, Icon::None, true).clicked() {
                        open_releases = true;
                    }
                    if style::button(ui, &pal, "GITHUB", BtnKind::Ghost, Icon::None, true).clicked() {
                        open_github = Some(card.repository_url().to_string());
                    }
                    if style::button(ui, &pal, self.tr("RELEASES", "RELEASES", "VERSIONES"), BtnKind::Ghost, Icon::None, true).clicked() {
                        open_releases = true;
                    }
                    }
                    if let Some(alternative_url) = card.alternative_releases_url() {
                        if style::button(ui, &pal, self.tr("FONTE ALTERNATIVA", "ALTERNATIVE SOURCE", "FUENTE ALTERNATIVA"), BtnKind::Ghost, Icon::None, true)
                            .on_hover_text(alternative_url).clicked()
                        {
                            open_alternative_releases = true;
                        }
                    }
                });
                return;
            };
            let date = option.release.published_at.as_deref().map(|d| d.get(0..10).unwrap_or(d).to_string()).unwrap_or_else(|| "--".to_string());
            let kind = format!(
                "{} / {}",
                if st.is_update_asset { self.tr("ATUALIZAÇÃO", "UPDATE", "ACTUALIZACIÓN") } else { self.tr("COMPLETO", "FULL", "COMPLETO") },
                if option.release.prerelease { self.tr("Pré-lançamento", "Pre-release", "Prelanzamiento") } else { self.tr("Lançamento", "Release", "Lanzamiento") }
            );
            style::stat_row(ui, &pal, self.tr("Arquivo", "File", "Archivo"), &option.asset.name, pal.text_primary);
            let asset_size_label = if option.asset.size == 0 { "N/D".to_string() } else { format_bytes(option.asset.size) };
            style::stat_row(ui, &pal, self.tr("Tamanho", "Size", "Tamaño"), &asset_size_label, pal.text_primary);
            style::stat_row(ui, &pal, self.tr("Publicada em", "Published on", "Publicado el"), &date, pal.text_primary);
            style::stat_row_last(ui, &pal, self.tr("Tipo", "Type", "Tipo"), &kind, if option.release.prerelease { pal.warning } else { pal.text_primary });
            ui.add_space(style::SP_SM);

            // Ação principal e estado, na ordem do mockup: botão (quando há o que fazer) → faixa de estado.
            let existing = installed_version.is_some();
            let same_version = installed_version.as_deref() == Some(option.version());
            let blocked_update_only = st.is_update_asset && !st.existing;
            if !st.option_compatible {
                status_banner(ui, Glyph::Bolt, pal.warning, self.tr("Este pacote não corresponde à GPU/plataforma detectada. A instalação foi bloqueada para evitar substituir arquivos por uma build incompatível.", "This package does not match the detected GPU/platform. Installation was blocked to prevent replacing files with an incompatible build.", "Este paquete no coincide con la GPU/plataforma detectada. Se bloqueó la instalación para evitar reemplazar archivos con una versión incompatible."));
            } else if blocked_update_only {
                status_banner(ui, Glyph::Bolt, pal.warning, self.tr("Este pacote UPDATE exige uma instalação anterior. Escolha uma release FULL.", "This UPDATE package requires a previous installation. Choose a FULL release.", "Este paquete UPDATE requiere una instalación anterior. Elige una versión FULL."));
            } else if same_version {
                // Estado informativo discreto: sem caixa, fundo ou borda para não competir
                // visualmente com o botão principal da release.
                ui.horizontal(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_glyph(ui.painter(), Glyph::Check, icon_rect.shrink(1.0), pal.success);
                    ui.label(RichText::new(self.tr("Projeto instalado e já na versão mais recente.", "Project is installed and already up to date.", "El proyecto está instalado y ya está actualizado."))
                        .font(style::sans(style::FS_12)).color(pal.text_secondary));
                });
            }
            // Ação principal alinhada à direita para manter a coluna VERSÕES limpa.
            ui.horizontal(|ui| {
                let state_label = if same_version {
                    self.tr("VERSÃO ATUAL INSTALADA", "CURRENT VERSION INSTALLED", "VERSIÓN ACTUAL INSTALADA")
                } else if existing {
                    self.tr("NOVA VERSÃO DISPONÍVEL", "NEW VERSION AVAILABLE", "NUEVA VERSIÓN DISPONIBLE")
                } else {
                    self.tr("PRONTO PARA INSTALAR", "READY TO INSTALL", "LISTO PARA INSTALAR")
                };
                ui.label(RichText::new(state_label).font(style::mono(style::FS_9)).color(pal.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(selected) = selected.as_ref() {
                        if st.option_compatible && !blocked_update_only {
                            let label = if same_version { self.tr("Reinstalar", "Reinstall", "Reinstalar") } else if existing { self.tr("Atualizar", "Update", "Actualizar") } else { self.tr("Instalar", "Install", "Instalar") };
                            let enabled = !working && asset_is_compatible(selected.project, &selected.release, &selected.asset, self.config.platform, self.gpu.vendor);
                            if style::button(ui, &pal, label, BtnKind::Success, Icon::Download, enabled).clicked() {
                                install = Some((selected.clone(), existing));
                            }
                        }
                    }
                });
            });

            ui.add_space(style::SP_SM);
            centered_action_row(ui, |ui| {
                if card == HomeProjectCard::LarpAmd {

                    if style::button(ui, &pal, "GTAHUB", BtnKind::Ghost, Icon::None, true).on_hover_text(card.repository_url()).clicked() {

                        open_github = Some(card.repository_url().to_string());

                    }

                } else {
                if style::button(ui, &pal, self.tr("NOTAS", "NOTES", "NOTAS"), BtnKind::Ghost, Icon::None, true).clicked() {
                    toggle_notes = true;
                }
                if style::button(ui, &pal, "GITHUB", BtnKind::Ghost, Icon::None, true).clicked() {
                    open_github = Some(card.repository_url().to_string());
                }
                if style::button(ui, &pal, self.tr("RELEASES", "RELEASES", "VERSIONES"), BtnKind::Ghost, Icon::None, true).clicked() {
                    open_releases = true;
                }
                }
                if card.alternative_releases_url().is_some()
                    && style::button(ui, &pal, self.tr("FONTE ALTERNATIVA", "ALTERNATIVE SOURCE", "FUENTE ALTERNATIVA"), BtnKind::Ghost, Icon::None, true).clicked()
                {
                    open_alternative_releases = true;
                }
            });
            if self.show_release_notes && card != HomeProjectCard::LarpAmd {
                ui.add_space(style::SP_SM);
                egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.label(
                        RichText::new(option.release.body.as_deref().unwrap_or(self.tr("Esta release não possui notas.", "This release has no notes.", "Esta versión no tiene notas.")))
                            .font(style::sans(style::FS_13))
                            .color(pal.text_primary),
                    );
                });
            }
        })(ui);
            // Altura natural = só o conteúdo (independente de `eq_h`); depois completa até a coluna mais alta.
            natural_h = finish_home_height(ui, top, eq_h);
        });
        if slot < 3 { self.home_nat[slot] = natural_h; }

        if let Some(index) = picked {
            if let Some(item) = releases.get(index) {
                self.selected_release_tag = item.release.tag_name.clone();
            }
        }
        if let Some((option, existing)) = install {
            self.start_install(option, existing);
        }
        if toggle_notes {
            self.show_release_notes = !self.show_release_notes;
        }
        if let Some(url) = open_github {
            self.open_project_link(&url);
        }
        if open_releases {
            self.open_project_link(self.selected_project.releases_url());
        }
        if open_alternative_releases {
            if let Some(url) = card.alternative_releases_url() { self.open_project_link(url); }
        }
        if refresh {
            self.refresh_catalog();
        }
    }

    fn draw_engine_version_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let project = self.selected_home_project;
        let installed = self.external_engine_installation(project);
        let supported = self.external_engine_supported(project);
        let title = self.tr("Versões", "Versions", "Versiones").to_string();
        let working = self.working;
        let releases = self.engine_releases(project).to_vec();
        let selected = self.selected_engine_release(project);
        let selected_tag = selected.as_ref().map(|r| r.tag_name.clone()).unwrap_or_default();
        let items: Vec<ListItem> = releases
            .iter()
            .map(|r| {
                let date = r.published_at.as_deref().and_then(|d| d.get(0..10)).unwrap_or("--");
                let kind = if r.prerelease { self.tr("Pré", "Pre-release", "Previa") } else { self.tr("Release", "Release", "Versión") };
                let label = format!("{} · {} · {}", r.tag_name, date, kind);
                let tooltip = if engine_release_installable(project, self.gpu.vendor, r) && supported { label.clone() } else {
                    format!("{} · {}", label, self.tr("Somente consulta", "View only", "Solo consulta"))
                };
                ListItem { tooltip, label, selected: r.tag_name == selected_tag }
            })
            .collect();
        let list_title = self.tr("Outras versões", "Other versions", "Otras versiones").to_string();
        let error = self.engine_release_errors.get(&project).cloned();
        let loaded = self.engine_releases_loaded.contains(&project);
        let blocked = match (project, self.config.platform, self.gpu.vendor) {
            _ if supported => None,
            (_, TargetOs::Linux, _) => Some(self.tr(
                "Instalação do motor CLI disponível nesta versão somente para Windows x64.",
                "CLI engine installation is available only on Windows x64 in this version.",
                "La instalación del motor CLI solo está disponible en Windows x64 en esta versión.",
            )),
            (HomeProjectCard::Vodka, _, GpuVendor::Nvidia) => Some(self.tr(
                "VODKA exige CPU x64 com AVX2. Instalação bloqueada neste processador.",
                "VODKA requires an x64 CPU with AVX2. Installation is blocked on this processor.",
                "VODKA requiere una CPU x64 con AVX2. La instalación está bloqueada en este procesador.",
            )),
            (HomeProjectCard::Vodka, _, GpuVendor::Amd) => Some(self.tr(
                "VODKA em Radeon é experimental: requer RDNA2+ (RX 6000/7000/9000), AVX2 e release estável v0.7.0+.",
                "VODKA on Radeon is experimental: requires RDNA2+ (RX 6000/7000/9000), AVX2, and stable release v0.7.0+.",
                "VODKA en Radeon es experimental: requiere RDNA2+ (RX 6000/7000/9000), AVX2 y una versión estable v0.7.0 o posterior.",
            )),
            (HomeProjectCard::Vodka, _, _) => Some(self.tr(
                "VODKA aceita NVIDIA e AMD Radeon RDNA2+ experimental, além de exigir CPU x64 com AVX2.",
                "VODKA supports NVIDIA and experimental AMD Radeon RDNA2+, and requires an x64 CPU with AVX2.",
                "VODKA admite NVIDIA y AMD Radeon RDNA2+ experimental, y requiere una CPU x64 con AVX2.",
            )),
            (HomeProjectCard::SherexAmd, _, _) => Some(self.tr(
                "Sherex AMD requer Windows x64 com GPU AMD Radeon.",
                "Sherex AMD requires Windows x64 with an AMD Radeon GPU.",
                "Sherex AMD requiere Windows x64 con una GPU AMD Radeon.",
            )),
            (HomeProjectCard::Jaxe, _, _) => Some(self.tr(
                "JAXE aceita somente GPU AMD Radeon RX 6000 ou mais recente.",
                "JAXE supports only AMD Radeon RX 6000 or newer GPUs.",
                "JAXE solo admite GPU AMD Radeon RX 6000 o posteriores.",
            )),
            (HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder, _, _) => Some(self.tr("Requer Windows x64 e GPU AMD ou NVIDIA.", "Requires Windows x64 and AMD or NVIDIA GPU.", "Requiere Windows x64 y GPU AMD o NVIDIA.")),
            _ => Some(self.tr(
                "MiniXS requer Windows x64 e GPU AMD ou NVIDIA.",
                "MiniXS requires Windows x64 and an AMD or NVIDIA GPU.",
                "MiniXS requiere Windows x64 y una GPU AMD o NVIDIA.",
            )),
        };
        let mut refresh = false;
        let mut install = false;
        let mut local = false;
        let mut link: Option<String> = None;
        let mut picked: Option<usize> = None;

        // A coluna externa usa a mesma medição e a mesma largura das colunas LARP.
        // Sem registrar a altura natural, o equalizador da Home recebia zero neste slot.
        let slot = self.home_col_slot;
        let eq_h = if self.home_layout.columns >= 2 && (slot as u8) < self.home_layout.columns { self.home_eq_height } else { 0.0 };
        let mut natural_h = 0.0_f32;
        self.card().show(ui, |ui| {
            let top = ui.cursor().top();
            let content_width = ui.available_width().max(1.0);
            ui.set_min_width(content_width);
            ui.set_max_width(content_width);
            ui.set_width(content_width);
            card_header(ui, &pal, Glyph::Cube, &title, |ui| {
                if style::icon_button(ui, &pal, Icon::Refresh, self.tr("Verificar versões", "Check versions", "Buscar versiones"), true).clicked() {
                    refresh = true;
                }
            });
            let hero_description = if project == HomeProjectCard::SherexAmd {
                self.tr(
                    "Port AMD derivado de VODKA; perfis e opções suportados são aplicados pelo RunnerAuto, sem abrir o launcher gráfico.",
                    "AMD port derived from VODKA; supported profiles and settings are applied by RunnerAuto without opening the graphical launcher.",
                    "Port AMD derivado de VODKA; RunnerAuto aplica los perfiles y opciones compatibles sin abrir el launcher gráfico.",
                )
            } else if project == HomeProjectCard::Jaxe {
                self.tr(
                    "Compatibilidade Xbox Series para Windows, otimizada para GPUs AMD Radeon RX 6000 ou mais recentes. O RunnerAuto baixa a release oficial e inicia pelo CLI.",
                    "Xbox Series compatibility for Windows, tuned for AMD Radeon RX 6000 or newer. RunnerAuto downloads the official release and launches through its CLI.",
                    "Compatibilidad Xbox Series para Windows, optimizada para AMD Radeon RX 6000 o más nuevas. RunnerAuto descarga la release oficial e inicia por CLI.",
                )
            } else if project == HomeProjectCard::Vodka {
                self.tr(
                    "Runtime CLI Windows x64. Radeon RDNA2+ pode apresentar instabilidade em algumas versões; em AMD, comece com FSR e Frame Generation desligado.",
                    "Windows x64 runtime CLI. Radeon RDNA2+ may be unstable on some versions; on AMD, start with FSR and Frame Generation off.",
                    "Runtime CLI Windows x64. Radeon RDNA2+ puede presentar inestabilidad en algunas versiones; en AMD, empieza con FSR y Frame Generation desactivado.",
                )
            } else {
                self.tr(
                    "Motor CLI independente, sem launcher gráfico.",
                    "Standalone CLI engine, without a graphical launcher.",
                    "Motor CLI independiente, sin launcher gráfico.",
                )
            };

            version_hero(ui, &pal, if selected_tag.is_empty() { "--" } else { &selected_tag }, hero_description, project.repository(), project.badge(self.locale), pal.success);
            if loaded {
                picked = choice_list(ui, &pal, project.memory_filter_id(), &list_title, &items, !working);
            } else {
                ui.label(RichText::new(self.tr("[LOADING] CONSULTANDO RELEASES", "[LOADING] CHECKING RELEASES", "[LOADING] BUSCANDO VERSIONES")).font(style::mono(style::FS_9_5)).color(pal.text_secondary));
            }
            if let Some(error) = &error {
                if !items.is_empty() {
                    ui.label(style::body(&pal, self.tr("Exibindo último catálogo disponível.", "Showing last available catalogue.", "Mostrando el último catálogo disponible.")));
                }
                status_banner(ui, Glyph::Bolt, pal.warning, &format!("{}: {}", self.tr("Não foi possível consultar as versões", "Could not check versions", "No se pudieron consultar las versiones"), error));
            } else if loaded && items.is_empty() {
                status_banner(ui, Glyph::Bolt, pal.warning, self.tr("Nenhuma release com pacote instalável foi encontrada.", "No release with an installable package was found.", "No se encontró una versión con un paquete instalable."));
            }
            style::stat_row(ui, &pal, self.tr("Instalada", "Installed", "Instalada"), installed.as_ref().map(|r| r.version.as_str()).unwrap_or("--"), if installed.is_some() { pal.success } else { pal.text_secondary });
            style::stat_row_last(ui, &pal, self.tr("Instalada em", "Installed on", "Instalada el"), installed.as_ref().map(|r| r.installed_at.as_str()).unwrap_or("--"), pal.text_primary);
            ui.add_space(style::SP_SM);
            let selected_installable = selected.as_ref().is_some_and(|r| engine_release_installable(project, self.gpu.vendor, r));
            if selected.is_some() && !selected_installable {
                status_banner(ui, Glyph::Bolt, pal.warning, self.tr("Versão disponível apenas para consulta: pacote ou GPU não suportado.", "Release available for viewing only: unsupported package or GPU.", "Versión disponible solo para consulta: paquete o GPU no compatible."));
            }
            let same = installed.as_ref().map(|r| r.version == selected_tag).unwrap_or(false);
            if let Some(reason) = blocked {
                status_banner(ui, Glyph::Bolt, pal.warning, reason);
                ui.add_space(style::SP_SM);
            }
            let label = if installed.is_none() {
                self.tr("Instalar", "Install", "Instalar")
            } else if same {
                self.tr("Reinstalar", "Reinstall", "Reinstalar")
            } else {
                self.tr("Atualizar", "Update", "Actualizar")
            };
            ui.horizontal_wrapped(|ui| {
                if style::button(ui, &pal, self.tr("Usar arquivo local", "Use local file", "Usar archivo local"), BtnKind::Ghost, Icon::None, supported && !working).clicked()
                {
                    local = true;
                }
                if style::button(ui, &pal, label, BtnKind::Success, Icon::Download, supported && !working && selected_installable).clicked() {
                    install = true;
                }
            });
            centered_action_row(ui, |ui| {
                if style::button(ui, &pal, self.tr("NOTAS", "NOTES", "NOTAS"), BtnKind::Ghost, Icon::None, true).clicked() {
                    link = Some(selected.as_ref()
                        .and_then(|release| release.html_url.clone())
                        .unwrap_or_else(|| project.release_page_url().to_string()));
                }
                let repository_label = if project.repository_url().contains("github.com/") { "GITHUB" } else { "GTAHUB" };
                if style::button(ui, &pal, repository_label, BtnKind::Ghost, Icon::None, true).clicked() {
                    link = Some(project.repository_url().to_string());
                }
                if style::button(ui, &pal, self.tr("RELEASES", "RELEASES", "VERSIONES"), BtnKind::Ghost, Icon::None, true).clicked() {
                    link = Some(project.release_page_url().to_string());
                }
                // Expor as origens alternativas já registradas, sem inventar URLs.
                if let Some(url) = project.alternative_releases_url() {
                        let label = self.tr("FONTE ALTERNATIVA", "ALTERNATE SOURCE", "FUENTE ALTERNATIVA");
                        if style::button(ui, &pal, label, BtnKind::Ghost, Icon::None, true)
                            .on_hover_text(url).clicked()
                        {
                            link = Some(url.to_string());
                        }
                }
            });
            // Igualdade de altura aplicada depois do conteúdo para não alterar a medição natural.
            natural_h = finish_home_height(ui, top, eq_h);
        });
        if slot < 3 { self.home_nat[slot] = natural_h; }

        if let Some(release) = picked.and_then(|i| releases.get(i)) {
            self.selected_engine_tags.insert(project, release.tag_name.clone());
        }
        if install {
            if project == HomeProjectCard::Jaxe {
                self.start_jaxe_installation();
            } else if let Some(release) = selected {
                self.start_engine_download(project, release);
            }
        }
        if let Some(url) = link {
            self.open_project_link(&url);
        }
        if local {
            self.start_external_engine_install();
        }
        if refresh {
            self.refresh_catalog();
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
        let enabled = record.is_some() && !self.working;
        let title = self.tr("Perfil", "Profile", "Perfil").to_string();
        let preset_title = self.tr("Preset gráfico", "Graphics preset", "Preset gráfico").to_string();
        let edit_label = self.tr("Editar presets", "Edit presets", "Editar presets").to_string();
        let window_label = self.tr("Modo janela", "Window mode", "Modo de ventana").to_string();
        let fullscreen_text = self.tr("Tela cheia", "Fullscreen", "Pantalla completa").to_string();
        let windowed_text = self.tr("Janela", "Windowed", "Ventana").to_string();
                let hint = self.tr("[INSTALE O PROJETO PARA AJUSTAR]", "[INSTALL THE PROJECT TO ADJUST]", "[INSTALE EL PROYECTO PARA AJUSTAR]").to_string();
        let caps = self.gpu.caps();
        let six_x_hint = self.tr("6x e 8x também dependem da versão do port aceitar o valor.", "6x and 8x also depend on the port version accepting the value.", "6x y 8x también dependen de que la versión del port acepte el valor.").to_string();
        let mut open_editor = false;
        let mut launcher_mode = self.config.launcher_mode;
        let mut changes: Vec<QuickChange> = Vec::new();
        let mut fps_value = quick.frame_rate;
        let mut fps_pending = self.quick_fps_pending;
        let mut fps_commit = false;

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
            card_header(ui, &pal, Glyph::Monitor, &title, |ui| {
                if style::icon_button(ui, &pal, Icon::Gear, &edit_label, enabled).clicked() {
                    open_editor = true;
                }
            });

            // O preset do motor vem primeiro e mostra apenas a plataforma selecionada.
            setting_row(ui, &pal, self.tr("Preset do motor", "Engine preset", "Preset del motor"), |ui| {
                let current_label = launcher_mode.label().replace("Xbox ", "");
                let options: Vec<style::SelectOption<XboxMode>> = XboxMode::ALL.iter().copied()
                    .map(|mode| {
                        let description = match mode {
                            XboxMode::SeriesS => self.tr("Preset de desempenho para o perfil Series S", "Performance preset for the Series S profile", "Preset de rendimiento para el perfil Series S"),
                            XboxMode::SeriesX => self.tr("Preset de qualidade para o perfil Series X", "Quality preset for the Series X profile", "Preset de calidad para el perfil Series X"),
                        };
                        style::SelectOption::new(mode, mode.label().replace("Xbox ", "")).description(description)
                    })
                    .collect();
                style::select_menu(ui, &pal, "project_launcher_mode", &mut launcher_mode, &current_label, &options, style::SELECT_WIDTH);
            });
            ui.add_space(style::SP_SM);

            // Preset gráfico fica logo depois do preset do motor.
            let profile_target = record.as_ref().map(|r| performance_profiles::Target::native(r, caps));
            ui.add_enabled_ui(enabled, |ui| {
                setting_row(ui, &pal, &preset_title.to_uppercase(), |ui| {
                    self.draw_smart_profile(ui, "native_profile_selector", profile_target, style::SELECT_WIDTH);
                });
            });
            ui.add_space(style::SP_SM);

            ui.add_enabled_ui(enabled, |ui| {
                setting_row(ui, &pal, &window_label, |ui| {
                    let current = if quick.borderless { fullscreen_text.clone() } else { windowed_text.clone() };
                    let options = [
                        style::SelectOption::new(true, fullscreen_text.clone()).description(self.tr("Ocupa toda a tela sem bordas", "Borderless full-screen window", "Ventana completa sin bordes")),
                        style::SelectOption::new(false, windowed_text.clone()).description(self.tr("Executa em uma janela redimensionável", "Runs in a resizable window", "Se ejecuta en una ventana redimensionable")),
                    ];
                    let mut next = quick.borderless;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_window_mode", &mut next, &current, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::Fullscreen(next)); }
                });
                setting_row(ui, &pal, self.tr("Upscaling", "Upscaling", "Reescalado"), |ui| {
                    let current = quick_settings::upscale_label(&quick);
                    let current_index = UPSCALE_OPTIONS.iter().position(|(label, _, _)| *label == current).unwrap_or(0);
                    let options: Vec<style::SelectOption<usize>> = UPSCALE_OPTIONS.iter().enumerate()
                        .filter(|(index, _)| quick_settings::upscale_option_available(*index, caps))
                        .map(|(index, (label, _, mode))| {
                            let description = match *mode {
                                "quality" => self.tr("Prioriza nitidez e fidelidade visual", "Prioritizes sharpness and visual fidelity", "Prioriza nitidez y fidelidad visual"),
                                "balanced" => self.tr("Equilibra qualidade de imagem e FPS", "Balances image quality and FPS", "Equilibra calidad de imagen y FPS"),
                                "performance" => self.tr("Prioriza FPS com maior fator de escala", "Prioritizes FPS with a higher scaling factor", "Prioriza FPS con un factor de escala mayor"),
                                _ => self.tr("Desativa o upscaling", "Disables upscaling", "Desactiva el reescalado"),
                            };
                            style::SelectOption::new(index, self.localized_upscale_label(label)).description(description)
                        })
                        .collect();
                    let selected_label = self.localized_upscale_label(&current);
                    let mut selected = current_index;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_upscaling", &mut selected, &selected_label, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::Upscaling(selected)); }
                });
                setting_row(ui, &pal, self.tr("Frame Generation", "Frame Generation", "Generación de fotogramas"), |ui| {
                    let current = quick.frame_generation;
                    let options: Vec<style::SelectOption<u8>> = std::iter::once(0).chain(caps.frame_multipliers().iter().copied())
                        .map(|multiplier| {
                            let label = if multiplier == 0 { self.tr("Desligado", "Off", "Desactivado").to_string() } else { format!("{multiplier}x") };
                            let option = style::SelectOption::new(multiplier, label);
                            if multiplier >= 6 {
                                option.description(six_x_hint.clone())
                            } else if multiplier == 0 {
                                option.description(self.tr("Não adiciona quadros intermediários", "Does not generate intermediate frames", "No genera fotogramas intermedios"))
                            } else {
                                option.description(self.tr("Gera quadros intermediários para aumentar a fluidez", "Generates intermediate frames for smoother motion", "Genera fotogramas intermedios para mayor fluidez"))
                            }
                        }).collect();
                    let selected_label = self.localized_upscale_label(&quick_settings::frame_generation_label(&quick, caps));
                    let mut selected = current;
                    let (_, changed) = style::select_menu(ui, &pal, "quick_frame_generation", &mut selected, &selected_label, &options, style::SELECT_WIDTH);
                    if changed { changes.push(QuickChange::FrameGeneration(selected)); }
                });
                setting_row(ui, &pal, self.tr("Limite de FPS", "FPS limit", "Límite de FPS"), |ui| {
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
        })(ui);

            // Altura natural = só o conteúdo (independente de `eq_h`); depois completa até a coluna mais alta.
            natural_h = finish_home_height(ui, top, eq_h);
        });
        if slot < 3 { self.home_nat[slot] = natural_h; }

        if launcher_mode != self.config.launcher_mode {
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

    fn unavailable_graphics_rows(&self, ui: &mut egui::Ui) {
        self.unavailable_profile_row(ui, "na_graphics", self.tr("PRESET GRÁFICO", "GRAPHICS PRESET", "PRESET GRÁFICO"));
        self.unavailable_profile_row(ui, "na_window", self.tr("Modo janela", "Window mode", "Modo de ventana"));
        self.unavailable_profile_row(ui, "na_upscale", "Upscaling");
        self.unavailable_profile_row(ui, "na_fg", "Frame Generation");
        self.unavailable_profile_row(ui, "na_fps", self.tr("Limite de FPS", "FPS limit", "Límite de FPS"));
    }

    fn profile_height_target(&self) -> f32 {
        if self.home_layout.columns >= 2 && (self.home_col_slot as u8) < self.home_layout.columns {
            self.home_eq_height
        } else { 0.0 }
    }

    fn draw_engine_profile_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let project = self.selected_home_project;
        let title = self.tr("Perfil", "Profile", "Perfil").to_string();
        let installed = self.external_engine_installation(project);
        let enabled = installed.as_ref().is_some_and(|r| r.executable.is_file() && project_registry::supports_gpu(project, external_engine_record_gpu(r).unwrap_or(self.gpu.vendor))) && self.external_engine_supported(project) && !self.working && !self.game_workload_active();
        let slot = self.home_col_slot;
        let target = self.profile_height_target();
        let mut edit = false;
        let natural = measured_profile_card(self.card(), ui, target, |ui| {
            ui.set_width(ui.available_width());
            card_header(ui, &pal, Glyph::Monitor, &title, |ui| {
                if style::icon_button(ui, &pal, Icon::Gear, self.tr("Editar presets", "Edit presets", "Editar presets"), enabled).clicked() {
                    edit = true;
                }
            });
            ui.add_enabled_ui(enabled, |ui| {
                let mut next = self.config.engine_console(project);
                setting_row(ui, &pal, self.tr("Preset do motor", "Engine preset", "Preset del motor"), |ui| {
                    let options = CONSOLE_PRESETS.map(|v| style::SelectOption::new(v, v.label()));
                    let label = next.label();
                    style::select_menu(ui, &pal, (project, "engine_home_console"), &mut next, label, &options, style::SELECT_WIDTH);
                });
                if next != self.config.engine_console(project) {
                    self.config.set_engine_console(project, next);
                    save_config(&self.config);
                }
                if let Some(record) = installed.as_ref() {
                    self.draw_external_native_quick(ui, record);
                } else {
                    self.unavailable_graphics_rows(ui);
                }
            });
        });
        self.home_nat[slot] = natural;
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
            ("upscaler", "Upscaling"),
            ("upscaler_mode", self.tr("Modo de upscaling", "Upscaling mode", "Modo de reescalado")),
            ("frame_generator", self.tr("Gerador de quadros", "Frame generator", "Generador de cuadros")),
            ("frame_generation", "Frame Generation"),
            ("frame_rate", self.tr("Limite de FPS", "FPS limit", "Límite de FPS")),
        ] {
            let Some(field) = native::fields(project).iter().find(|f| f.key == key) else { continue; };
            let in_menu = project == HomeProjectCard::MiniXs && key == "display_mode";
            let current = if in_menu { menu.get(key) } else { ini.get(key) }.unwrap_or_else(|| "default".into());
            let mut next = current.clone();
            let generator = ini.get("frame_generator").unwrap_or_else(|| "default".into());
            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr("Automático", "Automatic", "Automático"))];
            for &v in field.values {
                let allowed = native::allows(project, key, v, &generator, caps);
                if !allowed && !(project == HomeProjectCard::Vodka && key == "frame_generation") { continue; }
                let label = match (key, v) {
                    ("display_mode", "borderless") => self.tr("Tela sem bordas", "Borderless", "Sin bordes").to_string(),
                    ("display_mode", "borderless-windowed") => self.tr("Janela sem bordas", "Borderless window", "Ventana sin bordes").to_string(),
                    ("display_mode", "windowed") => self.tr("Janela", "Windowed", "Ventana").to_string(),
                    ("display_mode", "fullscreen") => self.tr("Tela cheia", "Fullscreen", "Pantalla completa").to_string(),
                    ("frame_generation", "off") => self.tr("Desligado", "Disabled", "Desactivado").to_string(),
                    ("upscaler", "off") => "TAAU".to_string(),
                    ("frame_rate", "0") => self.tr("Sem limite", "Unlimited", "Sin límite").to_string(),
                    ("frame_rate", _) => format!("{v} FPS"),
                    ("upscaler", "fsr") | ("frame_generator", "fsr") => "FSR".to_string(),
                    ("upscaler", "dlss") | ("frame_generator", "dlss") => "DLSS".to_string(),
                    ("upscaler", "xess") | ("frame_generator", "xess") => "XeSS".to_string(),
                    _ => i18n::translate_option_value(self.locale, v),
                };
                let option = style::SelectOption::new(v.to_string(), label);
                options.push(if allowed { option } else { option.unavailable(native::vodka_fg_unavailable_reason(&generator, caps, self.locale)) });
            }
            let title_value = options.iter().find(|o| o.value == current).map(|o| o.title.clone()).unwrap_or_else(|| current.clone());
            setting_row(ui, &pal, title, |ui| {
                let (response, _) = style::select_menu(ui, &pal, (project, key), &mut next, &title_value, &options, style::SELECT_WIDTH);
                let override_var = field.env.filter(|var| std::env::var_os(var).is_some());
                if let Some(var) = override_var {
                    response.on_hover_text(format!("{var} {}", self.tr("está definido; o motor pode priorizar o ambiente.", "is set; the engine may prioritize the environment.", "está definida; el motor puede priorizar el entorno.")));
                } else if project == HomeProjectCard::Vodka && key == "frame_generation" {
                    response.on_hover_text(self.tr("VODKA 0.7.6: máximo nativo 4x; FSR e XeSS em AMD, 2x. 8x não existe nesta versão.", "VODKA 0.7.6: native maximum 4x; FSR and XeSS on AMD, 2x. 8x is not available in this version.", "VODKA 0.7.6: máximo nativo 4x; FSR y XeSS en AMD, 2x. 8x no está disponible en esta versión."));
                }
            });
            if next != current {
                if in_menu {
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
                    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::MiniXs) {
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
    fn ensure_disk_scan(&mut self) {
        let storage_root = self
            .config
            .installations
            .iter()
            .find(|i| i.project == self.selected_project && i.platform == self.config.platform && i.gpu == self.gpu.vendor)
            .map(|i| i.install_root.clone())
            .unwrap_or_else(|| self.config.install_root.clone());
        if self.disk_root.as_ref() != Some(&storage_root) {
            self.disk_root = Some(storage_root.clone());
            self.disk = None;
            self.disk_scanning = false;
        }
        let game_running = self.game_workload_active();
        if !game_running && !self.disk_scanning && (self.disk.is_none() || self.disk_dirty || self.disk_checked.elapsed() > DISK_RESCAN_AFTER) {
            self.disk_scanning = true;
            self.disk_dirty = false;
            let result_root = storage_root.clone();
            let installations = self.config.installations.clone();
            let tx = self.tx.clone();
            thread::spawn(move || {
                let space = ops::disk_space(&storage_root);
                let (used, cache) = ops::runnerauto_usage_breakdown(&storage_root, &installations);
                let _ = tx.send(WorkerEvent::DiskScanned(result_root, space, used, cache));
            });
        }
    }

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
        let updates = self.config.installations.iter().filter(|i| self.latest_for_install(i).map(|r| r.version() != i.version).unwrap_or(false)).count();
        let need = self.selected_release().map(|o| o.asset.size.saturating_mul(2)).unwrap_or(0);
        let compatible = if self.selected_home_project.is_external_engine() {
            self.external_engine_supported(self.selected_home_project)
        } else if self.catalog_loaded {
            self.catalog_state().option.is_none() || self.catalog_state().option_compatible
        } else {
            true
        };
        let source_line = if let Some(error) = &benchmark_error {
            format!("{} · {}", self.tr("ERRO AO LER benchmarks.json", "COULD NOT READ benchmarks.json", "ERROR AL LEER benchmarks.json"), ellipsize(error, 52))
        } else if benchmark.and_then(|entry| entry.metric_evidence.as_deref()) == Some("user_reported_unverified") {
            self.tr(
                "FONTE: RELATO DO USUÁRIO · NÃO VERIFICADO",
                "SOURCE: USER-REPORTED · UNVERIFIED",
                "FUENTE: INFORMADO POR EL USUARIO · NO VERIFICADO",
            ).to_string()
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
        let storage_label = self.tr("Armazenamento", "Storage", "Almacenamiento").to_string();
        let loading_disk = self.tr("[LOADING] Calculando projeto + cache...", "[LOADING] Calculating project + cache...", "[LOADING] Calculando proyecto + caché...").to_string();
        let no_disk = self.tr("Não foi possível ler o espaço em disco.", "Could not read disk space.", "No se pudo leer el espacio en disco.").to_string();
        let disk = self.disk;
        let scanning = self.disk_scanning;
        let usage = self.disk_usage_bytes;
        let cache_usage = self.disk_cache_usage_bytes;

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
            match disk {
                Some((free, total)) => {
                    let occupied = total.saturating_sub(free);
                    let fraction = if total > 0 { (occupied as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                    let tight = need > 0 && free < need;
                    let arrow = if self.storage_open { "▴" } else { "▾" };
                    let title = format!("{}  {:.0}%  {arrow}", storage_label.to_uppercase(), fraction * 100.0);
                    let text = RichText::new(title).font(style::mono(style::FS_11)).color(if tight { pal.warning } else { pal.text_secondary });
                    if ui.add(egui::Button::new(text).frame(false)).clicked() {
                        self.storage_open = !self.storage_open;
                    }
                    if self.storage_open {
                    ui.add_space(style::SP_SM);
                    let width = ui.available_width();
                    style::segment_bar(ui, &pal, Some(fraction), width, 12.0, if fraction > 0.9 || tight { pal.warning } else { pal.success });
                    ui.add_space(style::SP_SM);
                    kv_line(ui, &pal, &i18n::ui_text(self.locale, "Project + cache"), &format_bytes(usage), pal.text_primary);
                    kv_line(ui, &pal, &i18n::ui_text(self.locale, "Project caches"), &format_bytes(cache_usage), pal.text_secondary);
                    kv_line(ui, &pal, &i18n::ui_text(self.locale, "Free on drive"), &format_bytes(free), if tight { pal.warning } else { pal.text_primary });
                    if need > 0 {
                        kv_line(ui, &pal, &i18n::ui_text(self.locale, "Required (≈)"), &format_bytes(need), if tight { pal.warning } else { pal.text_secondary });
                    }
                    }
                }
                None => {
                    ui.label(style::caps(&pal, &storage_label));
                    ui.add_space(style::SP_SM);
                    ui.label(style::body(&pal, if scanning { &loading_disk } else { &no_disk }));
                }
            }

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
