//! # Tema global (egui)
//!
//! Traduz a [`Palette`] e as medidas do RunnerAuto Style para o `egui::Style` do app inteiro:
//! famílias de texto, espaçamento padrão, cores e cantos dos widgets nativos (botão simples,
//! `DragValue`, itens de lista) e a cor da barra de título nativa. Chamado a cada troca de tema.

use super::color::Palette;
use super::metrics::*;
use super::typography::*;
use eframe::egui::{self, Context, Rounding, Stroke, Ui, Vec2};

/// Barra de rolagem flutuante: não reserva largura, então o conteúdo nunca se desloca quando ela
/// aparece. Usada na área rolável principal.
pub fn use_floating_scroll(ui: &mut Ui) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
}

pub fn apply_theme(ctx: &Context, pal: &Palette) {
    super::installed::LIGHT.store(!pal.dark, std::sync::atomic::Ordering::Relaxed);
    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (egui::TextStyle::Heading, sans_medium(FS_HEADING)),
        (egui::TextStyle::Body, sans(FS_BODY)),
        (egui::TextStyle::Monospace, mono(FS_12)),
        (egui::TextStyle::Button, mono(FS_12)),
        (egui::TextStyle::Small, sans(FS_12)),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(SP_SM, SP_SM);
    style.spacing.button_padding = Vec2::new(SP_MD, SP_SM);
    style.spacing.interact_size = Vec2::splat(ICON_BUTTON_SIZE);
    style.spacing.scroll = egui::style::ScrollStyle::thin();

    let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.dark_mode = pal.dark;
    v.panel_fill = pal.bg;
    v.window_fill = pal.surface;
    v.extreme_bg_color = pal.bg;
    v.faint_bg_color = pal.surface;
    v.code_bg_color = pal.surface_raised;
    v.window_stroke = Stroke::new(STROKE_HAIRLINE, pal.border_visible);
    v.window_rounding = Rounding::same(RADIUS_CARD);
    v.menu_rounding = Rounding::same(RADIUS_ROW);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.striped = false;
    v.hyperlink_color = pal.link;
    v.selection.bg_fill = pal.selection_fill();
    v.selection.stroke = Stroke::new(STROKE_HAIRLINE, pal.text_display);

    let r = Rounding::same(WIDGET_RADIUS);
    v.widgets.noninteractive.bg_fill = pal.surface;
    v.widgets.noninteractive.weak_bg_fill = pal.surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(STROKE_HAIRLINE, pal.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(STROKE_HAIRLINE, pal.text_primary);
    v.widgets.noninteractive.rounding = r;

    v.widgets.inactive.bg_fill = pal.surface;
    v.widgets.inactive.weak_bg_fill = pal.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(STROKE_HAIRLINE, pal.border_visible);
    v.widgets.inactive.fg_stroke = Stroke::new(STROKE_STRONG, pal.text_primary);
    v.widgets.inactive.rounding = r;
    v.widgets.inactive.expansion = 0.0;

    v.widgets.hovered.bg_fill = pal.surface_raised;
    v.widgets.hovered.weak_bg_fill = pal.surface_raised;
    v.widgets.hovered.bg_stroke = Stroke::new(STROKE_HAIRLINE, pal.text_secondary);
    v.widgets.hovered.fg_stroke = Stroke::new(STROKE_STRONG, pal.text_display);
    v.widgets.hovered.rounding = r;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = pal.surface_raised;
    v.widgets.active.weak_bg_fill = pal.surface_raised;
    v.widgets.active.bg_stroke = Stroke::new(STROKE_HAIRLINE, pal.text_primary);
    v.widgets.active.fg_stroke = Stroke::new(STROKE_STRONG, pal.text_display);
    v.widgets.active.rounding = r;
    v.widgets.active.expansion = 0.0;

    v.widgets.open = v.widgets.active;
    style.visuals = v;
    ctx.set_style(style);

    // A barra de título nativa acompanha o tema do app, não o do sistema.
    let window_theme = if pal.dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(window_theme));
}

