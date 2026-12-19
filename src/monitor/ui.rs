use super::*;
use crate::home_panels::Glyph;
use eframe::egui::{Align2, Rect, Vec2};

// The EMPTY state uses a static scrim; no pulse/repaint timer is needed.
const SHOW_EMPTY_SCRIM: bool = true;
#[cfg(windows)]
fn capture_source_label() -> &'static str {
    windows::CAPTURE_SOURCE
}

#[cfg(not(windows))]
fn capture_source_label() -> &'static str {
    "PresentMon / ETW"
}


fn monitor_colors() -> (Color32, Color32, Color32, Color32, Color32, Color32) {
    (
        Color32::from_rgb(47, 227, 181),
        Color32::from_rgb(159, 140, 255),
        Color32::from_rgb(95, 176, 255),
        Color32::from_rgb(140, 143, 147),
        Color32::from_rgb(165, 168, 172),
        Color32::from_rgb(74, 77, 81),
    )
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

const CARD_RADIUS: f32 = 12.0;
const CARD_BORDER: f32 = 0.5;

fn draw_dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    if !painter.clip_rect().intersects(rect) { return; }
    let inset = CARD_BORDER * 0.5;
    let rect = rect.shrink(inset);
    let r = (CARD_RADIUS - inset).min(rect.width() * 0.5).min(rect.height() * 0.5);
    if r <= 0.0 { return; }
    // One closed path, with an integer number of dash periods across the seam.
    let mut points = Vec::with_capacity(37);
    for (x, y, quarter) in [
        (rect.right() - r, rect.top() + r, -1.0),
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.left() + r, rect.bottom() - r, 1.0),
        (rect.left() + r, rect.top() + r, 2.0),
    ] {
        for step in 0..=8 {
            let a = (quarter + step as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            points.push(Pos2::new(x + r * a.cos(), y + r * a.sin()));
        }
    }
    points.push(points[0]);
    let length: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
    if length < 1.0 { return; }
    let pitch = length / (length / 8.0).round().max(1.0);
    painter.extend(egui::Shape::dashed_line(&points, Stroke::new(CARD_BORDER, color),
        pitch * 0.625, pitch * 0.375));
}

fn paint_monitor_glyph(painter: &egui::Painter, glyph: Glyph, area: Rect, color: Color32) {
    let center = area.center();
    let radius = area.width().min(area.height()) * 0.5;
    let stroke = Stroke::new(1.4_f32, color);
    match glyph {
        Glyph::Bars => {
            for (offset, height) in [(-0.58, 0.55), (0.0, 0.9), (0.58, 0.7)] {
                let bar = Rect::from_min_max(
                    Pos2::new(center.x + (offset - 0.17) * radius, center.y + (0.8 - height * 2.0) * radius),
                    Pos2::new(center.x + (offset + 0.17) * radius, center.y + 0.8 * radius),
                );
                painter.rect_filled(bar, Rounding::same(1.0), color);
            }
        }
        Glyph::Bolt => {
            let points = vec![
                Pos2::new(center.x + radius * 0.22, center.y - radius),
                Pos2::new(center.x - radius * 0.48, center.y + radius * 0.08),
                Pos2::new(center.x - radius * 0.02, center.y + radius * 0.08),
                Pos2::new(center.x - radius * 0.22, center.y + radius),
                Pos2::new(center.x + radius * 0.52, center.y - radius * 0.22),
                Pos2::new(center.x + radius * 0.05, center.y - radius * 0.22),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Glyph::Monitor => {
            let screen = Rect::from_center_size(
                center - Vec2::new(0.0, radius * 0.12),
                Vec2::new(radius * 1.85, radius * 1.28),
            );
            painter.rect_stroke(screen, Rounding::same(1.5), stroke);
            painter.line_segment(
                [Pos2::new(center.x, screen.bottom()), Pos2::new(center.x, screen.bottom() + radius * 0.42)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(center.x - radius * 0.48, screen.bottom() + radius * 0.42), Pos2::new(center.x + radius * 0.48, screen.bottom() + radius * 0.42)],
                stroke,
            );
        }
        Glyph::Diamond => {
            let points = vec![
                Pos2::new(center.x, center.y - radius * 0.9),
                Pos2::new(center.x + radius * 0.86, center.y - radius * 0.12),
                Pos2::new(center.x, center.y + radius * 0.9),
                Pos2::new(center.x - radius * 0.86, center.y - radius * 0.12),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
            painter.line_segment(
                [Pos2::new(center.x - radius * 0.86, center.y - radius * 0.12), Pos2::new(center.x + radius * 0.86, center.y - radius * 0.12)],
                stroke,
            );
        }
        Glyph::Chip => {
            let body = Rect::from_center_size(center, Vec2::splat(radius * 1.18));
            painter.rect_stroke(body, Rounding::same(2.0), stroke);
            painter.rect_stroke(Rect::from_center_size(center, Vec2::splat(radius * 0.48)), Rounding::ZERO, stroke);
            for offset in [-0.36_f32, 0.36] {
                painter.line_segment([Pos2::new(center.x + offset * radius, body.top()), Pos2::new(center.x + offset * radius, body.top() - radius * 0.34)], stroke);
                painter.line_segment([Pos2::new(center.x + offset * radius, body.bottom()), Pos2::new(center.x + offset * radius, body.bottom() + radius * 0.34)], stroke);
                painter.line_segment([Pos2::new(body.left(), center.y + offset * radius), Pos2::new(body.left() - radius * 0.34, center.y + offset * radius)], stroke);
                painter.line_segment([Pos2::new(body.right(), center.y + offset * radius), Pos2::new(body.right() + radius * 0.34, center.y + offset * radius)], stroke);
            }
        }
        Glyph::Cube => {
            let points: Vec<Pos2> = (0..6)
                .map(|index| {
                    let angle = (-90.0_f32 + 60.0 * index as f32).to_radians();
                    center + Vec2::new(angle.cos(), angle.sin()) * radius * 0.78
                })
                .collect();
            painter.add(egui::Shape::closed_line(points.clone(), stroke));
            for index in [1_usize, 3, 5] {
                painter.line_segment([center, points[index]], stroke);
            }
        }
        Glyph::Check => {
            painter.circle_stroke(center, radius * 0.7, stroke);
        }
    }
}

fn panel_rect(ui: &mut egui::Ui, height: f32, stroke: Color32, dashed: bool) -> (Rect, egui::Response) {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(CARD_RADIUS), Color32::from_rgb(20, 21, 22));
    if dashed {
        draw_dashed_rect(painter, rect, stroke);
    } else {
        painter.rect_stroke(rect.shrink(CARD_BORDER * 0.5), Rounding::same(CARD_RADIUS - CARD_BORDER * 0.5), Stroke::new(CARD_BORDER, stroke));
    }
    (rect, response)
}

#[allow(clippy::too_many_arguments)]
fn draw_metric_tile(
    ui: &mut egui::Ui,
    width: f32,
    glyph: Glyph,
    label: &str,
    value: &str,
    unit: &str,
    accent: Color32,
    ghost: bool,
    pulse: f32,
    memory: Option<(Option<f64>, Option<f64>)>,
    memory_caption: &str,
) {
    let height = 90.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    if !ui.is_rect_visible(rect) { return; }
    let clipped = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let painter = &clipped;
    let (_, _, _, muted, secondary, ghost_color) = monitor_colors();
    let border = if ghost {
        with_alpha(Color32::from_rgb(105, 109, 114), pulse * 0.65)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    };
    painter.rect_filled(rect, Rounding::same(CARD_RADIUS), Color32::from_rgb(20, 21, 22));
    if ghost {
        // Keep the skeleton surface flat and stable: #141516, without a pulsing veil.
        draw_dashed_rect(painter, rect, border);
    } else {
        painter.rect_stroke(rect.shrink(CARD_BORDER * 0.5), Rounding::same(CARD_RADIUS - CARD_BORDER * 0.5), Stroke::new(CARD_BORDER, border));
    }
    let icon_color = if ghost { with_alpha(ghost_color, pulse) } else { accent };
    paint_monitor_glyph(
        painter,
        glyph,
        Rect::from_min_size(rect.min + Vec2::new(10.0, 9.0), Vec2::splat(14.0)),
        icon_color,
    );
    let label = truncate_for_width(ui, label, style::sans(11.5), (rect.width() - 35.0).max(1.0));
    let label_color = if ghost { with_alpha(muted, pulse) } else { secondary };
    painter.text(
        Pos2::new(rect.left() + 30.0, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        label,
        style::sans(11.5),
        label_color,
    );

    let value_color = if ghost { with_alpha(ghost_color, pulse) } else if value == "· · · ·" { muted } else { accent };
    let reserved = if ghost || unit.is_empty() { 0.0 } else { 26.0 };
    let value_galley = ui.fonts(|fonts| {
        let normal = fonts.layout_no_wrap(value.to_string(), style::mono(20.0), value_color);
        let space = (rect.width() - 18.0 - reserved).max(1.0);
        if normal.size().x > space {
            fonts.layout_no_wrap(value.to_string(), style::mono((20.0 * space / normal.size().x).max(10.0)), value_color)
        } else { normal }
    });
    let value_pos = Pos2::new(rect.left() + 10.0, rect.top() + 43.0 - value_galley.size().y * 0.5);
    painter.galley(value_pos, value_galley.clone(), value_color);
    if !unit.is_empty() && !ghost {
        painter.text(
            Pos2::new(value_pos.x + value_galley.size().x + 5.0, rect.top() + 45.0),
            Align2::LEFT_CENTER,
            unit,
            style::mono(10.5),
            secondary,
        );
    }

    if let Some((peak_mb, total_mb)) = memory {
        let bar_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 10.0, rect.bottom() - 21.0),
            Vec2::new((rect.width() - 20.0).max(1.0), 4.0),
        );
        painter.rect_filled(bar_rect, Rounding::same(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 16));
        let fraction = match (peak_mb, total_mb) {
            (Some(peak), Some(total)) if total > 0.0 => (peak / total).clamp(0.0, 1.0) as f32,
            _ => 0.0,
        };
        if fraction > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width() * fraction, bar_rect.height())),
                Rounding::same(2.0),
                if ghost { with_alpha(accent, pulse) } else { accent },
            );
        }
        if !ghost {
            let caption = total_mb
                .map(|total| memory_caption.replace("{total}", &format!("{:.1}", total / 1024.0)))
                .unwrap_or_else(|| memory_caption.replace("{total}", "—"));
            painter.text(
                Pos2::new(rect.left() + 10.0, rect.bottom() - 7.0),
                Align2::LEFT_CENTER,
                caption,
                style::sans(9.5),
                muted,
            );
        }
    }
}

fn draw_metric_grid(
    ui: &mut egui::Ui,
    session: &Session,
    live: bool,
    samples_ready: bool,
    ghost: bool,
    pulse: f32,
    labels: [&str; 6],
    memory_caption: &str,
) {
    let (green, purple, blue, _, _, _) = monitor_colors();
    let available = ui.available_width();
    let gap = 8.0;
    let width = ((available - gap) * 0.5).max(1.0);
    let metrics = &session.metrics;
    let one_percent = if live && !samples_ready {
        "· · · ·".to_string()
    } else {
        metrics.fps_1_percent_low.map(|value| format!("{value:.1}")).unwrap_or_else(|| "— —".into())
    };
    let value_or_ghost = |value: Option<f64>, decimals: usize| {
        if ghost {
            "— —".to_string()
        } else {
            value.map(|value| format!("{value:.decimals$}")).unwrap_or_else(|| "— —".into())
        }
    };
    let entries = [
        (Glyph::Bars, labels[0], value_or_ghost(metrics.fps_average, 1), "FPS", green, None),
        (Glyph::Bolt, labels[1], value_or_ghost(metrics.fps_max, 1), "FPS", green, None),
        (Glyph::Monitor, labels[2], if ghost { "— —".into() } else { one_percent }, "FPS", green, None),
        (Glyph::Diamond, labels[3], value_or_ghost(metrics.frametime_average_ms, 2), "ms", purple, None),
        (Glyph::Chip, labels[4], value_or_ghost(metrics.vram_peak_mb.map(|v| v / 1024.0), 1), "GiB", purple, Some((metrics.vram_peak_mb, metrics.vram_total_mb))),
        (Glyph::Cube, labels[5], value_or_ghost(metrics.ram_peak_mb.map(|v| v / 1024.0), 1), "GiB", blue, Some((metrics.ram_peak_mb, metrics.ram_total_mb))),
    ];
    for row in entries.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (glyph, label, value, unit, accent, memory) in row.iter() {
                draw_metric_tile(
                    ui,
                    width,
                    *glyph,
                    label,
                    value,
                    unit,
                    *accent,
                    ghost,
                    pulse,
                    *memory,
                    memory_caption,
                );
            }
        });
        ui.add_space(8.0);
    }
}

fn draw_ghost_rank(ui: &mut egui::Ui, pulse: f32, prompt: &str, caption: &str) {
    let (_, _, _, muted, secondary, ghost) = monitor_colors();
    let (rect, _) = panel_rect(ui, 112.0, with_alpha(ghost, pulse * 0.75), true);
    let painter = ui.painter();
    // panel_rect already paints the fixed #141516 skeleton background.
    if !ui.is_rect_visible(rect) { return; }
    let center = rect.min + Vec2::new(26.0, 29.0);
    let at = |x: f32, y: f32| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.4_f32, with_alpha(ghost, pulse));
    painter.add(egui::Shape::closed_line(vec![
        at(-8.0, -10.0), at(8.0, -10.0), at(7.0, -2.0),
        at(5.0, 2.0), at(2.0, 4.0), at(-2.0, 4.0), at(-5.0, 2.0), at(-7.0, -2.0)
    ], stroke));
    for side in [-1.0, 1.0] {
        painter.add(egui::Shape::line(vec![
            at(side * 8.0, -8.0), at(side * 12.0, -8.0),
            at(side * 11.0, -3.0), at(side * 9.0, -1.0), at(side * 6.5, -1.0)
        ], stroke));
    }
    painter.line_segment([at(0.0, 4.0), at(0.0, 10.0)], stroke);
    painter.line_segment([at(-6.0, 10.0), at(6.0, 10.0)], stroke);
    let prompt = truncate_for_width(ui, prompt, style::sans(13.0), rect.width() - 56.0);
    let caption = truncate_for_width(ui, caption, style::sans(10.5), rect.width() - 24.0);
    painter.text(Pos2::new(rect.left() + 48.0, rect.top() + 29.0), Align2::LEFT_CENTER, prompt, style::sans(13.0), with_alpha(secondary, pulse));
    let bar = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 59.0), Vec2::new(rect.width() - 28.0, 6.0));
    painter.rect_filled(bar, Rounding::same(3.0), Color32::from_rgba_unmultiplied(255, 255, 255, 16));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 86.0), Align2::LEFT_CENTER, caption, style::sans(10.5), with_alpha(muted, pulse));
}

fn draw_empty_scrim(ui: &egui::Ui, rect: Rect, title: &str, description: &str) {
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let green = monitor_colors().0;

    // Flat translucent overlay in #191A1C at approximately 74% opacity.
    painter.rect_filled(
        rect,
        Rounding::same(CARD_RADIUS),
        Color32::from_rgba_unmultiplied(25, 26, 28, 189),
    );

    let center = rect.center();
    let play = vec![
        Pos2::new(center.x - 7.0, center.y - 42.0),
        Pos2::new(center.x - 7.0, center.y - 22.0),
        Pos2::new(center.x + 11.0, center.y - 32.0),
    ];
    // Outlined play glyph, matching the reference mockup.
    painter.add(egui::Shape::closed_line(play, Stroke::new(2.0_f32, green)));

    let title_color = Color32::from_rgb(235, 237, 238);
    let description_color = Color32::from_rgb(165, 168, 172);
    let title = truncate_for_width(ui, title, style::sans_medium(13.0), rect.width() - 16.0);
    let title_galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(title.to_owned(), style::sans_medium(13.0), title_color)
    });
    painter.galley(
        Pos2::new(center.x - title_galley.size().x * 0.5, center.y - 7.0),
        title_galley.clone(),
        title_color,
    );

    // Wrap the helper text to the available card width on compact window sizes.
    let description_galley = ui.fonts(|fonts| {
        fonts.layout(
            description.to_owned(),
            style::sans(10.5),
            description_color,
            (rect.width() - 36.0).max(1.0),
        )
    });
    painter.galley(
        Pos2::new(
            center.x - description_galley.size().x * 0.5,
            center.y + 15.0,
        ),
        description_galley,
        description_color,
    );
}

fn draw_live_strip(ui: &mut egui::Ui, current_fps: Option<f64>, time: f64, live_label: &str) {
    let (green, _, _, _, secondary, _) = monitor_colors();
    let (rect, _) = panel_rect(ui, 60.0, Color32::from_rgba_unmultiplied(green.r(), green.g(), green.b(), 90), false);
    let painter = ui.painter();
    if ui.is_rect_visible(rect) { ui.ctx().request_repaint_after(std::time::Duration::from_millis(250)); }
    let pulse = 0.35 + (0.65 * (0.5 + 0.5 * (time as f32 * std::f32::consts::TAU / 1.4).sin()));
    painter.circle_filled(Pos2::new(rect.left() + 18.0, rect.center().y), 4.0, with_alpha(green, pulse));
    painter.text(Pos2::new(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, live_label, style::mono(12.0), green);
    let fps = current_fps.map(|value| format!("{value:.1}")).unwrap_or_else(|| "— —".into());
    let galley = ui.fonts(|fonts| fonts.layout_no_wrap(fps, style::mono(26.0), Color32::from_rgb(235, 237, 238)));
    let unit_width = 28.0;
    let value_x = rect.right() - 15.0 - unit_width - galley.size().x;
    painter.galley(Pos2::new(value_x, rect.center().y - galley.size().y * 0.5), galley, Color32::from_rgb(235, 237, 238));
    painter.text(Pos2::new(rect.right() - 14.0, rect.center().y + 5.0), Align2::RIGHT_CENTER, "FPS", style::mono(10.5), secondary);
}

fn draw_sparkline(ui: &mut egui::Ui, samples: &VecDeque<(Instant, f64)>) -> Option<(f64, f64)> {
    let (green, _, _, _, _, _) = monitor_colors();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), egui::Sense::hover());
    let painter = ui.painter();
    let baseline = rect.bottom() - 5.0;
    painter.line_segment(
        [Pos2::new(rect.left() + 4.0, baseline), Pos2::new(rect.right() - 4.0, baseline)],
        Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
    );
    let values: Vec<f64> = samples.iter().map(|(_, value)| *value).filter(|value| value.is_finite()).collect();
    let min = values.iter().copied().reduce(f64::min)?;
    let max = values.iter().copied().reduce(f64::max)?;
    let span = (max - min).max(1.0);
    let now = Instant::now();
    let mut points = Vec::with_capacity(samples.len());
    for (at, value) in samples {
        let age = now.duration_since(*at).as_secs_f32().min(60.0);
        let x = rect.right() - 4.0 - (age / 60.0) * (rect.width() - 8.0);
        let normalized = ((*value - min) / span) as f32;
        let y = rect.bottom() - 8.0 - normalized * (rect.height() - 16.0);
        points.push(Pos2::new(x, y));
    }
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.5_f32, green));
    }
    if points.len() == 1 {
        painter.circle_filled(points[0], 1.5, green);
    }
    Some((min, max))
}

fn draw_rank_card(
    ui: &mut egui::Ui,
    ranking: &ranking::Ranking,
    rank_label: &str,
    subtitle: &str,
    score_caption: &str,
    top_caption: &str,
    leader_line: &str,
    top_tag: &str,
    score_tooltip: &str,
) -> bool {
    let (green, _, _, muted, secondary, _) = monitor_colors();
    let (rect, response) = panel_rect(ui, 154.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22), false);
    let clicked = ui.interact(rect, response.id.with("open-top-five"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(score_tooltip).clicked();
    let painter = ui.painter();
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 18.0), Align2::LEFT_CENTER, rank_label, style::mono(10.5), muted);
    let tag_width = (top_tag.chars().count() as f32 * 7.0 + 22.0).max(68.0);
    let tag = Rect::from_min_size(Pos2::new(rect.right() - tag_width - 12.0, rect.top() + 8.0), Vec2::new(tag_width, 22.0));
    painter.rect_stroke(tag, Rounding::same(11.0), Stroke::new(CARD_BORDER, green));
    painter.text(tag.center(), Align2::CENTER_CENTER, top_tag, style::sans(10.5), green);
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 56.0), Align2::LEFT_CENTER, format!("#{}", ranking.rank), style::mono(28.0), Color32::from_rgb(235, 237, 238));
    let offset = (28.0 + 17.0 * (ranking.rank.to_string().len() + 1) as f32).max(72.0);
    let subtitle = truncate_for_width(ui, subtitle, style::sans(10.5), (rect.width() - offset - 12.0).max(1.0));
    painter.text(Pos2::new(rect.left() + offset, rect.top() + 57.0), Align2::LEFT_CENTER, subtitle, style::sans(10.5), muted);
    let bar = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 79.0), Vec2::new(rect.width() - 28.0, 6.0));
    painter.rect_filled(bar, Rounding::same(3.0), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
    let fraction = if ranking.top_score > 0.0 { (ranking.score / ranking.top_score).clamp(0.0, 1.0) as f32 } else { 0.0 };
    if fraction > 0.0 {
        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * fraction, bar.height())), Rounding::same(3.0), green);
    }
    let right_width = ui.fonts(|f| f.layout_no_wrap(top_caption.to_owned(), style::sans(10.0), muted).size().x);
    let score_caption = truncate_for_width(ui, score_caption, style::sans(10.0), (rect.width() - right_width - 36.0).max(1.0));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 101.0), Align2::LEFT_CENTER, score_caption, style::sans(10.0), secondary);
    painter.text(Pos2::new(rect.right() - 14.0, rect.top() + 101.0), Align2::RIGHT_CENTER, top_caption, style::sans(10.0), muted);
    let leader_line = truncate_for_width(ui, leader_line, style::sans(10.0), rect.width() - 28.0);
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 132.0), Align2::LEFT_CENTER, leader_line, style::sans(10.0), muted);
    clicked
}

fn truncate_for_width(ui: &egui::Ui, value: &str, font: egui::FontId, max_width: f32) -> String {
    if ui.fonts(|fonts| fonts.layout_no_wrap(value.to_string(), font.clone(), Color32::WHITE).size().x) <= max_width {
        return value.to_string();
    }
    let mut result = value.to_string();
    while !result.is_empty()
        && ui.fonts(|fonts| fonts.layout_no_wrap(format!("{result}…"), font.clone(), Color32::WHITE).size().x) > max_width
    {
        result.pop();
    }
    format!("{result}…")
}

impl RunnerAutoApp {
    fn compare_sessions(&self, ui: &mut egui::Ui, rows: &[Session]) {
        let Some(last) = rows.iter().rev().find(|r| r.capture_status == "completed") else {
            return;
        };
        if last.gpu.is_none()
            || [
                "graphics_preset",
                "resolution",
                "frame_generation",
                "upscaling",
            ]
            .iter()
            .any(|k| last.profile[*k].is_null())
        {
            return;
        }
        let mut seen = HashSet::new();
        let comparable: Vec<_> = rows
            .iter()
            .rev()
            .filter(|s| {
                s.capture_status == "completed"
                    && s.gpu == last.gpu
                    && s.profile == last.profile
                    && s.metrics.fps_average.is_some()
                    && seen.insert(&s.project_version)
            })
            .take(6)
            .collect();
        if comparable.len() < 2 {
            return;
        }
        ui.small(self.tr(
            "FPS médio por versão · última sessão com a mesma configuração",
            "Average FPS per version · latest session with matching settings",
            "FPS promedio por versión · última sesión con la misma configuración",
        ));
        let max = comparable
            .iter()
            .filter_map(|s| s.metrics.fps_average)
            .fold(1.0_f64, f64::max);
        for s in comparable.iter().rev() {
            let n = s.metrics.fps_average.unwrap_or_default();
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() * 0.35, 18.],
                    egui::Label::new(&s.project_version).truncate(),
                )
                .on_hover_text(&s.project_version);
                ui.add(
                    egui::ProgressBar::new((n / max) as f32)
                        .fill(self.pal.success)
                        .text(format!("{n:.1} FPS")),
                );
            });
        }
    }
    fn session_status(&self, s: &Session) -> &str {
        match s.capture_status.as_str() {
            "completed" => self.tr("Registrada", "Saved", "Guardada"),
            "recovered" => self.tr("Recuperada", "Recovered", "Recuperada"),
            "pending" => self.tr("Em andamento", "In progress", "En curso"),
            _ => self.tr("Interrompida", "Interrupted", "Interrumpida"),
        }
    }

    fn session_profile(&self, s: &Session) -> String {
        s.profile["graphics_preset"]
            .as_str()
            .map(|k| i18n::ui_text(self.locale, k))
            .unwrap_or_else(|| "—".into())
    }

    fn session_label(&self, s: &Session) -> String {
        format!(
            "{} · {} · {}\n{} · {} min {:02} s · {}",
            s.project_name,
            s.project_version,
            self.session_profile(s),
            s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M"),
            s.duration_seconds / 60,
            s.duration_seconds % 60,
            self.session_status(s)
        )
    }

    fn history_card(&self, ui: &mut egui::Ui, s: &Session) -> egui::Rect {
        let pal = self.pal;
        style::list_card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.;
            ui.label(RichText::new(format!("{} · {}", s.project_name, s.project_version))
                .font(style::sans_medium(style::FS_13_5)).color(pal.text_primary));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string())
                    .font(style::sans(style::FS_12)).color(pal.text_secondary));
                ui.label(RichText::new(format!("{} min {:02} s", s.duration_seconds / 60, s.duration_seconds % 60))
                    .font(style::sans(style::FS_12)).color(pal.text_secondary));
                ui.colored_label(if s.capture_status == "completed" { pal.success } else { pal.warning }, self.session_status(s));
            });
            ui.label(RichText::new(self.session_profile(s)).font(style::sans_medium(style::FS_12)).color(pal.text_primary));
            ui.label(RichText::new(s.gpu.as_deref().unwrap_or("—")).font(style::sans(style::FS_12)).color(pal.text_secondary));
            let get = |k: &str| s.profile[k].as_str().unwrap_or("—");
            ui.label(RichText::new(format!("{} · {} · {} {}", get("resolution"), get("upscaling"), get("frame_generator"), get("frame_generation")))
                .font(style::sans(style::FS_12)).color(pal.text_secondary));
            ui.separator();
            let m = &s.metrics;
            let blue = if pal.dark { Color32::from_rgb(55, 160, 255) } else { Color32::from_rgb(20, 100, 200) };
            let purple = if pal.dark { Color32::from_rgb(165, 115, 255) } else { Color32::from_rgb(112, 62, 205) };
            let cells = [
                (self.tr("FPS médio", "Average FPS", "FPS promedio"), m.fps_average, "FPS", pal.success, 1),
                (self.tr("FPS máximo", "Max FPS", "FPS máximo"), m.fps_max, "FPS", pal.success, 1),
                ("1% Low", m.fps_1_percent_low, "FPS", blue, 1),
                (self.tr("Frametime", "Frame time", "Tiempo por cuadro"), m.frametime_average_ms, "ms", purple, 2),
                (self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"), m.vram_peak_mb.map(|v| v / 1024.), "GiB", purple, 1),
                (self.tr("RAM máxima", "Peak RAM", "RAM máxima"), m.ram_peak_mb.map(|v| v / 1024.), "GiB", blue, 1),
            ];
            let columns = if ui.available_width() >= 285. { 3 } else { 2 };
            for row in cells.chunks(columns) {
                ui.columns(columns, |cols| {
                    for (col, &(label, value, unit, color, decimals)) in cols.iter_mut().zip(row.iter()) {
                        col.label(RichText::new(label).font(style::sans(style::FS_10_5)).color(pal.text_secondary));
                        let value_text = value.map(|v| format!("{v:.decimals$} {unit}")).unwrap_or_else(|| "—".into());
                        col.label(RichText::new(value_text).font(style::sans_medium(style::FS_13_5))
                            .color(if value.is_some() { color } else { pal.text_secondary }));
                    }
                });
                ui.add_space(3.);
            }
        }).response.rect
    }

    pub(crate) fn draw_fps(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let card = self.selected_home_project;
        let root = folder(&self.config);
        let panel_start_y = ui.cursor().min.y;
        let panel_left = ui.max_rect().left();
        let panel_right = ui.max_rect().right();
        self.fps.poll(storage::path(
            &root,
            vendor(self.gpu.vendor),
            card.memory_filter_id(),
        ));
        let mut p = self.config.monitor;
        ui.horizontal(|ui| {
            ui.label(style::caps(
                &pal,
                self.tr("MONITORAMENTO", "PERFORMANCE MONITOR", "MONITORIZACIÓN"),
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if style::icon_button(
                    ui,
                    &pal,
                    Icon::Gear,
                    self.tr(
                        "Opções do monitor",
                        "Monitor settings",
                        "Opciones del monitor",
                    ),
                    true,
                )
                .clicked()
                {
                    self.fps.settings = !self.fps.settings;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(cfg!(windows), |ui| {
                style::toggle_success(ui, &pal, &mut p.enabled);
            });
            ui.label(self.tr(
                "Monitorar desempenho",
                "Monitor performance",
                "Monitorizar rendimiento",
            ));
        });
        if self.fps.settings {
            style::row_card_frame(&pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.checkbox(&mut p.live, self.tr("Exibir FPS ao vivo", "Show live FPS", "Mostrar FPS en vivo"));
                ui.checkbox(&mut p.memory, self.tr("Capturar RAM e VRAM", "Capture RAM and VRAM", "Capturar RAM y VRAM"));
                ui.checkbox(&mut p.recover, self.tr("Recuperar sessões interrompidas", "Recover interrupted sessions", "Recuperar sesiones interrumpidas"));
                ui.small(self.tr("Limite por projeto e fabricante", "Limit per project and vendor", "Límite por proyecto y fabricante"));
                ui.horizontal_wrapped(|ui| {
                    for n in [30, 100, 500, 0] {
                        ui.selectable_value(&mut p.limit, n, if n == 0 {
                            self.tr("Sem limite", "Unlimited", "Sin límite").to_string()
                        } else { n.to_string() });
                    }
                });
                ui.small(self.tr(
                    "Opções aplicadas na próxima partida. O limite remove as sessões mais antigas ao salvar.",
                    "Options apply next game. Saving removes older sessions above the limit.",
                    "Opciones para la próxima partida. Al guardar se eliminan las sesiones más antiguas que superen el límite.",
                ));
                ui.small(display_path(&root));
                if style::button_dense(
                    ui, &pal, self.tr("Pasta de monitoramento", "Monitoring folder", "Carpeta de monitorización"),
                    BtnKind::Secondary, Icon::Folder, true,
                ).clicked() {
                    if let Err(e) = create_and_open_folder(&root) {
                        self.fps.notice = Some(Event::Error(e.to_string()));
                    }
                }
                #[cfg(windows)]
                if style::button_dense(
                    ui, &pal, self.tr("Instalar / reparar e testar ETW", "Install / repair and test ETW", "Instalar / reparar y probar ETW"),
                    BtnKind::Secondary, Icon::Gear,
                    !self.game_workload_active() && !self.fps.jobs.iter().any(|j| !j.is_finished()),
                ).clicked() {
                    let dir = root.clone();
                    self.fps.notice = None;
                    self.fps.run(move || {
                        let _lock = storage::lock(&dir)?;
                        windows::repair(&dir)?;
                        Ok(Event::Repair)
                    });
                }
            });
        }
        if p != self.config.monitor {
            let old = std::mem::replace(&mut self.config.monitor, p);
            if let Err(e) = save_config_checked(&self.config) {
                self.config.monitor = old;
                self.fps.notice = Some(Event::Error(e.to_string()));
            } else if !p.enabled {
                self.fps.finish(true);
            }
        }
        let live_available = p.live
            && self
                .fps
                .live
                .as_ref()
                .is_some_and(|(session, _)| session.project_id == card.memory_filter_id());
        if matches!(&self.fps.notice, Some(Event::Repair)) {
            ui.colored_label(
                pal.success,
                self.tr(
                    "PresentMon verificado e teste ETW concluído.",
                    "PresentMon verified and ETW test passed.",
                    "PresentMon verificado y prueba ETW completada.",
                ),
            );
        }
        let last_session_index = self.fps.history.len().checked_sub(1);
        let capture_error = matches!(&self.fps.notice, Some(Event::Error(_))) || !cfg!(windows);
        let mut empty_scrim_rect = None;

        if p.enabled {
            if capture_error {
                let error_text = if cfg!(windows) {
                    self.tr(
                        "Falha no monitor. Confira os arquivos e as permissões ETW.",
                        "Monitor failed. Check files and ETW permissions.",
                        "Error del monitor. Comprueba los archivos y permisos ETW.",
                    )
                } else {
                    self.tr(
                        "Captura disponível no Windows x64.",
                        "Capture requires Windows x64.",
                        "Captura disponible en Windows x64.",
                    )
                };
                ui.label(
                    RichText::new(error_text)
                    .font(style::sans(10.5))
                    .color(pal.text_secondary),
                );
            } else if live_available {
                let Some((session, current_fps)) = self
                    .fps
                    .live
                    .as_ref()
                    .filter(|(session, _)| session.project_id == card.memory_filter_id())
                else {
                    return;
                };
                // The live worker sends at most two updates per second. The single
                // 250 ms timer is scheduled only after confirming the panel is visible.
                let time = ui.ctx().input(|input| input.time);
                draw_live_strip(
                    ui,
                    *current_fps,
                    time,
                    self.tr("AO VIVO", "LIVE", "EN VIVO"),
                );
                ui.add_space(4.0);
                let range = draw_sparkline(ui, &self.fps.live_samples);
                let (minimum, maximum) = range
                    .map(|(minimum, maximum)| (format!("{minimum:.1}"), format!("{maximum:.1}")))
                    .unwrap_or_else(|| ("—".into(), "—".into()));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(
                            self.tr(
                                "{minutes} min {seconds} s · em andamento",
                                "{minutes} min {seconds} s · in progress",
                                "{minutes} min {seconds} s · en curso",
                            )
                            .replace("{minutes}", &(session.duration_seconds / 60).to_string())
                            .replace("{seconds}", &format!("{:02}", session.duration_seconds % 60)),
                        )
                        .font(style::sans(9.5))
                        .color(pal.text_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(
                                self.tr(
                                    "Mín {minimum} · Máx {maximum}",
                                    "Min {minimum} · Max {maximum}",
                                    "Mín {minimum} · Máx {maximum}",
                                )
                                .replace("{minimum}", &minimum)
                                .replace("{maximum}", &maximum),
                            )
                            .font(style::sans(9.5))
                            .color(pal.text_secondary),
                        );
                    });
                });
                ui.add_space(8.0);
                let labels = [
                    self.tr("FPS médio", "Average FPS", "FPS promedio"),
                    self.tr("FPS máximo", "Max FPS", "FPS máximo"),
                    self.tr("1% Low", "1% Low", "1% Low"),
                    self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                    self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"),
                    self.tr("RAM máxima", "Peak RAM", "RAM máxima"),
                ];
                draw_metric_grid(
                    ui,
                    session,
                    true,
                    session.metrics.intervals >= metrics::MIN_INTERVALS_FOR_ONE_PERCENT_LOW,
                    false,
                    1.0,
                    labels,
                    self.tr("de {total} GiB", "of {total} GiB", "de {total} GiB"),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "{} · v{} · {}",
                        session.project_name,
                        session.project_version.trim_start_matches('v'),
                        self.session_profile(session),
                    ))
                    .font(style::sans(9.5))
                    .color(pal.text_secondary),
                );
                ui.label(
                    RichText::new(session.capture_source.as_str())
                        .font(style::sans(9.5))
                        .color(pal.text_secondary),
                );
            } else if let Some(session_index) = last_session_index {
                ui.horizontal(|ui| {
                    ui.label(style::caps(
                        &pal,
                        self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN"),
                    ));
                });
                let ranking = self.fps.ranking_for_index(&root, session_index);
                let session = &self.fps.history[session_index];
                match ranking {
                    Ok(Some(ranking)) => {
                        let subtitle = if ranking.total == 1 { self.tr("de 1 sessão · todos os projetos", "of 1 session · all projects", "de 1 sesión · todos los proyectos").to_owned() } else { self.tr(
                            "de {total} sessões · todos os projetos",
                            "of {total} sessions · all projects",
                            "de {total} sesiones · todos los proyectos",
                        )
                        .replace("{total}", &ranking.total.to_string()) };
                        let percent = if ranking.top_score > 0.0 {
                            (ranking.score / ranking.top_score * 100.0).round() as usize
                        } else {
                            0
                        };
                        let leader_version = ranking.leader.project_version.trim_start_matches('v');
                        let leader_line = format!(
                            "{} v{} · {}",
                            ranking.leader.project_name,
                            leader_version,
                            self.session_profile(&ranking.leader),
                        );
                        let modal_id = ui.make_persistent_id(("top-five", &session.session_id, &root));
                        let clicked = draw_rank_card(
                            ui,
                            &ranking,
                            self.tr("RANK GLOBAL", "GLOBAL RANK", "RANK GLOBAL"),
                            &subtitle,
                            &self.tr(
                                "Você {fps} FPS · {percent}% do Top 1",
                                "You {fps} FPS · {percent}% of Top 1",
                                "Tú {fps} FPS · {percent}% del Top 1",
                            )
                            .replace("{fps}", &format!("{:.1}", ranking.fps_average))
                            .replace("{percent}", &percent.to_string()),
                            &self.tr(
                                "Top 1 · {fps}",
                                "Top 1 · {fps}",
                                "Top 1 · {fps}",
                            )
                            .replace("{fps}", &format!("{:.1}", ranking.top_fps_average)),
                            &leader_line,
                            &format!("TOP {}%", ranking.top_percent),
                            &format!("{}\n{}", self.tr("Ver as cinco melhores sessões", "View the five best sessions", "Ver las cinco mejores sesiones"), if ranking.used_fallback {
                                self.tr("Pontuação usa somente FPS médio; 1% Low indisponível.", "Score uses average FPS only; 1% Low unavailable.", "La puntuación usa solo FPS promedio; 1% Low no disponible.")
                            } else {
                                self.tr("Pontuação: 60% FPS médio + 40% 1% Low.", "Score: 60% average FPS + 40% 1% Low.", "Puntuación: 60% FPS promedio + 40% 1% Low.")
                            }),
                        );
                        let open = clicked || ui.data(|d| d.get_temp::<bool>(modal_id).unwrap_or(false));
                        if open {
                            let closed = style::modal(ui.ctx(), &pal, "fps_top_five", self.tr("Top 5 por pontuação", "Top 5 by score", "Top 5 por puntuación"),
                                (ui.ctx().screen_rect().width() - 40.0).clamp(260.0, 480.0), |body| {
                                    egui::ScrollArea::vertical().max_height(body.ctx().screen_rect().height() * 0.55).show(body, |list| {
                                        for (i, row) in ranking.top_five.iter().enumerate() {
                                            if i > 0 { list.separator(); }
                                            list.strong(format!("#{}  {}  v{}", i + 1, row.project_name, row.project_version.trim_start_matches('v')));
                                            list.label(format!("{} · {:.1} FPS", self.session_profile(row), row.metrics.fps_average.unwrap_or_default()));
                                        }
                                    });
                                });
                            ui.data_mut(|d| d.insert_temp(modal_id, !closed));
                        }
                    }
                    Ok(None) => {
                        ui.label(
                            RichText::new(self.tr(
                                "Sessão não elegível para ranking (mínimo de 30 s).",
                                "Session is not eligible for ranking (30-second minimum).",
                                "La sesión no cumple el mínimo para el ranking (30 s).",
                            ))
                            .font(style::sans(10.0))
                            .color(pal.text_secondary),
                        );
                    }
                    Err(_) => {
                        ui.label(
                            RichText::new(self.tr(
                                "Não foi possível calcular o ranking global.",
                                "Unable to calculate the global ranking.",
                                "No se pudo calcular el ranking global.",
                            ))
                            .font(style::sans(10.0))
                            .color(pal.text_secondary),
                        );
                    }
                }
                ui.add_space(8.0);
                let labels = [
                    self.tr("FPS médio", "Average FPS", "FPS promedio"),
                    self.tr("FPS máximo", "Max FPS", "FPS máximo"),
                    self.tr("1% Low", "1% Low", "1% Low"),
                    self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                    self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"),
                    self.tr("RAM máxima", "Peak RAM", "RAM máxima"),
                ];
                draw_metric_grid(
                    ui,
                    session,
                    false,
                    true,
                    false,
                    1.0,
                    labels,
                    self.tr("de {total} GiB", "of {total} GiB", "de {total} GiB"),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "{} · v{} · {}",
                        session.project_name,
                        session.project_version.trim_start_matches('v'),
                        self.session_profile(session),
                    ))
                    .font(style::sans(9.5))
                    .color(pal.text_secondary),
                );
                ui.label(
                    RichText::new(
                        self.tr(
                            "{date} · {minutes} min {seconds} s · {status}",
                            "{date} · {minutes} min {seconds} s · {status}",
                            "{date} · {minutes} min {seconds} s · {status}",
                        )
                        .replace(
                            "{date}",
                            &session.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string(),
                        )
                        .replace("{minutes}", &(session.duration_seconds / 60).to_string())
                        .replace("{seconds}", &format!("{:02}", session.duration_seconds % 60))
                        .replace("{status}", self.session_status(session)),
                    )
                    .font(style::sans(9.5))
                    .color(pal.text_secondary),
                );
                ui.label(
                    RichText::new(session.capture_source.as_str())
                        .font(style::sans(9.5))
                        .color(pal.text_secondary),
                );
            } else {
                // EMPTY: stable skeleton under a static scrim until the first run.
                ui.horizontal(|ui| {
                    ui.label(style::caps(
                        &pal,
                        self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN"),
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(self.tr("aguardando", "waiting", "en espera"))
                                .font(style::sans(9.5))
                                .color(pal.text_secondary),
                        );
                    });
                });
                // Keep the heading row readable above the overlay, like the reference.
                let empty_top = ui.cursor().min.y;
                let pulse = 1.0;
                draw_ghost_rank(
                    ui,
                    pulse,
                    self.tr(
                        "Jogue 1 sessão para entrar no ranking",
                        "Play 1 session to enter the ranking",
                        "Juega 1 sesión para entrar en el ranking",
                    ),
                    self.tr(
                        "Comparado com todas as sessões de todos os projetos",
                        "Compared with all sessions across all projects",
                        "Comparado con todas las sesiones de todos los proyectos",
                    ),
                );
                ui.add_space(8.0);
                let ghost_session = Session {
                    session_id: String::new(),
                    timestamp: chrono::Utc::now(),
                    runnerauto_version: String::new(),
                    project_id: card.memory_filter_id().to_string(),
                    project_name: String::new(),
                    project_version: String::new(),
                    gpu_vendor: vendor(self.gpu.vendor).to_string(),
                    gpu: None,
                    driver_version: None,
                    profile: serde_json::Value::Null,
                    process_id: 0,
                    capture_source: capture_source_label().to_string(),
                    capture_status: String::new(),
                    duration_seconds: 0,
                    metrics: Default::default(),
                };
                let labels = [
                    self.tr("FPS médio", "Average FPS", "FPS promedio"),
                    self.tr("FPS máximo", "Max FPS", "FPS máximo"),
                    self.tr("1% Low", "1% Low", "1% Low"),
                    self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                    self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"),
                    self.tr("RAM máxima", "Peak RAM", "RAM máxima"),
                ];
                draw_metric_grid(
                    ui,
                    &ghost_session,
                    false,
                    false,
                    true,
                    pulse,
                    labels,
                    self.tr("de {total} GiB", "of {total} GiB", "de {total} GiB"),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(
                        self.tr(
                            "{source} · pronto para capturar",
                            "{source} · ready to capture",
                            "{source} · listo para capturar",
                        )
                        .replace("{source}", capture_source_label()),
                    )
                    .font(style::sans(9.5))
                    .color(pal.text_secondary),
                );
                empty_scrim_rect = Some(Rect::from_min_max(
                    Pos2::new(panel_left, empty_top),
                    Pos2::new(panel_right, ui.cursor().min.y),
                ));
            }
        }
        if SHOW_EMPTY_SCRIM {
            if let Some(rect) = empty_scrim_rect {
                draw_empty_scrim(
                    ui,
                    rect,
                    self.tr("Nenhuma sessão registrada", "No session recorded", "No hay sesiones registradas"),
                    self.tr(
                        "Abra o jogo com o monitor ativo. FPS, 1% Low, memória e rank aparecem aqui.",
                        "Launch the game with monitoring enabled. FPS, 1% Low, memory and rank appear here.",
                        "Abre el juego con el monitor activo. FPS, 1% Low, memoria y ranking aparecerán aquí.",
                    ),
                );
            }
        }

        // Keep the history entry below the monitoring block, but present its
        // contents in a centered modal rather than expanding the hardware card.
        let history_label = self.tr(
            "Histórico de desempenho",
            "Performance history",
            "Historial de rendimiento",
        );
        let history_button = ui.add_sized(
            [ui.available_width(), 30.0],
            egui::Button::new(
                RichText::new(history_label)
                    .font(style::sans(11.0))
                    .color(pal.text_secondary),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
        );
        if history_button.clicked() {
            self.fps.history_open = true;
        }
        if self.fps.history_open {
            let title = self.tr(
                "Histórico de desempenho",
                "Performance history",
                "Historial de rendimiento",
            );
            let page_id = ui.make_persistent_id((
                "fps-history-page",
                card.memory_filter_id(),
                &root,
                vendor(self.gpu.vendor),
            ));
            let rows = &self.fps.history;
            let screen_width = ui.ctx().screen_rect().width();
            let modal_width = (screen_width - 40.0).clamp(280.0, 720.0);
            let closed = style::modal(
                ui.ctx(),
                &pal,
                "fps_history_modal",
                title,
                modal_width,
                |modal_ui| {
                    modal_ui.collapsing(self.tr("Ranking histórico por FPS médio", "Historical ranking by average FPS", "Clasificación histórica por FPS promedio"), |refs| {
                        refs.small(self.tr("Referências manuais sem GPU ou duração confirmadas. Não entram no ranking das suas sessões.", "Manual references without confirmed GPU or duration. Excluded from your session ranking.", "Referencias manuales sin GPU o duración confirmadas. Se excluyen de la clasificación de tus sesiones."));
                        egui::ScrollArea::vertical().id_salt("historical-fps").max_height(126.0).show(refs, |list| {
                            for (i, (name, fps)) in crate::benchmarks::historical_rank().iter().enumerate() {
                                list.label(format!("#{}  {} · {:.1} FPS", i + 1, name, fps));
                            }
                        });
                    });
                    if rows.is_empty() {
                        modal_ui.small(self.tr(
                            "Sem sessões registradas.",
                            "No saved sessions.",
                            "Sin sesiones registradas.",
                        ));
                        return;
                    }
                    modal_ui.small(self.tr(
                        "Compare a mesma GPU, resolução, perfil e geração de quadros.",
                        "Compare the same GPU, resolution, profile and frame generation.",
                        "Compara la misma GPU, resolución, perfil y generación de fotogramas.",
                    ));
                    self.compare_sessions(modal_ui, rows);
                    const PAGE_SIZE: usize = 5;
                    let pages = rows.len().div_ceil(PAGE_SIZE);
                    let mut page = modal_ui
                        .data(|data| data.get_temp::<usize>(page_id).unwrap_or(0))
                        .min(pages.saturating_sub(1));
                    if pages > 1 {
                        modal_ui.horizontal_wrapped(|modal_ui| {
                            if modal_ui
                                .add_enabled(
                                    page > 0,
                                    egui::Button::new(self.tr("Anterior", "Previous", "Anterior")),
                                )
                                .clicked()
                            {
                                page -= 1;
                            }
                            if modal_ui
                                .add_enabled(
                                    page + 1 < pages,
                                    egui::Button::new(self.tr("Avançar", "Next", "Siguiente")),
                                )
                                .clicked()
                            {
                                page += 1;
                            }
                            modal_ui.small(format!("{}/{}", page + 1, pages));
                        });
                    }
                    modal_ui.data_mut(|data| data.insert_temp(page_id, page));
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .max_height((modal_ui.ctx().screen_rect().height() - 250.0).max(180.0))
                        .id_salt(("fps-history", page_id, page))
                        .show(modal_ui, |modal_ui| {
                            for session in rows
                                .iter()
                                .rev()
                                .skip(page * PAGE_SIZE)
                                .take(PAGE_SIZE)
                            {
                                self.history_card(modal_ui, session);
                                modal_ui.add_space(6.0);
                            }
                        });
                },
            );
            if closed {
                self.fps.history_open = false;
            }
        }
        ui.separator();
        let panel_rect = Rect::from_min_max(
            Pos2::new(panel_left, panel_start_y),
            Pos2::new(panel_right, ui.cursor().min.y),
        );
        let panel_visible = ui.clip_rect().intersects(panel_rect);
        self.fps
            .panel_visible
            .store(panel_visible, std::sync::atomic::Ordering::Relaxed);
        // EMPTY is deliberately static: no animation timer or idle repaint loop.
    }

}

#[cfg(test)]
#[test]
fn controls_render_in_three_locales() {
    let d = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: d.path().to_owned(),
            ..Default::default()
        },
        false,
    );
    app.fps.settings = true;
    assert!(app.config.monitor.enabled && app.config.monitor.live);
    for (locale, needle) in [
        (UiLocale::PtBr, "Exibir FPS ao vivo"),
        (UiLocale::En, "Show live FPS"),
        (UiLocale::Es, "Mostrar FPS en vivo"),
    ] {
        app.locale = locale;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(360., 950.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_col_info(ui));
            },
        );
        assert!(
            out.shapes.iter().any(
                |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text.contains(needle))
            ),
            "{needle}"
        );
        for obsolete in ["Referências do projeto", "Project references", "Referencias del proyecto", "benchmarks.json"] {
            assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.contains(obsolete))));
        }
        let folder_label = match locale {
            UiLocale::PtBr => "PASTA DE MONITORAMENTO",
            UiLocale::En => "MONITORING FOLDER",
            _ => "CARPETA DE MONITORIZACIÓN",
        };
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.to_uppercase() == folder_label)));
        app.fps.settings = false;
        let closed = ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360., 950.))),
            ..Default::default()
        }, |ctx| { egui::CentralPanel::default().show(ctx, |ui| app.draw_col_info(ui)); });
        assert!(!closed.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.to_uppercase() == folder_label)));
        app.fps.settings = true;
    }
}


#[cfg(test)]
#[test]
fn history_cards_keep_all_metrics_inside_their_dynamic_height() {
    let d = tempfile::tempdir().unwrap();
    let session = Session {
        session_id: "history-card".into(),
        timestamp: chrono::Utc::now(),
        runnerauto_version: env!("CARGO_PKG_VERSION").into(),
        project_id: "vodka".into(),
        project_name: "VODKA RDNA".into(),
        project_version: "v2026.12.19.12345".into(),
        gpu_vendor: "AMD".into(),
        gpu: Some("AMD Radeon RX 9060 XT".into()),
        driver_version: None,
        profile: serde_json::json!({
            "graphics_preset": "Runner FPS+", "resolution": "3840x2160",
            "upscaling": "fsr", "frame_generator": "xess", "frame_generation": "2x"
        }),
        process_id: 1, capture_source: "PresentMon / ETW".into(),
        capture_status: "completed".into(), duration_seconds: 149,
        metrics: metrics::Metrics {
            fps_average: Some(66.1), fps_max: Some(96.), fps_1_percent_low: Some(18.8),
            frametime_average_ms: Some(17.42), vram_peak_mb: Some(10.8 * 1024.),
            ram_peak_mb: Some(12.4 * 1024.), ..Default::default()
        },
    };
    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [260., 360., 560.] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
                install_root: d.path().to_owned(), ..Default::default()
            }, false);
            app.locale = locale;
            let mut rect = egui::Rect::NOTHING;
            let out = ctx.run(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 950.))),
                ..Default::default()
            }, |ctx| egui::CentralPanel::default().show(ctx, |ui| {
                rect = app.history_card(ui, &session);
            }).inner);
            for needle in ["66.1 FPS", "96.0 FPS", "18.8 FPS", "17.42 ms", "10.8 GiB", "12.4 GiB"] {
                let shape = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == needle => Some(t),
                    _ => None,
                }).unwrap_or_else(|| panic!("missing {needle} at {width} {locale:?}"));
                let bounds = egui::Rect::from_min_size(shape.pos, shape.galley.size());
                assert!(rect.expand(1.).contains_rect(bounds), "{needle} {width} {locale:?} {bounds:?} outside {rect:?}");
            }
            assert!(rect.width() <= width);
        }
    }
}

#[cfg(test)]
#[test]
fn performance_switch_uses_theme_green_when_enabled() {
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let pal = Palette::for_mode(theme);
        for enabled in [false, true] {
            let ctx = egui::Context::default();
            let mut on = enabled;
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    style::toggle_success(ui, &pal, &mut on);
                });
            });
            assert_eq!(on, enabled);
            let green = out.shapes.iter().any(|s|
                matches!(&s.shape, egui::Shape::Rect(r) if r.fill == pal.success));
            assert_eq!(green, enabled, "switch color must follow its value");
        }
    }
}
