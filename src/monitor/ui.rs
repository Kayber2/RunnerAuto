use super::*;
include!("dashboard.rs");
include!("share.rs");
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

const GREEN: Color32 = style::PANEL_MINT;
const PURPLE: Color32 = style::METRIC_PURPLE;
const GRAY: Color32 = Color32::from_gray(153);
const DIM: Color32 = Color32::from_gray(111);
const LINE: Color32 = Color32::from_gray(51);
const SLOT: f32 = 85.0;
const METRICS_HEIGHT: f32 = 61.;
const ENTRY_HEADER: f32 = 40.;
const HISTORY_DETAILS: f32 = 71.;
const ENTRY_GAP: f32 = 8.;

thread_local! {
    static HUD: std::cell::Cell<(bool,f32)> = const { std::cell::Cell::new((true,1.0)) };
}
fn tone(dark:Color32,light:Color32)->Color32 {
    HUD.with(|state| {
        let (night,amount)=state.get();
        let c=if night {dark}else{light};
        let gray=((c.r() as u32*30+c.g() as u32*59+c.b() as u32*11)/100) as u8;
        style::mix(Color32::from_gray(gray),c,amount)
    })
}
fn block(ui: &mut egui::Ui, h: f32) -> Rect {
    ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::hover())
        .0
}
fn card(p: &egui::Painter, r: Rect, radius: f32, dashed: bool) {
    p.rect_filled(r, radius, tone(Color32::from_gray(21), Color32::WHITE));
    if dashed {
        draw_dashed_rect(p, r, Color32::from_gray(62), radius);
    } else {
        p.rect_stroke(r, radius, Stroke::new(1.0_f32, tone(LINE, Color32::from_gray(177))));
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
        tone(GRAY, Color32::from_gray(74)),
    );
    fit(
        p,
        Pos2::new(r.right(), y),
        Align2::RIGHT_CENTER,
        width * (1.0 - fraction),
        right,
        style::mono(10.5),
        tone(GRAY, Color32::from_gray(74)),
    );
}
fn number(p: &egui::Painter, r: Rect, text: &str, unit: &str, size: f32, color: Color32) {
    let mut main = if size >= 30.0 {
        style::mono(size)
    } else {
        style::sans_medium(size)
    };
    let mut suffix = style::mono(10.5);
    let measure = |s: &str, f: egui::FontId| p.layout_no_wrap(s.to_owned(), f, tone(GRAY, Color32::from_gray(74))).size().x;
    let ratio =
        (r.width() / (measure(text, main.clone()) + measure(unit, suffix.clone()) + 5.0)).clamp(0.01, 1.0);
    main.size *= ratio;
    suffix.size *= ratio;
    let digits = p.layout_no_wrap(text.to_owned(), main, color);
    let units = p.layout_no_wrap(unit.to_owned(), suffix, tone(GRAY, Color32::from_gray(74)));
    let baseline = |g: &egui::Galley| {
        g.rows
            .first()
            .and_then(|r| r.glyphs.first())
            .map_or(0.0, |v| v.pos.y)
    };
    let y = r.bottom() - 3.0;
    let x = r.right() - units.size().x;
    p.galley(Pos2::new(x, y - baseline(&units)), units, tone(GRAY, Color32::from_gray(74)));
    p.galley(
        Pos2::new(x - 3.0 - digits.size().x, y - baseline(&digits)),
        digits,
        color,
    );
}
fn vertical(p: &egui::Painter, r: Rect, color: Color32) {
    p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0_f32, color));
}

fn segments(p: &egui::Painter, r: Rect, ratio: f64, color: Color32, empty: Color32) {
    if r.width() < 80. {
        return;
    }
    let step = (r.width() + 2.) / 20.;
    let filled = (ratio.clamp(0., 1.) * 20.).round() as usize;
    for i in 0..20 {
        let cell = Rect::from_min_size(
            r.min + Vec2::new(step * i as f32, 0.),
            Vec2::new(step - 2., r.height()),
        );
        p.rect_filled(cell, 0., if i < filled { color } else { empty });
    }
}

// Keep tracking and weight local to performance controls, including narrow layouts.
fn caption(
    p: &egui::Painter,
    (at, anchor): (Pos2, Align2),
    width: f32,
    text: &str,
    size: f32,
    color: Color32,
    bold: bool,
) {
    let build = |size: f32| {
        let mut job = egui::text::LayoutJob::single_section(
            text.to_owned(),
            egui::TextFormat {
                font_id: style::mono(size),
                color,
                extra_letter_spacing: size * if bold { 0.04 } else { 0.065 },
                ..Default::default()
            },
        );
        job.wrap.max_rows = 1;
        p.layout_job(job)
    };
    let mut galley = build(size);
    if galley.size().x > width {
        galley = build(size * (width - 1.).max(1.) / galley.size().x);
    }
    let pos = anchor.anchor_size(at, galley.size()).min;
    if bold {
        style::emphasized_galley(p, pos, galley, color);
    } else {
        p.galley(pos, galley, color);
    }
}

fn pill(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    active: bool,
    action_width: Option<f32>,
) -> bool {
    let text = label.to_uppercase();
    let font = style::mono(if action_width.is_some() { 11. } else { 12. });
    let width = action_width.unwrap_or_else(|| {
        (ui.painter()
            .layout_no_wrap(text.clone(), font.clone(), pal.text_primary)
            .size()
            .x
            + 34.
            + text.chars().count() as f32 * 0.72)
            .min(ui.max_rect().width())
    });
    let size = Vec2::new(
        width.max(1.),
        if action_width.is_some() { 36. } else { 30. },
    );
    let (r, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hot = response.hovered() || response.has_focus();
    let border = if action_width.is_some() {
        style::mix(pal.border, pal.success, 0.5)
    } else {
        pal.border_visible
    };
    let fill = if active {
        pal.text_display
    } else if response.is_pointer_button_down_on() {
        pal.border_visible
    } else if hot {
        pal.surface_raised
    } else {
        pal.surface
    };
    ui.painter().rect(
        r,
        18.,
        fill,
        Stroke::new(
            1.0_f32,
            if active {
                fill
            } else if hot {
                pal.success
            } else {
                border
            },
        ),
    );
    caption(
        ui.painter(),
        (r.center(), Align2::CENTER_CENTER),
        width - 16.,
        &text,
        font.size,
        if active {
            pal.bg
        } else if hot || action_width.is_some() {
            pal.text_display
        } else {
            pal.text_secondary
        },
        false,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn draw_metric_grid(
    ui: &mut egui::Ui,
    session: Option<&Session>,
    live: bool,
    labels: [&str; 6],
    caption: &str,
) {
    let m = session.map(|s| &s.metrics);
    let r = block(ui, 54.0);
    let p = ui.painter();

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
                p.line_segment(
                    pts,
                    Stroke::new(1.0_f32, tone(LINE, Color32::from_gray(177))),
                );
            } else {
                p.extend(egui::Shape::dashed_line(
                    &pts,
                    Stroke::new(1.0_f32, tone(LINE, Color32::from_gray(177))),
                    3.0,
                    3.0,
                ));
            }
        }
        let cell = Rect::from_min_size(Pos2::new(x + 7.0, r.top()), Vec2::new(w - 14.0, 48.0));
        fit(
            p,
            cell.min + Vec2::new(0.0, 12.0),
            Align2::LEFT_CENTER,
            cell.width(),
            labels[i],
            style::mono(11.0),
            tone(GRAY, Color32::from_gray(74)),
        );
        let text = value
            .map(|v| {
                if i == 3 {
                    format!("{v:.2}")
                } else {
                    format!("{v:.1}")
                }
            })
            .unwrap_or_else(|| "— —".into());
        let color = match i {
            2 => tone(style::METRIC_BLUE, Color32::from_rgb(20, 100, 200)),
            3 => tone(PURPLE, Color32::from_rgb(100, 63, 183)),
            _ => tone(GREEN, Color32::from_rgb(0, 110, 85)),
        };
        fit(
            p,
            cell.min + Vec2::new(0., 38.),
            Align2::LEFT_CENTER,
            cell.width(),
            &text,
            if value.is_some() {
                style::mono((w * 0.29).clamp(18., 24.))
            } else {
                style::mono(17.)
            },
            if value.is_some() {
                color
            } else {
                tone(DIM, Color32::from_gray(94))
            },
        );
    }
    ui.add_space(4.);
    let r = block(ui, 40.);
    let p = ui.painter();
    let w = (r.width() - 12.) / 2.;
    for (i, (peak, total)) in [
        (
            m.and_then(|v| v.vram_peak_mb),
            m.and_then(|v| v.vram_total_mb),
        ),
        (
            m.and_then(|v| v.ram_peak_mb),
            m.and_then(|v| v.ram_total_mb),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let at = r.min + Vec2::new((w + 12.) * i as f32, 0.);
        let gray = tone(GRAY, Color32::from_gray(74));
        fit(
            p,
            at,
            Align2::LEFT_TOP,
            w,
            labels[4 + i],
            style::mono(10.),
            gray,
        );
        let current = peak
            .map(|v| format!("{:.1} GiB", v / 1024.))
            .unwrap_or_else(|| "— —".into());
        let suffix = total
            .filter(|v| *v > 0.)
            .map(|v| caption.replace("{total}", &format!("{:.1}", v / 1024.)))
            .unwrap_or_default();
        fit(
            p,
            at + Vec2::new(0., 18.),
            Align2::LEFT_TOP,
            w * 0.46,
            &current,
            style::mono(14.),
            tone(Color32::WHITE, Color32::from_gray(30)),
        );
        fit(
            p,
            at + Vec2::new((w * 0.48).min(76.), 20.),
            Align2::LEFT_TOP,
            w - (w * 0.48).min(76.),
            &suffix,
            style::mono(11.),
            gray,
        );
    }
}

fn placeholder(ui: &mut egui::Ui, title: Option<&str>, body: &str) {
    let r = block(ui, if title.is_some() { SLOT } else { 76.0 });
    let p = ui.painter();
    card(p, r, 14.0, true);
    let center = r.center().x;
    let y = if let Some(title) = title {
        let a = Pos2::new(center, r.top() + 18.0);
        p.circle_stroke(a, 18.0, Stroke::new(1.0_f32, tone(GREEN, Color32::from_rgb(0,110,85)).gamma_multiply(0.5)));
        p.add(egui::Shape::closed_line(
            vec![
                a + Vec2::new(-3.0, -5.0),
                a + Vec2::new(5.0, 0.0),
                a + Vec2::new(-3.0, 5.0),
            ],
            Stroke::new(1.2_f32, tone(GREEN, Color32::from_rgb(0,110,85))),
        ));
        fit(
            p,
            Pos2::new(center, r.top() + 44.0),
            Align2::CENTER_CENTER,
            r.width() - 28.0,
            title,
            style::sans_medium(14.0),
            tone(Color32::WHITE, Color32::from_gray(30)),
        );
        r.top() + 68.0
    } else {
        r.center().y
    };
    let mut font = style::sans(12.0);
    let text = loop {
        let g = p.layout(
            body.to_owned(),
            font.clone(),
            tone(GRAY, Color32::from_gray(74)),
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
            tone(GRAY, Color32::from_gray(74)),
        );
    }
}

fn draw_live_strip(ui: &mut egui::Ui, fps: Option<f64>, label: &str) -> Rect {
    let rect = block(ui, 162.0);
    let p = ui.painter();
    p.rect_filled(rect, 14.0, tone(Color32::from_rgb(20, 26, 24), Color32::from_rgb(235,248,244)));
    p.rect_stroke(rect, 14.0, Stroke::new(1.0_f32, Color32::from_rgb(31, 95, 78)));
    let inner = rect.shrink2(Vec2::new(12.0, 5.0));
    let pill = Rect::from_min_size(inner.min + Vec2::new(0.0, 7.0), Vec2::new(78.0, 24.0));
    p.rect_filled(pill, 12.0, tone(GREEN, Color32::from_rgb(0,110,85)).gamma_multiply(0.1));
    p.circle_filled(pill.left_center() + Vec2::new(10.0, 0.0), 3.0, tone(GREEN, Color32::from_rgb(0,110,85)));
    fit(
        p,
        pill.left_center() + Vec2::new(19.0, 0.0),
        Align2::LEFT_CENTER,
        54.0,
        label,
        style::mono(10.0),
        tone(GREEN, Color32::from_rgb(0,110,85)),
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
        tone(Color32::WHITE, Color32::from_gray(30)),
    );
    inner
}

// Keep the original FPS summary. Only the chart uses raw frame intervals.
fn frame_budget(profile: &serde_json::Value) -> Option<f64> {
    let limit = &profile["fps_limit"];
    let fps = limit
        .as_f64()
        .or_else(|| limit.as_str()?.trim().parse::<f64>().ok())?;
    (1.0..=1000.).contains(&fps).then_some(1000. / fps)
}

fn draw_frametime(
    ui: &egui::Ui,
    inner: Rect,
    samples: &VecDeque<(Instant, f64)>,
    budget: Option<f64>,
    reduce_motion: bool,
) {
    if !ui.is_rect_visible(inner) {
        return;
    }
    let now = Instant::now();
    // PresentMon dispatches once per second. Play the buffered columns in
    // timestamp order instead of moving the entire trace on each dispatch.
    let lag = if reduce_motion { 0. } else { 1.05 };
    let area = Rect::from_min_max(
        inner.min + Vec2::new(3., 69.),
        inner.right_bottom() - Vec2::new(35., 22.),
    );
    if area.width() < 30. {
        return;
    }
    let p = ui.painter();
    let violet = tone(PURPLE, Color32::from_rgb(100, 63, 183));
    let orange = tone(
        Color32::from_rgb(255, 106, 0),
        Color32::from_rgb(183, 66, 0),
    );
    let mint = tone(GREEN, Color32::from_rgb(0, 110, 85));
    let gray = tone(GRAY, Color32::from_gray(74));
    fit(
        p,
        inner.min + Vec2::new(2., 55.),
        Align2::LEFT_CENTER,
        inner.width() * 0.6,
        "FRAMETIME · 30 s",
        style::mono(9.),
        violet,
    );
    let mut data = Vec::with_capacity(samples.len());
    for &(stamp, ms) in samples {
        let age = now.saturating_duration_since(stamp).as_secs_f64() - lag;
        if age <= 30. && ms.is_finite() && ms > 0. {
            data.push((age, ms));
        }
    }
    if !reduce_motion && !data.is_empty() {
        ui.ctx().request_repaint_after(Duration::from_millis(66));
    }
    let mut levels: Vec<_> = data.iter().filter(|v| v.0 >= 0.).map(|v| v.1).collect();
    let typical = if levels.is_empty() {
        16.667
    } else {
        let n = levels.len() / 2;
        *levels.select_nth_unstable_by(n, f64::total_cmp).1
    };
    let target = budget.unwrap_or(typical);
    let high = levels
        .iter()
        .copied()
        .fold(33.333_f64.max(target), f64::max);
    let scale = high * 1.24;
    let y = |ms: f64| area.bottom() - area.height() * (ms / scale).min(1.) as f32;
    let x = |age: f64| area.right() - area.width() * (age / 30.) as f32;
    let mut labels = Vec::<f32>::new();
    let mut guides = vec![(16.667, gray), (33.333, gray)];
    if budget.is_some() {
        guides.insert(0, (target, mint));
    }
    for (ms, color) in guides {
        let h = y(ms);
        if labels.iter().any(|prev| (h - *prev).abs() < 10.) {
            continue;
        }
        labels.push(h);
        p.extend(egui::Shape::dashed_line(
            &[Pos2::new(area.left(), h), Pos2::new(area.right(), h)],
            Stroke::new(
                0.85_f32,
                color.gamma_multiply(if color == mint { 0.8 } else { 0.38 }),
            ),
            3.,
            4.,
        ));
        fit(
            p,
            Pos2::new(inner.right(), h),
            Align2::RIGHT_CENTER,
            32.,
            &format!("{ms:.1}"),
            style::mono(8.5),
            color,
        );
    }
    let mut trace = Vec::new();
    let mut peaks = Vec::new();
    let mut peak = 0_f64;
    for (i, &(age, ms)) in data.iter().enumerate() {
        if age < 0. {
            if i > 0 {
                let (prev, val) = data[i - 1];
                if prev > 0. && prev - age < 1.5 {
                    trace.push(Pos2::new(
                        area.right(),
                        y(val + (ms - val) * prev / (prev - age)),
                    ));
                }
            }
            break;
        }
        let point = Pos2::new(x(age), y(ms));
        trace.push(point);
        peak = peak.max(ms);
        if ms > target * 1.4
            && (i == 0 || ms > data[i - 1].1)
            && data
                .get(i + 1)
                .is_none_or(|next| next.0 < 0. || ms >= next.1)
        {
            peaks.push((point, ms, age));
        }
    }
    if peak > 0. {
        fit(
            p,
            Pos2::new(inner.right(), inner.top() + 55.),
            Align2::RIGHT_CENTER,
            inner.width() * 0.38,
            &format!("↑ {peak:.1} ms"),
            style::mono(9.),
            if peaks.is_empty() { violet } else { orange },
        );
    }
    let mut fill = egui::Mesh::default();
    for (i, pt) in trace.iter().enumerate() {
        fill.colored_vertex(*pt, violet.gamma_multiply(0.22));
        fill.colored_vertex(Pos2::new(pt.x, area.bottom()), violet.gamma_multiply(0.045));
        if i > 0 {
            let j = (2 * i) as u32;
            fill.add_triangle(j - 2, j - 1, j);
            fill.add_triangle(j, j - 1, j + 1);
        }
    }
    if let Some(&end) = trace.last() {
        p.add(egui::Shape::mesh(fill));
        p.add(egui::Shape::line(trace, Stroke::new(1.6_f32, violet)));
        p.circle_filled(end, 2.4, violet);
    }
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut used = Vec::<f32>::new();
    for (pt, ms, age) in peaks {
        if !reduce_motion && age < 0.7 {
            p.circle_filled(
                pt,
                3. + age as f32 * 6.,
                orange.gamma_multiply(0.3 * (1. - age as f32 / 0.7)),
            );
        }
        p.circle_filled(pt, 2.7, orange);
        let label_x = pt.x.clamp(area.left() + 14., area.right() - 14.);
        if used.len() < 3 && used.iter().all(|u| (label_x - u).abs() > 34.) {
            fit(
                p,
                Pos2::new(label_x, pt.y - 7.),
                Align2::CENTER_CENTER,
                30.,
                &format!("{ms:.1}"),
                style::mono(8.5),
                orange,
            );
            used.push(label_x);
        }
    }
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
    let inner = r.shrink2(Vec2::new(1.0, 3.0));
    let a = inner.min;
    let w = inner.width();
    fit(
        p,
        a + Vec2::new(0.0, 27.0),
        Align2::LEFT_CENTER,
        w * 0.15,
        &format!("#{}", ranking.rank),
        style::doto(38.0),
        tone(Color32::WHITE, Color32::from_gray(30)),
    );
    let x = w * 0.17;
    fit(
        p,
        a + Vec2::new(x, 10.0),
        Align2::LEFT_CENTER,
        w * 0.54,
        rank_label,
        style::mono(10.0),
        tone(GRAY, Color32::from_gray(74)),
    );
    fit(p,a+Vec2::new(x,33.),Align2::LEFT_CENTER,w*0.54,subtitle,style::sans(11.5),tone(GRAY,Color32::from_gray(74)));
    let badge = Rect::from_min_size(a + Vec2::new(w * 0.74, 16.0), Vec2::new(w * 0.26, 24.0));
    p.rect_stroke(badge, 12.0, Stroke::new(1.0_f32, tone(GREEN, Color32::from_rgb(0,110,85)).gamma_multiply(0.65)));
    fit(
        p,
        badge.center(),
        Align2::CENTER_CENTER,
        badge.width() - 12.0,
        top_tag,
        style::mono(10.5),
        tone(GREEN, Color32::from_rgb(0,110,85)),
    );
    segments(
        p,
        Rect::from_min_size(a + Vec2::new(0.0, 48.0), Vec2::new(w, 8.0)),
        if ranking.top_score > 0.0 {
            ranking.score / ranking.top_score
        } else {
            0.0
        },
        tone(GREEN, Color32::from_rgb(0,110,85)),
        tone(LINE, Color32::from_gray(177)),
    );
    pair(p, inner, a.y + 69.0, score_caption, top_caption, 0.69);
    res.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{leader_line}\n{score_tooltip}"))
        .clicked()
}

// Recorded values take priority. The nominal scale is not a runtime measurement.
fn render_size(profile: &serde_json::Value) -> Option<String> {
    let read = |k:&str| profile[k].as_str().filter(|v| !v.is_empty() && *v!="—");
    if let Some(base)=read("base_resolution") {return Some(base.to_owned());}
    let output=read("resolution")?;
    let (w,h)=output.split_once(['x','X','×'])?;
    let (w,h)=(w.trim().parse::<u32>().ok()?,h.trim().parse::<u32>().ok()?);
    if w==0 || h==0 {return None;}
    let mode=read("upscaling_mode")?;
    if !matches!(read("upscaling")?, "fsr"|"dlss") {return None;}
    let scale=match mode {
        "native"=>return Some(output.to_owned()),
        "ultra quality"=>0.77,
        "quality"=>0.667,
        "balanced"=>0.58,
        "performance"=>0.5,
        "ultra performance"=>0.333,
        _=>return None,
    };
    let dim=|v:u32| (v as f64*scale/16.).round()*16.;
    Some(format!("≈{:.0}×{:.0}",dim(w),dim(h)))
}

#[cfg(test)]
#[test]
fn render_size_distinguishes_recorded_estimated_and_missing_data() {
    let mut v=serde_json::json!({"resolution":"3840x2160","upscaling":"fsr","upscaling_mode":"quality"});
    assert_eq!(render_size(&v).as_deref(),Some("≈2560×1440"));
    v["upscaling"]="off".into();
    assert!(render_size(&v).is_none());
    v["base_resolution"]="1920x1080".into();
    assert_eq!(render_size(&v).as_deref(),Some("1920x1080"));
    assert!(render_size(&serde_json::Value::Null).is_none());
}

/// Position-based gradient for the worst-results view, not a new FPS threshold.
fn worst_rank_fps_color(pal: &style::Palette, index: usize, total: usize) -> Color32 {
    let stops = if pal.dark {
        [
            Color32::from_rgb(255, 83, 95),
            Color32::from_rgb(255, 153, 65),
            Color32::from_rgb(247, 216, 85),
            Color32::from_rgb(152, 226, 95),
            pal.success,
        ]
    } else {
        [
            Color32::from_rgb(180, 35, 24),
            Color32::from_rgb(174, 75, 13),
            Color32::from_rgb(133, 100, 0),
            Color32::from_rgb(77, 112, 24),
            pal.success,
        ]
    };
    let t = index.min(total.saturating_sub(1)) as f32
        / total.saturating_sub(1).max(1) as f32;
    let scaled = t * (stops.len() - 1) as f32;
    let segment = (scaled.floor() as usize).min(stops.len() - 2);
    style::mix(stops[segment], stops[segment + 1], scaled - segment as f32)
}

#[cfg(test)]
#[test]
fn worst_rank_fps_gradient_has_contrasting_endpoints_and_intermediate_steps() {
    for theme in [style::ThemeMode::Dark, style::ThemeMode::Light] {
        let pal = style::Palette::for_mode(theme).performance();
        let red = worst_rank_fps_color(&pal, 0, 5);
        assert!(red.r() > red.g() && red.r() > red.b());
        assert_eq!(worst_rank_fps_color(&pal, 0, 1), red);
        assert_eq!(worst_rank_fps_color(&pal, 4, 5), pal.success);
        assert_eq!(worst_rank_fps_color(&pal, 99, 5), pal.success);
        for index in 0..4 {
            assert_ne!(worst_rank_fps_color(&pal, index, 5),
                worst_rank_fps_color(&pal, index + 1, 5));
        }
    }
}

#[derive(Clone, Copy)]
struct RankHeader {
    result: Option<(usize, f64)>,
    color: Color32,
    ratio: Option<f64>,
    fps_color: Option<Color32>,
    note: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Benchmarks {
    dashboard: Dashboard,
    confirm_reset:bool,
    reset_result:Option<Result<usize,String>>,
    project: Option<HomeProjectCard>,
    ranking: bool,
    source: Option<(PathBuf, &'static str)>,
    pending: Option<thread::JoinHandle<Result<ranking::Board>>>,
    view: Option<RankView>,
    mode: usize,
    page: usize,
}
impl Benchmarks {
    pub(super) fn invalidate(&mut self) {
        self.source = None;
        self.view = None;
        self.pending = None;
    }
    fn load(&mut self, root: PathBuf, vendor: &'static str, project: &str) {
        if !self
            .source
            .as_ref()
            .is_some_and(|(r, v)| r == &root && *v == vendor)
        {
            self.invalidate();
            self.source = Some((root.clone(), vendor));
            match thread::Builder::new()
                .name("RunnerAuto Benchmarks".into())
                .spawn(move || ranking::Board::load(&root, vendor))
            {
                Ok(job) => self.pending = Some(job),
                Err(e) => {
                    self.view = Some(RankView {
                        board: Err(e.into()),
                        project: project.into(),
                        vendor,
                        tab: self.mode,
                        page: 0,
                    })
                }
            }
        }
        if self.pending.as_ref().is_some_and(|job| job.is_finished()) {
            let board = self
                .pending
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("RA-BENCHMARKS-LOAD")));
            self.view = Some(RankView {
                board,
                project: project.into(),
                vendor,
                tab: self.mode,
                page: self.page,
            });
        }
    }
}
impl RunnerAutoApp {
    pub(crate) fn open_benchmarks(&mut self, project: HomeProjectCard) {
        self.screen = Screen::Benchmarks;
        let b = &mut self.fps.benchmarks;
        b.dashboard=Dashboard::default();
        b.confirm_reset=false;
        b.reset_result=None;
        b.project = Some(project);
        b.ranking = false;
        b.mode = 0;
        b.page = 0;
        b.invalidate();
        self.fps.file = None;
    }
}

struct RankView {
    board: Result<ranking::Board>,
    project: String,
    vendor: &'static str,
    tab: usize,
    page: usize,
}

impl RunnerAutoApp {
    fn ranking_contents(&self, body: &mut egui::Ui, state: &mut RankView) {
        let pal = self.pal.performance();
        let Ok(board) = &state.board else {
            body.colored_label(
                pal.warning,
                self.tr(
                    "Não foi possível calcular o ranking global.",
                    "Unable to calculate the global ranking.",
                    "No se pudo calcular el ranking global.",
                ),
            );
            return;
        };
        body.spacing_mut().interact_size.y = 28.;
        body.spacing_mut().item_spacing.y = 4.;
        body.spacing_mut().button_padding.y = 4.;
        body.horizontal_wrapped(|ui| {
            for (tab, label) in [
                self.tr(
                    "Top 10 por pontuação",
                    "Top 10 by score",
                    "Top 10 por puntuación",
                ),
                self.tr("Por projeto", "By project", "Por proyecto"),
                self.tr("Piores resultados", "Lowest scores", "Peores resultados"),
            ]
            .into_iter()
            .enumerate()
            {
                if pill(ui, &pal, label, state.tab == tab, None) && state.tab != tab {
                    state.tab = tab;
                    state.page = 0;
                }
            }
        });
        if state.tab == 0 {
            if let Some(ranking) = ranking::summary(board, &state.project) {
                let ui = &mut *body;
                let subtitle = if ranking.total == 1 {
                    self.tr(
                        "1 projeto · melhor sessão",
                        "1 project · best session",
                        "1 proyecto · mejor sesión",
                    )
                    .to_owned()
                } else {
                    self.tr(
                        "{total} projetos · melhor sessão",
                        "{total} projects · best session",
                        "{total} proyectos · mejor sesión",
                    )
                    .replace("{total}", &ranking.total.to_string())
                };
                let percent = if ranking.top_score > 0.0 {
                    (ranking.score / ranking.top_score * 100.0).round() as usize
                } else {
                    0
                };
                let leader_version = ranking.leader.project_version.trim_start_matches('v');
                let leader_line = format!(
                    "{} v{} · {} · {:.1} FPS",
                    ranking.leader.project_name,
                    leader_version,
                    self.session_profile(&ranking.leader),
                    ranking.top_fps_average,
                );

                let clicked = draw_rank_card(
                    ui,
                    &ranking,
                    self.tr("RANK GLOBAL", "GLOBAL RANK", "RANK GLOBAL"),
                    &subtitle,
                    &format!("{:.2} PTS · {}%", ranking.score, percent),
                    &format!("#1 · {:.2} PTS", ranking.top_score),
                    &leader_line,
                    &if ranking.rank == 1 {
                        self.tr("LÍDER", "LEADER", "LÍDER").to_owned()
                    } else {
                        format!("{} / {}", ranking.rank, ranking.total)
                    },
                    &format!(
                        "{:.1} FPS · {}\n{}",
                        ranking.fps_average,
                        self.tr(
                            "Abrir ranking por projeto",
                            "Open project leaderboard",
                            "Abrir clasificación por proyecto"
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

                if clicked {
                    state.tab = 1;
                    state.page = 0;
                }
            }
        }
        type Entry<'a> = (Option<usize>, &'a Session, Option<(f64, bool)>);
        let mut entries: Vec<Entry<'_>> = Vec::new();
        let mut add = |idx: usize| {
            let r = &board.rows[idx];
            entries.push((
                Some(entries.len() + 1),
                &r.session,
                Some((r.score, r.used_fallback)),
            ));
        };
        match state.tab {
            0 => board.top().iter().copied().for_each(add),
            1 => {
                for (idx, r) in board.rows.iter().enumerate() {
                    if r.session.project_id == state.project {
                        add(idx);
                    }
                }
                for row in &board.excluded {
                    if row.project_id == state.project {
                        entries.push((None, row, None));
                    }
                }
            }
            _ => board.worst.iter().copied().for_each(add),
        }
        let entry_count = entries.len();
        let page_size = if state.tab == 1 {
            10
        } else {
            entries.len().max(1)
        };
        let pages = entries.len().div_ceil(page_size);
        state.page = state.page.min(pages.saturating_sub(1));
        let top_score = board
            .top()
            .first()
            .map(|&i| board.rows[i].score)
            .unwrap_or(0.);
        body.horizontal_wrapped(|ui| {
            let description = match state.tab {
                0 => self.tr(
                    "Melhor sessão de cada projeto",
                    "Best session per project",
                    "Mejor sesión por proyecto",
                ),
                1 => self.tr(
                    "Maior pontuação primeiro",
                    "Highest score first",
                    "Mayor puntuación primero",
                ),
                _ => self.tr(
                    "Pior sessão de cada projeto, da menor pontuação para a maior",
                    "Lowest session per project, lowest score first",
                    "Peor sesión por proyecto, de menor a mayor puntuación",
                ),
            };
            let caption = format!(
                "{}  |  {}  |  ≥ 30 s  |  60% FPS + 40% 1% Low",
                description.to_uppercase(),
                state.vendor
            );
            let width = if pages > 1 && ui.available_width() > 580. {
                ui.available_width() - 160.
            } else {
                ui.available_width()
            };
            let (line, _) = ui.allocate_exact_size(Vec2::new(width, 26.), egui::Sense::hover());
            self::caption(
                ui.painter(),
                (line.left_center(), Align2::LEFT_CENTER),
                width,
                &caption.to_uppercase(),
                11.,
                pal.text_secondary,
                false,
            );
            if pages > 1 {
                if ui
                    .add_enabled(state.page > 0, egui::Button::new("‹"))
                    .clicked()
                {
                    state.page -= 1;
                }
                ui.label(format!("{} / {pages}", state.page + 1));
                if ui
                    .add_enabled(state.page + 1 < pages, egui::Button::new("›"))
                    .clicked()
                {
                    state.page += 1;
                }
            }
        });
        body.add_space(14.);
        body.scope(|list| {
            list.spacing_mut().item_spacing.y = ENTRY_GAP;
            if entries.is_empty() {
                list.label(self.tr(
                    "Nenhum resultado nesta seleção.",
                    "No results for this selection.",
                    "No hay resultados para esta selección.",
                ));
            }
            for (place, row, score) in entries
                .into_iter()
                .skip(state.page * page_size)
                .take(page_size)
            {
                let accent = match (state.tab, place) {
                    (_, None) => pal.text_secondary,
                    (2, _) => pal.warning,
                    (_, Some(1)) => {
                        if pal.dark {
                            Color32::from_rgb(247, 199, 85)
                        } else {
                            Color32::from_rgb(139, 86, 0)
                        }
                    }
                    (_, Some(2)) => {
                        if pal.dark {
                            Color32::from_rgb(185, 205, 228)
                        } else {
                            Color32::from_rgb(68, 87, 110)
                        }
                    }
                    (_, Some(3)) => {
                        if pal.dark {
                            Color32::from_rgb(229, 153, 99)
                        } else {
                            Color32::from_rgb(150, 74, 24)
                        }
                    }
                    _ => pal.success,
                };
                list.push_id((&row.project_id, &row.session_id), |ui| {
                    let note = match score {
                        None => Some(self.tr(
                            "Fora do ranking · menos de 30 s ou sem FPS válido",
                            "Unranked · under 30 s or no valid FPS",
                            "Sin posición · menos de 30 s o sin FPS válidos",
                        )),
                        Some((_, true)) => Some(self.tr(
                            "Somente FPS médio",
                            "Average FPS only",
                            "Solo FPS promedio",
                        )),
                        _ => None,
                    };
                    let ratio = score
                        .filter(|_| state.tab == 0 && top_score > 0.)
                        .map(|(points, _)| points / top_score);
                    let fps_color = if state.tab == 2 {
                        place.map(|position| {
                            worst_rank_fps_color(&pal, position.saturating_sub(1), entry_count)
                        })
                    } else {
                        None
                    };
                    self.session_card(
                        ui,
                        row,
                        Some(RankHeader {
                            result: place.zip(score.map(|v| v.0)),
                            color: accent,
                            ratio,
                            fps_color,
                            note,
                        }),
                    );
                });
            }
        });
    }

    fn benchmark_history(&self, ui: &mut egui::Ui, card: HomeProjectCard) {
        let pal = self.pal.performance();
        let root = folder(&self.config);
        let page_id = ui.make_persistent_id((
            "fps-history-page",
            card.memory_filter_id(),
            &root,
            vendor(self.gpu.vendor),
        ));
        let rows = &self.fps.history;
        ui.spacing_mut().interact_size.y = 26.;
        ui.spacing_mut().button_padding.y = 4.;
        ui.spacing_mut().item_spacing.y = ENTRY_GAP;
        const PAGE_SIZE: usize = 5;
        let pages = rows.len().div_ceil(PAGE_SIZE);
        let view_id = page_id.with("ranking");
        let mut ranking = ui.data(|d| d.get_temp::<bool>(view_id).unwrap_or(false));
        let mut page = ui
            .data(|d| d.get_temp::<usize>(page_id).unwrap_or(0))
            .min(pages.saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            if pill(
                ui,
                &pal,
                self.tr("Comparar versões", "Compare versions", "Comparar versiones"),
                ranking,
                None,
            ) {
                ranking = !ranking;
            }
            if pages > 1 {
                let size = Vec2::new(ui.max_rect().width().min(270.), 32.);
                let (bar, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter()
                    .rect_stroke(bar, 16., Stroke::new(1.0_f32, pal.border_visible));
                let count = format!("{} / {}", page + 1, pages);
                for (i, (label, enabled)) in [
                    (self.tr("Anterior", "Previous", "Anterior"), page > 0),
                    (count.as_str(), false),
                    (self.tr("Avançar", "Next", "Siguiente"), page + 1 < pages),
                ]
                .into_iter()
                .enumerate()
                {
                    let w = size.x / 3.;
                    let cell = Rect::from_min_size(
                        bar.min + Vec2::new(w * i as f32, 0.),
                        Vec2::new(w, 32.),
                    );
                    if i > 0 {
                        vertical(ui.painter(), cell, pal.border_visible);
                    }
                    let mut color = if enabled || i == 1 {
                        pal.text_primary
                    } else {
                        pal.text_primary.gamma_multiply(0.4)
                    };
                    if enabled {
                        let response = ui
                            .interact(cell, page_id.with(i), egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.hovered() {
                            color = pal.success;
                        }
                        if response.clicked() {
                            if i == 0 {
                                page -= 1;
                            } else {
                                page += 1;
                            }
                        }
                    }
                    fit(
                        ui.painter(),
                        cell.center(),
                        Align2::CENTER_CENTER,
                        w - 12.,
                        &label.to_uppercase(),
                        style::mono(11.),
                        color,
                    );
                }
            }
        });
        ui.data_mut(|d| {
            d.insert_temp(page_id, page);
            d.insert_temp(view_id, ranking);
        });

        ui.add_space(12.);
        if ranking {
            if !self.compare_sessions(ui, rows) {
                ui.small(self.tr(
                    "Nenhuma versão comparável com a mesma configuração.",
                    "No comparable versions with matching settings.",
                    "No hay versiones comparables con la misma configuración.",
                ));
            }
            ui.add_space(6.);
        }
        if rows.is_empty() {
            ui.small(self.tr(
                "Sem sessões registradas.",
                "No saved sessions.",
                "Sin sesiones registradas.",
            ));
        }
        for session in rows.iter().rev().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            self.history_card(ui, session);
        }
    }

    fn compare_sessions(&self, ui: &mut egui::Ui, rows: &[Session]) -> bool {
        let Some(last) = rows.iter().rev().find(|r| r.capture_status == "completed") else {
            return false;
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
            return false;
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
            return false;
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
        true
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

    fn metrics_band(&self, ui: &mut egui::Ui, s: &Session, rank_fps_color: Option<Color32>) {
        let pal = self.pal.performance();
        let m = &s.metrics;
        let blue = if pal.dark {
            style::METRIC_BLUE
        } else {
            Color32::from_rgb(20, 100, 200)
        };
        let purple = if pal.dark {
            style::METRIC_PURPLE
        } else {
            Color32::from_rgb(112, 62, 205)
        };
        let cells = [
            (
                self.tr("FPS médio", "Average FPS", "FPS promedio"),
                m.fps_average,
                "FPS",
                rank_fps_color.unwrap_or(pal.success),
                1,
            ),
            (
                self.tr("FPS máximo", "Max FPS", "FPS máximo"),
                m.fps_max,
                "FPS",
                rank_fps_color.unwrap_or(pal.success),
                1,
            ),
            ("1% Low", m.fps_1_percent_low, "FPS", rank_fps_color.unwrap_or(blue), 1),
            (
                self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                m.frametime_average_ms,
                "ms",
                purple,
                2,
            ),
            (
                self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"),
                m.vram_peak_mb.map(|v| v / 1024.),
                "GiB",
                purple,
                1,
            ),
            (
                self.tr("RAM máxima", "Peak RAM", "RAM máxima"),
                m.ram_peak_mb.map(|v| v / 1024.),
                "GiB",
                blue,
                1,
            ),
        ];

        let band = block(ui, METRICS_HEIGHT);
        let p = ui.painter();
        p.rect_filled(band, 0., pal.surface_raised);
        for (i, (label, value, unit, color, decimals)) in cells.into_iter().enumerate() {
            let edge = |n: usize| {
                band.left()
                    + band.width()
                        * if n <= 3 {
                            n as f32 * 0.2
                        } else {
                            0.6 + (n - 3) as f32 * (0.4 / 3.)
                        }
            };
            let cell = Rect::from_min_max(
                Pos2::new(edge(i), band.top()),
                Pos2::new(edge(i + 1), band.bottom()),
            );
            if i > 0 {
                vertical(p, cell, pal.border_visible);
            }
            let inner = cell.shrink2(Vec2::new((cell.width() * 0.07).min(12.), 0.));
            caption(p, (inner.min + Vec2::new(0., 14.), Align2::LEFT_CENTER),
                inner.width(), &label.to_uppercase(), 10., pal.text_secondary, false);
            let at = inner.min + Vec2::new(0., if i<3 {38.} else {36.});
            let Some(v) = value else {
                fit(
                    p,
                    at,
                    Align2::LEFT_CENTER,
                    inner.width(),
                    "—",
                    style::mono(20.),
                    pal.text_disabled,
                );
                continue;
            };
            let size = if i < 3 {
                (inner.width() * 0.17).clamp(20., 30.)
            } else {
                17.
            };
            let layout = |scale: f32| {
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_rows = 1;
                let font = if i < 3 {
                    style::doto(size * scale)
                } else {
                    style::mono(size * scale)
                };
                job.append(
                    &format!("{v:.decimals$}"),
                    0.,
                    egui::TextFormat::simple(font, color),
                );
                job.append(
                    &format!(" {unit}"),
                    0.,
                    egui::TextFormat::simple(style::mono(11. * scale), pal.text_secondary),
                );
                p.layout_job(job)
            };
            let mut text = layout(1.);
            let mut scale = 1.;
            for _ in 0..2 {
                if text.size().x <= inner.width() - 1. { break; }
                scale *= (inner.width() - 2.).max(1.) / text.size().x;
                text = layout(scale);
            }
            style::emphasized_galley(p, at - Vec2::new(0., text.size().y * 0.5), text, color);
        }
    }

    fn history_card(&self, ui: &mut egui::Ui, s: &Session) -> egui::Rect {
        self.session_card(ui, s, None)
    }

    fn session_card(&self, ui: &mut egui::Ui, s: &Session, rank: Option<RankHeader>) -> Rect {
        let pal = self.pal.performance();
        Frame::none().fill(pal.surface).stroke(Stroke::new(1.0_f32, pal.border)).rounding(12.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            let get = |key: &str| s.profile[key].as_str().filter(|v| !v.is_empty() && *v != "—");
            let tech = |key: &str| {
                let name = get(key)?;
                let mut text = if name.eq_ignore_ascii_case("xess") {"XeSS".to_owned()} else {name.to_ascii_uppercase()};
                if let Some(version) = get(&name.to_ascii_lowercase()) {
                    text.push(' ');
                    text.push_str(version);
                }
                Some(text)
            };
            let join = |parts: &[Option<String>]| {
                let line = parts.iter().flatten().cloned().collect::<Vec<_>>().join(" · ");
                if line.is_empty() { "—".to_owned() } else { line }
            };
            let cap = |x: Option<f64>| x.map(|v|format!("{:.1} GiB",v/1024.)).unwrap_or_else(||"—".into());
            let groups = [
                [
                    format!("{} · {}", s.project_name, s.project_version),
                    format!("{}  ·  {} min {:02} s", s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M"),
                        s.duration_seconds / 60, s.duration_seconds % 60),
                    format!("{}  ·  {}", self.session_profile(s), self.session_status(s)),
                ],
                [
                    format!("CPU  {}", get("cpu").unwrap_or("—")),
                    s.gpu.as_deref().unwrap_or("—").to_owned(),
                    format!("VRAM  {}  ·  RAM  {}", cap(s.metrics.vram_total_mb), cap(s.metrics.ram_total_mb)),
                ],
                [
                    format!("{} {}  ·  {} {}",
                        self.tr("Base","Base","Base"),
                        render_size(&s.profile).as_deref().unwrap_or("—"),
                        self.tr("Saída","Output","Salida"),get("resolution").unwrap_or("—")),
                    format!("Upscaling  {}  ·  {} {}", tech("upscaling").unwrap_or_else(||"—".into()),
                        self.tr("Modo","Mode","Modo"),get("upscaling_mode").unwrap_or("—")),
                    join(&[Some(format!("FG  {}  {}",tech("frame_generator").unwrap_or_else(||"—".into()),get("frame_generation").unwrap_or("—"))),
                        get("fps_limit").map(|v|format!("{v} FPS"))]),
                ],
            ];
            let status = if s.capture_status == "completed" { pal.success } else { pal.warning };
            let narrow = ui.available_width() < 680.;
            let note = rank.and_then(|header| header.note);
            let head = block(ui, if narrow && rank.is_none() { 76. } else if note.is_some() { 60. } else { ENTRY_HEADER });
            let p = ui.painter();
            let corners = egui::Rounding { nw:12., ne:12., ..Default::default() };
            p.rect_filled(head, corners, pal.bg);
            p.line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0_f32,pal.border_visible));
            let inner = head.shrink2(Vec2::new(12., 0.));
            if let Some(header) = rank {
                let width = inner.width();
                let at = inner.min + Vec2::new(0.,20.);
                if let Some((place,points)) = header.result {
                    let badge = (width*0.18).min(54.);
                    let score_width = (width*0.38).min(110.);
                    let bar_width = if header.ratio.is_some() && width>=620. { 216. } else { 0. };
                    fit(p,at,Align2::LEFT_CENTER,badge-4.,&format!("#{place}"),style::doto(24.),header.color);
                    fit(p,at+Vec2::new(badge,0.),Align2::LEFT_CENTER,width-badge-score_width-bar_width-8.,
                        &s.project_name,style::sans_medium(17.),pal.text_display);
                    if let Some(ratio) = header.ratio.filter(|_| bar_width>0.) {
                        let bar = Rect::from_min_size(at+Vec2::new(width-score_width-bar_width,-4.),Vec2::new(200.,8.));
                        segments(p,bar,ratio,header.color,pal.segment_empty);
                    }
                    caption(p,(at+Vec2::new(width,0.),Align2::RIGHT_CENTER),score_width,&format!("{points:.2} PTS"),18.,header.color,true);
                } else {
                    fit(p,at,Align2::LEFT_CENTER,width,&s.project_name,style::sans_medium(17.),pal.text_display);
                }
                if let Some(note) = note {
                    fit(p,at+Vec2::new(0.,24.),Align2::LEFT_CENTER,width,note,style::sans(12.),pal.text_secondary);
                }
            } else {
                let [name, date, label] = &groups[0];
                let width = inner.width();
                let date_start = (p.layout_no_wrap(name.clone(),style::sans_medium(17.),pal.text_display).size().x+12.).min(width*0.35);
                let row = |y| inner.left_top() + Vec2::new(0., y);
                fit(p, row(if narrow {14.} else {20.}), Align2::LEFT_CENTER, if narrow {width} else {width*0.34},
                    name, style::sans_medium(17.), pal.text_display);
                fit(p, if narrow {row(34.)} else {row(20.)+Vec2::new(date_start,0.)},
                    Align2::LEFT_CENTER, if narrow {width} else {width*0.65-date_start}, date, style::sans(12.), pal.text_secondary);
                let w = (p.layout_no_wrap(label.to_uppercase(),style::mono(11.),status).size().x+24.)
                    .min(if narrow { width } else {width*0.34});
                let badge = Rect::from_min_size(if narrow {row(48.)} else {row(9.)+Vec2::new(width-w,0.)}, Vec2::new(w,22.));
                p.rect_stroke(badge, 11., Stroke::new(1.0_f32,status));
                fit(p,badge.center(),Align2::CENTER_CENTER,w-12.,&label.to_uppercase(),style::mono(11.),status);
            }
            if rank.is_none() { self.metrics_band(ui,s,None); }
            let first = usize::from(rank.is_none());
            let count = 3-first;
            let stack = ui.available_width() < 900.;
            let h = if first == 1 && !stack { HISTORY_DETAILS } else { 89. };
            let zone = block(ui, if stack { h * count as f32 } else { h });
            let w = if stack {zone.width()} else {zone.width()/count as f32};
            // All three supported translations put the noun last in this existing caption.
            let caption = self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN");
            let session_label = caption.split_whitespace().next_back().unwrap_or(caption);
            let titles = [session_label, self.tr("Hardware","Hardware","Hardware"),"Render"];
            for idx in first..3 {
                let offset = (idx-first) as f32;
                let start = zone.min + if stack {Vec2::new(0.,offset*h)} else {Vec2::new(w*offset,0.)};
                let col = Rect::from_min_size(start,Vec2::new(w,h));
                let p = ui.painter();
                if idx > first && !stack { vertical(p,col,pal.border_visible); }
                let line = |y: f32, text: &str, font, color| {
                    fit(p,start+Vec2::new(12.,y),Align2::LEFT_CENTER,w-24.,text,font,color);
                };
                let [title, detail, info] = &groups[idx];
                self::caption(p,(start+Vec2::new(12.,15.),Align2::LEFT_CENTER),w-24.,&titles[idx].to_uppercase(),10.,pal.text_secondary,false);
                line(36., title,style::sans_medium(14.),pal.text_display);
                if first == 1 && !stack {
                    line(55.,&format!("{detail} · {info}"),style::sans(11.5),pal.text_secondary);
                } else {
                    line(55.,detail,style::sans(11.5),pal.text_secondary);
                    line(73.,info,style::sans(11.5),if idx==0 {status} else {pal.text_secondary});
                }
                if idx==2 {
                    let header = ui.interact(Rect::from_min_size(start,Vec2::new(w,46.)),ui.next_auto_id().with(("base",&s.session_id)),egui::Sense::hover());
                    header.on_hover_text(self.tr("Resolução base e saída configurada. ≈ indica uma estimativa pela escala do modo. — indica dado indisponível.",
                        "Base and configured output resolution. ≈ indicates a mode-based estimate. — indicates unavailable data.",
                        "Resolución base y salida configurada. ≈ indica una estimación según el modo. — indica un dato no disponible."));

                    let info_label = ui.interact(Rect::from_min_max(start+Vec2::new(0.,46.),col.max),ui.next_auto_id().with(("fg",&s.session_id)),egui::Sense::hover());
                    info_label.on_hover_text(self.tr("Gerador de quadros · Multiplicador · Limite de FPS","Frame generator · Multiplier · FPS limit","Generador de fotogramas · Multiplicador · Límite de FPS"));
                }
            }
            if let Some(header) = rank { self.metrics_band(ui,s,header.fps_color); }
            if let Some(files) = s.profile["modules"].as_array().filter(|m| !m.is_empty()) {
                egui::CollapsingHeader::new(self.tr("DLLs carregadas · Versão do arquivo", "Loaded DLLs · File version", "DLL cargadas · Versión del archivo"))
                    .id_salt(&s.session_id).show(ui, |ui| {
                        for file in files.iter().filter_map(|v|v.as_str()) { ui.label(file); }
                    });
            }
        }).response.rect
    }

    pub(crate) fn draw_fps(&mut self, ui: &mut egui::Ui) {
        self.monitor_frame(ui, cfg!(any(windows,target_os="linux")));
    }

    pub(crate) fn profile_recap(&mut self, ui: &mut egui::Ui) {
        if let Some(s) = self
            .fps
            .history
            .last()
            .filter(|s| s.project_id == self.selected_home_project.memory_filter_id())
        {
            let pal = self.pal.performance();
            ui.add_space(6.);
            let bold = |p: &egui::Painter, at: Pos2, anchor: Align2, w: f32, text: &str| {
                let mut font = style::mono(11.);
                let measured = p
                    .layout_no_wrap(text.to_owned(), font.clone(), pal.text_display)
                    .size()
                    .x;
                if measured > w {
                    font.size *= (w - 1.).max(1.) / measured;
                }
                let galley = p.layout_no_wrap(text.to_owned(), font, pal.text_display);
                let rect = anchor.anchor_size(at, galley.size());
                style::emphasized_galley(p, rect.min, galley, pal.text_display);
            };
            let header = block(ui, 22.);
            let painter = ui.painter();
            bold(
                painter,
                header.left_center(),
                Align2::LEFT_CENTER,
                header.width() * 0.49,
                self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN"),
            );
            let project = format!(
                "{} · v{}",
                s.project_name,
                s.project_version.trim_start_matches('v')
            );
            fit(
                painter,
                header.right_center(),
                Align2::RIGHT_CENTER,
                header.width() * 0.49,
                &project,
                style::sans_medium(12.),
                pal.text_primary,
            );
            ui.add_space(6.);
            let row = block(ui, 62.);
            let width = (row.width() - 16.) / 3.;
            let metrics = [
                (
                    self.tr("FPS médio", "Average FPS", "FPS promedio"),
                    s.metrics.fps_average,
                    1,
                    "",
                ),
                ("1% Low", s.metrics.fps_1_percent_low, 1, ""),
                (
                    self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                    s.metrics.frametime_average_ms,
                    2,
                    " ms",
                ),
            ];
            for (i, (label, value, digits, unit)) in metrics.into_iter().enumerate() {
                let tile = Rect::from_min_size(
                    row.min + Vec2::new(i as f32 * (width + 8.), 0.),
                    Vec2::new(width, 62.),
                );
                let paint = ui.painter();
                if i > 0 {
                    vertical(paint, tile, pal.border_visible);
                }
                bold(
                    paint,
                    tile.min + Vec2::new(8., 5.),
                    Align2::LEFT_TOP,
                    width - 12.,
                    &label.to_uppercase(),
                );
                let text = value
                    .map(|v| format!("{v:.digits$}"))
                    .unwrap_or_else(|| "—".into());
                fit(
                    paint,
                    tile.min + Vec2::new(8., 20.),
                    Align2::LEFT_TOP,
                    width - 12.,
                    &text,
                    if value.is_some() {
                        style::doto(22.)
                    } else {
                        style::mono(18.)
                    },
                    pal.success,
                );
                if !unit.is_empty() && value.is_some() {
                    fit(
                        paint,
                        tile.min + Vec2::new(8., 46.),
                        Align2::LEFT_TOP,
                        width - 12.,
                        unit.trim(),
                        style::mono(10.),
                        pal.text_display,
                    );
                }
            }
            ui.add_space(3.);
            let foot = block(ui, 20.);
            let duration = format!(
                "{} min {:02} s",
                s.duration_seconds / 60,
                s.duration_seconds % 60
            );
            bold(
                ui.painter(),
                foot.left_center(),
                Align2::LEFT_CENTER,
                foot.width() * 0.63,
                &self.session_profile(s).to_uppercase(),
            );
            bold(
                ui.painter(),
                foot.right_center(),
                Align2::RIGHT_CENTER,
                foot.width() * 0.36,
                &duration.to_uppercase(),
            );
        }
    }

    fn monitor_frame(&mut self, ui: &mut egui::Ui, available: bool) {
        HUD.with(|v| {
            v.set((
                self.pal.dark,
                if self.config.monitor.enabled { 1. } else { 0. },
            ))
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            self.draw_monitor_content(ui, available);
        });
    }

    fn draw_monitor_content(&mut self, ui: &mut egui::Ui, available: bool) {
        let pal = self.pal.performance();
        let card = self.selected_home_project;
        let root = folder(&self.config);
        let panel_start_y = ui.cursor().min.y;
        let panel_left = ui.max_rect().left();
        let panel_right = ui.max_rect().right();
        self.fps.drain();
        self.fps.poll(storage::path(
            &root,
            vendor(self.gpu.vendor),
            card.memory_filter_id(),
        ));
        let mut p = self.config.monitor;
        style::card_frame(&pal).fill(pal.surface_raised).stroke(Stroke::new(1.0_f32,pal.border)).rounding(egui::Rounding::same(12.)).inner_margin(egui::Margin::same(8.)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let header = block(ui, 28.0);
        fit(
            ui.painter(),
            header.left_center(),
            Align2::LEFT_CENTER,
            header.width() - 34.0,
            self.tr("MONITORAMENTO", "PERFORMANCE MONITOR", "MONITORIZACIÓN"),
            style::mono(11.0),
            tone(GRAY, Color32::from_gray(74)),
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
        let row = block(ui, 28.0);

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
            .rect_filled(switch, 11.0, if enabled { pal.success } else { tone(LINE, Color32::from_gray(177)) });
        ui.painter().circle_filled(
            switch.center() + Vec2::new(if enabled { 9.0 } else { -9.0 }, 0.0),
            8.0,
            if !pal.dark {Color32::WHITE} else if enabled { Color32::BLACK } else { GRAY },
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
            tone(Color32::from_gray(232), Color32::from_gray(35)),
        );
        ui.add_space(4.0);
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
                #[cfg(target_os="linux")]
                ui.small(self.tr("MangoHud · Vulkan. Ative antes de jogar. O histórico requer amostras de quadros.","MangoHud · Vulkan. Enable before launching. History requires frame samples.","MangoHud · Vulkan. Activa antes de jugar. El historial requiere muestras de fotogramas."));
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
            } else if cfg!(target_os="linux") {
                self.tr("Sem quadros. Verifique o MangoHud no ambiente do jogo. No PengVIn, use Reparar dependências.","No frames. Check MangoHud in the game environment. For PengVIn, use Repair dependencies.","Sin cuadros. Revisa MangoHud en el entorno del juego. En PengVIn, usa Reparar dependencias.").into()
            } else {
                self.tr(
                    "Falha no monitor. Confira os arquivos e as permissões ETW.",
                    "Monitor failed. Check files and ETW permissions.",
                    "Error del monitor. Comprueba los archivos y permisos ETW.",
                )
                .to_owned()
            };
            let notice_top=ui.cursor().top();
            if self.config.infinite_carousel && ui.ctx().screen_rect().height()<820. {
                let r=block(ui,36.);
                fit(ui.painter(),r.center(),Align2::CENTER_CENTER,r.width()-8.,&message,style::sans(12.),pal.text_secondary);
            }else{placeholder(ui, None, &message);}
            if available && p.enabled {
                if let Some(Event::Error(detail)) = &self.fps.notice {
                    let rect=Rect::from_min_max(Pos2::new(ui.min_rect().left(),notice_top),ui.min_rect().right_bottom());
                    ui.interact(rect,ui.id().with("monitor-error-detail"),egui::Sense::hover()).on_hover_text(detail);
                }
            }
        } else {
            let active = live.is_some();
            let session = if let Some((session, current_fps)) = live {
                let inner = draw_live_strip(ui, *current_fps, self.tr("AO VIVO", "LIVE", "EN VIVO"));
                draw_frametime(ui,inner,&self.fps.frametimes,frame_budget(&session.profile),self.config.reduce_motion);
                let raw=self.fps.live_samples.iter().map(|v|v.1);
                let range=raw.clone().reduce(f64::min).zip(raw.reduce(f64::max));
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
                ui.add_space(4.0);
                self.fps.history.last()
            };
            ui.add_space(3.0);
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
            ui.add_space(3.0);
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
                style::mono(11.),
                tone(GRAY, Color32::from_gray(74)),
            );
        }
        });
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
    // PresentMon controls belong to the Windows panel.
    app.config.platform = TargetOs::Windows;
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
fn layout_session() -> Session {
    Session {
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
            "cpu": "13th Gen Intel(R) Core(TM) i5-13400F", "fps_limit": "60", "upscaling_mode": "native",
            "upscaling": "fsr", "frame_generator": "xess", "frame_generation": "2x"
        }),
        process_id: 1, capture_source: "PresentMon / ETW".into(),
        capture_status: "completed".into(), duration_seconds: 149,
        metrics: metrics::Metrics {
            fps_average: Some(66.1), fps_max: Some(96.), fps_1_percent_low: Some(18.8),
            frametime_average_ms: Some(17.42), vram_peak_mb: Some(10.8 * 1024.),
            ram_peak_mb: Some(12.4 * 1024.), ..Default::default()
        },
    }
}

#[cfg(test)]
#[test]
fn history_cards_keep_all_metrics_inside_their_dynamic_height() {
    let d = tempfile::tempdir().unwrap();
    let session = layout_session();
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [260., 360., 560., 899., 920., 1024., 1088., 1280., 1920.] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
                theme, install_root: d.path().to_owned(), ..Default::default()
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
                assert_eq!(shape.galley.rows.len(), 1);
                let bounds = egui::Rect::from_min_size(shape.pos, shape.galley.size());
                assert!(rect.expand(1.).contains_rect(bounds), "{needle} {width} {locale:?} {bounds:?} outside {rect:?}");
            }
            assert!(rect.width() <= width);
            if width >= 1024. { assert!(rect.height() <= 178., "{rect:?}"); }
            if matches!(width as i32, 1088 | 1280 | 1920) {
                app.fps.file = Some(storage::path(&folder(&app.config), vendor(app.gpu.vendor),
                    app.selected_home_project.memory_filter_id()));
                app.fps.history = vec![session.clone(); 7];
                app.fps.loading=false;
                let (height, expected) = match width as i32 {
                    1280 => (720., 3),
                    1920 => (1080., 5),
                    _ => (468., 2),
                };
                let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
                let frame = || ctx.run(egui::RawInput {
                    screen_rect: Some(screen), ..Default::default()
                }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.benchmark_history(ui,app.selected_home_project));
                });
                // Measure the inline page after fonts settle.
                frame();
                frame();
                let out = frame();
                for needle in ["66.1 FPS", "96.0 FPS", "18.8 FPS", "17.42 ms", "10.8 GiB", "12.4 GiB"] {
                    let visible_rows = out.shapes.iter().filter_map(|item| {
                        let egui::Shape::Text(t) = &item.shape else { return None };
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        (t.galley.job.text == needle && screen.intersect(item.clip_rect).contains_rect(bounds))
                            .then_some(bounds.top().round() as i32)
                    }).collect::<std::collections::BTreeSet<_>>();
                    let visible = visible_rows.len();
                    assert!(visible >= expected, "{theme:?} {locale:?} {width} {needle}: {visible} fully visible");
                }
                let mut view=RankView {
                    board:Ok(ranking::Board {
                        rows:vec![ranking::ScoredSession{session:session.clone(),score:47.18,used_fallback:false}],
                        best:vec![0],worst:vec![0],excluded:vec![],
                    }),
                    vendor:"AMD",project:session.project_id.clone(),tab:0,page:0
                };
                for tab in 0..3 {
                    view.tab=tab;
                    let mut frame=|| ctx.run(egui::RawInput {screen_rect:Some(screen),..Default::default()},|ctx|{
                        egui::CentralPanel::default().show(ctx,|ui|app.ranking_contents(ui,&mut view));
                    });
                    frame();frame();
                    let output=frame();
                    for needle in ["47.18 PTS","66.1 FPS","96.0 FPS","18.8 FPS","17.42 ms","10.8 GiB","12.4 GiB","XeSS","3840x2160"] {
                        assert!(output.shapes.iter().any(|item| matches!(&item.shape,egui::Shape::Text(t)
                            if t.galley.job.text.contains(needle) && screen.intersect(item.clip_rect)
                                .contains_rect(Rect::from_min_size(t.pos,t.galley.size())))),"{locale:?} {tab} {needle}");
                    }
                }
            }
        }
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
            "cpu": "13th Gen Intel(R) Core(TM) i5-13400F", "fps_limit": "60", "upscaling_mode": "native",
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
            frametime_tail_ms: Vec::new(),
            vram_peak_mb: Some(10.8 * 1024.),
            ram_peak_mb: Some(12.4 * 1024.),
            intervals: 500,
            ram_total_mb: Some(31.8 * 1024.),
            vram_total_mb: Some(15.8 * 1024.),
        },
    };

    for theme in [ThemeMode::Dark, ThemeMode::Light] {
    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [300., 356., 372.] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(
                &ctx,
                UserConfig {
                    theme, install_root: d.path().into(),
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
                        app.fps.frametimes.push_back((now-Duration::from_millis((60-i)*500),if i%13==0 {31.4} else {10.}));
                        app.fps
                            .live_samples
                            .push_back((now - std::time::Duration::from_millis((60 - i) * 500), v));
                    }
                }
                app.config.monitor.enabled = state != "off";
                app.config.reduce_motion = true;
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
                let mut blurred_metric=false;
                for shape in &out.shapes {
                    let content=match &shape.shape {
                        egui::Shape::Vec(layers) if layers.len()==9 && layers.iter().all(|l|matches!(l,egui::Shape::Text(_)))=>{
                            let center=layers.last().unwrap();
                            if let egui::Shape::Text(t)=center {
                                if t.galley.text()=="17.58" {blurred_metric=t.opacity_factor<0.5;}
                            }
                            center
                        }
                        other=>other
                    };
                    if let egui::Shape::Text(t) = content {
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
                    assert!(!blurred_metric, "paused metrics must remain sharp");
                    assert!(texts.iter().any(|(_, msg)| *msg == "17.58"));
                }
                heights.push(rect.height());
            }
            eprintln!("{locale:?} {width} {heights:?}");
            assert_eq!(heights[0], heights[1]);
            assert!(heights[3] >= heights[1] && heights[2] > heights[0]);
        }
    }
    }
}

#[cfg(test)]
#[test]
fn home_panels_share_geometry_without_benchmark_buttons() {
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [1000., 1280., 1920.] {
            let d = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(
                &ctx,
                UserConfig {
                    theme, install_root: d.path().into(),
                    ..Default::default()
                },
                false,
            );
            // PresentMon controls belong to the Windows panel.
            app.config.platform = TargetOs::Windows;
            app.locale = locale;
            let project = app.selected_home_project;
            app.disk_project = Some(project);
            app.disk = Some(Default::default());
            app.fps.file = Some(storage::path(
                &folder(&app.config),
                vendor(app.gpu.vendor),
                project.memory_filter_id(),
            ));
            let mut saved = layout_session();
            saved.project_id = project.memory_filter_id().to_owned();
            app.fps.history.push(saved);
            let label = app
                .tr(
                    "Histórico de desempenho",
                    "Performance history",
                    "Historial de rendimiento",
                )
                .to_uppercase();
            let surface = app.pal.surface;
            let mut draw = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 1080.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(Frame::none())
                            .show(ctx, |ui| app.draw_home_panels(ui));
                    },
                )
            };
            draw(vec![]);
            draw(vec![]);
            let out = draw(vec![]);
            let cards: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    egui::Shape::Rect(r) if r.fill == surface && r.rect.height() > 200. => {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(cards.len(), 3, "{locale:?} {width} {cards:?}");
            for card in &cards {
                assert!(
                    (card.width() - (width - 16.) / 3.).abs() < 1.,
                    "{width} {cards:?}"
                );
                assert!(
                    (card.height() - cards[0].height()).abs() < 1.,
                    "{width} {cards:?}"
                );
            }
            let mut hits = vec![];
            for item in &out.shapes {
                if let egui::Shape::Text(t) = &item.shape {
                    let text = t.galley.text().to_uppercase();
                    assert!(!["VER HISTÓRICO", "VIEW HISTORY", "VER HISTORIAL"]
                        .contains(&text.as_str()));
                    if text == label {
                        assert_eq!(t.galley.rows.len(), 1);
                        hits.push(t.pos + t.galley.size() * 0.5);
                    }
                }
            }
            assert!(hits.is_empty());
            let rank=app.tr("Ranking","Leaderboard","Clasificación").to_uppercase();
            assert!(!out.shapes.iter().any(|item|matches!(&item.shape,egui::Shape::Text(t) if t.galley.text().to_uppercase()==rank || t.galley.text().contains("RANK GLOBAL"))));
        }
    }
    }
}
#[cfg(test)]
#[test]
fn benchmarks_navigation_preserves_sessions() {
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
    app.locale = UiLocale::PtBr;
    app.gpu.vendor = GpuVendor::Amd;
    app.selected_home_project = HomeProjectCard::Vodka;
    app.screen = Screen::Installed;
    for job in app.fps.jobs.drain(..) {
        job.join().unwrap();
    }
    app.fps.drain();
    let root = folder(&app.config);
    let mut session = layout_session();
    session.project_id = app.selected_home_project.memory_filter_id().into();
    storage::commit(&root, &session, 100).unwrap();
    let path = storage::path(&root, "AMD", &session.project_id);
    let before = std::fs::read(&path).unwrap();
    let mut frame = |events| {
        let out = ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1240., 850.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| app.draw_header_navigation(ui, false));
                    if app.screen == Screen::Benchmarks {
                        app.draw_benchmarks(ui);
                    }
                });
            },
        );
        out.shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape {
                    Some((
                        t.galley.text().to_uppercase(),
                        t.pos + t.galley.size() * 0.5,
                    ))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    for (button, expected) in [
        ("BENCHMARKS", "MELHOR"),
        ("HISTÓRICO","1% LOW"),
        ("COMPARAR","SÃO NECESSÁRIAS DUAS SESSÕES."),
        ("RANKING","66.1"),
    ] {
        let labels = frame(vec![]);
        let pos = labels
            .iter()
            .find(|(t, _)| t == button)
            .unwrap_or_else(|| panic!("{button}: {labels:?}"))
            .1;
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        let start = Instant::now();
        loop {
            let labels = frame(vec![]);
            if labels.iter().any(|(t, _)| t == expected) {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "{button}: {labels:?}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(app.screen == Screen::Benchmarks && !app.fps.benchmarks.ranking);
    assert_eq!(before, std::fs::read(path).unwrap());
}





