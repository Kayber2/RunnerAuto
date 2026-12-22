//! Home carousel: stage with blurred art, info column, project ring and segment bar.
use super::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Key, Pos2, Rect, Sense, Shape, Ui};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

const STAGE_H: f32 = 400.;
const FLOW_LEFT: f32 = 380.;
const NARROW: f32 = 860.;
const BEAM_SECS: f64 = 3.6;

pub(super) type Cards = arrayvec::ArrayVec<HomeProjectCard, { HomeProjectCard::ALL.len() }>;
pub(super) fn interval() -> f32 {
    2.8
}
fn wrap(x: f32, n: usize) -> f32 {
    if n <= 2 {
        return x;
    }
    let size = n as f32;
    (x + size / 2.).rem_euclid(size) - size / 2.
}
fn bounded(x: f32, n: usize) -> f32 {
    if n <= 2 {
        x.clamp(0., n.saturating_sub(1) as f32)
    } else {
        x
    }
}
fn index(x: f32, n: usize) -> usize {
    bounded(x.round(), n).rem_euclid(n.max(1) as f32) as usize
}
fn snap(x: f32, velocity: f32, n: usize) -> f32 {
    bounded((x + (velocity * 0.18).clamp(-4., 4.)).round(), n)
}
fn slot(d: f32) -> (f32, f32) {
    let a = d.abs();
    (
        (1. - 0.2 * a).max(0.).powi(2),
        1. - 0.55 * (a * 80. / 180.).min(1.),
    )
}
fn retained(cards: &[HomeProjectCard], card: HomeProjectCard) -> usize {
    cards.iter().position(|c| *c == card).unwrap_or(0)
}
fn autoplay(n: usize, on: bool, quiet: bool, paused: bool) -> bool {
    n > 2 && on && !quiet && !paused
}
struct Tween {
    from: f32,
    start: f64,
    secs: f64,
    moving: bool,
}
fn glide_secs(distance: f32) -> f64 {
    (620. + 120. * distance as f64).min(1200.) / 1000.
}
fn ease(t: f32, moving: bool) -> f32 {
    if moving {
        1. - (1. - t).powi(3)
    } else if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}
fn decelerate(pos: f32, target: f32, dt: f32) -> f32 {
    pos + (target - pos) * (1. - (-dt.clamp(0., 0.05) / 0.17).exp())
}
/// CSS `cubic-bezier(x1, y1, x2, y2)` evaluated at time `x`.
fn bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let at = |t: f32, a: f32, b: f32| {
        3. * (1. - t) * (1. - t) * t * a + 3. * (1. - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if at(mid, x1, x2) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at((lo + hi) / 2., y1, y2)
}
/// Project owner, only for hosts where the path names it reliably.
pub(super) fn author(repository_url: &str) -> Option<String> {
    let url = url::Url::parse(repository_url).ok()?;
    let host = url.host_str()?;
    let parts: Vec<&str> = url.path_segments()?.filter(|p| !p.is_empty()).collect();
    let owner = match (host, parts.as_slice()) {
        ("github.com", [owner, _, ..]) => *owner,
        ("git.gtahub.st", ["github", mirror, ..]) => mirror.split_once("--")?.0,
        ("git.gtahub.st", [owner, _, ..]) if *owner != "github" => *owner,
        _ => return None,
    };
    (!owner.is_empty()).then(|| owner.to_owned())
}

/// Best FPS per project, read from the monitor history off the UI thread.
#[derive(Default)]
struct Best {
    revision: u64,
    cache: HashMap<std::path::PathBuf, Option<f64>>,
    channel: Option<(mpsc::Sender<Loaded>, mpsc::Receiver<Loaded>)>,
}
type Loaded = (std::path::PathBuf, Option<f64>);
impl Best {
    fn get(&mut self, ctx: &egui::Context, revision: u64, file: std::path::PathBuf) -> Option<f64> {
        if self.revision != revision {
            // A new channel also discards results of loads started before the change.
            self.revision = revision;
            self.cache.clear();
            self.channel = None;
        }
        let (tx, rx) = self.channel.get_or_insert_with(mpsc::channel);
        while let Ok((path, value)) = rx.try_recv() {
            self.cache.insert(path, value);
        }
        if let Some(value) = self.cache.get(&file) {
            return *value;
        }
        self.cache.insert(file.clone(), None);
        let (tx, ctx) = (tx.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("RunnerAuto best FPS".into()).spawn(move || {
            let value = crate::monitor::best_fps(&file);
            let _ = tx.send((file, value));
            ctx.request_repaint();
        });
        None
    }
}

#[derive(Default)]
pub(super) struct State {
    pub blocked: bool,
    anchor: Option<HomeProjectCard>,
    pos: f32,
    target: f32,
    tween: Option<Tween>,
    drag: Option<Drag>,
    dragged: bool,
    wheel: Option<f64>,
    next: Option<f64>,
    amb: Option<(HomeProjectCard, Option<HomeProjectCard>, f64)>,
    blurred: HashMap<HomeProjectCard, egui::TextureHandle>,
    best: Best,
    beam: Option<(HomeProjectCard, f64)>,
}
#[derive(Clone, Copy)]
struct Drag {
    x: f32,
    origin: f32,
    /// Pixels per project; negative on the cards, positive on the bar.
    unit: f32,
    moved: bool,
}
impl State {
    pub fn reset(&mut self) {
        self.anchor = None;
    }
    /// `glide` is the timed movement of clicks, keys and autoplay; releases decelerate.
    fn go(&mut self, to: f32, n: usize, now: f64, glide: bool) {
        self.target = self.pos + wrap(bounded(to, n) - self.pos, n);
        self.wheel = None;
        self.next = None;
        let distance = (self.target - self.pos).abs();
        self.tween = (glide && distance > 0.005).then(|| Tween {
            from: self.pos,
            start: now,
            secs: glide_secs(distance),
            moving: self.tween.is_some(),
        });
    }
}
fn label(r: &egui::Response, name: &str) {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
}

#[derive(Clone, Copy)]
enum Icon {
    Prev,
    Next,
    Play,
    Stop,
}
/// Painted, never text glyphs, so both platforms centre them identically.
fn icon(painter: &egui::Painter, kind: Icon, c: Pos2, ink: Color32) {
    let line = |points: [(f32, f32); 3]| {
        Shape::line(
            points.map(|(x, y)| c + vec2(x, y)).to_vec(),
            Stroke::new(1.5_f32, ink),
        )
    };
    painter.add(match kind {
        Icon::Prev => line([(1.75, -3.5), (-1.75, 0.), (1.75, 3.5)]),
        Icon::Next => line([(-1.75, -3.5), (1.75, 0.), (-1.75, 3.5)]),
        // 10 px icon box; the triangle centroid is the circle centre.
        Icon::Play => {
            let k = 10. / 12.;
            Shape::convex_polygon(
                vec![c + vec2(-2.4, -4.2) * k, c + vec2(4.8, 0.) * k, c + vec2(-2.4, 4.2) * k],
                ink,
                Stroke::NONE,
            )
        }
        Icon::Stop => Shape::rect_filled(Rect::from_center_size(c, vec2(6., 6.)), 0.5, ink),
    });
}
fn elided(painter: &egui::Painter, text: &str, font: FontId, ink: Color32, width: f32) -> (std::sync::Arc<egui::Galley>, bool) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.));
    let galley = painter.layout_job(job);
    let cut = galley.elided;
    (galley, cut)
}
/// Clockwise outline of a rounded rectangle, subdivided for per-segment alpha.
fn outline(rect: Rect, r: f32) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_2;
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -1.),
        (pos2(rect.right() - r, rect.bottom() - r), 0.),
        (pos2(rect.left() + r, rect.bottom() - r), 1.),
        (pos2(rect.left() + r, rect.top() + r), 2.),
    ];
    let mut rough = vec![];
    for (c, quarter) in corners {
        for i in 0..=8 {
            let a = (quarter + i as f32 / 8.) * FRAC_PI_2;
            rough.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    rough.push(rough[0]);
    let mut fine = vec![];
    for pair in rough.windows(2) {
        let steps = (pair[0].distance(pair[1]) / 3.).ceil().max(1.) as usize;
        for i in 0..steps {
            fine.push(pair[0].lerp(pair[1], i as f32 / steps as f32));
        }
    }
    fine.push(rough[0]);
    fine
}
/// One sweep of the green beam, same stops as the reference conic gradient.
fn beam(painter: &egui::Painter, rect: Rect, t: f32, green: Color32) {
    let p = bezier(t, 0.45, 0.05, 0.25, 1.);
    let fade = if p < 0.12 { p / 0.12 } else if p > 0.75 { (1. - p) / 0.25 } else { 1. }.clamp(0., 1.);
    let halo = (if t < 0.35 { t / 0.35 } else { (1. - t) / 0.65 }).clamp(0., 1.);
    // Soft rings outside the box only, like the reference box-shadow.
    for i in 1..=8 {
        let grow = i as f32 * 2.;
        let alpha = 0.10 * halo * (1. - i as f32 / 9.);
        painter.rect_stroke(rect.expand(grow), 14. + grow, Stroke::new(2_f32, green.gamma_multiply(alpha)));
    }
    let white = Color32::from_rgb(0xea, 0xff, 0xf6);
    let turn = p * 420. / 360.;
    for pair in outline(rect.expand(0.5), 14.5).windows(2) {
        let v = pair[0].lerp(pair[1], 0.5) - rect.center();
        let f = (v.x.atan2(-v.y) / std::f32::consts::TAU - turn).rem_euclid(1.);
        let (ink, alpha) = if f < 0.60 {
            continue;
        } else if f < 0.82 {
            (green, (f - 0.60) / 0.22)
        } else if f < 0.88 {
            let k = (f - 0.82) / 0.06;
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
            (Color32::from_rgb(mix(green.r(), white.r()), mix(green.g(), white.g()), mix(green.b(), white.b())), 1.)
        } else if f < 0.94 {
            (white, (0.94 - f) / 0.06)
        } else {
            continue;
        };
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.5_f32, ink.gamma_multiply(alpha * fade)));
    }
}
fn blurred_art(card: HomeProjectCard) -> egui::ColorImage {
    let art = new_ports::card_art(card);
    let [w, h] = art.size;
    let raw: Vec<u8> = art.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
    let full = image::RgbaImage::from_raw(w as u32, h as u32, raw).expect("card art size");
    let small = image::imageops::resize(&full, 32, 24, image::imageops::FilterType::Triangle);
    let soft = image::imageops::blur(&small, 2.5);
    let large = image::imageops::resize(&soft, 128, 96, image::imageops::FilterType::CatmullRom);
    let mut out = image::imageops::blur(&large, 4.);
    // The reference also applies saturate(1.5).
    for px in out.pixels_mut() {
        let l = 0.213 * px[0] as f32 + 0.715 * px[1] as f32 + 0.072 * px[2] as f32;
        for k in 0..3 {
            px[k] = (l + (px[k] as f32 - l) * 1.5).clamp(0., 255.) as u8;
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([128, 96], out.as_raw())
}
fn cover_uv(texture: egui::Vec2, rect: egui::Vec2, top_aligned: bool) -> Rect {
    let ratio = (rect.x / rect.y) / (texture.x / texture.y);
    let (u, v) = if ratio >= 1. { (1., 1. / ratio) } else { (ratio, 1.) };
    let top = if top_aligned { 0. } else { (1. - v) / 2. };
    Rect::from_min_size(pos2((1. - u) / 2., top), vec2(u, v))
}

impl RunnerAutoApp {
    pub(super) fn carousel_preferences(&mut self, ui: &mut Ui) {
        let mut changed = false;
        let pal = self.pal;
        style::row_card_frame(&pal).show(ui, |ui| {
            let titles = [
                self.tr(
                    "Carrossel infinito",
                    "Infinite carousel",
                    "Carrusel infinito",
                ),
                self.tr(
                    "Autoplay do carrossel",
                    "Carousel autoplay",
                    "Reproducción automática del carrusel",
                ),
            ];
            for (i, title) in titles.into_iter().enumerate() {
                ui.add_enabled_ui(
                    i == 0 || (self.config.infinite_carousel && !self.config.reduce_motion),
                    |ui| {
                        ui.horizontal(|ui| {
                            let v = if i == 0 {
                                &mut self.config.infinite_carousel
                            } else {
                                &mut self.config.carousel_auto
                            };
                            changed |= style::toggle(ui, &pal, v).changed();
                            ui.label(title);
                        })
                    },
                );
            }
            ui.add_enabled_ui(
                self.config.infinite_carousel && !self.config.reduce_motion,
                |ui| {
                    let title = self.tr(
                        "Intervalo do autoplay",
                        "Autoplay interval",
                        "Intervalo de reproducción automática",
                    );
                    changed |= style::compact_slider(ui, &pal, Some(160.0), |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.config.carousel_seconds, 1.0..=30.)
                                .step_by(0.1)
                                .suffix(" s")
                                .trailing_fill(true)
                                .text(title),
                        )
                    })
                    .changed();
                },
            );
        });
        if changed {
            self.carousel.reset();
            save_config(&self.config);
        }
    }
    /// Pill button of the info column. Returns the response and its width.
    fn best_fps_text(&mut self, ctx: &egui::Context, best: &mut Best, card: HomeProjectCard) -> Option<String> {
        let file = crate::monitor::history_file(&self.config, self.gpu.vendor, card);
        best.get(ctx, self.fps.revision, file).map(|v| format!("{:.0}", v))
    }

    /// Info column over the cards. Returns the rectangles that must not start a drag.
    #[allow(clippy::too_many_arguments)]
    fn hero_info(&mut self, ui: &mut Ui, s: &mut State, area: Rect, card: HomeProjectCard, k: usize, n: usize, now: f64) -> Vec<Rect> {
        let pal = self.pal;
        let quiet = self.config.reduce_motion;
        let painter = ui.painter().clone();
        let width = area.width();
        let fps = self.best_fps_text(ui.ctx(), &mut s.best, card);
        let number = fps.as_ref().map(|v| painter.layout_no_wrap(v.clone(), style::doto(58.), pal.success));
        let fps_title = self.tr("Melhor FPS", "Best FPS", "Mejor FPS");
        let box_w = number.as_ref().map(|g| {
            let head = painter.layout_no_wrap(fps_title.to_owned(), style::sans(12.), pal.text_secondary).size().x;
            (g.size().x.max(head) + 32.).max(92.)
        });
        let name_max = width - box_w.map_or(0., |w| w + 20.);
        let mut size = (ui.ctx().screen_rect().width() * 0.05).clamp(40., 64.);
        let measured = painter.layout_no_wrap(card.label().to_owned(), style::sans_medium(size), pal.text_primary).size().x;
        if measured > name_max {
            size = (size * name_max / measured).max(28.);
        }
        let (name, _) = elided(&painter, card.label(), style::sans_medium(size), pal.text_primary, name_max);
        let by = author(card.repository_url()).map(|owner| {
            let by = self.tr("por", "by", "por");
            elided(&painter, &format!("{by} {owner}"), style::sans(12.), pal.text_secondary, name_max).0
        });
        let names_h = name.size().y + by.as_ref().map_or(0., |g| 6. + g.size().y);
        let box_h = number.as_ref().map(|g| 9. + 15. + g.size().y.min(62.) + 8.);
        let title_h = names_h.max(box_h.unwrap_or(0.));
        let installed = self.home_card_is_installed(card);
        let status = if installed {
            let sha = if self.home_card_sha256_verified(card) { " · SHA-256" } else { "" };
            format!("✓ {}{sha}", self.tr("Instalado", "Installed", "Instalado"))
        } else {
            self.tr("Não instalado", "Not installed", "No instalado").to_owned()
        };
        let total = 26. + title_h + 20. + 18. + 3. * 14.;
        let mut y = area.center().y - total / 2.;
        let x = area.left();

        painter.text(pos2(x, y), Align2::LEFT_TOP, format!("{:02} / {:02}", k + 1, n), style::doto(22.), pal.text_primary);
        y += 26. + 14.;
        let top = y + (title_h - names_h) / 2.;
        let name_size = name.size();
        painter.galley(pos2(x, top), name, pal.text_primary);
        let mut names_w = name_size.x;
        if let Some(by) = by {
            names_w = names_w.max(by.size().x);
            painter.galley(pos2(x, top + name_size.y + 6.), by, pal.text_secondary);
        }
        if let (Some(number), Some(w), Some(h)) = (number, box_w, box_h) {
            let rect = Rect::from_min_size(pos2(x + names_w + 20., y + (title_h - h) / 2.), vec2(w, h));
            let (fill, edge) = if pal.dark {
                (Color32::from_black_alpha(89), Color32::from_white_alpha(20))
            } else {
                (Color32::from_white_alpha(215), pal.border)
            };
            painter.rect(rect, 14., fill, Stroke::new(1_f32, edge));
            painter.text(pos2(rect.center().x, rect.top() + 9.), Align2::CENTER_TOP, fps_title, style::sans(12.), pal.text_secondary);
            let at = pos2(rect.center().x - number.size().x / 2., rect.bottom() - 8. - number.size().y);
            if pal.dark {
                for (radius, alpha) in [(4., 0.05), (2., 0.09)] {
                    for step in 0..8 {
                        let offset = egui::Vec2::angled(step as f32 * std::f32::consts::FRAC_PI_4) * radius;
                        painter.galley_with_override_text_color(at + offset, number.clone(), pal.success.gamma_multiply(alpha));
                    }
                }
            }
            painter.galley(at, number, pal.success);
            if !quiet {
                if !s.beam.is_some_and(|(c, _)| c == card) {
                    s.beam = Some((card, now));
                }
                let t = s.beam.map_or(1., |(_, start)| ((now - start) / BEAM_SECS) as f32);
                if t < 1. {
                    beam(&painter, rect, t.max(0.), pal.success);
                    ui.ctx().request_repaint();
                }
            }
        } else {
            s.beam = None;
        }
        y += title_h + 14.;
        let (support, _) = elided(&painter, card.hardware(self.locale), style::sans(15.), pal.text_primary, width);
        painter.galley(pos2(x, y), support, pal.text_primary);
        y += 20. + 14.;
        let ink = if installed { pal.success } else { pal.text_secondary };
        let (status, _) = elided(&painter, &status, style::sans(14.), ink, width);
        painter.galley(pos2(x, y), status, ink);

        Vec::new()
    }

    /// Previous, one segment per project and next. A single green thumb follows the ring.
    fn segment_bar(&self, ui: &mut Ui, s: &mut State, rect: Rect, cards: &[HomeProjectCard], blocked: bool, now: f64) {
        let pal = self.pal;
        let n = cards.len();
        let focus = Id::new("home-ring-center");
        let mid_y = rect.top() + 22.;
        let bar = Rect::from_min_max(pos2(rect.left() + 54., rect.top()), pos2(rect.right() - 54., rect.bottom()));
        let segment = ((bar.width() - 8. * (n - 1) as f32) / n as f32).max(1.);
        let unit = segment + 8.;
        let painter = ui.painter().clone();
        let active = index(if s.drag.is_some() || s.wheel.is_some() { s.pos } else { s.target }, n);

        let names = [
            self.tr("Projeto anterior", "Previous project", "Proyecto anterior"),
            self.tr("Próximo projeto", "Next project", "Proyecto siguiente"),
        ];
        for (i, (kind, x)) in [(Icon::Prev, rect.left() + 22.), (Icon::Next, rect.right() - 22.)].into_iter().enumerate() {
            let c = pos2(x, mid_y);
            let enabled = n > 2 || if i == 0 { active > 0 } else { active + 1 < n };
            let hit = ui.interact(Rect::from_center_size(c, vec2(44., 44.)), focus.with(("control", i)), Sense::click());
            label(&hit, names[i]);
            let lit = hit.hovered() || hit.has_focus();
            painter.circle_stroke(c, 21.5, Stroke::new(1_f32, if lit { pal.success } else { pal.border_visible }));
            icon(&painter, kind, c, if enabled { pal.text_primary } else { pal.text_disabled });
            if enabled && !blocked && hit.clicked() {
                s.go(s.target.round() + if i == 0 { -1. } else { 1. }, n, now, !self.config.reduce_motion);
            }
        }

        for (i, card) in cards.iter().enumerate() {
            let x = bar.left() + i as f32 * unit;
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(segment, rect.height()));
            let hit = ui.interact(cell, focus.with(("segment", i)), Sense::click_and_drag());
            label(&hit, card.label());
            painter.rect_filled(
                Rect::from_min_size(pos2(x, mid_y - 4.), vec2(segment, 8.)),
                2.,
                if pal.dark { Color32::from_gray(44) } else { pal.border_visible },
            );
            if hit.has_focus() {
                painter.rect_stroke(cell, 4., Stroke::new(1_f32, pal.success));
            }
            let ink = if i == active { pal.text_primary } else { pal.text_secondary };
            let (name, cut) = elided(&painter, card.label(), style::sans(13.), ink, segment);
            painter.galley(pos2(x + (segment - name.size().x) / 2., mid_y + 12.), name, ink);
            if hit.clicked() && !blocked && !s.dragged {
                s.go(i as f32, n, now, !self.config.reduce_motion);
            }
            if cut {
                hit.on_hover_text(card.label());
            }
        }

        let size = n as f32;
        let p = if n > 2 { s.pos.rem_euclid(size) } else { bounded(s.pos, n) };
        let clip = painter.with_clip_rect(painter.clip_rect().intersect(bar));
        for copy in 0..if n > 2 { 2 } else { 1 } {
            let x = bar.left() + (p - copy as f32 * size) * unit;
            clip.rect_filled(Rect::from_min_size(pos2(x, mid_y - 4.), vec2(segment, 8.)), 2., pal.success);
        }
        if !blocked && ui.rect_contains_pointer(bar) && ui.input(|i| i.pointer.primary_pressed()) {
            s.drag = ui.input(|i| i.pointer.interact_pos()).map(|p| Drag { x: p.x, origin: s.pos, unit, moved: false });
            s.dragged = false;
        }
    }

    pub(super) fn draw_ring(&mut self, ui: &mut Ui, cards: &[HomeProjectCard]) {
        let n = cards.len();
        let screen = ui.ctx().screen_rect();
        let inset = (style::page_margin(screen.width()) - style::HOME_GALLERY_PAGE_MARGIN).max(0.);
        let full = ui.available_width();
        let w = (full - inset * 2.).max(1.);
        let narrow = w < NARROW;
        let stage_h = if narrow { STAGE_H + 260. } else { STAGE_H };
        let bar_h = if n > 1 { 14. + 52. } else { 0. };
        let (_, area) = ui.allocate_space(vec2(full, stage_h + bar_h + 8.));
        let stage = Rect::from_min_size(area.min + vec2(inset, 0.), vec2(w, stage_h));
        let flow = if narrow {
            Rect::from_min_max(pos2(stage.left(), stage.bottom() - 300.), stage.max)
        } else {
            Rect::from_min_max(pos2(stage.left() + FLOW_LEFT, stage.top()), stage.max)
        };
        let card_w = (flow.width() * 0.62).min(420.);
        let size = vec2(card_w, card_w * 0.75);
        let step = card_w * 0.8;
        let focus = Id::new("home-ring-center");
        let now = ui.input(|i| i.time);
        let quiet = self.config.reduce_motion;
        let mut s = std::mem::take(&mut self.carousel);
        if s.anchor != Some(self.selected_home_project) {
            let k = retained(cards, self.selected_home_project);
            if cards[k] != self.selected_home_project {
                self.select_home_project(cards[k]);
            }
            s.anchor = Some(cards[k]);
            s.pos = k as f32;
            s.target = s.pos;
            s.tween = None;
            s.drag = None;
            s.wheel = None;
            s.next = None;
        }
        let blocked = s.blocked
            || self.project_filter_panel_open
            || ui.memory(|m| m.any_popup_open())
            || self.hidden_to_tray
            || self.edge_dock.hidden()
            || ui.input(|i| !i.focused || i.viewport().minimized == Some(true));
        let paused = blocked || self.fps.pauses_carousel();
        let playable = n > 2 && !quiet;
        let mut toggle = false;
        let auto_rect = Rect::from_min_size(pos2(stage.right() - 14. - 30., stage.top() + 14.), vec2(30., 30.));

        if !blocked {
            // Arrows work with the carousel focused or with nothing focused at all.
            let focused = ui.memory(|m| m.focused());
            if focused == Some(focus) || focused.is_none() {
                if focused.is_some() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(focus, egui::EventFilter { horizontal_arrows: true, ..Default::default() })
                    });
                }
                ui.input_mut(|i| {
                    for (key, dest) in [
                        (Key::ArrowLeft, s.target.round() - 1.),
                        (Key::ArrowRight, s.target.round() + 1.),
                        (Key::Home, 0.),
                        (Key::End, (n - 1) as f32),
                    ] {
                        if i.consume_key(egui::Modifiers::NONE, key) {
                            s.go(dest, n, now, !quiet);
                        }
                    }
                    toggle = i.consume_key(egui::Modifiers::NONE, Key::Space);
                });
            }
            if n > 1 && ui.rect_contains_pointer(stage) {
                let delta = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
                let v = if delta.x.abs() > delta.y.abs() { delta.x } else { delta.y };
                if v != 0. {
                    s.target = bounded(s.target - v / 100., n);
                    s.tween = None;
                    s.wheel = Some(now + 0.14);
                    s.next = None;
                }
            }
        } else {
            s.drag = None;
        }

        // Stage background and crossfading blurred art, chosen by the card on screen.
        let shown = |s: &State| {
            cards[index(if s.drag.is_some_and(|d| d.moved) || s.wheel.is_some() { s.pos } else { s.target }, n)]
        };
        let pal = self.pal;
        let front = shown(&s);
        ui.painter().rect_filled(stage, 24., pal.surface);
        match s.amb {
            Some((current, _, _)) if current == front => {}
            previous => s.amb = Some((front, previous.map(|p| p.0), if quiet { now - 1. } else { now })),
        }
        if let Some((current, previous, start)) = s.amb {
            let t = ((now - start) / 0.4).clamp(0., 1.) as f32;
            let strength = if pal.dark { 0.45 } else { 0.18 };
            for (card, alpha) in [(previous, 1. - t), (Some(current), t)] {
                let Some(card) = card.filter(|_| alpha > 0.) else { continue };
                let texture = s.blurred.entry(card).or_insert_with(|| {
                    ui.ctx().load_texture(format!("card-blur-{card:?}"), blurred_art(card), egui::TextureOptions::LINEAR)
                });
                egui::Image::new((texture.id(), stage.size()))
                    .uv(cover_uv(texture.size_vec2(), stage.size(), false))
                    .tint(Color32::WHITE.gamma_multiply(strength * alpha))
                    .rounding(24.)
                    .paint_at(ui, stage);
            }
            if t < 1. {
                ui.ctx().request_repaint();
            }
        }

        // Cards, far to near.
        let mut order = [(0usize, 0f32); HomeProjectCard::ALL.len()];
        for (i, pair) in order[..n].iter_mut().enumerate() {
            *pair = (i, wrap(i as f32 - s.pos, n));
        }
        order[..n].sort_unstable_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let center = index(s.pos, n);
        for &(i, d) in &order[..n] {
            let (scale, light) = slot(d);
            let rect = Rect::from_center_size(flow.center() + vec2(d * step, 0.), size * scale);
            if rect.width() < 2. || !rect.intersects(stage) {
                continue;
            }
            let central = i == center;
            let mut sense = Sense::click();
            sense.focusable = central;
            let id = if central { focus } else { focus.with(("side", cards[i])) };
            let hit = ui.interact(rect.intersect(stage), id, sense);
            label(&hit, cards[i].label());
            let mut layer = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            layer.set_clip_rect(ui.clip_rect().intersect(stage.shrink(1.)));
            layer.multiply_opacity(scale);
            let radius = 20. * rect.width() / 420.;
            if central {
                let shadow = egui::Shadow { offset: vec2(0., 24.), blur: 60., spread: 0., color: Color32::from_black_alpha(if pal.dark { 180 } else { 60 }) };
                layer.painter().add(shadow.as_shape(rect, radius));
            }
            let (texture, texture_size) = self.card_texture(layer.ctx(), cards[i]);
            egui::Image::new((texture, rect.size()))
                .uv(cover_uv(texture_size, rect.size(), false))
                .tint(Color32::from_gray((255. * light) as u8))
                .rounding(radius)
                .paint_at(&layer, rect);
            let border = if central {
                pal.success
            } else if hit.hovered() {
                pal.success.gamma_multiply(0.62)
            } else if pal.dark {
                Color32::from_rgb(55, 55, 62)
            } else {
                pal.border_visible
            };
            layer.painter().rect_stroke(rect.shrink(1.), radius - 1., Stroke::new(2_f32, border));
            if !blocked && hit.clicked() && !s.dragged {
                s.go(i as f32, n, now, !quiet);
                ui.memory_mut(|m| m.request_focus(focus));
            }
        }
        ui.painter().rect_stroke(stage, 24., Stroke::new(1_f32, pal.border));

        // Info column is drawn after the cards: it sits on top of them.
        let info = if narrow {
            Rect::from_min_max(stage.min + vec2(32., 0.), pos2(stage.right() - 32., flow.top()))
        } else {
            let room = flow.center().x - card_w / 2. - 16. - (stage.left() + 32.);
            Rect::from_min_size(stage.min + vec2(32., 0.), vec2(room.clamp(260., 540.), stage_h))
        };
        let front = shown(&s);
        let mut taken = self.hero_info(ui, &mut s, info, front, retained(cards, front), n, now);

        if playable {
            let playing = self.config.carousel_auto;
            let tip = if playing {
                self.tr("Parar autoplay", "Stop autoplay", "Detener reproducción automática")
            } else {
                self.tr("Iniciar autoplay", "Start autoplay", "Iniciar reproducción automática")
            };
            let hit = ui.interact(auto_rect, focus.with("autoplay"), Sense::click());
            label(&hit, tip);
            let lit = playing || hit.hovered() || hit.has_focus();
            let fade = if lit { 1. } else { 0.6 };
            ui.painter().circle(
                auto_rect.center(),
                15.,
                Color32::from_black_alpha((102. * fade) as u8),
                Stroke::new(1_f32, if hit.has_focus() { pal.success } else { Color32::from_white_alpha((36. * fade) as u8) }),
            );
            icon(ui.painter(), if playing { Icon::Stop } else { Icon::Play }, auto_rect.center(), Color32::from_rgb(242, 244, 243).gamma_multiply(fade));
            if !blocked && hit.clicked() {
                toggle = true;
            }
            hit.on_hover_text(tip);
            taken.push(auto_rect);
        }

        if n > 1 {
            let rect = Rect::from_min_size(pos2(stage.left(), stage.bottom() + 14.), vec2(w, 52.));
            self.segment_bar(ui, &mut s, rect, cards, blocked, now);
        }

        // Drag on the cards; buttons keep their own clicks.
        if !blocked && n > 1 && ui.rect_contains_pointer(stage) && ui.input(|i| i.pointer.primary_pressed()) {
            s.dragged = false;
            s.drag = ui
                .input(|i| i.pointer.interact_pos())
                .filter(|p| !taken.iter().any(|r| r.contains(*p)))
                .map(|p| Drag { x: p.x, origin: s.pos, unit: -step, moved: false });
            if s.drag.is_some() {
                ui.memory_mut(|m| m.request_focus(focus));
            }
        }
        if let Some(mut drag) = s.drag {
            let (p, down, v) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down(), i.pointer.velocity().x));
            if let Some(p) = p {
                drag.moved |= (p.x - drag.x).abs() > 4.;
                if drag.moved {
                    s.pos = bounded(drag.origin + (p.x - drag.x) / drag.unit, n);
                    s.target = s.pos;
                    s.tween = None;
                    s.wheel = None;
                    s.next = None;
                    s.dragged = true;
                }
            }
            s.drag = down.then_some(drag);
            if !down && drag.moved {
                s.go(snap(s.pos, v / drag.unit, n), n, now, false);
            }
        }
        if let Some(t) = s.wheel {
            if now >= t {
                s.go(s.target.round(), n, now, false);
            } else {
                ui.ctx().request_repaint_after(Duration::from_secs_f64(t - now));
            }
        }

        if toggle && playable {
            self.config.carousel_auto = !self.config.carousel_auto;
            save_config(&self.config);
            ui.ctx().request_repaint();
        }
        if autoplay(n, self.config.carousel_auto, quiet, paused || s.drag.is_some() || s.wheel.is_some()) {
            let deadline = *s.next.get_or_insert(now + self.config.carousel_seconds.clamp(1., 30.) as f64);
            if now >= deadline {
                s.go(s.target.round() + 1., n, now, true);
            } else {
                ui.ctx().request_repaint_after(Duration::from_secs_f64(deadline - now));
            }
        } else {
            s.next = None;
        }

        // Advance the movement for the next frame.
        let held = s.drag.is_some_and(|d| d.moved);
        if quiet && !held {
            s.tween = None;
            s.pos = s.target;
        } else if let Some(t) = &s.tween {
            let k = ((now - t.start) / t.secs).clamp(0., 1.) as f32;
            s.pos = t.from + (s.target - t.from) * ease(k, t.moving);
            if k >= 1. {
                s.pos = s.target;
                s.tween = None;
            }
        } else if !held {
            s.pos = decelerate(s.pos, s.target, ui.input(|i| i.stable_dt));
            if (s.target - s.pos).abs() < 0.005 {
                s.pos = s.target;
            }
        }
        if s.pos != s.target || s.tween.is_some() || s.drag.is_some() {
            ui.ctx().request_repaint();
        } else if s.wheel.is_none() {
            let k = index(s.pos, n);
            s.pos = k as f32;
            s.target = s.pos;
        }
        // Clicks, keys and autoplay select at once; drag and wheel only when they end.
        if !held && s.wheel.is_none() {
            let card = cards[index(s.target, n)];
            if card != self.selected_home_project {
                self.select_home_project(card);
                s.anchor = Some(card);
                ui.ctx().request_repaint();
            }
        }
        self.carousel = s;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring() {
        for n in [1, 2, 3, 5, 13] {
            for i in 0..n {
                for j in 0..n {
                    let d = wrap(i as f32 - j as f32, n);
                    assert_eq!(index(j as f32 + d, n), i);
                    if n > 2 {
                        assert!(d.abs() <= n as f32 / 2.);
                    }
                }
            }
        }
        assert_eq!(wrap(12., 13), -1.);
        assert_eq!(wrap(-12., 13), 1.);
        assert_eq!(snap(2.6, 0., 13), 3.);
        assert_eq!(snap(0., -99., 13), -4.);
        assert_eq!(snap(1., 30., 2), 1.);
        for (i, want) in [1., 0.64, 0.36, 0.16, 0.04].into_iter().enumerate() {
            assert!((slot(i as f32).0 - want).abs() < 0.0001);
        }
        assert!(autoplay(3, true, false, false));
        assert!(!autoplay(2, true, false, false));
        assert!(!autoplay(3, true, false, true));
        assert!(!autoplay(3, true, true, false));
    }
    #[test]
    fn filters() {
        for gpu in 0..=2 {
            for ram in [None, Some(8), Some(16), Some(32)] {
                for vram in [None, Some(4), Some(8), Some(16)] {
                    for docs in [false, true] {
                        let list: Vec<_> = HomeProjectCard::filtered(gpu)
                            .into_iter()
                            .filter(|c| {
                                project_memory_status(*c, ram, vram)
                                    != ProjectMemoryStatus::PotentialPressure
                                    && (!docs || project_has_documented_memory_profile(*c))
                            })
                            .collect();
                        for card in HomeProjectCard::ALL {
                            assert_eq!(
                                list.get(retained(&list, card)),
                                list.iter().find(|c| **c == card).or(list.first())
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn motion_curves() {
        assert_eq!(glide_secs(1.), 0.74);
        assert_eq!(glide_secs(9.), 1.2);
        for moving in [false, true] {
            assert_eq!(ease(0., moving), 0.);
            assert_eq!(ease(1., moving), 1.);
        }
        assert_eq!(ease(0.5, false), 0.5);
        assert!(ease(0.2, true) > ease(0.2, false));
        assert!((decelerate(0., 1., 0.05) - (1. - (-0.05f32 / 0.17).exp())).abs() < 1e-6);
        assert_eq!(decelerate(0., 1., 9.), decelerate(0., 1., 0.05));
        assert!(bezier(0., 0.45, 0.05, 0.25, 1.) < 0.001);
        assert!(bezier(1., 0.45, 0.05, 0.25, 1.) > 0.999);
    }
    #[test]
    fn authors() {
        for (url, want) in [
            ("https://github.com/skuza-oss/vodka", Some("skuza-oss")),
            ("https://git.gtahub.st/github/Androtim--MiniVI", Some("Androtim")),
            ("https://git.gtahub.st/MrEikka/jaxe", Some("MrEikka")),
            ("https://git.gtahub.st/github/sem-separador", None),
            ("https://app.radicle.xyz/nodes/x/rad:abc", None),
            ("", None),
        ] {
            assert_eq!(author(url).as_deref(), want, "{url}");
        }
        assert_eq!(author(HomeProjectCard::PengVIn.repository_url()), None);
    }
    /// Draws real frames: timed glide on click, bar drag, wrap-around and two projects.
    #[test]
    fn glide_bar_drag_and_wrap() {
        let ctx = egui::Context::default();
        style::install_fonts(&ctx);
        let root = tempfile::tempdir().unwrap();
        let cfg = UserConfig { install_root: root.path().into(), reduce_motion: false, ..Default::default() };
        let mut app = RunnerAutoApp::new_with_config(&ctx, cfg, false);
        app.config.platform = TargetOs::Windows;
        let cards = [HomeProjectCard::Vodka, HomeProjectCard::MiniXs, HomeProjectCard::Jaxe];
        app.selected_home_project = cards[0];
        let mut t = 0.;
        let mut frame = |app: &mut RunnerAutoApp, cards: &[HomeProjectCard], events: Vec<egui::Event>| {
            t += 1. / 60.;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.))),
                time: Some(t),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| app.draw_ring(ui, cards));
            });
        };
        let key = |key| {
            vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
        };
        frame(&mut app, &cards, vec![]);
        frame(&mut app, &cards, key(Key::ArrowRight));
        assert_eq!(app.selected_home_project, cards[1]);
        for _ in 0..20 {
            frame(&mut app, &cards, vec![]);
        }
        assert!(app.carousel.pos > 0.05 && app.carousel.pos < 0.95);
        for _ in 0..40 {
            frame(&mut app, &cards, vec![]);
        }
        assert_eq!(app.carousel.pos, 1.);
        // Last to first takes the short way.
        frame(&mut app, &cards, key(Key::End));
        for _ in 0..60 {
            frame(&mut app, &cards, vec![]);
        }
        frame(&mut app, &cards, key(Key::ArrowRight));
        assert_eq!(app.selected_home_project, cards[0]);
        assert_eq!(app.carousel.target, 3.);
        for _ in 0..60 {
            frame(&mut app, &cards, vec![]);
        }
        // Dragging the bar follows the indicator and commits only on release.
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let inset = (style::page_margin(1280.) - style::HOME_GALLERY_PAGE_MARGIN).max(0.);
        let segment = (1280. - inset * 2. - 108. - 16.) / 3.;
        let from = egui::pos2(inset + 54. + segment / 2., 400. + 14. + 22.);
        let to = from + vec2(segment + 8., 0.);
        frame(&mut app, &cards, vec![egui::Event::PointerMoved(from), button(from, true)]);
        for i in 1..=30 {
            frame(&mut app, &cards, vec![egui::Event::PointerMoved(from.lerp(to, i as f32 / 30.))]);
        }
        for _ in 0..30 {
            frame(&mut app, &cards, vec![egui::Event::PointerMoved(to)]);
        }
        assert_eq!(app.selected_home_project, cards[0]);
        frame(&mut app, &cards, vec![button(to, false)]);
        for _ in 0..90 {
            frame(&mut app, &cards, vec![]);
        }
        assert_eq!(app.selected_home_project, cards[1]);
        // Two projects: no ring and no autoplay.
        let pair = [HomeProjectCard::MiniXs, HomeProjectCard::Jaxe];
        app.carousel.reset();
        frame(&mut app, &pair, vec![]);
        frame(&mut app, &pair, key(Key::ArrowLeft));
        assert_eq!(app.selected_home_project, pair[0]);
        assert!(!autoplay(2, true, false, false));
    }
    #[test]
    fn input_commit_and_pause() {
        let ctx = egui::Context::default();
        let root = tempfile::tempdir().unwrap();
        let cfg = UserConfig {
            install_root: root.path().into(),
            reduce_motion: true,
            ..Default::default()
        };
        let mut app = RunnerAutoApp::new_with_config(&ctx, cfg, false);
        app.config.platform=TargetOs::Windows;
        let cards = [
            HomeProjectCard::Vodka,
            HomeProjectCard::MiniXs,
            HomeProjectCard::StivenLvdk,
        ];
        app.selected_home_project = cards[0];
        let focus = Id::new("home-ring-center");
        let frame = |app: &mut RunnerAutoApp, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.))),
                time: Some(t),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_ring(ui, &cards));
            });
        };
        let key = |key| {
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        frame(&mut app, 0., vec![]);
        ctx.memory_mut(|m| m.request_focus(focus));
        frame(&mut app, 0.01, vec![]);
        frame(&mut app, 0.02, key(Key::ArrowLeft));
        assert_eq!(app.selected_home_project, cards[2]);
        frame(&mut app, 0.20, vec![]);
        assert_eq!(app.selected_home_project, cards[2]);
        app.project_filter_panel_open = true;
        frame(&mut app, 0.22, key(Key::Home));
        frame(&mut app, 0.45, vec![]);
        assert_eq!(app.selected_home_project, cards[2]);
        app.project_filter_panel_open = false;
        // Centre of the middle card: the flow area starts 380 px into the stage.
        let inset = (style::page_margin(1280.) - style::HOME_GALLERY_PAGE_MARGIN).max(0.);
        let point = egui::pos2(8. + inset + 380. + (1264. - inset * 2. - 380.) / 2., 208.);
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let left = point - vec2(230., 0.);
        frame(
            &mut app,
            0.51,
            vec![egui::Event::PointerMoved(left), pointer(left, true)],
        );
        frame(&mut app, 0.53, vec![pointer(left, false)]);
        frame(&mut app, 0.54, vec![]);
        frame(&mut app, 0.72, vec![]);
        assert_eq!(app.selected_home_project, cards[1]);
        frame(
            &mut app,
            1.,
            vec![egui::Event::PointerMoved(point), pointer(point, true)],
        );
        frame(&mut app, 1.2, vec![egui::Event::PointerMoved(left)]);
        frame(&mut app, 1.5, vec![pointer(left, false)]);
        frame(&mut app, 1.7, vec![]);
        assert_eq!(app.selected_home_project, cards[2]);
        frame(
            &mut app,
            2.,
            vec![
                egui::Event::PointerMoved(point),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., -100.),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        for i in 1..=90 {
            frame(&mut app, 2. + i as f64 / 60., vec![]);
        }
        assert_eq!(app.selected_home_project, cards[0]);
    }
    #[test]
    fn old_configuration() {
        let mut config = serde_json::to_value(UserConfig::default()).unwrap();
        for k in [
            "infinite_carousel",
            "carousel_auto",
            "carousel_seconds",
            "stiven_console",
        ] {
            config.as_object_mut().unwrap().remove(k);
        }
        let old: UserConfig = serde_json::from_value(config).unwrap();
        assert!(old.infinite_carousel && !old.carousel_auto);
        assert_eq!(old.carousel_seconds, 2.8);
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn linux_two_cards_commit_on_input_frame() {
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: dir.path().into(),
            platform: TargetOs::Linux,
            reduce_motion: false,
            ..Default::default()
        },
        false,
    );
    let cards = [HomeProjectCard::PengVIn, HomeProjectCard::LarpCity];
    app.selected_home_project = cards[0];
    for i in 0..13 {
        let mut events = vec![];
        if i == 2 || i == 11 {
            events.push(egui::Event::Key {
                key: if i == 2 {
                    Key::ArrowRight
                } else {
                    Key::ArrowLeft
                },
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1240., 840.))),
                time: Some(i as f64 / 60.),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_ring(ui, &cards));
            },
        );
        ctx.memory_mut(|m| m.request_focus(Id::new("home-ring-center")));
        assert_eq!(
            app.selected_home_project,
            cards[usize::from((2..11).contains(&i))],
            "frame {i}"
        );
        if i == 10 {
            assert!(app.carousel.pos > 0. && app.carousel.pos < 1.);
        }
    }
}
