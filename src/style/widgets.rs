//! # Elementos (widgets) do RunnerAuto Style
//!
//! Botões, abas, switch, controle segmentado, select, marcadores, linhas de dado, barra de
//! progresso segmentada, número de destaque, diálogo modal, campo de texto e cartão de escolha.
//! Todos recebem a [`Palette`] e usam apenas tokens de `color`, `typography` e `metrics`.
//!
//! | Elemento | Altura | Forma |
//! | --- | --- | --- |
//! | [`button`], [`button_full`], [`segmented`] | `CONTROL_HEIGHT` 32 | pílula |
//! | [`button_dense`] | `CONTROL_HEIGHT_DENSE` 28 | pílula |
//! | [`nav_tab`] | `TAB_HEIGHT` 36 | pílula |
//! | [`select_menu`] | `SELECT_HEIGHT` 24 | pílula + menu de cartões |
//! | [`chip`], [`badge`] | `MARKER_HEIGHT` 22 | pílula |
//! | [`toggle`] | 44 × 24 (área 28) | pílula + polegar circular |
//! | [`icon_button`] | 44 × 44 | contorno circular no hover |

use super::color::{faded, mix, tint, Palette};
use super::icons::{paint_icon, Icon};
use super::layout::{dialog_frame, trailing};
use super::metrics::*;
use super::typography::*;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align2, Color32, Context, Id, Pos2, Rect, Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2};
use std::time::Duration;

// ───────────────────────────── botões ─────────────────────────────
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    /// Ação principal: pílula invertida (uma por tela).
    Primary,
    Secondary,
    Ghost,
    /// Destrutivo: contorno vermelho.
    Danger,
    /// Interrupção ativa (STOP): preenchimento vermelho.
    Alert,
    /// Ação confirmada/principal em verde Núcleo.
    Success,
}


/// Cabeçalho compacto para as páginas de Preferências, alinhado aos mockups de configuração.
/// O ícone usa o acento da interface e o título mantém a tipografia técnica do sistema.
pub fn settings_header(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    title: &str,
    subtitle: Option<&str>,
) {
    ui.horizontal(|ui| {
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(ICON_BUTTON_SIZE), Sense::hover());
        ui.painter().rect_filled(
            icon_rect,
            Rounding::same(RADIUS_ROW),
            tint(pal.success, 24),
        );
        ui.painter().rect_stroke(
            icon_rect,
            Rounding::same(RADIUS_ROW),
            Stroke::new(STROKE_HAIRLINE, tint(pal.success, 96)),
        );
        let glyph_size = TAB_ICON_SIZE;
        paint_icon(
            ui.painter(),
            icon,
            Rect::from_center_size(icon_rect.center(), Vec2::splat(glyph_size)),
            pal.success,
        );
        ui.add_space(SP_SM);
        ui.vertical(|ui| {
            ui.label(caps_accent(pal, title));
            if let Some(subtitle) = subtitle.filter(|value| !value.trim().is_empty()) {
                ui.add_space(SP_XS);
                ui.add(egui::Label::new(body(pal, subtitle)).wrap());
            }
        });
    });
}

pub(crate) fn header_play(ui: &mut Ui, pal: &Palette, label: &str, _kind: BtnKind, icon: Icon, enabled: bool) -> Response {
    // The geometry and icon never change with availability.
    let width = if ui.available_width() < 303. { 116. } else { 130. };
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, 44.), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let p = ui.painter();
    let hot = enabled && (resp.hovered() || resp.has_focus());
    let fill = if enabled { pal.success } else { pal.surface_raised };
    let ink = if enabled { pal.check_ink() } else { pal.text_disabled };
    let border = if enabled || hot { pal.success } else { pal.border_visible };
    p.rect(r, 22., fill, Stroke::new(if resp.has_focus() { 2_f32 } else { 1_f32 }, border));
    let c = egui::pos2(r.left() + 22., r.center().y);
    p.circle_filled(c, 15., ink);
    if icon == Icon::Play {
        p.add(Shape::convex_polygon(vec![c + egui::vec2(-4., -7.), c + egui::vec2(8., 0.), c + egui::vec2(-4., 7.)], fill, Stroke::NONE));
    } else {
        paint_icon(p, icon, Rect::from_center_size(c, Vec2::splat(14.)), fill);
    }
    let text = label.to_uppercase();
    let raw = p.layout_no_wrap(text.clone(), sans_medium(15.), ink).size().x;
    let size = 15. * ((width - 52.) / raw.max(1.)).min(1.);
    p.text(egui::pos2((c.x + 18. + r.right() - 5.) / 2., r.center().y), Align2::CENTER_CENTER, text, sans_medium(size), ink);
    if hot { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

pub fn button(ui: &mut Ui, pal: &Palette, label: &str, kind: BtnKind, icon: Icon, enabled: bool) -> Response {
    button_sized(ui, pal, label, kind, icon, enabled, CONTROL_HEIGHT, FS_BUTTON, 22.0, None)
}

/// Botão de largura integral para ações principais de um painel ou coluna.
pub fn button_full(ui: &mut Ui, pal: &Palette, label: &str, kind: BtnKind, icon: Icon, enabled: bool) -> Response {
    let width = ui.available_width().max(88.0);
    button_sized(ui, pal, label, kind, icon, enabled, CONTROL_HEIGHT, FS_BUTTON, 22.0, Some(width))
}

/// Botão em versão compacta (mesma forma, altura menor) para listas densas.
pub fn button_dense(ui: &mut Ui, pal: &Palette, label: &str, kind: BtnKind, icon: Icon, enabled: bool) -> Response {
    button_sized(ui, pal, label, kind, icon, enabled, CONTROL_HEIGHT_DENSE, FS_BUTTON_DENSE, 14.0, None)
}

pub fn library_toggle(ui: &mut Ui, pal: &Palette, label: &str, open: bool) -> Response {
    let text = layout(ui, &label.to_uppercase(), mono(FS_BUTTON_DENSE), LS_CAPS);
    let size = Vec2::new(text.size().x + 72.0, CONTROL_HEIGHT_DENSE);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let active = open || response.hovered() || response.has_focus();
    let color = if active { pal.success } else { pal.text_primary };
    let p = ui.painter();
    p.rect_stroke(rect, Rounding::same(size.y * 0.5), Stroke::new(1.0_f32, if active { color } else { pal.border_visible }));
    let y = rect.center().y;
    paint_icon(p, Icon::Sliders, Rect::from_center_size(Pos2::new(rect.left()+20.0, y), Vec2::splat(16.0)), color);
    p.galley_with_override_text_color(Pos2::new(rect.left()+36.0, y-text.size().y*0.5), text, color);
    let x = rect.right()-17.0;
    let d = if open { -2.0 } else { 2.0 };
    p.add(Shape::line(vec![Pos2::new(x-4.0,y-d), Pos2::new(x,y+d), Pos2::new(x+4.0,y-d)], Stroke::new(1.5_f32,color)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// Space Mono ships in one weight. Reinforce its strokes without changing glyph advances.
pub(crate) fn emphasized_galley(
    p: &egui::Painter,
    pos: Pos2,
    text: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    p.galley(pos + Vec2::new(0.55, 0.), text.clone(), color);
    p.galley(pos, text, color);
}

pub(crate) fn version_link(ui: &mut Ui, pal: &Palette, label: &str) -> Response {
    button_sized(
        ui,
        pal,
        label,
        BtnKind::Ghost,
        Icon::None,
        true,
        36.,
        10.5,
        5.,
        None,
    )
}

pub(crate) fn version_action(ui: &mut Ui, pal: &Palette, label: &str, enabled: bool, update: bool) -> Response {
    let mut local = *pal;
    if local.dark {
        local.bg = super::PANEL_INK;
    }
    button_sized(
        ui,
        &local,
        label,
        BtnKind::Success,
        if update { Icon::Refresh } else { Icon::Download },
        enabled,
        36.,
        11.,
        20.,
        Some(ui.available_width()),
    )
}

fn button_sized(ui: &mut Ui, pal: &Palette, label: &str, kind: BtnKind, icon: Icon, enabled: bool, height: f32, size: f32, pad: f32, width_override: Option<f32>) -> Response {
    let galley = layout(ui, &label.to_uppercase(), mono(size), LS_CAPS);
    let icon_w = if icon == Icon::None { 0.0 } else { 14.0 + 10.0 };
    // Botão fantasma mantém o mesmo raio, com folga menor (≈ SP_SM na escala padrão).
    let pad = if kind == BtnKind::Ghost { pad * 0.36 } else { pad };
    let content_width = (galley.size().x + icon_w + pad * 2.0).max(if kind == BtnKind::Ghost { 0.0 } else { height * 2.0 });
    let width = width_override.map_or(content_width, |available| available.max(content_width.min(88.0)));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), if enabled { Sense::click() } else { Sense::hover() });

    let hovered = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();
    let (fill, stroke, fg) = match kind {
        BtnKind::Primary => {
            let f = if down || hovered { mix(pal.text_display, pal.text_primary, 0.08) } else { pal.text_display };
            (f, Color32::TRANSPARENT, pal.bg)
        }
        BtnKind::Secondary => {
            let line = if hovered || down { pal.text_primary } else { pal.border_visible };
            let fg = if hovered || down { pal.text_display } else { pal.text_primary };
            (Color32::TRANSPARENT, line, fg)
        }
        BtnKind::Ghost => {
            (Color32::TRANSPARENT, Color32::TRANSPARENT, if hovered || down { pal.text_display } else { pal.text_secondary })
        }
        BtnKind::Danger => {
            let f = if hovered || down { pal.accent.gamma_multiply(0.15) } else { Color32::TRANSPARENT };
            (f, pal.accent, pal.accent)
        }
        BtnKind::Alert => {
            let f = if hovered || down { mix(pal.accent, Color32::WHITE, 0.12) } else { pal.accent };
            (f, Color32::TRANSPARENT, Color32::WHITE)
        }
        BtnKind::Success => {
            let green = pal.success;
            let f = if hovered || down { mix(green, Color32::WHITE, 0.08) } else { green };
            (f, Color32::TRANSPARENT, pal.bg)
        }
    };

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let radius = Rounding::same(height / 2.0);
        if fill != Color32::TRANSPARENT {
            p.rect_filled(rect, radius, faded(fill, enabled));
        }
        if stroke != Color32::TRANSPARENT {
            p.rect_stroke(rect, radius, Stroke::new(1.0_f32, faded(stroke, enabled)));
        }
        if resp.has_focus() {
            p.rect_stroke(rect.expand(2.0), Rounding::same(height / 2.0 + 2.0), Stroke::new(1.0_f32, pal.text_secondary));
        }
        let content_w = galley.size().x + icon_w;
        let mut x = rect.center().x - content_w / 2.0;
        if icon != Icon::None {
            let icon_rect = Rect::from_center_size(Pos2::new(x + 7.0, rect.center().y), Vec2::splat(14.0));
            if matches!(icon, Icon::Refresh) && height == 36. {
                let angle = if enabled { (ui.input(|i| i.time) % 2.0) as f32 * std::f32::consts::PI } else { 0.0 };
                if enabled { ui.ctx().request_repaint(); }
                super::mock_icons::paint(p, super::mock_icons::Mock::Refresh, icon_rect, faded(fg, enabled), angle);
            } else {
                paint_icon(p, icon, icon_rect, faded(fg, enabled));
            }
            x += icon_w;
        }
        p.galley_with_override_text_color(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, faded(fg, enabled));
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    resp
}

/// Navegação desktop: ícone geométrico + texto em caixa alta. O item ativo é distinguido
/// por contraste e acento no ícone, sem colchetes, régua inferior ou preenchimento excessivo.
pub(crate) fn compact_nav(ui: &mut Ui, pal: &Palette, label: &str, icon: Icon, active: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ICON_BUTTON_SIZE, 40.), Sense::click());
    if active || r.hovered() { ui.painter().rect_filled(rect, 20., pal.surface_raised); }
    if r.has_focus() { ui.painter().rect_stroke(rect, 20., Stroke::new(1.0_f32, pal.success)); }
    paint_icon(ui.painter(), icon, Rect::from_center_size(rect.center(), Vec2::splat(TAB_ICON_SIZE)),
        if active { pal.success } else { pal.text_secondary });
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    r.on_hover_text(label)
}

pub fn nav_tab(ui: &mut Ui, pal: &Palette, label: &str, icon: Icon, active: bool) -> Response {
    nav_tab_sized(ui, pal, label, icon, active, TAB_PAD_X, TAB_ICON_GAP, TAB_HEIGHT)
}

pub(crate) const HEADER_PAD: f32 = 7.;
pub(crate) const HEADER_GAP: f32 = 6.;

pub(crate) fn header_tab(ui: &mut Ui, pal: &Palette, label: &str, icon: Icon, active: bool) -> Response {
    nav_tab_sized(ui, pal, label, icon, active, HEADER_PAD, HEADER_GAP, 40.)
}

fn nav_tab_sized(ui: &mut Ui, pal: &Palette, label: &str, icon: Icon, active: bool, pad: f32, gap: f32, height: f32) -> Response {
    let upper = label.to_uppercase();
    let galley = layout(ui, &upper, mono(FS_LABEL), LS_CAPS);
    let icon_w = if icon == Icon::None { 0.0 } else { TAB_ICON_SIZE + gap };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + icon_w + pad * 2.0, height), Sense::click());

    let focus_t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let active_t = ui.ctx().animate_bool_with_time(resp.id.with("active"), active, 0.18);
    // Aba ativa/hover: pílula discreta, na mesma linguagem dos botões e selects.
    let pill = Rounding::same(rect.height() / 2.0);
    if active_t > 0.01 {
        ui.painter().rect_filled(rect, pill, pal.surface_raised.gamma_multiply(active_t));
    }
    if focus_t > 0.01 && !active {
        ui.painter().rect_stroke(rect, pill, Stroke::new(1.0_f32, pal.border_visible.gamma_multiply(focus_t)));
    }
    let text_color = mix(mix(pal.text_secondary, pal.text_display, focus_t), pal.text_display, active_t);
    let icon_color = if active { pal.success } else { text_color };
    // Conteúdo (ícone + texto) começa exatamente em `pad` e termina em `pad` da borda direita.
    let mut x = rect.left() + pad;
    if icon != Icon::None {
        paint_icon(
            ui.painter(),
            icon,
            Rect::from_center_size(Pos2::new(x + TAB_ICON_SIZE * 0.5, rect.center().y), Vec2::splat(TAB_ICON_SIZE)),
            icon_color,
        );
        x += icon_w;
    }
    let text_pos = Pos2::new(x, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley_with_override_text_color(text_pos, galley, text_color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    resp
}

/// Variante da aba de navegação com o verde de destaque do aplicativo no estado ativo.
/// Usada na página Configurações do Jogo para tornar a categoria selecionada inequívoca.
pub fn nav_tab_accent(ui: &mut Ui, pal: &Palette, label: &str, icon: Icon, active: bool) -> Response {
    let upper = label.to_uppercase();
    let galley = layout(ui, &upper, mono(FS_LABEL), LS_CAPS);
    let icon_w = if icon == Icon::None { 0.0 } else { TAB_ICON_SIZE + TAB_ICON_GAP };
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + icon_w + TAB_PAD_X * 2.0, TAB_HEIGHT),
        Sense::click(),
    );
    let focus_t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let active_t = ui.ctx().animate_bool_with_time(resp.id.with("active"), active, 0.18);
    let pill = Rounding::same(rect.height() / 2.0);
    if active_t > 0.01 {
        ui.painter().rect_filled(rect, pill, mix(pal.surface_raised, pal.success, active_t));
    }
    if focus_t > 0.01 && !active {
        ui.painter().rect_stroke(rect, pill, Stroke::new(1.0_f32, pal.success.gamma_multiply(0.65 * focus_t)));
    }
    let text_color = mix(
        mix(pal.text_secondary, pal.success, focus_t),
        pal.on_success(),
        active_t,
    );
    let icon_color = if active { pal.on_success() } else { text_color };
    let mut x = rect.left() + TAB_PAD_X;
    if icon != Icon::None {
        paint_icon(
            ui.painter(),
            icon,
            Rect::from_center_size(Pos2::new(x + TAB_ICON_SIZE * 0.5, rect.center().y), Vec2::splat(TAB_ICON_SIZE)),
            icon_color,
        );
        x += icon_w;
    }
    let text_pos = Pos2::new(x, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley_with_override_text_color(text_pos, galley, text_color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    resp
}

// ───────────────────────────── controles ─────────────────────────────

/// Interruptor mecânico: trilho em pílula, polegar circular, transição de 150 ms.
pub fn toggle(ui: &mut Ui, pal: &Palette, on: &mut bool) -> Response {
    toggle_with_track(ui, pal, on, if pal.dark { pal.text_display } else { pal.success })
}

/// Switch for positive/active status using the same accent as success buttons.
pub fn toggle_success(ui: &mut Ui, pal: &Palette, on: &mut bool) -> Response {
    toggle_with_track(ui, pal, on, pal.success)
}

fn toggle_with_track(ui: &mut Ui, pal: &Palette, on: &mut bool, track_on: Color32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(SWITCH_WIDTH + 8.0, SWITCH_HIT_HEIGHT), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let track = Rect::from_center_size(rect.center(), Vec2::new(SWITCH_WIDTH, SWITCH_HEIGHT));
    let p = ui.painter();
    let (track_off, knob_off, knob_on) = if pal.dark {
        (pal.border_visible, pal.text_disabled, pal.bg)
    } else {
        (Color32::from_rgb(208, 208, 208), Color32::WHITE, Color32::WHITE)
    };
    p.rect_filled(track, Rounding::same(SWITCH_HEIGHT / 2.0), mix(track_off, track_on, t));
    let x = egui::lerp((track.left() + 12.0)..=(track.right() - 12.0), t);
    p.circle_filled(Pos2::new(x, track.center().y), 8.0, mix(knob_off, knob_on, t));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, ""));
    resp
}

/// Controle segmentado (2 a 4 opções). O segmento ativo é invertido.
/// `fill_width`: `Some(largura)` reparte a largura igualmente; `None` usa a largura do conteúdo.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    pal: &Palette,
    salt: &str,
    value: &mut T,
    options: &[(T, &str)],
    fill_width: Option<f32>,
) -> bool {
    let h = CONTROL_HEIGHT;
    let galleys: Vec<_> = options.iter().map(|(_, label)| layout(ui, &label.to_uppercase(), mono(FS_LABEL), LS_CAPS_WIDE)).collect();
    let widths: Vec<f32> = match fill_width {
        Some(total) => vec![total / options.len() as f32; options.len()],
        None => galleys.iter().map(|g| g.size().x + 36.0).collect(),
    };
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, h), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_stroke(rect, Rounding::same(h / 2.0), Stroke::new(1.0_f32, pal.border_visible));

    let mut changed = false;
    let mut x = rect.left();
    for (i, ((option, _), galley)) in options.iter().zip(galleys.into_iter()).enumerate() {
        let seg = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(widths[i], h));
        let resp = ui.interact(seg, ui.make_persistent_id((salt, i)), Sense::click());
        let active = *value == *option;
        if active {
            painter.rect_filled(seg.shrink(3.0), Rounding::same(h / 2.0 - 3.0), pal.success);
        }
        let color = if active {
            pal.bg
        } else if resp.hovered() {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        paint_galley_centered(&painter, seg, galley, color);
        super::glow::button_border(ui,&resp,h/2.,pal.success);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !active {
            *value = *option;
            changed = true;
        }
        x += widths[i];
    }
    changed
}

/// Item de um seletor flutuante do RunnerAuto. Descrição, ícone e amostra de cor são opcionais;
/// quando a descrição existe, o item ganha uma segunda linha no estilo do menu da referência.
#[derive(Clone)]
pub struct SelectOption<T> {
    pub value: T,
    pub title: String,
    pub description: Option<String>,
    pub icon: Icon,
    pub swatch: Option<Color32>,
    pub enabled: bool,
}

impl<T> SelectOption<T> {
    pub fn new(value: T, title: impl Into<String>) -> Self {
        Self { value, title: title.into(), description: None, icon: Icon::None, swatch: None, enabled: true }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn unavailable(mut self, reason: impl Into<String>) -> Self {
        self.enabled = false;
        self.description = Some(reason.into());
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    pub fn swatch(mut self, color: Color32) -> Self {
        self.swatch = Some(color);
        self
    }
}

/// Seletor global do RunnerAuto: campo fechado com a altura compacta original (24 px) e menu
/// flutuante de cartões arredondados. A lista suporta título, descrição, ícone e amostra de cor.
/// A seleção permanece no tipo original do chamador; não converte valores em texto.
pub fn select_menu<T: Clone + PartialEq>(
    ui: &mut Ui,
    pal: &Palette,
    salt: impl std::hash::Hash,
    value: &mut T,
    selected_label: &str,
    options: &[SelectOption<T>],
    width: f32,
) -> (Response, bool) {
    let (response,changed,_) = select_menu_pick(ui,pal,salt,value,selected_label,options,width);
    (response,changed)
}

/// The third result distinguishes reselecting the current row from dismissing the menu.
pub(crate) fn select_menu_pick<T: Clone + PartialEq>(
    ui: &mut Ui,
    pal: &Palette,
    salt: impl std::hash::Hash,
    value: &mut T,
    selected_label: &str,
    options: &[SelectOption<T>],
    width: f32,
) -> (Response, bool, bool) {
    let mut picked=false;
    let id = ui.make_persistent_id(salt);
    let popup_id = id.with("runnerauto_select_popup");
    let ctx = ui.ctx().clone();
    let mut open = ctx.data(|data| data.get_temp::<bool>(popup_id).unwrap_or(false));
    let enabled = ui.is_enabled();
    if !enabled { open = false; }
    let width = width.max(1.0).min(ui.available_width().max(1.0));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let home = ui.stack().iter().any(|node| node.tags().contains("home-setting"));
    let height = if home { 26. } else { SELECT_HEIGHT };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);

    let hover_t = ctx.animate_bool_with_time(id.with("field_hover"), response.hovered(), 0.12);
    let open_t = ctx.animate_bool_with_time(id.with("field_open"), open, 0.14);
    let field_fill = faded(mix(pal.surface, pal.surface_raised, (0.30 + hover_t * 0.55 + open_t * 0.15).clamp(0.0, 1.0)), enabled);
    let field_stroke = faded(mix(pal.border, pal.border_visible, (hover_t * 0.75 + open_t * 0.25).clamp(0.0, 1.0)), enabled);
    // egui already fades disabled widgets. Avoid applying two fades to Home values.
    let muted = home && !enabled && ui.is_visible();
    let painter = if muted {
        let mut p = egui::Painter::new(ui.ctx().clone(), ui.layer_id(), ui.clip_rect());
        p.set_opacity(ui.opacity());
        p
    } else { ui.painter().clone() };
    let field_fill = if muted {pal.surface_raised} else {field_fill};
    let field_stroke = if muted {pal.border} else {field_stroke};
    painter.rect_filled(rect, Rounding::same(height * 0.5), field_fill);
    painter.rect_stroke(rect, Rounding::same(height * 0.5), Stroke::new(1.0_f32, field_stroke));
    let field_font = if home {
        let mut font = sans_medium(13.);
        let measured = painter.layout_no_wrap(selected_label.to_owned(), font.clone(), pal.text_primary).size().x;
        if measured > 0. { font.size *= ((width - 40.).max(1.) / measured).min(1.); }
        font
    } else { mono(SELECT_FONT) };
    painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top()),
        Pos2::new((rect.right() - 28.0).max(rect.left() + 8.0), rect.bottom()),
    )).text(
        Pos2::new(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        selected_label,
        field_font,
        if muted {pal.text_secondary} else {faded(pal.text_primary, enabled)},
    );
    let arrow_x = rect.right() - 13.0;
    let arrow_color = if muted {pal.text_secondary} else {faded(if open || response.hovered() { pal.success } else { pal.text_secondary }, enabled)};
    let arrow = if open {
        vec![Pos2::new(arrow_x - 4.0, rect.center().y + 2.0), Pos2::new(arrow_x, rect.center().y - 2.0), Pos2::new(arrow_x + 4.0, rect.center().y + 2.0)]
    } else {
        vec![Pos2::new(arrow_x - 4.0, rect.center().y - 2.0), Pos2::new(arrow_x, rect.center().y + 2.0), Pos2::new(arrow_x + 4.0, rect.center().y - 2.0)]
    };
    painter.add(Shape::line(arrow, Stroke::new(1.5_f32, arrow_color)));

    let keyboard_toggle = response.has_focus() && ctx.input(|input| input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space));
    if response.clicked() || keyboard_toggle {
        open = !open;
    }
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, selected_label));

    let mut changed = false;
    let popup_progress = ctx.animate_bool_with_time(popup_id.with("reveal"), open, 0.16);
    if open {
        let row_heights: f32 = options.iter().map(|option| if option.description.as_deref().unwrap_or("").trim().is_empty() { 37.0 } else { 64.0 }).sum();
        let popup_height = (row_heights + 16.0 + options.len() as f32 * ui.spacing().item_spacing.y).min(390.0).max(52.0);
        let screen = ctx.screen_rect();
        // O menu pode ser mais largo que o campo sem alterar a largura/altura do controle fechado.
        let popup_width = width.max(224.0).min((screen.width() - 12.0).max(84.0));
        let below_space = (screen.bottom() - rect.bottom() - 8.0).max(0.0);
        let above_space = (rect.top() - screen.top() - 8.0).max(0.0);
        let place_above = below_space < popup_height && above_space > below_space;
        let available_popup_space = (if place_above { above_space } else { below_space }).max(72.0);
        let shown_height = popup_height.min(available_popup_space);
        let mut pos = Pos2::new(rect.left(), if place_above { rect.top() - shown_height - 5.0 } else { rect.bottom() + 5.0 });
        pos.y += if place_above { (1.0 - popup_progress) * 5.0 } else { (1.0 - popup_progress) * -5.0 };
        if pos.x + popup_width > screen.right() - 4.0 {
            pos.x = (screen.right() - popup_width - 4.0).max(screen.left() + 4.0);
        }

        let area = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain(true)
            .show(&ctx, |ui| {
                ui.set_min_width(popup_width);
                ui.set_max_width(popup_width);
                egui::Frame::none()
                    .fill(pal.surface_raised)
                    .stroke(Stroke::new(1.0_f32, pal.border_visible))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(egui::Margin::same(7.0))
                    .show(ui, |ui| {
                        ui.set_min_width(popup_width - 14.0);
                        ui.set_max_width(popup_width - 14.0);
                        egui::ScrollArea::vertical()
                            .max_height((shown_height - 14.0).max(48.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if options.is_empty() {
                                    ui.label(RichText::new("—").font(mono(SELECT_FONT)).color(pal.text_disabled));
                                }
                                for (index, option) in options.iter().enumerate() {
                                    let description = option.description.as_deref().unwrap_or("").trim();
                                    let row_height = if description.is_empty() { 37.0 } else { 64.0 };
                                    let row_width = ui.available_width().max(popup_width - 28.0);
                                    let (row_rect, row_response) = ui.allocate_exact_size(Vec2::new(row_width, row_height), if option.enabled { Sense::click() } else { Sense::hover() });
                                    let selected = option.enabled && *value == option.value;
                                    let hover = ctx.animate_bool_with_time(row_response.id.with("option_hover"), row_response.hovered(), 0.10);
                                    let selected_tint = if selected { 0.34 } else { hover * 0.72 };
                                    let fill = mix(pal.surface, pal.surface_raised, selected_tint);
                                    if option.enabled && (row_response.hovered() || selected) {
                                        ui.painter().rect_filled(row_rect, Rounding::same(9.0), fill);
                                        ui.painter().rect_stroke(
                                            row_rect,
                                            Rounding::same(9.0),
                                            Stroke::new(1.0_f32, if selected { tint(pal.success, 100) } else { tint(pal.border_visible, 190) }),
                                        );
                                    }

                                    let mut content_left = row_rect.left() + 10.0;
                                    if let Some(swatch) = option.swatch {
                                        let swatch_rect = Rect::from_center_size(Pos2::new(content_left + 7.0, row_rect.center().y), Vec2::splat(12.0));
                                        ui.painter().circle_filled(swatch_rect.center(), 5.0, swatch);
                                        ui.painter().circle_stroke(swatch_rect.center(), 5.0, Stroke::new(1.0_f32, pal.border_visible));
                                        content_left += 22.0;
                                    } else if option.icon != Icon::None {
                                        let icon_rect = Rect::from_center_size(Pos2::new(content_left + 9.0, row_rect.center().y), Vec2::splat(18.0));
                                        paint_icon(ui.painter(), option.icon, icon_rect, if selected { pal.success } else { pal.text_secondary });
                                        content_left += 26.0;
                                    }
                                    let text_right = row_rect.right() - if selected { 27.0 } else { 10.0 };
                                    let title_y = if description.is_empty() { row_rect.center().y } else { row_rect.top() + 17.0 };
                                    let text_clip = Rect::from_min_max(Pos2::new(content_left, row_rect.top()), Pos2::new(text_right, row_rect.bottom()));
                                    ui.painter().with_clip_rect(text_clip).text(
                                        Pos2::new(content_left, title_y),
                                        Align2::LEFT_CENTER,
                                        &option.title,
                                        sans_medium(12.0),
                                        if !option.enabled { pal.text_disabled } else if selected { pal.text_display } else { pal.text_primary },
                                    );
                                    if !description.is_empty() {
                                        let mut description_job = LayoutJob::single_section(
                                            description.to_string(),
                                            TextFormat { font_id: sans(10.5), color: pal.text_secondary, ..Default::default() },
                                        );
                                        description_job.wrap.max_width = (text_right - content_left).max(40.0);
                                        description_job.wrap.max_rows = 2;
                                        let description_galley = ui.fonts(|fonts| fonts.layout_job(description_job));
                                        ui.painter().with_clip_rect(text_clip).galley_with_override_text_color(
                                            Pos2::new(content_left, row_rect.top() + 27.0),
                                            description_galley,
                                            pal.text_secondary,
                                        );
                                    }
                                    if selected {
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(Pos2::new(row_rect.left() + 1.5, row_rect.top() + 8.0), Vec2::new(3.0, row_rect.height() - 16.0)),
                                            Rounding::same(1.5), pal.success,
                                        );
                                        paint_icon(
                                            ui.painter(), Icon::Check,
                                            Rect::from_center_size(Pos2::new(text_right + 8.0, row_rect.center().y), Vec2::splat(18.0)),
                                            pal.success,
                                        );
                                    }
                                    if option.enabled && row_response.hovered() {
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if option.enabled && row_response.clicked() {
                                        picked=true;
                                        if !selected {
                                            *value = option.value.clone();
                                            changed = true;
                                        }
                                        open = false;
                                    }
                                    let _ = index;
                                    ui.add_space(3.0);
                                }
                            });
                    });
            });
        let popup_rect = area.response.rect;
        let clicked_outside = ctx.input(|input| {
            input.pointer.any_click()
                && input.pointer.interact_pos().map(|pointer| !rect.contains(pointer) && !popup_rect.contains(pointer)).unwrap_or(false)
        });
        if clicked_outside || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        if changed {
            ctx.request_repaint();
        }
    }

    ctx.data_mut(|data| {
        data.insert_temp(popup_id, open);
        if open { data.insert_temp(egui::Id::new("runnerauto_edge_select_open"), true); }
    });
    (response, changed, picked)
}

/// Escopo de compatibilidade para espaçamento de widgets compactos ainda não migrados.
/// Os campos de seleção devem preferir [`select_menu`], o seletor flutuante global.
pub fn select_scope<R>(ui: &mut Ui, build: impl FnOnce(&mut Ui) -> R) -> R {
    // Cantos totalmente circulares (formato pílula): raio = metade da altura.
    let select_radius = Rounding::same(WIDGET_RADIUS);
    let previous = {
        let v = ui.visuals();
        (v.widgets.inactive.rounding, v.widgets.hovered.rounding, v.widgets.active.rounding, v.widgets.open.rounding)
    };
    let previous_spacing = (ui.spacing().interact_size.y, ui.spacing().button_padding);
    {
        let v = ui.visuals_mut();
        v.widgets.inactive.rounding = select_radius;
        v.widgets.hovered.rounding = select_radius;
        v.widgets.active.rounding = select_radius;
        v.widgets.open.rounding = select_radius;
    }
    {
        let sp = ui.spacing_mut();
        sp.interact_size.y = SELECT_HEIGHT;
        sp.button_padding = Vec2::new(8.0, 3.0);
    }
    let result = build(ui);
    {
        let v = ui.visuals_mut();
        v.widgets.inactive.rounding = previous.0;
        v.widgets.hovered.rounding = previous.1;
        v.widgets.active.rounding = previous.2;
        v.widgets.open.rounding = previous.3;
    }
    {
        let sp = ui.spacing_mut();
        sp.interact_size.y = previous_spacing.0;
        sp.button_padding = previous_spacing.1;
    }
    result
}

/// Marcador com contorno (AMD RADEON, ATIVO, JOGO NÃO CONFIGURADO…): pílula de `MARKER_HEIGHT`.
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    chip_sized(ui, text, color)
}

/// Mesmo marcador de `chip`. Mantido por compatibilidade: todos os marcadores têm a mesma altura.
/// Devolve a `Response` para permitir tooltips e interações de hover nos chamadores.
pub fn chip_dense(ui: &mut Ui, text: &str, color: Color32) -> Response {
    chip_sized(ui, text, color)
}

fn chip_sized(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let g = layout(ui, &text.to_uppercase(), mono(FS_MARKER), LS_CAPS);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(g.size().x + 22.0, MARKER_HEIGHT),
        Sense::hover(),
    );
    ui.painter().rect_stroke(rect, Rounding::same(MARKER_HEIGHT / 2.0), Stroke::new(1.0_f32, color));
    paint_galley_centered(ui.painter(), rect, g, color);
    response
}

/// Badge de canal (Principal / Experimental): pílula com preenchimento translúcido, borda e texto na mesma cor.
/// Devolve a `Response` para o chamador anexar o tooltip.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> egui::Response {
    let g = layout(ui, text, sans_medium(FS_11_5), LS_BADGE);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 22.0, MARKER_HEIGHT), Sense::hover());
    let fill = tint(color, if resp.hovered() { 56 } else { 36 });
    ui.painter().rect_filled(rect, Rounding::same(MARKER_HEIGHT / 2.0), fill);
    paint_galley_centered(ui.painter(), rect, g, color);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Help); }
    resp
}

/// Linha de dado: rótulo à esquerda, valor à direita, divisor fino. A cor vai no valor, nunca no rótulo.
pub fn stat_row(ui: &mut Ui, pal: &Palette, label: &str, value: &str, value_color: Color32) {
    stat_row_div(ui, pal, label, value, value_color, true, STAT_ROW_HEIGHT, FS_11, FS_12_5);
}

/// Igual a `stat_row`, mas sem o divisor: usada na última linha de um grupo.
pub fn stat_row_last(ui: &mut Ui, pal: &Palette, label: &str, value: &str, value_color: Color32) {
    stat_row_div(ui, pal, label, value, value_color, false, STAT_ROW_HEIGHT, FS_11, FS_12_5);
}

/// Linha de dado compacta (26 px): usada em listas que precisam mostrar mais itens na tela.
pub fn stat_row_dense(ui: &mut Ui, pal: &Palette, label: &str, value: &str, value_color: Color32, divider: bool) {
    stat_row_div(ui, pal, label, value, value_color, divider, STAT_ROW_HEIGHT_DENSE, FS_9_5, FS_11);
}

/// Linha de dado ainda mais baixa (22 px) para cartões compactos, como o de Instalados.
pub fn stat_row_tight(ui: &mut Ui, pal: &Palette, label: &str, value: &str, value_color: Color32, divider: bool) {
    stat_row_div(ui, pal, label, value, value_color, divider, STAT_ROW_HEIGHT_TIGHT, FS_9, FS_10_5);
}

fn stat_row_div(ui: &mut Ui, pal: &Palette, label: &str, value: &str, value_color: Color32, divider: bool, height: f32, label_size: f32, value_size: f32) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter().clone();

    let lg = layout(ui, &label.to_uppercase(), mono(label_size), LS_CAPS_WIDE);
    let label_w = lg.size().x;
    p.galley_with_override_text_color(Pos2::new(rect.left(), rect.center().y - lg.size().y / 2.0), lg, pal.text_secondary);

    let mut job = LayoutJob::single_section(
        value.to_owned(),
        TextFormat { font_id: mono(value_size), color: Color32::WHITE, ..Default::default() },
    );
    job.wrap.max_width = (width - label_w - SP_LG).max(40.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let vg = ui.fonts(|f| f.layout_job(job));
    let truncated=vg.elided;
    let vpos = Pos2::new(rect.right() - vg.size().x, rect.center().y - vg.size().y / 2.0);
    p.galley_with_override_text_color(vpos, vg, value_color);

    if divider {
        p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, pal.border));
    }
    if truncated || value.chars().count() > 28 {
        resp.on_hover_text(value);
    }
}

/// Barra de progresso segmentada: blocos discretos de pontas retas, 2px de intervalo.
/// `fraction = None` anima um bloco deslizante (progresso indeterminado), em passos mecânicos.
pub fn segment_bar(ui: &mut Ui, pal: &Palette, fraction: Option<f32>, width: f32, height: f32, fill: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let gap = 2.0;
    let n = (((width + gap) / (12.0 + gap)).floor() as usize).max(4);
    let seg_w = (width - gap * (n as f32 - 1.0)) / n as f32;
    let tick = (ui.input(|i| i.time) * 10.0).floor() as usize;
    // Qualquer uso real acima de zero ocupa ao menos um bloco: `round()` ocultava caches pequenos.
    let filled = fraction.map(|f| {
        let f = f.clamp(0.0, 1.0);
        if f <= 0.0 { 0 } else { ((f * n as f32).ceil() as usize).clamp(1, n) }
    });
    let p = ui.painter();
    for k in 0..n {
        let on = match filled {
            Some(count) => k < count,
            None => {
                let head = tick % (n + 5);
                k <= head && head - k < 5
            }
        };
        let x = rect.left() + k as f32 * (seg_w + gap);
        let seg = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(seg_w, height));
        p.rect_filled(seg, Rounding::ZERO, if on { fill } else { pal.segment_empty });
    }
    if fraction.is_none() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

/// Número ou texto de destaque em Doto (matriz de pontos). Encolhe para caber em `max_w`.
pub fn hero(ui: &mut Ui, pal: &Palette, text: &str, base: f32, max_w: f32) {
    hero_aligned(ui, pal, text, base, max_w, false);
}

/// Igual a `hero`, mas o retângulo ocupa só a largura do texto. Usado para encostar o número
/// no limite direito do layout (ex.: versão no cartão de Instalados).
pub fn hero_right(ui: &mut Ui, pal: &Palette, text: &str, base: f32, max_w: f32) {
    hero_aligned(ui, pal, text, base, max_w, true);
}

fn hero_aligned(ui: &mut Ui, pal: &Palette, text: &str, base: f32, max_w: f32, tight_width: bool) {
    let max_w = max_w.max(1.0).min(ui.available_width().max(1.0));
    let mut size = base.max(16.0);
    let mut shown = text.to_owned();
    let mut galley = layout(ui, &shown, doto(size), 0.0);

    // Reduz a tipografia até caber no limite real da coluna.
    while galley.size().x > max_w && size > 18.0 {
        size = (size - 2.0).max(18.0);
        galley = layout(ui, &shown, doto(size), 0.0);
    }

    // Versões excepcionalmente longas são abreviadas com reticências; o texto
    // completo continua disponível ao passar o mouse, sem alargar a coluna.
    if galley.size().x > max_w {
        let chars: Vec<char> = text.chars().collect();
        let mut fitted = String::new();
        for keep in (1..=chars.len()).rev() {
            let candidate = format!("{}…", chars.iter().take(keep).collect::<String>());
            let candidate_galley = layout(ui, &candidate, doto(size), 0.0);
            if candidate_galley.size().x <= max_w {
                fitted = candidate;
                galley = candidate_galley;
                break;
            }
        }
        if fitted.is_empty() {
            fitted = "…".to_owned();
            galley = layout(ui, &fitted, doto(size), 0.0);
        }
        shown = fitted;
    }

    // A Doto reserva muito espaço vazio acima dos algarismos (~26% do corpo) e um pouco abaixo.
    // Cortamos esse vazio para o número ficar colado ao cabeçalho do cartão.
    let crop_top = size * 0.24;
    let crop_bottom = size * 0.08;
    let height = (galley.size().y - crop_top - crop_bottom).max(size * 0.7);
    let width = if tight_width { galley.size().x.min(max_w) } else { max_w };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let paint_at = Pos2::new(rect.min.x, rect.min.y - crop_top);
    ui.painter().with_clip_rect(rect.expand2(Vec2::new(2.0, 3.0))).galley_with_override_text_color(paint_at, galley, pal.text_display);
    if shown != text {
        response.on_hover_text(text);
    }
}

/// Diálogo modal: fundo escurecido, superfície com borda, sem barra de título nativa.
/// Retorna `true` quando o `[ X ]` foi clicado.
pub fn modal(ctx: &Context, pal: &Palette, id: &str, title: &str, width: f32, body: impl FnOnce(&mut Ui)) -> bool {
    let screen = ctx.screen_rect();
    let frame = dialog_frame(pal);
    egui::Area::new(Id::new((id, "backdrop")))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            ui.painter().rect_filled(rect, Rounding::ZERO, pal.scrim());
        });

    let mut closed = !ctx.memory(|m| m.any_popup_open())
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    egui::Window::new(title)
        .id(Id::new(id))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(caps(pal, title));
                trailing(ui, |ui| {
                    let close = button(ui, pal, "[ X ]", BtnKind::Ghost, Icon::None, true);
                    if close.clicked() {
                        closed = true;
                    }
                });
            });
            ui.add_space(SP_SM);
            body(ui);
        });
    closed
}

/// Botão só de ícone (engrenagem, voltar): área de toque de 44px, contorno circular ao passar o mouse.
pub fn icon_button(ui: &mut Ui, pal: &Palette, icon: Icon, tooltip: &str, enabled: bool) -> Response {
    icon_button_sized(ui, pal, icon, tooltip, enabled, 18.0)
}

/// Botão só de ícone com glifo dimensionável. A área clicável e o foco permanecem
/// idênticos ao botão padrão; a variante maior permite alinhar os utilitários do topo
/// ao tamanho dos ícones das abas de navegação.
pub fn icon_button_sized(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    glyph_size: f32,
) -> Response {
    icon_button_sized_impl(ui, pal, icon, tooltip, enabled, glyph_size, None)
}

/// Botão de ícone com cor semântica fixa. Usado no atalho Ko-fi para manter o tom verde
/// do tema mesmo quando o ponteiro passa sobre o controle.
pub fn icon_button_sized_tinted(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    glyph_size: f32,
    icon_color: Color32,
) -> Response {
    icon_button_sized_impl(ui, pal, icon, tooltip, enabled, glyph_size, Some(icon_color))
}

fn icon_button_sized_impl(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    glyph_size: f32,
    icon_color: Option<Color32>,
) -> Response {
    let header = ui.stack().iter().any(|node| node.tags().contains("home-heading"));
    let side = if header { 28. } else { ICON_BUTTON_SIZE };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let focused = enabled && resp.has_focus();
    let p = ui.painter();
    let spin = ui.ctx().animate_bool_with_time(resp.id.with("spin"), hovered, 0.35);
    if header {
        let border = if hovered || focused { pal.success } else { pal.border_visible };
        p.rect_stroke(rect, 9.0, Stroke::new(1.0_f32, border));
    } else if hovered || focused {
        let outline = if focused { pal.success } else { pal.border_visible };
        p.circle_stroke(rect.center(), if header { 13. } else { 18. }, Stroke::new(if focused { 1.6 } else { 1.0_f32 }, outline));
    }
    let color = icon_color.unwrap_or_else(|| {
        if focused { pal.success } else if hovered { pal.text_display } else { pal.text_secondary }
    });
    let glyph_size = glyph_size.clamp(14.0, 36.0);
    let animated = match icon {
        Icon::Gear if header => Some((super::mock_icons::Mock::Gear, std::f32::consts::FRAC_PI_4)),
        Icon::Refresh if header => Some((super::mock_icons::Mock::Refresh, std::f32::consts::PI)),
        _ => None,
    };
    if let Some((mock, turn)) = animated {
        super::mock_icons::paint(p, mock, Rect::from_center_size(rect.center(), Vec2::splat(16.0)), faded(color, enabled), spin * turn);
    } else {
        paint_icon(p, icon, Rect::from_center_size(rect.center(), Vec2::splat(glyph_size)), faded(color, enabled));
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    resp.on_hover_text(tooltip)
}

/// Controle lateral da galeria. A área interativa ocupa toda a altura dos cards,
/// fazendo o centro do ícone coincidir matematicamente com o centro vertical da faixa.
/// A largura permanece compacta para manter as setas próximas aos cartões.
pub fn icon_button_compact(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    gallery_height: f32,
) -> Response {
    let control_height = gallery_height.max(44.0);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(32.0, control_height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && resp.hovered();
    let focused = enabled && resp.has_focus();
    let painter = ui.painter();
    if hovered || focused {
        let outline = if focused { pal.success } else { pal.border_visible };
        painter.circle_stroke(rect.center(), 14.0, Stroke::new(if focused { 1.6 } else { 1.0_f32 }, outline));
    }
    let color = if focused { pal.success } else if hovered { pal.text_display } else { pal.text_secondary };
    paint_icon(painter, icon, Rect::from_center_size(rect.center(), Vec2::splat(18.0)), faded(color, enabled));
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    resp.on_hover_text(tooltip)
}

/// Meia-altura (em px) do chevron das setas do carrossel. Aumenta junto com o
/// controle circular, mantendo o ícone legível sem competir com os cards.
pub fn carousel_chevron_half_height(control_height: f32) -> f32 {
    (control_height * 0.045).clamp(6.0, 9.0)
}

/// Raio do contorno circular dos controles laterais do carrossel.
/// O limite pela largura mantém pelo menos 2 px de respiro dentro da área clicável.
pub fn carousel_control_ring_radius(control_width: f32, control_height: f32) -> f32 {
    let half_height = carousel_chevron_half_height(control_height);
    (half_height * 2.5)
        .clamp(16.0, 18.0)
        .min((control_width * 0.5 - 2.0).max(0.0))
}

/// Chevron `‹` / `›` proporcional, centrado em `center`.
fn paint_chevron(p: &egui::Painter, center: Pos2, half_height: f32, forward: bool, color: Color32) {
    let half_width = half_height * 0.55;
    let dir = if forward { 1.0 } else { -1.0 };
    let tip = Pos2::new(center.x + dir * half_width, center.y);
    let top = Pos2::new(center.x - dir * half_width, center.y - half_height);
    let bottom = Pos2::new(center.x - dir * half_width, center.y + half_height);
    let stroke = Stroke::new((half_height * 0.26).clamp(1.4, 1.9), color);
    p.add(Shape::line(vec![top, tip, bottom], stroke));
}

/// Botão de ícone desenhado em um retângulo absoluto calculado pelo layout pai.
/// Útil para controles que precisam compartilhar exatamente o mesmo eixo geométrico
/// de outro componente (por exemplo, as setas laterais do carrossel). Para
/// `Icon::Back`/`Icon::Forward` usa o chevron compacto; outros ícones mantêm 18 px.
pub fn icon_button_at_rect(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    rect: Rect,
    id: Id,
) -> Response {
    let response = ui.interact(
        rect,
        id,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && response.hovered();
    let focused = enabled && response.has_focus();
    let painter = ui.painter();
    let half_height = carousel_chevron_half_height(rect.height());
    // O anel maior fica centralizado e preserva uma margem interna na área clicável.
    let ring_radius = carousel_control_ring_radius(rect.width(), rect.height());

    if !pal.dark { painter.circle_filled(rect.center(), ring_radius, Color32::WHITE); }
    if hovered || focused {
        let outline = if focused { pal.success } else { pal.border_visible };
        painter.circle_stroke(
            rect.center(),
            ring_radius,
            Stroke::new(if focused { 1.6 } else { 1.0_f32 }, outline),
        );
    }

    let color = if focused {
        pal.success
    } else if hovered {
        pal.text_display
    } else {
        pal.text_secondary
    };
    match icon {
        Icon::Back => paint_chevron(painter, rect.center(), half_height, false, faded(color, enabled)),
        Icon::Forward => paint_chevron(painter, rect.center(), half_height, true, faded(color, enabled)),
        Icon::Gear => {
            let spin = ui.ctx().animate_bool_with_time(id.with("spin"), hovered, 0.35);
            super::mock_icons::paint(painter, super::mock_icons::Mock::Gear, Rect::from_center_size(rect.center(), Vec2::splat(16.0)), faded(color, enabled), spin * std::f32::consts::FRAC_PI_2);
        }
        other => {
            let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
            paint_icon(painter, other, icon_rect, faded(color, enabled));
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    response.on_hover_text(tooltip)
}

/// Campo de texto de uma linha: sem moldura, só o sublinhado (1px, mais claro no foco).
pub fn text_input(ui: &mut Ui, pal: &Palette, text: &mut String, width: f32, hint: &str) -> Response {
    let (_, rect) = ui.allocate_space(Vec2::new(width, 40.0));
    let edit = egui::TextEdit::singleline(text)
        .font(mono(FS_12_5))
        .text_color(pal.text_primary)
        .frame(false)
        .desired_width(width)
        .vertical_align(egui::Align::Center)
        .hint_text(RichText::new(hint).font(mono(FS_12_5)).color(pal.text_disabled));
    let resp = ui.put(rect, edit);
    let line = if resp.has_focus() {
        pal.text_primary
    } else if resp.hovered() {
        pal.text_secondary
    } else {
        pal.border_visible
    };
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, line));
    resp
}

/// Cartão clicável para escolher uma entre poucas opções. `selected` marca a última escolha.
pub fn choice_card(ui: &mut Ui, pal: &Palette, width: f32, min_height: f32, title: &str, subtitle: &str, selected: bool, enabled: bool) -> Response {
    let inner = width - SP_LG * 2.0;
    let tg = layout(ui, &title.to_uppercase(), mono(FS_12_5), LS_CAPS_WIDE);
    let sg = ui.fonts(|f| f.layout(subtitle.to_owned(), sans(FS_13), Color32::WHITE, inner));
    let height = (SP_LG * 2.0 + tg.size().y + SP_SM + sg.size().y).max(min_height);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let p = ui.painter();
    let radius = Rounding::same(12.0);
    p.rect_filled(rect, radius, if hovered { pal.surface_raised } else { pal.surface });
    let line = if selected {
        pal.text_display
    } else if hovered {
        pal.text_secondary
    } else {
        pal.border_visible
    };
    p.rect_stroke(rect, radius, Stroke::new(1.0_f32, faded(line, enabled)));
    let x = rect.left() + SP_LG;
    p.galley_with_override_text_color(Pos2::new(x, rect.top() + SP_LG), tg.clone(), faded(pal.text_display, enabled));
    p.galley_with_override_text_color(Pos2::new(x, rect.top() + SP_LG + tg.size().y + SP_SM), sg, faded(pal.text_secondary, enabled));
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, title));
    resp
}

/// Shared dimensions for the complete PC preset grid. Measure all translated titles
/// and descriptions so every card has the same height, including at narrow widths.
pub struct ProfileCardLayout {
    width: f32,
    height: f32,
    pad: f32,
    gap: f32,
    icon_size: f32,
    title_size: f32,
    title_height: f32,
    description_size: f32,
    description_width: f32,
    compact: bool,
}

impl ProfileCardLayout {
    pub fn new(ui: &Ui, width: f32, compact: bool, profiles: &[(&str, &str)]) -> Self {
        let pad = if compact { SP_SM } else { SP_MD };
        let gap = if compact { SP_XS } else { SP_SM };
        let icon_size = if compact { SP_2XL } else { SP_2XL + SP_LG };
        let title_size = if compact || width < 250.0 { FS_14 } else { FS_TITLE };
        let description_size = if compact { FS_12 } else { FS_BODY };
        let inner = (width - 2.0 * pad).max(1.0);
        let description_width = if compact { (inner - MARKER_HEIGHT - gap).max(1.0) } else { inner };
        let (title_height, description_height) = ui.fonts(|f| {
            let mut th = f.row_height(&sans_medium(title_size));
            let mut dh = 3.0 * f.row_height(&sans(description_size));
            for (title, description) in profiles {
                th = th.max(f.layout((*title).to_owned(), sans_medium(title_size), Color32::WHITE, inner).size().y);
                dh = dh.max(f.layout((*description).to_owned(), sans(description_size), Color32::WHITE, description_width).size().y);
            }
            (th, dh)
        });
        let footer = if compact { 0.0 } else { 2.0 * gap + MARKER_HEIGHT };
        let height = 2.0 * pad + icon_size + title_height + MARKER_HEIGHT + description_height + 3.0 * gap + footer;
        Self { width, height, pad, gap, icon_size, title_size, title_height, description_size, description_width, compact }
    }
}

/// Data already computed by the Home filter. The widget has no filtering state.
pub struct ProfileCard<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub count: &'a str,
    pub vram_gb: u8,
    pub ram_gb: u8,
    pub performance: &'a str,
    pub level: usize,
    pub selected: bool,
    pub enabled: bool,
}

/// A single keyboard-focusable button, drawn with the same semantic palette as choice_card.
pub fn profile_card(ui: &mut Ui, pal: &Palette, layout_spec: &ProfileCardLayout, card: ProfileCard<'_>) -> Response {
    let l = layout_spec;
    let enabled = card.enabled && ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(l.width, l.height), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let selected = card.selected;
    let p = ui.painter();
    let radius = Rounding::same(RADIUS_CARD);
    let fg = |color| if enabled { color } else { pal.text_disabled };
    let surface = if selected { mix(pal.surface_raised, pal.success, if hovered { 0.18 } else { 0.10 }) }
        else if hovered { mix(pal.surface_raised, pal.surface, 0.35) } else { pal.surface_raised };
    if selected && enabled {
        p.rect_stroke(rect.expand(SP_HALF), Rounding::same(RADIUS_CARD + SP_HALF), Stroke::new(SP_XS, tint(pal.success, 42)));
    }
    p.rect_filled(rect, radius, if enabled { surface } else { mix(surface, pal.surface, 0.60) });
    let border = if selected { pal.success } else if hovered { pal.text_secondary } else if enabled { pal.border_visible } else { pal.border };
    p.rect_stroke(rect, radius, Stroke::new(if selected { STROKE_STRONG } else { STROKE_HAIRLINE }, border));
    if enabled && resp.has_focus() {
        p.rect_stroke(rect.expand(FOCUS_RING_GAP + SP_HALF), Rounding::same(RADIUS_CARD + FOCUS_RING_GAP + SP_HALF), Stroke::new(STROKE_STRONG, pal.text_primary));
    }

    let p = p.with_clip_rect(rect);
    let inner = rect.shrink(l.pad);
    let x = inner.left();
    let icon_rect = Rect::from_min_size(inner.min, Vec2::splat(l.icon_size));
    let icon_bg = if selected && enabled { pal.success } else { mix(pal.surface_raised, pal.border_visible, 0.18) };
    p.rect_filled(icon_rect, Rounding::same(RADIUS_CARD), icon_bg);
    paint_icon(&p, Icon::Pc, Rect::from_center_size(icon_rect.center(), Vec2::splat(l.icon_size * 0.60)),
        if selected && enabled { pal.on_success() } else { fg(pal.success) });

    let count_width = (inner.width() - l.icon_size - SP_XS).max(1.0);
    let (number, suffix) = card.count.split_once(' ').unwrap_or((card.count, ""));
    let mut count_job = LayoutJob::default();
    count_job.append(number, 0.0, TextFormat { font_id: mono(FS_13), color: fg(pal.text_primary), ..Default::default() });
    count_job.append(suffix, SP_XS, TextFormat { font_id: mono(FS_11), color: fg(pal.text_secondary), ..Default::default() });
    count_job.wrap.max_width = count_width;
    let count = ui.fonts(|f| f.layout_job(count_job));
    p.galley(Pos2::new(inner.right() - count.size().x, inner.top() + SP_HALF), count, fg(pal.text_secondary));
    let title_y = icon_rect.bottom() + l.gap;
    let title = ui.fonts(|f| f.layout(card.title.to_owned(), sans_medium(l.title_size), Color32::WHITE, inner.width()));
    p.galley_with_override_text_color(Pos2::new(x, title_y), title, fg(pal.text_primary));

    let chip_y = title_y + l.title_height + l.gap;
    let mut chip_x = x;
    for (name, value) in [("VRAM", card.vram_gb), ("RAM", card.ram_gb)] {
        let key = layout(ui, name, mono(FS_MARKER), LS_LABEL_SM);
        let value = layout(ui, &format!("{value} GB"), mono(FS_MARKER), LS_LABEL_SM);
        let chip_w = key.size().x + value.size().x + 2.0 * SP_XS + SP_XS;
        let chip = Rect::from_min_size(Pos2::new(chip_x, chip_y), Vec2::new(chip_w, MARKER_HEIGHT));
        p.rect_stroke(chip, Rounding::same(pill(MARKER_HEIGHT)), Stroke::new(STROKE_HAIRLINE, if enabled { pal.border_visible } else { pal.border }));
        let value_x = chip.left() + 2.0 * SP_XS + key.size().x;
        p.galley_with_override_text_color(Pos2::new(chip.left() + SP_XS, chip.center().y - key.size().y / 2.0), key, fg(pal.text_secondary));
        p.galley_with_override_text_color(Pos2::new(value_x, chip.center().y - value.size().y / 2.0), value, fg(pal.success));
        chip_x = chip.right() + SP_XS;
    }

    let description = ui.fonts(|f| f.layout(card.description.to_owned(), sans(l.description_size), Color32::WHITE, l.description_width));
    p.galley_with_override_text_color(Pos2::new(x, chip_y + MARKER_HEIGHT + l.gap), description, fg(pal.text_secondary));
    let check_center = Pos2::new(inner.right() - MARKER_HEIGHT / 2.0, inner.bottom() - MARKER_HEIGHT / 2.0);
    if !l.compact {
        let footer_y = inner.bottom() - MARKER_HEIGHT;
        let line_y = footer_y - l.gap;
        p.line_segment([Pos2::new(x, line_y), Pos2::new(inner.right(), line_y)], Stroke::new(STROKE_HAIRLINE, if selected { mix(pal.border, pal.success, 0.35) } else { pal.border }));
        // Same typography as caps(), at marker size to reserve room for all four bars.
        let label = layout(ui, &card.performance.to_uppercase(), mono(FS_MARKER), LS_LABEL_SM);
        let y = footer_y + MARKER_HEIGHT / 2.0;
        let bar_x = x + label.size().x + SP_XS;
        p.galley_with_override_text_color(Pos2::new(x, y - label.size().y / 2.0), label, fg(pal.text_secondary));
        let end = inner.right() - MARKER_HEIGHT - SP_XS;
        let seg_w = ((end - bar_x - 3.0 * SP_HALF) / 4.0).max(0.0);
        for i in 0..4 {
            let segment = Rect::from_min_size(Pos2::new(bar_x + i as f32 * (seg_w + SP_HALF), y - SP_HALF), Vec2::new(seg_w, SP_XS));
            p.rect_filled(segment, Rounding::same(SP_HALF), if i < card.level && enabled { pal.success } else { pal.border_visible });
        }
    }
    if selected && enabled {
        p.circle_filled(check_center, MARKER_HEIGHT / 2.0, pal.success);
        paint_icon(&p, Icon::Check, Rect::from_center_size(check_center, Vec2::splat(SP_MD)), pal.on_success());
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, format!("{} — {} — VRAM {} GB / RAM {} GB", card.title, card.count, card.vram_gb, card.ram_gb)));
    resp
}

/// Divisor horizontal de 1px na largura disponível.
pub fn divider(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, pal.border);
}

/// Escopo de slider compacto. O tema global usa `interact_size` do tamanho dos botões de
/// ícone (44 px), o que deixava o puxador nativo do `egui::Slider` enorme (raio = altura / 2,5).
/// Todo slider do app passa por aqui: puxador de ~13 px, trilho de 4 px, mesmas cores.
pub fn compact_slider<R>(ui: &mut Ui, pal: &Palette, width: Option<f32>, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        let spacing = ui.spacing_mut();
        spacing.interact_size.y = SLIDER_HEIGHT;
        spacing.slider_rail_height = SLIDER_RAIL_HEIGHT;
        if let Some(width) = width {
            spacing.slider_width = width;
        }
        let visuals = ui.visuals_mut();
        visuals.selection.bg_fill = pal.success;
        visuals.widgets.inactive.bg_fill = pal.border_visible;
        for state in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active] {
            state.fg_stroke = Stroke::new(1.5_f32, pal.success);
        }
        visuals.widgets.hovered.bg_fill = pal.surface_raised;
        visuals.widgets.active.bg_fill = pal.success;
        add(ui)
    })
    .inner
}

/// Slider de percentual compacto (0–100).
pub fn percent_slider(ui: &mut Ui, pal: &Palette, value: &mut u8, width: f32) -> Response {
    compact_slider(ui, pal, Some(width), |ui| {
        ui.add(egui::Slider::new(value, 0..=100).show_value(false).trailing_fill(true))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::epaint::Shape as EShape;

    #[test]
    fn header_play_keeps_same_geometry_when_disabled() {
        let ctx = Context::default();
        install_fonts(&ctx);
        for mode in [super::super::color::ThemeMode::Dark, super::super::color::ThemeMode::Light] {
            let pal = Palette::for_mode(mode);
            for width in [260., 800.] {
                for label in ["Jogar", "Play Game", "Jugar"] {
                    let _ = ctx.run(egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 300.))),
                        ..Default::default()
                    }, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let a = header_play(ui, &pal, label, BtnKind::Success, Icon::Play, true);
                            let b = header_play(ui, &pal, label, BtnKind::Success, Icon::Play, false);
                            assert_eq!(a.rect.size(), b.rect.size());
                            assert!(!b.clicked());
                        });
                    });
                }
            }
        }
    }

    #[test]
    fn pc_profile_cards_share_geometry_and_disabled_cards_are_inert() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let profiles = [
            ("PC ENTRADA", "ideal para jogos leves e e-sports em 1080p."),
            ("PC INTERMEDIÁRIO", "roda a maioria dos jogos atuais em 1080p com boa fluidez."),
            ("PC AVANÇADO", "focado em 1440p e jogos pesados com configurações altas."),
            ("PC TOPO", "máximo desempenho para 4K, ray tracing e altas taxas de quadros."),
        ];
        for mode in [super::super::color::ThemeMode::Dark, super::super::color::ThemeMode::Light] {
            let pal = Palette::for_mode(mode);
            for compact in [false, true] {
                for width in [213.0, 280.0, 440.0] {
                    let _ = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let l = ProfileCardLayout::new(ui, width, compact, &profiles);
                            for (index, (title, description)) in profiles.iter().enumerate() {
                                let resp = profile_card(ui, &pal, &l, ProfileCard {
                                    title, description, count: "0 projetos", vram_gb: 4, ram_gb: 8,
                                    performance: "Desempenho", level: index + 1, selected: index == 0, enabled: index == 0,
                                });
                                assert!((resp.rect.width() - l.width).abs() < 0.01);
                                assert!((resp.rect.height() - l.height).abs() < 0.01);
                                if index > 0 {
                                    assert!(!resp.clicked() && !resp.has_focus());
                                }
                            }
                        });
                    });
                }
            }
        }
    }

    #[test]
    fn pc_profile_card_pointer_click_requires_enabled() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let pal = Palette::for_mode(super::super::color::ThemeMode::Dark);
        let render = |events: Vec<egui::Event>, enabled: bool| {
            let mut response = None;
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 400.0))),
                events,
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let profiles = [("PC ENTRADA", "ideal para jogos leves e e-sports em 1080p.")];
                    let l = ProfileCardLayout::new(ui, 280.0, true, &profiles);
                    response = Some(profile_card(ui, &pal, &l, ProfileCard {
                        title: profiles[0].0, description: profiles[0].1,
                        count: if enabled { "10 projetos" } else { "0 projetos" },
                        vram_gb: 4, ram_gb: 8, performance: "Desempenho", level: 1,
                        selected: false, enabled,
                    }));
                });
            });
            response.unwrap()
        };
        let pos = render(vec![], true).rect.center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(vec![egui::Event::PointerMoved(pos), pointer(true)], true);
        assert!(render(vec![pointer(false)], true).clicked());
        render(vec![pointer(true)], false);
        assert!(!render(vec![pointer(false)], false).clicked());
    }

    /// Renderiza uma aba sem janela e devolve (retângulo da aba, retângulo do texto desenhado).
    fn render_tab(label: &str, icon: Icon, active: bool) -> (Rect, Rect) {
        let ctx = Context::default();
        install_fonts(&ctx);
        let pal = Palette::for_mode(super::super::color::ThemeMode::Dark);
        let mut tab_rect = Rect::NOTHING;
        let mut run = || {
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    tab_rect = nav_tab(ui, &pal, label, icon, active).rect;
                });
            })
        };
        run(); // 1ª passada carrega as fontes; a 2ª é a medida real
        let out = run();
        let mut text_rect = Rect::NOTHING;
        for clipped in &out.shapes {
            if let EShape::Text(t) = &clipped.shape {
                let r = Rect::from_min_size(t.pos, t.galley.size());
                if r.width() > 0.0 && text_rect == Rect::NOTHING {
                    text_rect = r;
                }
            }
        }
        (tab_rect, text_rect)
    }

    #[test]
    fn home_disabled_select_keeps_contrast_in_both_themes() {
        for mode in [
            super::super::ThemeMode::Light,
            super::super::ThemeMode::Dark,
        ] {
            let ctx = Context::default();
            install_fonts(&ctx);
            let pal = Palette::for_mode(mode).performance();
            super::super::apply_theme(&ctx, &pal);
            let mut selected = 0u8;
            let mut field = Rect::NOTHING;
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .ui_stack_info(egui::UiStackInfo::default().with_tag("home-setting")),
                        |ui| {
                            ui.add_enabled_ui(false, |ui| {
                                let (response, changed) = select_menu(
                                    ui,
                                    &pal,
                                    "disabled-test",
                                    &mut selected,
                                    "Automático",
                                    &[SelectOption::new(0, "Automático")],
                                    126.,
                                );
                                assert!(!response.enabled() && !changed);
                                field = response.rect;
                            });
                        },
                    );
                });
            });
            assert_eq!(field.height(), 26.);
            let value = output
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Text(text) if text.galley.text() == "Automático" => Some(text),
                    _ => None,
                })
                .expect("disabled value");
            assert!(field.contains_rect(Rect::from_min_size(value.pos, value.galley.size())));
            assert_eq!(
                value.galley.job.sections[0].format.color,
                pal.text_secondary
            );
            assert_eq!(value.opacity_factor, 1.);
        }
    }

    #[test]
    fn select_menu_keeps_the_original_compact_field_height() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let pal = Palette::for_mode(super::super::color::ThemeMode::Dark);
        let mut selected = 1u8;
        let options = [
            SelectOption::new(1u8, "Public").description("Shared with anyone who has the link"),
            SelectOption::new(2u8, "Private").description("Only accessible to you"),
        ];
        let mut field_rect = Rect::NOTHING;
        let mut run = || {
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    field_rect = select_menu(ui, &pal, "select_height_test", &mut selected, "Public", &options, SELECT_WIDTH).0.rect;
                });
            })
        };
        run(); // Primeira passada instala as fontes.
        run();
        assert!((field_rect.height() - SELECT_HEIGHT).abs() < 0.01);
    }

    #[test]
    fn nav_tab_text_has_equal_padding_on_both_sides() {
        for (label, icon) in [("Início", Icon::Home), ("Instalados", Icon::Gamepad), ("Sobre", Icon::About), ("Grupo", Icon::None)] {
            for active in [false, true] {
                let (tab, text) = render_tab(label, icon, active);
                let left_pad_to_text = text.left() - tab.left();
                let right_pad = tab.right() - text.right();
                let icon_w = if icon == Icon::None { 0.0 } else { TAB_ICON_SIZE + TAB_ICON_GAP };
                assert!((left_pad_to_text - (TAB_PAD_X + icon_w)).abs() < 0.6, "{label}: esquerda {left_pad_to_text}");
                assert!((right_pad - TAB_PAD_X).abs() < 0.6, "{label}: direita {right_pad}");
            }
        }
    }
}
