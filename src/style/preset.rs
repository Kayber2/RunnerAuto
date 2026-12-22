//! Header only. The backing adapters own IDs, availability and persistence.
use super::{icons::paint_icon, mix, mono, sans, sans_medium, Icon, Palette, SelectOption};
use crate::{i18n::tr, UiLocale};
use egui::*;

fn glyph(p: &Painter, c: Pos2, k: usize, ink: Color32) {
    let stroke = Stroke::new(1.5_f32, ink);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            stroke,
        ));
    };
    match k {
        0 => paint_icon(
            p,
            Icon::Sliders,
            Rect::from_center_size(c, Vec2::splat(18.)),
            ink,
        ),
        1 => {
            line(&[
                (-7., 4.),
                (-6., 0.),
                (-3., -3.),
                (0., -4.),
                (3., -3.),
                (6., 0.),
                (7., 4.),
            ]);
            line(&[(0., 4.), (4., -2.)]);
        }
        2 => line(&[
            (1., -7.),
            (-5., 1.),
            (0., 1.),
            (-1., 7.),
            (6., -2.),
            (1., -2.),
            (1., -7.),
        ]),
        3 => {
            p.circle_stroke(c, 6., stroke);
            line(&[(0., -6.), (0., 6.)]);
        }
        4 => line(&[
            (0., -7.),
            (2., -2.),
            (7., 0.),
            (2., 2.),
            (0., 7.),
            (-2., 2.),
            (-7., 0.),
            (-2., -2.),
            (0., -7.),
        ]),
        5 => line(&[(0., -7.), (6., -2.), (0., 7.), (-6., -2.), (0., -7.)]),
        6 => paint_icon(
            p,
            Icon::Pc,
            Rect::from_center_size(c, Vec2::splat(19.)),
            ink,
        ),
        11 => line(&[
            (-6., 6.),
            (-5., 2.),
            (4., -7.),
            (7., -4.),
            (-2., 5.),
            (-6., 6.),
        ]),
        _ => paint_icon(
            p,
            Icon::Gamepad,
            Rect::from_center_size(c, Vec2::splat(19.)),
            ink,
        ),
    }
}

fn fit(p: &Painter, x: f32, y: f32, w: f32, s: &str, mut font: FontId, color: Color32) -> f32 {
    let width = p
        .layout_no_wrap(s.into(), font.clone(), color)
        .size()
        .x
        .max(1.);
    font.size = (font.size * (w / width).min(1.)).max(9.);
    p.with_clip_rect(Rect::from_min_size(pos2(x, y - 10.), vec2(w.max(0.), 20.)))
        .text(pos2(x, y), Align2::LEFT_CENTER, s, font, color)
        .right()
}

fn bounds(screen: Rect, anchor: Rect) -> Rect {
    let safe = screen.shrink(6.);
    let w = safe.width().min(392.);
    let top = (anchor.bottom() + 10.).min(safe.bottom() - safe.height().min(118.));
    Rect::from_min_size(
        pos2(
            (anchor.right() - w).clamp(safe.left(), (safe.right() - w).max(safe.left())),
            top,
        ),
        vec2(w, (safe.bottom() - top).min(512.)),
    )
}

pub(crate) fn menu<T: Clone + PartialEq>(
    ui: &mut Ui,
    pal: &Palette,
    salt: impl std::hash::Hash,
    l: UiLocale,
    project: &str,
    value: &mut T,
    opts: &[SelectOption<T>],
    width: f32,
) -> (Response, bool, bool) {
    let ctx = ui.ctx().clone();
    let id = Id::new(("header-preset", salt, project));
    let owner = Id::new("runnerauto-preset-owner");
    if let Some(old) = ctx.data(|d| d.get_temp::<Id>(owner)) {
        if old != id {
            ctx.memory_mut(|m| {
                if m.is_popup_open(old) {
                    m.close_popup()
                }
            });
        }
    }
    let current = opts.iter().position(|o| o.value == *value).unwrap_or(0);
    let mut cursor = ctx
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(current)
        .min(opts.len() - 1);
    let mut open = ctx.memory(|m| m.is_popup_open(id));
    let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    let mut pick = None;
    let mut follow =
        open && ctx.data(|d| d.get_temp::<Rect>(id.with("viewport"))) != Some(ctx.screen_rect());
    if open && ui.is_enabled() {
        let down = key(Key::ArrowDown);
        if down || key(Key::ArrowUp) {
            for _ in opts {
                cursor = (cursor + if down { 1 } else { opts.len() - 1 }) % opts.len();
                if opts[cursor].enabled {
                    break;
                }
            }
            follow = true;
        }
        if key(Key::Escape) {
            open = false;
        } else if key(Key::Enter) && opts[cursor].enabled {
            pick = Some(cursor);
            open = false;
        }
    }
    let (rect, r) = ui.allocate_exact_size(
        vec2(width.min(ui.available_width()).max(1.), 44.),
        Sense::click(),
    );
    if r.clicked() && pick.is_none() {
        open = !open;
        cursor = current;
        follow = open;
    }
    if !ui.is_enabled() {
        open = false;
    }
    r.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::ComboBox,
            ui.is_enabled(),
            format!("{project} · {}", opts[current].title),
        )
    });
    let p = ui.painter();
    let a = pal.success;
    let muted = pal.text_secondary;
    let fg = pal.text_primary;
    if open || r.has_focus() {
        p.rect_filled(rect.expand(4.), 26., a.gamma_multiply(0.09));
    }
    p.rect(
        rect,
        22.,
        pal.surface,
        Stroke::new(
            1.0_f32,
            if open || r.hovered() {
                mix(pal.surface, a, 0.5)
            } else {
                pal.border_visible
            },
        ),
    );
    let c = pos2(rect.left() + 22., rect.center().y);
    p.circle_filled(c, 16., a);
    glyph(p, c, current, pal.on_success());
    let x = c.x + 24.;
    let w = rect.right() - x - 24.;
    fit(
        p,
        x,
        c.y - 10.,
        w,
        &project.to_uppercase(),
        mono(9.5),
        muted,
    );
    fit(
        p,
        x,
        c.y + 7.,
        w,
        opts[current]
            .title
            .strip_prefix("PengVIn · ")
            .unwrap_or(&opts[current].title),
        sans_medium(14.),
        fg,
    );
    paint_icon(
        p,
        if open {
            Icon::ScrollUp
        } else {
            Icon::ScrollDown
        },
        Rect::from_center_size(pos2(rect.right() - 14., c.y), Vec2::splat(14.)),
        a,
    );
    if open {
        ctx.memory_mut(|m| m.open_popup(id));
        ctx.data_mut(|d| {
            d.insert_temp(owner, id);
            d.insert_temp(Id::new("runnerauto_edge_select_open"), true);
        });
        let viewport = ctx.screen_rect();
        ctx.data_mut(|d| d.insert_temp(id.with("viewport"), viewport));
        let b = bounds(viewport, rect);
        let area = Area::new(id.with("area"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(b.min)
            .default_size(b.size())
            .constrain(false)
            .show(&ctx, |ui| {
                ui.set_min_size(b.size());
                ui.set_max_size(b.size());
                let panel = Rect::from_min_size(ui.min_rect().min, b.size());
                let p = ui.painter().clone();
                p.rect(
                    panel,
                    22.,
                    pal.surface,
                    Stroke::new(1.0_f32, pal.border_visible),
                );
                let inner = panel.shrink(8.);
                let left = inner.left() + 10.;
                let right = inner.right() - 10.;
                let t = |pt, en, es| tr(l, pt, en, es);
                p.text(
                    pos2(left, inner.top() + 15.),
                    Align2::LEFT_CENTER,
                    t("PRESET GRÁFICO", "GRAPHICS PRESET", "PREAJUSTE GRÁFICO"),
                    mono(10.),
                    muted,
                );
                if b.width() > 335. {
                    p.text(
                        pos2(right, inner.top() + 15.),
                        Align2::RIGHT_CENTER,
                        t("QUALIDADE", "QUALITY", "CALIDAD"),
                        mono(10.),
                        muted,
                    );
                }
                let footer = b.height() >= 172.;
                if footer {
                    let y = inner.bottom() - 12.;
                    let gap = if b.width() < 350. { 8. } else { 18. };
                    let mut at = left;
                    for (key, label) in [
                        ("↑↓", t("navegar", "navigate", "navegar")),
                        ("↵", t("selecionar", "select", "elegir")),
                        ("Esc", t("fechar", "close", "cerrar")),
                    ] {
                        let size = if key == "Esc" { 29. } else { 22. };
                        let cap = Rect::from_min_size(pos2(at, y - 9.), vec2(size, 18.));
                        p.rect_stroke(cap, 4., Stroke::new(1.0_f32, pal.border_visible));
                        p.text(cap.center(), Align2::CENTER_CENTER, key, mono(10.), fg);
                        at = p
                            .text(
                                pos2(cap.right() + 5., y),
                                Align2::LEFT_CENTER,
                                label,
                                mono(10.),
                                muted,
                            )
                            .right()
                            + gap;
                    }
                }
                let list = Rect::from_min_max(
                    inner.min + vec2(0., 32.),
                    inner.max - vec2(0., if footer { 28. } else { 0. }),
                );
                ui.allocate_new_ui(
                    UiBuilder::new()
                        .max_rect(list)
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        ScrollArea::vertical()
                            .id_salt(id)
                            .auto_shrink([false, false])
                            .min_scrolled_height(1.)
                            .max_height(list.height())
                            .show(ui, |ui| {
                                let count = (list.height() / 59.).floor().max(1.);
                                let height = ((list.height() + 2.) / count - 2.).min(88.);
                                let mut clip = ui.clip_rect();
                                clip.min.y = clip.min.y.max(list.top());
                                clip.max.y = clip.max.y.min(list.bottom());
                                ui.set_clip_rect(clip);
                                for (i, opt) in opts.iter().enumerate() {
                                    let selected = i == current;
                                    let wide = ui.available_width() > 325.;
                                    let bars = wide && (1..=5).contains(&i);
                                    let tw = ui.available_width() - if bars { 148. } else { 96. };
                                    let desc = opt.description.as_deref().unwrap_or("");
                                    let brief = if !opt.enabled {
                                        desc
                                    } else {
                                        match i {
                                            0 => t(
                                                "Configuração base do projeto",
                                                "Base project settings",
                                                "Configuración base del proyecto",
                                            ),
                                            1 => t(
                                                "Series S · foco em desempenho",
                                                "Series S · performance first",
                                                "Series S · prioriza el rendimiento",
                                            ),
                                            2 => t(
                                                "Prioriza a fluidez",
                                                "Prioritizes frame rate",
                                                "Prioriza la fluidez",
                                            ),
                                            3 => t(
                                                "Equilibra fluidez e imagem",
                                                "Balances speed and detail",
                                                "Equilibra fluidez e imagen",
                                            ),
                                            4 => t(
                                                "Imagem em primeiro lugar",
                                                "Image quality first",
                                                "Prioriza la imagen",
                                            ),
                                            5 => t(
                                                "Mais detalhes e texturas",
                                                "More detail and textures",
                                                "Más detalles y texturas",
                                            ),
                                            6 => t(
                                                "Escala de renderização de 100%",
                                                "100% render scale",
                                                "Escala de renderizado del 100%",
                                            ),
                                            11 => t(
                                                "Seus ajustes salvos",
                                                "Your saved settings",
                                                "Tus ajustes guardados",
                                            ),
                                            _ => desc.lines().next().unwrap_or(desc),
                                        }
                                    };
                                    let sub = ui.painter().layout(
                                        brief.into(),
                                        sans(12.),
                                        muted,
                                        tw.max(50.),
                                    );
                                    let (row, resp) = ui.allocate_exact_size(
                                        vec2(
                                            ui.available_width(),
                                            (38. + sub.size().y).max(height),
                                        ),
                                        if opt.enabled {
                                            Sense::click()
                                        } else {
                                            Sense::hover()
                                        },
                                    );
                                    if follow && cursor == i {
                                        resp.scroll_to_me_animation(
                                            Some(Align::Center),
                                            egui::style::ScrollAnimation::none(),
                                        );
                                    }
                                    if resp.clicked() && opt.enabled {
                                        pick = Some(i);
                                    }
                                    let focus = opt.enabled
                                        && (resp.hovered() || cursor == i || resp.has_focus());
                                    let p = ui.painter();
                                    if matches!(i, 6 | 11) {
                                        p.hline(
                                            row.shrink(8.).x_range(),
                                            row.top() - 1.,
                                            Stroke::new(1.0_f32, pal.border),
                                        );
                                    }
                                    if selected || focus {
                                        p.rect(
                                            row,
                                            13.,
                                            if selected {
                                                mix(pal.surface, a, 0.08)
                                            } else {
                                                pal.surface_raised
                                            },
                                            Stroke::new(
                                                1.0_f32,
                                                if selected {
                                                    mix(pal.surface, a, 0.4)
                                                } else {
                                                    pal.border_visible
                                                },
                                            ),
                                        );
                                    }
                                    let c = pos2(row.left() + 27., row.center().y);
                                    p.rect_filled(
                                        Rect::from_center_size(c, Vec2::splat(34.)),
                                        11.,
                                        if selected { a } else { pal.surface_raised },
                                    );
                                    glyph(p, c, i, if selected { pal.on_success() } else { muted });
                                    let x = row.left() + 56.;
                                    let y = row.center().y - (sub.size().y + 5.) * 0.5;
                                    let end = fit(
                                        p,
                                        x,
                                        y,
                                        tw,
                                        &opt.title,
                                        sans_medium(14.),
                                        if opt.enabled { fg } else { pal.text_disabled },
                                    );
                                    if opt.enabled && matches!(i, 2 | 4) {
                                        let badge = t("RECOMENDADO", "RECOMMENDED", "RECOMENDADO");
                                        if end + 86. < x + tw {
                                            p.rect_filled(
                                                Rect::from_min_size(
                                                    pos2(end + 6., y - 9.),
                                                    vec2(78., 18.),
                                                ),
                                                9.,
                                                mix(pal.surface, a, 0.14),
                                            );
                                            p.text(
                                                pos2(end + 45., y),
                                                Align2::CENTER_CENTER,
                                                badge,
                                                mono(9.),
                                                a,
                                            );
                                        }
                                    }
                                    p.galley(pos2(x, y + 11.), sub, muted);
                                    if bars {
                                        for j in 0..5 {
                                            p.rect_filled(
                                                Rect::from_min_size(
                                                    pos2(
                                                        row.right() - 87. + j as f32 * 8.,
                                                        c.y - 4.,
                                                    ),
                                                    vec2(6., 8.),
                                                ),
                                                0.,
                                                if j < i && opt.enabled {
                                                    a
                                                } else {
                                                    pal.border_visible
                                                },
                                            );
                                        }
                                    }
                                    if selected {
                                        let dot = pos2(row.right() - 21., c.y);
                                        p.circle_filled(dot, 11., a);
                                        paint_icon(
                                            p,
                                            Icon::Check,
                                            Rect::from_center_size(dot, Vec2::splat(14.)),
                                            pal.on_success(),
                                        );
                                    }
                                    if !desc.is_empty() && brief != desc {
                                        resp.on_hover_text(desc);
                                    }
                                }
                            });
                    },
                );
            });
        if area.response.clicked_elsewhere() && !r.clicked() {
            open = false;
        }
        ctx.data_mut(|d| d.insert_temp(id, cursor));
    }
    if !open || pick.is_some() {
        ctx.data_mut(|d| d.remove::<Rect>(id.with("viewport")));
        ctx.memory_mut(|m| {
            if m.is_popup_open(id) {
                m.close_popup()
            }
        });
    }
    let changed = pick.is_some_and(|i| opts[i].value != *value);
    if let Some(i) = pick {
        *value = opts[i].value.clone();
        ctx.request_repaint();
    }
    (r, changed, pick.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responsive_popup_bounds() {
        for w in [320., 360., 480., 720., 1320., 1920.] {
            for h in [300., 360., 500., 640., 1080.] {
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                for x in [0., w / 2., w - 204.] {
                    for y in [12., 60., 108.] {
                        let anchor = Rect::from_min_size(pos2(x, y), vec2(204., 44.));
                        let b = bounds(screen, anchor);
                        assert!(
                            screen.contains_rect(b)
                                && b.height() >= 118.
                                && b.top() >= anchor.bottom() + 8.
                                && b.width() <= 392.
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn responsive_menu_input() {
        let ctx = Context::default();
        super::super::install_fonts(&ctx);
        let pal = Palette::for_mode(super::super::ThemeMode::Dark);
        let opts: Vec<_> = (0..12)
            .map(|i| {
                let opt = SelectOption::new(i, format!("Preset {i}"));
                if i == 1 {
                    opt.unavailable("locked")
                } else {
                    opt
                }
            })
            .collect();
        let mut value = 0;
        let mut frame = |events: Vec<Event>, w: f32| {
            let mut click = false;
            let input = RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 300.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    click = menu(
                        ui,
                        &pal,
                        "test",
                        UiLocale::PtBr,
                        "PengVIn",
                        &mut value,
                        &opts,
                        204.,
                    )
                    .2;
                });
            });
            (value, click, ctx.memory(|m| m.any_popup_open()))
        };
        let pointer = |pressed| {
            vec![
                Event::PointerMoved(pos2(50., 22.)),
                Event::PointerButton {
                    pos: pos2(50., 22.),
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        let key = |key| {
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]
        };
        frame(vec![], 1320.);
        frame(pointer(true), 1320.);
        assert_eq!(frame(pointer(false), 1320.), (0, false, true));
        frame(vec![], 320.);
        assert_eq!(frame(key(Key::ArrowDown), 320.), (0, false, true));
        assert_eq!(frame(key(Key::Enter), 320.), (2, true, false));
        frame(pointer(true), 320.);
        assert_eq!(frame(pointer(false), 320.), (2, false, true));
        frame(key(Key::ArrowUp), 320.);
        assert_eq!(frame(key(Key::Escape), 320.), (2, false, false));
        frame(pointer(true), 320.);
        frame(pointer(false), 320.);
        frame(key(Key::ArrowUp), 320.);
        frame(vec![], 320.);
        frame(vec![], 320.);
        let pos = pos2(70., 125.);
        let tap = |pressed| {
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
        frame(tap(true), 320.);
        assert_eq!(frame(tap(false), 320.), (0, true, false));
    }
}
