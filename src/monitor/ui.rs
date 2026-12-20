use super::*;
use eframe::egui::{Align2, Rect, Vec2};
const CARD_BORDER: f32 = 0.5;

fn draw_dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32, radius: f32) {
    if !painter.clip_rect().intersects(rect) {
        return;
    }
    let inset = CARD_BORDER * 0.5;
    let rect = rect.shrink(inset);
    let r = (radius - inset).min(rect.width() * 0.5).min(rect.height() * 0.5);
    if r <= 0.0 {
        return;
    }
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
    if length < 1.0 {
        return;
    }
    let pitch = length / (length / 8.0).round().max(1.0);
    painter.extend(egui::Shape::dashed_line(
        &points,
        Stroke::new(CARD_BORDER, color),
        pitch * 0.625,
        pitch * 0.375,
    ));
}

const GREEN: Color32 = Color32::from_rgb(52, 224, 180);
const PURPLE: Color32 = Color32::from_rgb(170, 151, 255);
const GRAY: Color32 = Color32::from_gray(164);
const DIM: Color32 = Color32::from_gray(111);
const LINE: Color32 = Color32::from_gray(44);
const SLOT: f32 = 136.0;

fn block(ui: &mut egui::Ui, h: f32) -> Rect {
    ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::hover())
        .0
}
fn card(p: &egui::Painter, r: Rect, radius: f32, dashed: bool) {
    p.rect_filled(r, radius, Color32::from_gray(21));
    if dashed {
        draw_dashed_rect(p, r, Color32::from_gray(62), radius);
    } else {
        p.rect_stroke(r, radius, Stroke::new(1.0_f32, LINE));
    }
}
fn fit(p: &egui::Painter, at: Pos2, anchor: Align2, w: f32, s: &str, mut font: egui::FontId, c: Color32) {
    if w <= 0.0 {
        return;
    }
    let size = p.layout_no_wrap(s.to_owned(), font.clone(), c).size().x;
    if size > w {
        font.size *= w / size;
    }
    p.text(at, anchor, s, font, c);
}
fn pair(p: &egui::Painter, r: Rect, y: f32, left: &str, right: &str, fraction: f32) {
    let width = (r.width() - 8.0).max(0.0);
    fit(
        p,
        Pos2::new(r.left(), y),
        Align2::LEFT_CENTER,
        width * fraction,
        left,
        style::mono(10.5),
        GRAY,
    );
    fit(
        p,
        Pos2::new(r.right(), y),
        Align2::RIGHT_CENTER,
        width * (1.0 - fraction),
        right,
        style::mono(10.5),
        GRAY,
    );
}
fn number(p: &egui::Painter, r: Rect, text: &str, unit: &str, size: f32, color: Color32) {
    let mut main = if size >= 30.0 {
        style::mono(size)
    } else {
        style::sans_medium(size)
    };
    let mut suffix = style::mono(10.5);
    let measure = |s: &str, f: egui::FontId| p.layout_no_wrap(s.to_owned(), f, GRAY).size().x;
    let ratio =
        (r.width() / (measure(text, main.clone()) + measure(unit, suffix.clone()) + 5.0)).clamp(0.01, 1.0);
    main.size *= ratio;
    suffix.size *= ratio;
    let digits = p.layout_no_wrap(text.to_owned(), main, color);
    let units = p.layout_no_wrap(unit.to_owned(), suffix, GRAY);
    let baseline = |g: &egui::Galley| {
        g.rows
            .first()
            .and_then(|r| r.glyphs.first())
            .map_or(0.0, |v| v.pos.y)
    };
    let y = r.bottom() - 3.0;
    let x = r.right() - units.size().x;
    p.galley(Pos2::new(x, y - baseline(&units)), units, GRAY);
    p.galley(
        Pos2::new(x - 3.0 - digits.size().x, y - baseline(&digits)),
        digits,
        color,
    );
}
fn track(p: &egui::Painter, r: Rect, amount: f64, c: Color32) {
    p.rect_filled(r, 2.0, LINE);
    if amount > 0.0 {
        p.rect_filled(
            Rect::from_min_size(r.min, Vec2::new(r.width() * amount.min(1.0) as f32, 4.0)),
            2.0,
            c,
        );
    }
}

fn draw_metric_grid(
    ui: &mut egui::Ui,
    session: Option<&Session>,
    live: bool,
    labels: [&str; 6],
    caption: &str,
) {
    let m = session.map(|s| &s.metrics);
    let r = block(ui, 60.0);
    let p = ui.painter();
    card(p, r, 12.0, m.is_none());
    let w = r.width() / 4.0;
    let vals = [
        m.and_then(|v| v.fps_average),
        m.and_then(|v| v.fps_max),
        m.filter(|v| !live || v.intervals >= metrics::MIN_INTERVALS_FOR_ONE_PERCENT_LOW)
            .and_then(|v| v.fps_1_percent_low),
        m.and_then(|v| v.frametime_average_ms),
    ];
    for (i, value) in vals.into_iter().enumerate() {
        let x = r.left() + w * i as f32;
        if i > 0 {
            let pts = [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())];
            if m.is_some() {
                p.line_segment(pts, Stroke::new(1.0_f32, LINE));
            } else {
                p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0_f32, LINE), 3.0, 3.0));
            }
        }
        let cell = Rect::from_min_size(Pos2::new(x + 7.0, r.top()), Vec2::new(w - 14.0, 48.0));
        fit(
            p,
            cell.min + Vec2::new(0.0, 16.0),
            Align2::LEFT_CENTER,
            cell.width(),
            labels[i],
            style::mono(10.0),
            GRAY,
        );
        if let Some(v) = value {
            if i == 3 {
                number(p, cell, &format!("{v:.2}"), "ms", 18.0, PURPLE);
            } else {
                number(p, cell, &format!("{v:.1}"), "FPS", 18.0, GREEN);
            }
        } else {
            fit(
                p,
                cell.left_bottom(),
                Align2::LEFT_BOTTOM,
                cell.width(),
                "— —",
                style::mono(17.0),
                DIM,
            );
        }
    }
    ui.add_space(12.0);
    let r = block(ui, 44.0);
    let p = ui.painter();
    let w = (r.width() - 14.0) / 2.0;
    for (i, (peak, total, c)) in [
        (
            m.and_then(|v| v.vram_peak_mb),
            m.and_then(|v| v.vram_total_mb),
            PURPLE,
        ),
        (
            m.and_then(|v| v.ram_peak_mb),
            m.and_then(|v| v.ram_total_mb),
            Color32::from_rgb(124, 166, 255),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let a = r.min + Vec2::new((w + 14.0) * i as f32, 0.0);
        fit(
            p,
            a,
            Align2::LEFT_TOP,
            w * 0.51,
            labels[4 + i],
            style::mono(10.0),
            GRAY,
        );
        let value = Rect::from_min_max(a + Vec2::new(w * 0.54, 0.0), a + Vec2::new(w, 14.0));
        if let Some(v) = peak {
            number(
                p,
                value,
                &format!("{:.1}", v / 1024.0),
                "GiB",
                12.5,
                Color32::WHITE,
            );
        } else {
            p.text(
                value.right_top(),
                Align2::RIGHT_TOP,
                "— —",
                style::mono(11.0),
                DIM,
            );
        }
        let total = total.filter(|t| *t > 0.0);
        track(
            p,
            Rect::from_min_size(a + Vec2::new(0.0, 20.0), Vec2::new(w, 4.0)),
            peak.zip(total).map_or(0.0, |(v, t)| v / t),
            c,
        );
        if let Some(t) = total {
            fit(
                p,
                a + Vec2::new(0.0, 30.0),
                Align2::LEFT_TOP,
                w,
                &caption.replace("{total}", &format!("{:.1}", t / 1024.0)),
                style::mono(10.5),
                GRAY,
            );
        }
    }
}

fn placeholder(ui: &mut egui::Ui, title: Option<&str>, body: &str) {
    let r = block(ui, if title.is_some() { SLOT } else { 76.0 });
    let p = ui.painter();
    card(p, r, 14.0, true);
    let center = r.center().x;
    let y = if let Some(title) = title {
        let a = Pos2::new(center, r.top() + 34.0);
        p.circle_stroke(a, 18.0, Stroke::new(1.0_f32, GREEN.gamma_multiply(0.5)));
        p.add(egui::Shape::closed_line(
            vec![
                a + Vec2::new(-3.0, -5.0),
                a + Vec2::new(5.0, 0.0),
                a + Vec2::new(-3.0, 5.0),
            ],
            Stroke::new(1.2_f32, GREEN),
        ));
        fit(
            p,
            Pos2::new(center, r.top() + 70.0),
            Align2::CENTER_CENTER,
            r.width() - 28.0,
            title,
            style::sans_medium(14.0),
            Color32::WHITE,
        );
        r.top() + 102.0
    } else {
        r.center().y
    };
    let mut font = style::sans(12.0);
    let text = loop {
        let g = p.layout(
            body.to_owned(),
            font.clone(),
            GRAY,
            (r.width() - 28.0).clamp(1.0, 280.0),
        );
        if g.size().y <= 37.0 || font.size <= 8.0 {
            break g;
        }
        font.size -= 0.5;
    };
    for row in &text.rows {
        let line: String = row.glyphs.iter().map(|g| g.chr).collect();
        p.text(
            Pos2::new(center, y - text.size().y * 0.5 + row.rect.center().y),
            Align2::CENTER_CENTER,
            line.trim(),
            font.clone(),
            GRAY,
        );
    }
}

fn draw_live_strip(ui: &mut egui::Ui, fps: Option<f64>, label: &str) -> Rect {
    let rect = block(ui, 144.0);
    let p = ui.painter();
    p.rect_filled(rect, 14.0, Color32::from_rgb(20, 26, 24));
    p.rect_stroke(rect, 14.0, Stroke::new(1.0_f32, Color32::from_rgb(31, 95, 78)));
    let inner = rect.shrink2(Vec2::new(14.0, 12.0));
    let pill = Rect::from_min_size(inner.min + Vec2::new(0.0, 7.0), Vec2::new(78.0, 24.0));
    p.rect_filled(pill, 12.0, GREEN.gamma_multiply(0.1));
    p.circle_filled(pill.left_center() + Vec2::new(10.0, 0.0), 3.0, GREEN);
    fit(
        p,
        pill.left_center() + Vec2::new(19.0, 0.0),
        Align2::LEFT_CENTER,
        54.0,
        label,
        style::mono(10.0),
        GREEN,
    );
    let value = Rect::from_min_max(
        inner.min + Vec2::new(86.0, 0.0),
        inner.right_top() + Vec2::new(0.0, 37.0),
    );
    number(
        p,
        value,
        &fps.map_or_else(|| "— —".to_owned(), |v| format!("{v:.1}")),
        "FPS",
        34.0,
        Color32::WHITE,
    );
    inner
}

// Keep raw statistics on the original sample buffer. All filtering below is visual only.
fn draw_sparkline(ui: &egui::Ui, inner: Rect, samples: &VecDeque<(Instant, f64)>) -> Option<(f64, f64)> {
    let raw = samples.iter().map(|(_, v)| *v).filter(|v| v.is_finite());
    let range = raw.clone().reduce(f64::min).zip(raw.reduce(f64::max));
    if !ui.is_rect_visible(inner) {
        return range;
    }
    let p = ui.painter();
    let now = Instant::now();
    let graph = Rect::from_min_max(
        inner.min + Vec2::new(5.0, 45.0),
        inner.right_bottom() - Vec2::new(20.0, 23.0),
    );
    let cap = range.map_or(65.0, |(_, max)| (max as f32 * 1.1).max(65.0));
    let y = |v: f32| graph.bottom() - graph.height() * (v / cap).clamp(0.0, 1.0);
    for guide in [30.0, 60.0] {
        let line = [
            Pos2::new(graph.left(), y(guide)),
            Pos2::new(graph.right(), y(guide)),
        ];
        p.extend(egui::Shape::dashed_line(
            &line,
            Stroke::new(0.7_f32, Color32::from_gray(52)),
            2.0,
            4.0,
        ));
        p.text(
            Pos2::new(inner.right(), y(guide)),
            Align2::RIGHT_CENTER,
            format!("{guide:.0}"),
            style::mono(8.0),
            GRAY,
        );
    }
    let Some((first, _)) = samples.front() else {
        return range;
    };
    let mut points = Vec::with_capacity(samples.len());
    let mut ema = None;
    let age = now.saturating_duration_since(*first).as_secs_f32();
    for (stamp, v) in samples {
        if !v.is_finite() {
            continue;
        }
        let smooth = ema.map_or(*v as f32, |old: f32| old + 0.25 * (*v as f32 - old));
        let elapsed = now.saturating_duration_since(*stamp).as_secs_f32();
        let x = age.min(30.0) - elapsed;
        ema = Some(smooth);
        if x >= 0.0 {
            points.push(Pos2::new(graph.left() + graph.width() * x / 30.0, y(smooth)));
        }
    }
    if let Some(&end) = points.last() {
        // Cubic Hermite segments with horizontal endpoint tangents, bounded by the samples.
        let mut curve = Vec::with_capacity(points.len() * 4);
        curve.push(points[0]);
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            for j in 1..=4 {
                let t = j as f32 / 4.0;
                curve.push(Pos2::new(
                    a.x + (b.x - a.x) * t,
                    a.y + (b.y - a.y) * t * t * (3.0 - 2.0 * t),
                ));
            }
        }
        let mut fill = egui::Mesh::default();
        for (i, &pt) in curve.iter().enumerate() {
            fill.colored_vertex(pt, Color32::from_rgba_unmultiplied(52, 224, 180, 71));
            fill.colored_vertex(Pos2::new(pt.x, graph.bottom()), Color32::TRANSPARENT);
            if i > 0 {
                let n = 2 * i as u32;
                fill.add_triangle(n - 2, n - 1, n);
                fill.add_triangle(n, n - 1, n + 1);
            }
        }
        if curve.len() > 1 {
            p.add(egui::Shape::mesh(fill));
            p.circle_filled(curve[0], 0.875, GREEN);
            p.add(egui::Shape::line(curve, Stroke::new(1.75_f32, GREEN)));
        }
        p.circle_filled(end, 6.0, GREEN.gamma_multiply(0.20));
        p.circle_filled(end, 3.0, GREEN);
    }
    range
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
    let (r, res) = ui.allocate_exact_size(Vec2::new(ui.available_width(), SLOT), egui::Sense::click());
    let p = ui.painter();
    card(p, r, 14.0, false);
    let inner = r.shrink2(Vec2::new(14.0, 12.0));
    let a = inner.min;
    let w = inner.width();
    fit(
        p,
        a + Vec2::new(0.0, 27.0),
        Align2::LEFT_CENTER,
        w * 0.15,
        &format!("#{}", ranking.rank),
        style::sans_medium(30.0),
        Color32::WHITE,
    );
    let x = w * 0.17;
    fit(
        p,
        a + Vec2::new(x, 10.0),
        Align2::LEFT_CENTER,
        w * 0.54,
        rank_label,
        style::mono(10.0),
        GRAY,
    );
    let (count, scope) = subtitle.split_once(" · ").unwrap_or((subtitle, ""));
    for (i, line) in [count, scope].iter().enumerate() {
        fit(
            p,
            a + Vec2::new(x, 29.0 + i as f32 * 18.0),
            Align2::LEFT_CENTER,
            w * 0.54,
            line,
            style::mono(10.5),
            GRAY,
        );
    }
    let badge = Rect::from_min_size(a + Vec2::new(w * 0.74, 16.0), Vec2::new(w * 0.26, 24.0));
    p.rect_stroke(badge, 12.0, Stroke::new(1.0_f32, GREEN.gamma_multiply(0.65)));
    fit(
        p,
        badge.center(),
        Align2::CENTER_CENTER,
        badge.width() - 12.0,
        top_tag,
        style::mono(10.5),
        GREEN,
    );
    track(
        p,
        Rect::from_min_size(a + Vec2::new(0.0, 72.0), Vec2::new(w, 4.0)),
        if ranking.top_score > 0.0 {
            ranking.score / ranking.top_score
        } else {
            0.0
        },
        GREEN,
    );
    pair(p, inner, a.y + 99.0, score_caption, top_caption, 0.69);
    res.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{leader_line}\n{score_tooltip}"))
        .clicked()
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
        self.monitor_frame(ui, cfg!(windows));
    }

    fn monitor_frame(&mut self, ui: &mut egui::Ui, available: bool) {
        Frame::none()
            .fill(Color32::from_gray(17))
            .stroke(Stroke::new(1.0_f32, LINE))
            .rounding(18.0)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                self.draw_monitor_content(ui, available);
            });
    }

    fn draw_monitor_content(&mut self, ui: &mut egui::Ui, available: bool) {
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
        let header = block(ui, 28.0);
        fit(
            ui.painter(),
            header.left_center(),
            Align2::LEFT_CENTER,
            header.width() - 34.0,
            self.tr("MONITORAMENTO", "PERFORMANCE MONITOR", "MONITORIZACIÓN"),
            style::mono(10.0),
            GRAY,
        );
        let gear = Rect::from_center_size(header.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(28.0));
        if style::icon_button_at_rect(
            ui,
            &pal,
            Icon::Gear,
            self.tr("Opções do monitor", "Monitor settings", "Opciones del monitor"),
            true,
            gear,
            ui.make_persistent_id("fps-gear"),
        )
        .clicked()
        {
            self.fps.settings = !self.fps.settings;
        }
        ui.add_space(10.0);
        let row = block(ui, 40.0);

        if available
            && ui
                .interact(row, ui.make_persistent_id("fps-toggle"), egui::Sense::click())
                .clicked()
        {
            p.enabled = !p.enabled;
        }
        let enabled = p.enabled && available;
        let switch = Rect::from_center_size(row.left_center() + Vec2::new(20.0, 0.0), Vec2::new(40.0, 22.0));
        ui.painter()
            .rect_filled(switch, 11.0, if enabled { pal.success } else { LINE });
        ui.painter().circle_filled(
            switch.center() + Vec2::new(if enabled { 9.0 } else { -9.0 }, 0.0),
            8.0,
            if enabled { Color32::BLACK } else { GRAY },
        );
        fit(
            ui.painter(),
            row.left_center() + Vec2::new(52.0, 0.0),
            Align2::LEFT_CENTER,
            row.width() - 52.0,
            self.tr(
                "Monitorar desempenho",
                "Monitor performance",
                "Monitorizar rendimiento",
            ),
            style::sans(14.0),
            Color32::from_gray(232),
        );
        ui.add_space(12.0);
        if self.fps.settings {
            style::row_card_frame(&pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y=6.0;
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
            ui.add_space(10.0);
        }
        if p != self.config.monitor {
            let old = std::mem::replace(&mut self.config.monitor, p);
            if let Err(e) = save_config_checked(&self.config) {
                self.config.monitor = old;
                self.fps.notice = Some(Event::Error(e.to_string()));
            } else if !p.enabled {
                self.fps.pause_capture(false);
            } else if !old.enabled && self.fps.launch.is_some() {
                self.fps.restart_pending = true;
                ui.ctx().request_repaint();
            }
        }
        let live_available = p.enabled && p.live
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
        let locale = self.locale;
        let t = |key: &str| i18n::ui_text(locale, key);
        let live = self.fps.live.as_ref().filter(|_| live_available);
        let paused_summary = !p.enabled && last_session_index.is_some();
        if paused_summary {
            ui.colored_label(pal.text_secondary, self.tr(
                "Coleta desligada · Dados salvos",
                "Monitoring off · Saved data",
                "Monitorización desactivada · Datos guardados",
            ));
            ui.add_space(6.0);
        }
        if !paused_summary && (!p.enabled || !available || matches!(&self.fps.notice, Some(Event::Error(_)))) {
            let message = if !available {
                self.tr(
                    "Captura disponível no Windows x64.",
                    "Capture requires Windows x64.",
                    "Captura disponible en Windows x64.",
                )
                .to_owned()
            } else if !p.enabled {
                t("hud.off")
            } else {
                self.tr(
                    "Falha no monitor. Confira os arquivos e as permissões ETW.",
                    "Monitor failed. Check files and ETW permissions.",
                    "Error del monitor. Comprueba los archivos y permisos ETW.",
                )
                .to_owned()
            };
            placeholder(ui, None, &message);
        } else {
            let active = live.is_some();
            let session = if let Some((session, current_fps)) = live {
                let inner = draw_live_strip(ui, *current_fps, self.tr("AO VIVO", "LIVE", "EN VIVO"));
                let range = draw_sparkline(ui, inner, &self.fps.live_samples);
                let (minimum, maximum) = range
                    .map(|(minimum, maximum)| (format!("{minimum:.1}"), format!("{maximum:.1}")))
                    .unwrap_or_else(|| ("—".into(), "—".into()));
                let elapsed = self
                    .tr(
                        "{minutes} min {seconds} s · em andamento",
                        "{minutes} min {seconds} s · in progress",
                        "{minutes} min {seconds} s · en curso",
                    )
                    .replace("{minutes}", &(session.duration_seconds / 60).to_string())
                    .replace("{seconds}", &format!("{:02}", session.duration_seconds % 60));
                let minmax = self
                    .tr(
                        "Mín {minimum} · Máx {maximum}",
                        "Min {minimum} · Max {maximum}",
                        "Mín {minimum} · Máx {maximum}",
                    )
                    .replace("{minimum}", &minimum)
                    .replace("{maximum}", &maximum);
                pair(ui.painter(), inner, inner.bottom() - 7.0, &elapsed, &minmax, 0.54);
                Some(session)
            } else {
                let line = block(ui, 16.0);
                let stamp = self
                    .fps
                    .history
                    .last()
                    .map(|s| {
                        format!(
                            "{} · {} min {:02} s",
                            s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M"),
                            s.duration_seconds / 60,
                            s.duration_seconds % 60
                        )
                    })
                    .unwrap_or_else(|| t("hud.wait"));
                pair(
                    ui.painter(),
                    line,
                    line.center().y,
                    self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN"),
                    &stamp,
                    0.32,
                );
                ui.add_space(10.0);
                if let Some(session_index) = last_session_index {
                    let ranking = self.fps.ranking_for_index(&root, session_index);
                    let session = &self.fps.history[session_index];
                    let rank_top = ui.cursor().min.y;
                    match ranking {
                        Ok(Some(ranking)) => {
                            let subtitle = if ranking.total == 1 {
                                self.tr(
                                    "de 1 sessão · todos os projetos",
                                    "of 1 session · all projects",
                                    "de 1 sesión · todos los proyectos",
                                )
                                .to_owned()
                            } else {
                                self.tr(
                                    "de {total} sessões · todos os projetos",
                                    "of {total} sessions · all projects",
                                    "de {total} sesiones · todos los proyectos",
                                )
                                .replace("{total}", &ranking.total.to_string())
                            };
                            let subtitle = subtitle.trim_start_matches("de ").trim_start_matches("of ");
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
                                &self
                                    .tr(
                                        "Você {fps} FPS · {percent}% do Top 1",
                                        "You {fps} FPS · {percent}% of Top 1",
                                        "Tú {fps} FPS · {percent}% del Top 1",
                                    )
                                    .replace("{fps}", &format!("{:.1}", ranking.fps_average))
                                    .replace("{percent}", &percent.to_string()),
                                &self
                                    .tr("Top 1 · {fps}", "Top 1 · {fps}", "Top 1 · {fps}")
                                    .replace("{fps}", &format!("{:.1}", ranking.top_fps_average)),
                                &leader_line,
                                &format!("TOP {}%", ranking.top_percent),
                                &format!(
                                    "{}\n{}",
                                    self.tr(
                                        "Ver as cinco melhores sessões",
                                        "View the five best sessions",
                                        "Ver las cinco mejores sesiones"
                                    ),
                                    if ranking.used_fallback {
                                        self.tr(
                                            "Pontuação usa somente FPS médio; 1% Low indisponível.",
                                            "Score uses average FPS only; 1% Low unavailable.",
                                            "La puntuación usa solo FPS promedio; 1% Low no disponible.",
                                        )
                                    } else {
                                        self.tr(
                                            "Pontuação: 60% FPS médio + 40% 1% Low.",
                                            "Score: 60% average FPS + 40% 1% Low.",
                                            "Puntuación: 60% FPS promedio + 40% 1% Low.",
                                        )
                                    }
                                ),
                            );
                            let open = clicked || ui.data(|d| d.get_temp::<bool>(modal_id).unwrap_or(false));
                            if open {
                                let closed = style::modal(
                                    ui.ctx(),
                                    &pal,
                                    "fps_top_five",
                                    self.tr("Top 5 por pontuação", "Top 5 by score", "Top 5 por puntuación"),
                                    (ui.ctx().screen_rect().width() - 40.0).clamp(260.0, 480.0),
                                    |body| {
                                        egui::ScrollArea::vertical()
                                            .max_height(body.ctx().screen_rect().height() * 0.55)
                                            .show(body, |list| {
                                                for (i, row) in ranking.top_five.iter().enumerate() {
                                                    if i > 0 {
                                                        list.separator();
                                                    }
                                                    list.strong(format!(
                                                        "#{}  {}  v{}",
                                                        i + 1,
                                                        row.project_name,
                                                        row.project_version.trim_start_matches('v')
                                                    ));
                                                    list.label(format!(
                                                        "{} · {:.1} FPS",
                                                        self.session_profile(row),
                                                        row.metrics.fps_average.unwrap_or_default()
                                                    ));
                                                }
                                            });
                                    },
                                );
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
                    ui.add_space((rank_top + SLOT - ui.cursor().min.y).max(0.0));
                    Some(session)
                } else {
                    placeholder(
                        ui,
                        Some(self.tr(
                            "Nenhuma sessão registrada",
                            "No session recorded",
                            "No hay sesiones registradas",
                        )),
                        &t("hud.empty"),
                    );
                    None
                }
            };
            ui.add_space(10.0);
            draw_metric_grid(
                ui,
                session,
                active,
                [
                    &t("hud.avg"),
                    &t("hud.max"),
                    "1% LOW",
                    &t("hud.frame"),
                    &t("hud.vram"),
                    &t("hud.ram"),
                ],
                self.tr("de {total} GiB", "of {total} GiB", "de {total} GiB"),
            );
            ui.add_space(12.0);
            let line = block(ui, 16.0);
            let context = session
                .map(|s| {
                    format!(
                        "{} · v{} · {}{}",
                        s.project_name,
                        s.project_version.trim_start_matches('v'),
                        self.session_profile(s),
                        if active {
                            String::new()
                        } else {
                            format!(" · {}", self.session_status(s))
                        }
                    )
                })
                .unwrap_or_else(|| t("hud.first"));
            fit(
                ui.painter(),
                line.left_center(),
                Align2::LEFT_CENTER,
                line.width(),
                &context,
                style::mono(10.5),
                GRAY,
            );
        }
        ui.add_space(10.0);
        let divider = block(ui, 1.0);
        ui.painter().rect_filled(divider, 0.0, LINE);
        let history_label = self.tr(
            "Histórico de desempenho",
            "Performance history",
            "Historial de rendimiento",
        );
        let history_button = ui.add_sized(
            [ui.available_width(), 44.0],
            egui::Button::new(
                RichText::new(history_label)
                    .font(style::sans(12.0))
                    .color(GRAY),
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

#[cfg(test)]
#[test]
fn hardware_states_fit_and_share_height() {
    let d = tempfile::tempdir().unwrap();
    let mut session = Session {
        session_id: "history-card".into(),
        timestamp: chrono::Utc::now(),
        runnerauto_version: env!("CARGO_PKG_VERSION").into(),
        project_id: "vodka".into(),
        project_name: "VODKA".into(),
        project_version: "v0.8.1".into(),
        gpu_vendor: "AMD".into(),
        gpu: Some("AMD Radeon RX 9060 XT".into()),
        driver_version: None,
        profile: serde_json::json!({
            "graphics_preset": "Runner FPS+", "resolution": "3840x2160",
            "upscaling": "fsr", "frame_generator": "xess", "frame_generation": "2x"
        }),
        process_id: 1,
        capture_source: "PresentMon / ETW".into(),
        capture_status: "completed".into(),
        duration_seconds: 149,
        metrics: metrics::Metrics {
            fps_average: Some(66.1),
            fps_max: Some(96.),
            fps_1_percent_low: Some(18.8),
            frametime_average_ms: Some(17.58),
            vram_peak_mb: Some(10.8 * 1024.),
            ram_peak_mb: Some(12.4 * 1024.),
            intervals: 500,
            ram_total_mb: Some(31.8 * 1024.),
            vram_total_mb: Some(15.8 * 1024.),
        },
    };

    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [300., 356., 372.] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(
                &ctx,
                UserConfig {
                    install_root: d.path().into(),
                    ..Default::default()
                },
                false,
            );
            app.locale = locale;
            session.project_id = app.selected_home_project.memory_filter_id().to_owned();
            let root = folder(&app.config);
            app.fps.file = Some(storage::path(&root, vendor(app.gpu.vendor), &session.project_id));
            let mut heights = Vec::new();
            for state in ["empty", "result", "live", "off"] {
                if state == "result" {
                    app.fps.history.push(session.clone());
                    app.fps.ranking_cache = Some((
                        root.clone(),
                        session.session_id.clone(),
                        Ok(Some(ranking::Ranking {
                            rank: 1,
                            total: 1,
                            top_percent: 100,
                            score: 50.,
                            top_score: 50.,
                            fps_average: 66.1,
                            top_fps_average: 66.1,
                            used_fallback: false,
                            leader: session.clone(),
                            top_five: Arc::new(vec![session.clone()]),
                        })),
                    ));
                }
                if state == "live" {
                    app.fps.live = Some((session.clone(), Some(60.0)));
                    let now = Instant::now();
                    for i in 0..=60 {
                        let v = if i == 60 {
                            60.0
                        } else if i < 10 {
                            31.7 + ((i as f64 - 4.).abs() * 5.0)
                        } else {
                            60.0 - 0.5 * (i as f64).sin().abs()
                        };
                        app.fps
                            .live_samples
                            .push_back((now - std::time::Duration::from_millis((60 - i) * 500), v));
                    }
                }
                app.config.monitor.enabled = state != "off";
                let mut rect = Rect::NOTHING;
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width + 16., 720.))),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .show(ctx, |ui| {
                                rect = ui.scope(|ui| app.monitor_frame(ui, true)).response.rect;
                            })
                            .inner
                    },
                );
                assert!(rect.width() <= width + 1., "{state}: {rect:?}");
                let mut texts: Vec<(Rect, &str)> = vec![];
                for shape in &out.shapes {
                    if let egui::Shape::Text(t) = &shape.shape {
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        let msg = t.galley.job.text.as_str();
                        assert!(
                            rect.expand(1.0).contains_rect(bounds),
                            "{state} {msg} {bounds:?} {rect:?}"
                        );
                        assert!(!msg.contains("PresentMon"));
                        for (other, prev) in &texts {
                            assert!(
                                !other.shrink(0.6).intersects(bounds.shrink(0.6)),
                                "{locale:?} {width} {state}: {prev} {other:?} / {msg} {bounds:?}"
                            );
                        }
                        texts.push((bounds, msg));
                    }
                }
                if state == "live" {
                    assert!(texts
                        .iter()
                        .any(|(_, msg)| msg.contains("31.7") && msg.contains("60.0")));
                    assert!(texts.iter().any(|(_, msg)| *msg == "17.58"));
                }
                if state == "off" {
                    assert!(texts.iter().any(|(_, msg)| *msg == "17.58"));
                }
                heights.push(rect.height());
            }
            eprintln!("{locale:?} {width} {heights:?}");
            assert_eq!(heights[0], heights[1]);
            assert!(heights[3] >= heights[1] && heights[2] < heights[0]);
        }
    }
}
