//! Shared controls for the native and external settings editors.
use super::*;
use egui::{Response, RichText, Stroke, Ui, Vec2};
use home_panels::{metric_tile, Glyph};

pub(super) fn button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    active: bool,
    width: f32,
    pill: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let active = active && enabled;
    let radius = if pill { 17. } else { 8. };
    let bg = if !enabled {
        p.surface
    } else if active {
        p.success
    } else if pill {
        egui::Color32::TRANSPARENT
    } else {
        p.surface_raised
    };
    let fg = if !enabled { p.text_disabled } else if active { p.bg } else { p.text_secondary };
    let (rect, r) = ui.allocate_exact_size(
        Vec2::new(width, if pill { 34. } else { 34. }),
        egui::Sense::click(),
    );
    let hovered = r.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if active && ui.is_enabled() {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            radius + 1.,
            Stroke::new(3.0_f32, style::tint(p.success, 28)),
        );
    }
    let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    paint.rect_filled(
        rect,
        radius,
        if enabled && hovered && !active {
            style::mix(bg, p.success, 0.12)
        } else {
            bg
        },
    );
    let mut font = if pill {
        style::mono(10.5)
    } else {
        style::sans_medium(12.)
    };
    let max = width - 8.;
    let mut galley = paint.layout_no_wrap(label.into(), font.clone(), fg);
    if galley.size().x > max {
        font.size = (font.size * max / galley.size().x).max(9.);
        galley = paint.layout_no_wrap(label.into(), font, fg);
    }
    paint.galley(rect.center() - galley.size() / 2., galley, fg);
    style::glow::button_border(ui, &r, radius, p.success);
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    r
}

pub(super) fn page(width: f32, total: usize, offset: usize) -> (usize, usize) {
    let visible = (((width - 104.) / 146.).floor() as usize)
        .clamp(1, 6)
        .min(total);
    (offset.min(total - visible), visible)
}

pub(super) fn reveal_selection(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("reveal_active_preset"), true));
}

pub(super) fn strip(
    ui: &mut Ui,
    p: &Palette,
    key: &str,
    items: &[(String, String, bool)],
    selected: Option<usize>,
) -> Option<usize> {
    let id = ui.make_persistent_id(("presets", key));
    let width = ui.available_width();
    let (mut start, n) = page(
        width,
        items.len(),
        ui.data(|d| d.get_temp(id))
            .unwrap_or_else(|| selected.unwrap_or(0).saturating_sub(2)),
    );
    if n == 0 {
        return None;
    }
    // Follow a newly selected preset once, then let the user scroll freely.
    let previous = ui.data_mut(|d| {
        let old = d.get_temp::<Option<usize>>(id.with("active"));
        d.insert_temp(id.with("active"), selected);
        old
    });
    let reveal = ui
        .data_mut(|d| d.remove_temp::<bool>(egui::Id::new("reveal_active_preset")))
        .unwrap_or(false);
    if reveal || previous != Some(selected) {
        if let Some(i) = selected {
            if i < start || i >= start + n {
                start = i.saturating_sub(n / 2).min(items.len() - n);
            }
        }
    }
    let more = n < items.len();
    let cell = (width - if more { 104. } else { 0. }) / n as f32;
    let mut click = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        let group_width = n as f32 * cell.min(160.) - 6. + if more { 104. } else { 0. };
        ui.add_space(((width - group_width).max(0.0)) * 0.5);
        if more
            && ui
                .add_enabled_ui(start > 0, |ui| button(ui, p, "‹", false, 34., true))
                .inner
                .clicked()
        {
            start = start.saturating_sub(1);
        }
        if more { ui.add_space(12.); }
        let cell = cell.min(160.);
        let (track, _) =
            ui.allocate_exact_size(Vec2::new(n as f32 * cell - 6., 36.), egui::Sense::hover());
        let position = ui
            .ctx()
            .animate_value_with_time(id.with("slide"), start as f32, 0.16);
        let shift = (start as f32 - position).clamp(-1., 1.) * 3.;
        for (i, (title, hint, enabled)) in items.iter().enumerate().skip(start).take(n) {
            let pos = track.min + egui::vec2((i - start) as f32 * cell + shift, 0.);
            let rect = egui::Rect::from_min_size(pos, Vec2::new(cell - 6., 36.));
            let mut slot = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt((key, i))
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            slot.set_clip_rect(track.expand2(egui::vec2(10., 7.)).intersect(ui.clip_rect()));
            if !enabled {
                slot.disable();
            }
            let r = button(&mut slot, p, title, selected == Some(i), cell - 6., false);
            if r.on_hover_text(hint).on_disabled_hover_text(hint).clicked() {
                click = Some(i);
            }
        }
        if more { ui.add_space(12.); }
        if more
            && ui
                .add_enabled_ui(start + n < items.len(), |ui| {
                    button(ui, p, "›", false, 34., true)
                })
                .inner
                .clicked()
        {
            start += 1;
        }
    });
    ui.data_mut(|d| d.insert_temp(id, start));
    ui.add_space(6.);
    ui.separator();
    click
}

pub(super) fn matches(input: &str, values: &[&str]) -> bool {
    if input.trim().is_empty() {
        return true;
    }
    let hay = values.join(" ").replace('_', " ").to_lowercase();
    input
        .replace('_', " ")
        .to_lowercase()
        .split_whitespace()
        .all(|word| hay.contains(word))
}

pub(super) fn tabs(
    ui: &mut Ui,
    p: &Palette,
    id: &str,
    groups: &[String],
    counts: &[usize],
    tab: &mut usize,
    filter: &mut String,
    locale: UiLocale,
) {
    let all = groups.len();
    let width = ui.available_width();
    let inline = width >= 780.;
    // A busca ocupa uma faixa compacta e fixa à direita; o restante fica para as categorias.
    // Antes, a reserva de 314 px fazia os últimos nomes ficarem escondidos sob o campo.
    let search_width = if inline { 242.0 } else { width };
    let tabs_width = if inline { (width - search_width - 10.0).max(220.0) } else { width };
    let search = |ui: &mut Ui, filter: &mut String| {
        let hint = i18n::ui_text(locale, "FILTER OPTIONS IN THIS TAB");
        egui::Frame::none()
            .fill(p.surface_raised)
            .stroke(Stroke::new(1.0_f32, p.border_visible))
            .rounding(9.)
            .inner_margin(egui::Margin::symmetric(9., 3.))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.), egui::Sense::hover());
                    style::icons::paint_icon(ui.painter(), Icon::Search, rect, p.success);
                    let r = ui.add_sized(
                        Vec2::new(160., 22.),
                        egui::TextEdit::singleline(filter)
                            .id_salt((id, "filter"))
                            .desired_width(160.)
                            .font(style::mono(10.5))
                            .frame(false)
                            .hint_text(hint),
                    );
                    style::glow::button_border(ui, &r, 6., p.success);
                    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                        r.request_focus();
                    }
                    if !filter.is_empty() && ui.small_button("×").clicked() {
                        filter.clear();
                        r.request_focus();
                    }
                });
            });
    };
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(tabs_width, 32.),
            Layout::top_down(Align::LEFT),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt((id, "categories"))
                    .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for i in std::iter::once(all).chain(0..all) {
                                let count = if i == all {
                                    counts.iter().sum()
                                } else {
                                    counts[i]
                                };
                                if count == 0 && i != all {
                                    continue;
                                }
                                let name = if i == all {
                                    i18n::tr(locale, "TODOS", "ALL", "TODOS")
                                } else {
                                    groups[i].as_str()
                                };
                                let label = format!("{} · {count:02}", name.to_uppercase());
                                let w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        label.clone(),
                                        style::mono(10.5),
                                        p.text_primary,
                                    )
                                    .size()
                                    .x
                                    + 24.;
                                if button(ui, p, &label, *tab == i, w, true).clicked() {
                                    *tab = i;
                                    filter.clear();
                                }
                            }
                        });
                    });
            },
        );
        if inline {
            ui.allocate_ui_with_layout(
                Vec2::new(search_width, 32.),
                Layout::right_to_left(Align::Center),
                |ui| search(ui, filter),
            );
        }
    });
    if !inline {
        ui.allocate_ui_with_layout(
            Vec2::new(width, 32.),
            Layout::right_to_left(Align::Center),
            |ui| search(ui, filter),
        );
    }
    ui.separator();
    ui.add_space(6.);
}

pub(super) fn card(p: &Palette, overridden: bool) -> style::CardFrame {
    style::row_card_frame(p)
        .rounding(egui::Rounding::same(11.))
        .inner_margin(egui::Margin::symmetric(18., 17.))
        .stroke(Stroke::new(
            1.0_f32,
            if overridden {
                style::mix(p.border, p.success, 0.24)
            } else {
                p.border
            },
        ))
}

pub(super) fn control(
    ui: &mut Ui,
    p: &Palette,
    key: &str,
    value: &mut String,
    selected: &str,
    options: &[style::SelectOption<String>],
) -> Response {
    let available = ui.available_width().clamp(130., 236.);
    let numeric = options.len() > 4
        && options
            .iter()
            .skip(1)
            .all(|o| o.enabled && o.value.trim_end_matches('%').parse::<f64>().is_ok());
    let bools = options.len() == 3
        && options
            .iter()
            .skip(1)
            .all(|o| matches!(o.value.as_str(), "on" | "off" | "true" | "false"));
    let mut index = options.iter().position(|o| o.value == *value).unwrap_or(0);
    let before = index;
    let response = ui
        .allocate_ui_with_layout(
            Vec2::new(available, 40.),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                if bools {
                    for (i, o) in options.iter().enumerate() {
                        if ui
                            .add_enabled_ui(o.enabled, |ui| {
                                button(ui, p, &o.title, index == i, (available - 6.) / 3., true)
                            })
                            .inner
                            .clicked()
                        {
                            index = i;
                        }
                    }
                } else if numeric {
                    // Slider segmentado de terminais: quadrados compactos em vez do thumb circular padrão.
                    let track_width = (available - 76.).max(48.);
                    let (track, slider) = ui.allocate_exact_size(
                        Vec2::new(track_width, 26.),
                        egui::Sense::click_and_drag(),
                    );
                    if slider.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if (slider.clicked() || slider.dragged()) && options.len() > 1 {
                        if let Some(pointer) = slider.interact_pointer_pos() {
                            let t = ((pointer.x - track.left()) / track.width().max(1.)).clamp(0., 1.);
                            index = (t * (options.len() - 1) as f32).round() as usize;
                        }
                    }
                    let gap = 3.0;
                    let segments = (((track_width + gap) / 8.0).floor() as usize).clamp(5, 20);
                    let block_width = 5.0;
                    let gap = (track.width()-5.0*segments as f32)/(segments-1) as f32;
                    let active_segment = index * (segments - 1) / (options.len() - 1).max(1);
                    for segment in 0..segments {
                        let x = track.left() + segment as f32 * (block_width + gap);
                        let rect = egui::Rect::from_min_size(
                            egui::pos2(x, track.center().y - 2.5),
                            Vec2::new(block_width, 5.0),
                        );
                        ui.painter().rect_filled(
                            rect,
                            1.0,
                            if segment <= active_segment { style::mix(p.success, p.bg, 0.10) } else { p.border_visible },
                        );
                    }
                    let marker_x = track.left() + active_segment as f32 * (block_width + gap);
                    let marker = egui::Rect::from_min_size(
                        egui::pos2(marker_x - 1.0, track.center().y - 9.0),
                        Vec2::new(block_width + 2.0, 18.0),
                    );
                    ui.painter().rect_filled(marker, 2.0, p.success);
                    style::glow::button_border(ui, &slider, 6., p.success);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(70., 22.), egui::Sense::hover());
                    ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).text(
                        r.right_center(), egui::Align2::RIGHT_CENTER, selected,
                        style::mono(10.), p.text_primary,
                    );
                    resp.on_hover_text(selected);
                } else {
                    let prev = (0..index).rev().find(|&i| options[i].enabled);
                    let next = (index + 1..options.len()).find(|&i| options[i].enabled);
                    if ui
                        .add_enabled_ui(prev.is_some(), |ui| button(ui, p, "‹", false, 26., false))
                        .inner
                        .clicked()
                    {
                        index = prev.unwrap_or(index);
                    }
                    let (r, _) = style::select_menu(
                        ui,
                        p,
                        ("inspector", key),
                        value,
                        selected,
                        options,
                        available - 58.,
                    );
                    style::glow::button_border(ui, &r, 6., p.success);
                    if ui
                        .add_enabled_ui(next.is_some(), |ui| button(ui, p, "›", false, 26., false))
                        .inner
                        .clicked()
                    {
                        index = next.unwrap_or(index);
                    }
                    // Keep the full marker row below the select, including its focus halo.
                    let n = options.len().min(16).min(((r.rect.width()+4.)/12.).floor().max(1.) as usize);
                    let marker_y = r.rect.bottom()+14.;
                    ui.expand_to_include_rect(egui::Rect::from_center_size(
                        egui::pos2(r.rect.center().x,marker_y),Vec2::new(r.rect.width(),12.)));
                    for i in 0..n {
                        let x = r.rect.center().x + (i as f32 - (n as f32 - 1.) / 2.) * 12.;
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(
                                egui::pos2(x, marker_y),
                                Vec2::new(8., 8.),
                            ),
                            2.,
                            if i == index * n / options.len().max(1) {
                                p.success
                            } else {
                                p.border_visible
                            },
                        );
                    }
                }
            },
        )
        .response;
    if index != before {
        *value = options[index].value.clone();
    }
    response
}

#[derive(Clone, Debug)]
pub(super) struct ChangeItem {
    pub label: String,
    pub key: String,
    pub from: String,
    pub to: String,
}

#[derive(Default, Clone, Copy)]
pub(super) struct Actions {
    pub reset: bool,
    pub reset_all: bool,
}

impl RunnerAutoApp {
    pub(super) fn inspector_side(
        &mut self,
        ui: &mut Ui,
        target: &performance_profiles::Target,
        version: &str,
        count: usize,
        tab: usize,
        enabled: bool,
        changes: &[ChangeItem],
    ) -> Actions {
        let p = self.pal;
        let project = target.project;
        let key = ui.make_persistent_id(("overrides", project, version));
        let mut actions = Actions::default();
        let width = ui.available_width();
        let wide = width >= 940.;
        let size = if wide { 256. } else { width.min(460.) };
        let origin = ui.cursor().min + egui::vec2(if wide { width - size } else { 0. }, 0.);
        let mut side = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("inspector", project))
                .max_rect(egui::Rect::from_min_size(origin, Vec2::new(size, 390.)))
                .layout(Layout::top_down(Align::LEFT)),
        );
        side.set_width(size);
        let peak = self.fps.inspector_peak(project, version);
        let value = peak.map(|(used, _)| format!("{:.1}", used / 1024.));
        let title = self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima");
        metric_tile(
            &mut side, &p, Vec2::new(size, 72.), Glyph::Bars, title,
            value.as_deref(), "GiB", p.success,
            self.tr("Última sessão medida desta versão", "Last measured session for this release", "Última sesión medida de esta versión"),
        );
        if let Some((used, Some(total))) = peak.filter(|v| v.1.is_some_and(|t| t > 0.)) {
            side.add(egui::ProgressBar::new((used / total).clamp(0., 1.) as f32).fill(p.success).desired_height(5.));
        }
        side.add_space(8.);
        card(&p, false).show(&mut side, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(self.tr_source("Console profile")).font(style::sans_medium(14.)).color(p.success));
            ui.add_space(8.);
            let native = project_registry::get(project).is_none();
            let current = if native {
                if self.config.launcher_mode == XboxMode::SeriesS { EngineConsoleMode::SeriesS } else { EngineConsoleMode::SeriesX }
            } else { self.config.engine_console(project) };
            let mut next = current;
            ui.add_enabled_ui(enabled, |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 8.) / 2.;
                    for (mode, name) in [(EngineConsoleMode::SeriesS, "Series S"), (EngineConsoleMode::SeriesX, "Series X")] {
                        if button(ui, &p, name, current == mode, w, false).clicked() { next = mode; }
                    }
                });
                if button(ui, &p, self.tr("Restaurar Series S", "Restore Series S", "Restaurar Series S"), false, ui.available_width(), false).clicked() {
                    next = EngineConsoleMode::SeriesS;
                }
            });
            if current != next {
                let mut config = self.config.clone();
                if native {
                    config.launcher_mode = if next == EngineConsoleMode::SeriesS { XboxMode::SeriesS } else { XboxMode::SeriesX };
                } else { config.set_engine_console(project, next); }
                match target.save_console(&self.config, &config, self.locale) {
                    Ok(()) => { self.config = config; self.manual_saved(ui.ctx()); }
                    Err(e) => self.error_dialog = Some(format!("{e:#}")),
                }
            }
        });
        side.add_space(8.);
        metric_tile(
            &mut side, &p, Vec2::new(size, 70.), Glyph::Diamond,
            self.tr("Opções alteradas", "Overridden options", "Opciones modificadas"),
            Some(&count.to_string()), "", p.success, "",
        );
        side.add_space(3.);
        let view = side.add_enabled_ui(!changes.is_empty(), |ui| {
            button(ui, &p, self.tr("Ver alterações", "View changes", "Ver cambios"), false, size, false)
        }).inner;
        if view.clicked() {
            ui.data_mut(|d| d.insert_temp(key.with("show_changes"), true));
        }

        let reset_id = key.with(("reset", tab));
        let pending = ui.data(|d| d.get_temp::<bool>(reset_id)).unwrap_or(false);
        side.horizontal(|ui| {
            let pressed = ui.add_enabled_ui(enabled, |ui| button(
                ui, &p,
                if pending { self.tr("Confirmar redefinição", "Confirm reset", "Confirmar restablecimiento") }
                else { self.tr("Redefinir seção", "Reset section", "Restablecer sección") },
                pending, size - if pending { 72. } else { 0. }, false,
            )).inner.clicked();
            if pressed {
                if pending {
                    actions.reset = true;
                    ui.data_mut(|d| d.insert_temp(reset_id, false));
                } else {
                    ui.data_mut(|d| d.insert_temp(reset_id, true));
                }
            }
            if pending && button(ui, &p, self.tr("Cancelar", "Cancel", "Cancelar"), false, 66., false).clicked() {
                ui.data_mut(|d| d.insert_temp(reset_id, false));
            }
        });
        if wide {
            ui.set_width(width - size - 22.);
            ui.set_min_height(side.min_rect().height() + 4.);
        } else { ui.advance_cursor_after_rect(side.min_rect()); }

        let modal_id = format!("inspector_changes_{:?}_{}", project, version.replace(' ', "_"));
        let show_changes = ui.data(|d| d.get_temp::<bool>(key.with("show_changes"))).unwrap_or(false);
        if show_changes {
            let modal_title = self.tr(
                "ALTERAÇÕES VS. PADRÃO", "CHANGES VS. DEFAULT", "CAMBIOS VS. PREDETERMINADO",
            );
            let title = format!("{modal_title}  {:02}", changes.len());
            let closed = style::modal(ui.ctx(), &p, &modal_id, &title, 520., |modal_ui| {
                egui::ScrollArea::vertical().max_height(330.).auto_shrink([false, false]).show(modal_ui, |list| {
                    if changes.is_empty() {
                        list.label(RichText::new(self.tr("Nenhuma opção foi alterada.", "No options have been changed.", "No se han cambiado opciones.")).color(p.text_secondary));
                    }
                    for change in changes {
                        egui::Frame::none().fill(p.surface).stroke(Stroke::new(1_f32, p.border)).rounding(9.).inner_margin(egui::Margin::symmetric(12., 9.)).show(list, |row| {
                            row.horizontal(|row| {
                                row.vertical(|column| {
                                    column.label(RichText::new(&change.label).font(style::sans_medium(12.)).color(p.text_display));
                                    column.label(RichText::new(&change.key).font(style::mono(9.)).color(p.text_disabled));
                                });
                                row.with_layout(Layout::right_to_left(Align::Center), |values| {
                                    values.label(RichText::new(&change.to).font(style::mono(10.)).color(p.success));
                                    values.label(RichText::new("→").color(p.text_disabled));
                                    values.label(RichText::new(&change.from).font(style::mono(10.)).strikethrough().color(p.text_disabled));
                                });
                            });
                        });
                        list.add_space(5.);
                    }
                });
                modal_ui.separator();
                modal_ui.horizontal(|footer| {
                    let restore_all = footer.add_enabled_ui(enabled, |footer| button(footer, &p, self.tr("Restaurar tudo ao padrão", "Restore all defaults", "Restaurar todo a los valores predeterminados"), false, 210., false)).inner;
                    if restore_all.clicked() {
                        actions.reset_all = true;
                        footer.data_mut(|d| d.insert_temp(key.with("show_changes"), false));
                    }
                    footer.with_layout(Layout::right_to_left(Align::Center), |footer| {
                        if button(footer, &p, self.tr("Fechar", "Close", "Cerrar"), true, 76., false).clicked() {
                            footer.data_mut(|d| d.insert_temp(key.with("show_changes"), false));
                        }
                    });
                });
            });
            if closed { ui.data_mut(|d| d.insert_temp(key.with("show_changes"), false)); }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slider_and_search() {
        assert_eq!(page(1400., 11, 0), (0, 6));
        assert_eq!(page(1400., 11, 8), (5, 6));
        assert_eq!(page(1000., 4, 2), (0, 4));
        assert!(matches("FRAME gen", &["frame_generation"]));
        assert!(matches("modo", &["Modo de tela"]));
        assert!(!matches("texture", &["upscaler"]));
    }

    #[test]
    fn navigate_and_filter() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        style::install_fonts(&ctx);
        let p = Palette::for_mode(UserConfig::default().theme);
        let items: Vec<_> = (0..8)
            .map(|i| (i.to_string(), String::new(), true))
            .collect();
        let mut filter = String::new();
        let mut time = 0.;
        let mut frame = |events| {
            let mut picked = None;
            time += 0.3;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1000., 600.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        picked = strip(ui, &p, "test", &items, None);
                        tabs(
                            ui,
                            &p,
                            "test",
                            &[],
                            &[],
                            &mut 0,
                            &mut filter,
                            UiLocale::PtBr,
                        );
                    });
                },
            );
            picked
        };
        frame(vec![]);
        {
            let mut click = |x| {
                let pos = egui::pos2(x, 23.);
                let event = |pressed| {
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ]
                };
                frame(vec![]);
                frame(vec![]);
                frame(event(true));
                frame(event(false))
            };
            assert_eq!(click(970.), None);
            assert_eq!(click(90.), Some(1));
            assert_eq!(click(20.), None);
            assert_eq!(click(90.), Some(0));
        }
        frame(vec![Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        frame(vec![Event::Text("frame".into())]);
        assert_eq!(filter, "frame");
    }
}

#[test]
fn preset_end_caps_and_select_markers_have_clearance() {
    for width in [960., 1242., 1920.] {
        for active in [0,11] {
            let ctx=egui::Context::default();
            style::install_fonts(&ctx);
            let p=Palette::for_mode(ThemeMode::Light);
            let items:Vec<_>=(0..12).map(|i|(format!("Preset {i}"),String::new(),true)).collect();
            let out=ctx.run(egui::RawInput{
                screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,Vec2::new(width,500.))),
                ..Default::default()
            },|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    ui.add_space(15.);
                    strip(ui,&p,"edge",&items,Some(active));
                    let options:Vec<_>=(0..12).map(|i|style::SelectOption::new(format!("x{i}"),format!("Item {i}"))).collect();
                    control(ui,&p,"test",&mut "x0".to_string(),"Item 0",&options);
                });
            });
            let mut markers=0;
            let mut end=false;
            let mut bottom=None;
            for s in &out.shapes {
                if let egui::Shape::Rect(r)=&s.shape {
                    if r.fill==p.success && r.rect.width()>80. {
                        assert!(s.clip_rect.contains_rect(r.rect));
                        end=true;
                    }
                    if r.rect.width()>100. && r.rect.height()<=30. {bottom=Some(r.rect.bottom());}
                    if r.rect.size()==Vec2::splat(8.) {
                        assert!(r.rect.top()-bottom.unwrap()>=9.);
                        assert!(s.clip_rect.contains_rect(r.rect));
                        markers+=1;
                    }
                }
            }
            assert!(end);
            assert_eq!(markers,12);
        }
    }
}
