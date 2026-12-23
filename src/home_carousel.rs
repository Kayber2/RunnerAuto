//! Home carousel: stage with blurred art, info column, project ring and segment bar.
use super::*;
use egui::{pos2, vec2, Color32, FontId, Id, Key, Pos2, Rect, Sense, Shape, Ui};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

const STAGE_H: f32 = 400.;
const FLOW_LEFT: f32 = 380.;
const NARROW: f32 = 860.;
/// Segment bar with its round arrow buttons: the space above it and its height.
const BAR_GAP: f32 = 14.;
const BAR_H: f32 = 44.;
const BEAM_SECS: f64 = 3.6;
const HERO_ENTRY_SECS: f64 = 0.62;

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

/// Short, per-card HUD entrance used when the carousel selects a project without FPS data.
/// Reduced motion bypasses the entrance completely.
fn hero_entry_progress(elapsed: f64, reduce_motion: bool) -> f32 {
    if reduce_motion {
        return 1.0;
    }
    let t = (elapsed.max(0.0) / HERO_ENTRY_SECS).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// True while the selected carousel card is gliding, being dragged, or settling after wheel input.
fn carousel_transitioning(state: &State) -> bool {
    state.tween.is_some()
        || state.wheel.is_some()
        || state.drag.is_some_and(|drag| drag.moved)
        || (state.pos - state.target).abs() > 0.005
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
    cache: HashMap<std::path::PathBuf, Option<crate::monitor::HomeHeroMetrics>>,
    channel: Option<(mpsc::Sender<Loaded>, mpsc::Receiver<Loaded>)>,
}
type Loaded = (std::path::PathBuf, crate::monitor::HomeHeroMetrics);
impl Best {
    fn get(
        &mut self,
        ctx: &egui::Context,
        revision: u64,
        file: std::path::PathBuf,
        config: UserConfig,
        gpu: GpuVendor,
        card: HomeProjectCard,
    ) -> Option<crate::monitor::HomeHeroMetrics> {
        if self.revision != revision {
            // A new channel also discards results of loads started before the change.
            self.revision = revision;
            self.cache.clear();
            self.channel = None;
        }
        let (tx, rx) = self.channel.get_or_insert_with(mpsc::channel);
        while let Ok((path, value)) = rx.try_recv() {
            self.cache.insert(path, Some(value));
        }
        if let Some(value) = self.cache.get(&file) {
            return *value;
        }
        self.cache.insert(file.clone(), None);
        let (tx, ctx) = (tx.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("RunnerAuto Home metrics".into()).spawn(move || {
            let value = crate::monitor::home_hero_metrics(&config, gpu, card);
            let _ = tx.send((file, value));
            ctx.request_repaint();
        });
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeroTelemetryState {
    NotInstalled,
    Waiting,
    Measured,
}

#[derive(Clone, Copy, Debug)]
struct HeroMotion {
    state: HeroTelemetryState,
    started: f64,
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
    hero_motion: HashMap<HomeProjectCard, HeroMotion>,
    // Track the card currently represented by the HUD so no-data visuals replay on carousel changes.
    hero_active: Option<HomeProjectCard>,
    hero_entered: f64,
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
fn elided_with_spacing(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    ink: Color32,
    width: f32,
    letter_spacing: f32,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
    if let Some(section) = job.sections.first_mut() {
        section.format.extra_letter_spacing = letter_spacing;
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.));
    let galley = painter.layout_job(job);
    let cut = galley.elided;
    (galley, cut)
}

fn elided(painter: &egui::Painter, text: &str, font: FontId, ink: Color32, width: f32) -> (std::sync::Arc<egui::Galley>, bool) {
    elided_with_spacing(painter, text, font, ink, width, 0.)
}

/// Decorative waveform; amplitude is driven by real FPS only when a live sample exists.
fn paint_digital_wave(painter: &egui::Painter, rect: Rect, t: f32, color: Color32, fps: Option<f64>) {
    let p = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let scale = (rect.height() / 80.).min(1.).max(0.05);
    let amplitude = fps.map_or(1., |v| (v / 60.).clamp(0.15, 2.) as f32);
    let columns = ((rect.width() / 4.).round() as usize).clamp(12, 61);
    for j in -4_i32..=4 {
        for i in 0..columns {
            let u = i as f32 / (columns - 1) as f32;
            let envelope = (u * std::f32::consts::PI).sin().max(0.);
            let v = u * 8.6 - t * 1.35 + j as f32 * 0.18;
            let y = rect.center().y + scale * (j as f32 * 4.4 + envelope * amplitude * (v.sin() * 13. + (u * 13. + t * 0.7 + j as f32 * 0.1).sin() * 5.));
            let light = (u * std::f32::consts::TAU - t * 1.1).cos().max(0.).powi(5);
            let alpha = envelope * (1. - j.abs() as f32 * 0.14) * (0.42 + light * 0.55);
            p.circle_filled(pos2(rect.left() + 4. + u * (rect.width() - 8.).max(0.), y), (1.05 + light * 0.52) * scale, color.gamma_multiply(alpha));
        }
    }
}

/// Paint one clipped, single-line hero label and expose the full value in its tooltip.
fn paint_hero_line(
    ui: &mut Ui,
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    pos: Pos2,
    max_width: f32,
    id: Id,
    letter_spacing: f32,
) -> egui::Vec2 {
    let (galley, clipped) = elided_with_spacing(painter, text, font, color, max_width, letter_spacing);
    let size = galley.size();
    painter.galley(pos, galley, color);
    let rect = Rect::from_min_size(pos, vec2(max_width.max(1.), size.y.max(1.)));
    let response = ui.interact(rect, id, Sense::hover());
    let _response = if clipped { response.on_hover_text(text) } else { response };
    size
}
/// Render unavailable measurements as a soft, defocused placeholder instead of a sharp dash.
/// Only missing values use this treatment; measured values and their FPS halo are untouched.
fn paint_hero_line_blurred(
    ui: &mut Ui,
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    pos: Pos2,
    max_width: f32,
    id: Id,
    pulse: f32,
) -> egui::Vec2 {
    let (galley, clipped) = elided(painter, text, font, color, max_width);
    let size = galley.size();
    // Multiple faint passes create the soft LED ghost from the HUD mockup.
    // `pulse` animates only unavailable values; reduce-motion fixes it at 1.0.
    for (offset, alpha) in [
        (vec2(-1.1, 0.), 0.12),
        (vec2(1.1, 0.), 0.12),
        (vec2(0., -1.0), 0.10),
        (vec2(0., 1.0), 0.10),
        (vec2(-0.7, -0.7), 0.08),
        (vec2(0.7, 0.7), 0.08),
    ] {
        painter.galley(pos + offset, galley.clone(), color.gamma_multiply((alpha * pulse).clamp(0.0, 1.0)));
    }
    painter.galley(pos, galley, color.gamma_multiply((0.18 * pulse).clamp(0.0, 1.0)));
    let rect = Rect::from_min_size(pos, vec2(max_width.max(1.), size.y.max(1.)));
    let response = ui.interact(rect, id, Sense::hover());
    let _response = if clipped { response.on_hover_text(text) } else { response };
    size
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
/// Longest soft edge of the left veil, in points.
const VEIL_FADE: f32 = 280.;

/// Veil strength at `x`: 1 up to `solid`, 0 from `end`, with a smootherstep in between
/// so neither edge of the gradient shows as a line.
fn veil_mask(x: f32, solid: f32, end: f32) -> f32 {
    let t = ((x - solid) / (end - solid).max(1.)).clamp(0., 1.);
    1. - t * t * t * (t * (t * 6. - 15.) + 10.)
}

/// Alpha of each background layer (bottom to top) when the stack is repainted over the
/// cards at strength `mask`, so that the result is exactly
/// `mask * background + (1 - mask) * cards`. `alphas` are the layers' original alphas,
/// the first one being the opaque surface.
fn veil_alphas(alphas: [f32; 3], mask: f32) -> [f32; 3] {
    let mut out = [0.; 3];
    let (mut through, mut taken) = (1.0_f32, 0.0_f32);
    for i in (0..3).rev() {
        // Share of this layer in the finished background.
        let weight = alphas[i] * through;
        through *= 1. - alphas[i];
        out[i] = (mask * weight / (1. - taken).max(1e-4)).clamp(0., 1.);
        taken += mask * weight;
    }
    out
}

/// Repaints the stage background over the left side of the cards, fading to nothing.
/// Using the same surface color and blurred art keeps it seamless in every theme,
/// project color and crossfade.
fn paint_left_veil(
    painter: &egui::Painter,
    stage: Rect,
    radius: f32,
    (solid, end): (f32, f32),
    surface: Color32,
    art: [Option<(egui::TextureId, Rect, f32)>; 2],
) {
    // Columns: dense through the rounded corner, then even steps across the gradient.
    let mut xs: Vec<f32> = (0..=12).map(|i| stage.left() + radius * i as f32 / 12.).collect();
    let from = solid.max(stage.left() + radius);
    let to = end.min(stage.right() - radius).max(from);
    xs.extend((0..=40).map(|i| from + (to - from) * i as f32 / 40.));
    let alphas = [1., art[0].map_or(0., |a| a.2), art[1].map_or(0., |a| a.2)];
    let layers = [
        Some((egui::TextureId::default(), None, surface)),
        art[0].map(|a| (a.0, Some(a.1), Color32::WHITE)),
        art[1].map(|a| (a.0, Some(a.1), Color32::WHITE)),
    ];
    for (layer, item) in layers.into_iter().enumerate() {
        let Some((texture, uv, ink)) = item else { continue };
        let mut mesh = egui::Mesh::with_texture(texture);
        for (i, &x) in xs.iter().enumerate() {
            // Follow the stage's rounded left corners.
            let dx = (radius - (x - stage.left())).max(0.);
            let inset = radius - (radius * radius - dx * dx).max(0.).sqrt();
            let color = ink.gamma_multiply(veil_alphas(alphas, veil_mask(x, solid, end))[layer]);
            for y in [stage.top() + inset, stage.bottom() - inset] {
                let pos = pos2(x, y);
                let uv = uv.map_or(egui::epaint::WHITE_UV, |uv| {
                    let rel = (pos - stage.min) / stage.size();
                    uv.min + rel * uv.size()
                });
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
            }
            if i > 0 {
                let v = 2 * i as u32;
                mesh.add_triangle(v - 2, v - 1, v);
                mesh.add_triangle(v - 1, v + 1, v);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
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
    /// Loads the selected project's Home hero statistics without blocking the UI thread.
    fn hero_metrics(&mut self, ctx: &egui::Context, best: &mut Best, card: HomeProjectCard) -> Option<crate::monitor::HomeHeroMetrics> {
        let file = crate::monitor::history_file(&self.config, self.gpu.vendor, card);
        best.get(ctx, self.fps.revision, file, self.config.clone(), self.gpu.vendor, card)
    }

    /// Info column over the cards. Returns the rectangles that must not start a drag.
    #[allow(clippy::too_many_arguments)]
    fn hero_info(&mut self, ui: &mut Ui, s: &mut State, area: Rect, card: HomeProjectCard, k: usize, n: usize, now: f64, _carousel_moving: bool) -> Vec<Rect> {
        let pal = self.pal;
        let hero = style::home_hero_colors(&pal);
        let quiet = self.config.reduce_motion;
        // The carousel switches the HUD to the incoming card at the start of its glide.
        // Restart the no-data entrance for that card instead of inheriting a static/global phase.
        if s.hero_active != Some(card) {
            s.hero_active = Some(card);
            s.hero_entered = now;
        }
        let hero_elapsed = (now - s.hero_entered).max(0.0);
        let painter = ui.painter().clone();
        let panel_width = area.width().min(390.).max(1.);
        let horizontal_margin = 30_f32.min(panel_width * 0.12);
        let x = area.left() + horizontal_margin;
        let inner_width = (panel_width - horizontal_margin * 2.).max(1.);
        let scale_x = (inner_width / 330.).min(1.).max(0.1);
        let box_scale = (inner_width / 216.).min(1.).max(0.1);
        let box_width = 104. * box_scale;
        let record_text_x = x + 112. * box_scale;
        let record_text_width = (inner_width - 112. * box_scale).max(1.);
        let column_x = [x, x + 112. * scale_x, x + 224. * scale_x];
        let column_width = [
            (104. * scale_x).min(inner_width),
            (104. * scale_x).min((inner_width - 112. * scale_x).max(1.)),
            (inner_width - 224. * scale_x).max(1.),
        ];

        let installed = self.home_card_is_installed(card);
        let verified = installed && self.home_card_sha256_verified(card);
        let loaded_metrics = self.hero_metrics(ui.ctx(), &mut s.best, card).unwrap_or_default();
        // Do not present stale telemetry for a project that is no longer installed.
        let metrics = if installed { loaded_metrics } else { crate::monitor::HomeHeroMetrics::default() };
        let measured = metrics.best_fps.is_some()
            || metrics.fps_average.is_some()
            || metrics.fps_1_percent_low.is_some()
            || metrics.score.is_some();
        let target_state = if !installed {
            HeroTelemetryState::NotInstalled
        } else if measured {
            HeroTelemetryState::Measured
        } else {
            HeroTelemetryState::Waiting
        };
        // Both disconnected and waiting states have no measurements. Their HUD entrance
        // and placeholder animation are replayed whenever the carousel changes project.
        let no_data_state = !measured;
        let monitoring = self.config.monitor.enabled;
        let live_fps = if monitoring { self.fps.carousel_live_fps(card) } else { None };
        let motion = s.hero_motion.entry(card).or_insert_with(|| HeroMotion {
            // When metrics are already present on first display, start from the waiting state so
            // the first populated render still has the short, intentional count-up transition.
            state: if target_state == HeroTelemetryState::Measured { HeroTelemetryState::Waiting } else { target_state },
            started: now,
        });
        if motion.state != target_state {
            motion.state = target_state;
            motion.started = now;
        }
        let transition_linear = if target_state == HeroTelemetryState::Measured && !quiet {
            ((now - motion.started) / 0.90).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let transition_progress = 1.0 - (1.0 - transition_linear).powi(3);
        // Telemetry metrics are f64; convert the animation factor once so the count-up
        // display does not mix f32 and f64. This does not change the transition curve/timing.
        let transition_progress_f64 = f64::from(transition_progress);
        let transitioning = target_state == HeroTelemetryState::Measured && transition_linear < 1.0;
        if transitioning && live_fps.is_none() {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let best_text = metrics.best_fps.map(|value| format!("{value:.0}")).unwrap_or_else(|| "--".into());
        let best_display_text = metrics.best_fps.map(|value| format!("{:.0}", value * transition_progress_f64)).unwrap_or_else(|| "--".into());
        let average_text = metrics.fps_average.map(|value| format!("{:.1}", value * transition_progress_f64)).unwrap_or_else(|| "--.-".into());
        let low_text = metrics.fps_1_percent_low.map(|value| format!("{:.1}", value * transition_progress_f64)).unwrap_or_else(|| "--.-".into());
        let score_text = metrics.score.map(|value| format!("{:.1}", value * transition_progress_f64)).unwrap_or_else(|| "--.-".into());

        let counter = format!("{:02} / {:02}", k + 1, n);
        let top_label = self.tr(
            "SEU DESEMPENHO NESTE PC",
            "YOUR PERFORMANCE ON THIS PC",
            "TU RENDIMIENTO EN ESTE PC",
        );
        let fps_title = self.tr("Recorde de FPS", "FPS Record", "Récord de FPS");
        let record_note = match target_state {
            HeroTelemetryState::NotInstalled => self.tr(
                "Instale este projeto para liberar a telemetria de FPS neste PC.",
                "Install this project to enable FPS telemetry on this PC.",
                "Instala este proyecto para habilitar la telemetría de FPS en este PC.",
            ),
            HeroTelemetryState::Waiting => self.tr(
                "Jogue 30 s para medir o desempenho real neste PC.",
                "Play for 30 s to measure real performance on this PC.",
                "Juega 30 s para medir el rendimiento real en este PC.",
            ),
            HeroTelemetryState::Measured => self.tr(
                "Sua melhor marca até agora neste PC.",
                "Your best mark so far on this PC.",
                "Tu mejor marca hasta ahora en este PC.",
            ),
        };
        let telemetry_label = match target_state {
            HeroTelemetryState::NotInstalled => self.tr("NÃO INSTALADO", "NOT INSTALLED", "NO INSTALADO"),
            HeroTelemetryState::Waiting => self.tr("EM ESPERA", "WAITING", "EN ESPERA"),
            HeroTelemetryState::Measured if transitioning => self.tr("Medição concluída", "Measurement complete", "Medición completada"),
            HeroTelemetryState::Measured => self.tr("TELEMETRIA ATIVA", "TELEMETRY ACTIVE", "TELEMETRÍA ACTIVA"),
        };
        let telemetry_detail = match target_state {
            HeroTelemetryState::NotInstalled => self.tr(
                "Módulo desconectado",
                "Module disconnected",
                "Módulo desconectado",
            ).to_owned(),
            HeroTelemetryState::Waiting => self.tr(
                "Pronto para coleta",
                "Ready for collection",
                "Listo para recopilar",
            ).to_owned(),
            HeroTelemetryState::Measured if transitioning => self.tr(
                "Medição concluída",
                "Measurement complete",
                "Medición completada",
            ).to_owned(),
            HeroTelemetryState::Measured => self.tr(
                "Pico {fps} · 1% {low}",
                "Peak {fps} · 1% {low}",
                "Pico {fps} · 1% {low}",
            )
            .replace("{fps}", &best_text)
            .replace("{low}", &low_text),
        };
        let telemetry_badge = self.tr("Medição concluída", "Measurement complete", "Medición completada");
        let progress_value = match target_state {
            HeroTelemetryState::NotInstalled | HeroTelemetryState::Waiting => 0.0,
            HeroTelemetryState::Measured => transition_linear,
        };
        let progress_label = format!("{:02.0}%", progress_value * 100.0);
        // The installed/no-measurement state follows the mockup's 2.4 s standby LED pulse.
        // Reduced motion keeps every placeholder at a constant opacity.
        let waiting_pulse = if no_data_state && !quiet {
            let phase = (hero_elapsed / 2.4 * std::f64::consts::TAU).sin() as f32;
            0.72 + (phase * 0.5 + 0.5) * 0.28
        } else {
            1.0
        };
        let stat_labels = [
            self.tr("FPS médio", "Average FPS", "FPS promedio"),
            self.tr("FPS 1% baixo", "FPS 1% low", "FPS 1% bajo"),
            self.tr("Nota geral", "Overall score", "Puntuación general"),
        ];
        let stat_values = [average_text.as_str(), low_text.as_str(), score_text.as_str()];
        let stat_missing = [
            !installed || metrics.fps_average.is_none(),
            !installed || metrics.fps_1_percent_low.is_none(),
            !installed || metrics.score.is_none(),
        ];
        let stat_colors = [hero.text, hero.amber, hero.green];

        let counter_size = painter.layout_no_wrap(counter.clone(), style::doto(24.), hero.text).size();
        let top_size = painter.layout_no_wrap(top_label.to_owned(), style::mono(12.), hero.muted).size();
        let (fps_label, fps_title_clipped) = elided(
            &painter,
            fps_title,
            style::sans_medium(11.),
            hero.box_label,
            (box_width - 16. * box_scale).max(1.),
        );
        let (number, number_clipped) = elided(
            &painter,
            &best_display_text,
            style::doto(52.),
            hero.green,
            (box_width - 16. * box_scale).max(1.),
        );
        let reserved_number_height = painter.layout_no_wrap("000".to_owned(), style::doto(52.), hero.green).size().y;
        let box_height = (8. + fps_label.size().y + 4. + reserved_number_height + 8.)
            .max(8. + 10. + 4. + 11. + 5. + 2. + 5. + 9. + 8. + 13. + 8.);
        let note_size = painter.layout_no_wrap(record_note.to_owned(), style::sans(13.), hero.muted).size();
        let stat_label_sizes = stat_labels.map(|label| painter.layout_no_wrap(label.to_owned(), style::sans(13.), hero.muted).size());
        let stat_value_height = painter.layout_no_wrap("000.0".to_owned(), style::doto(22.), hero.text).size().y;
        let stats_height = stat_label_sizes.iter().map(|size| size.y).fold(0_f32, f32::max)
            + 4.
            + stat_value_height;

        let name_font = style::sans_medium(30.);
        let (name_galley, _) = elided(&painter, card.label(), name_font.clone(), hero.text, inner_width);
        let owner = author(card.repository_url()).map(|owner| format!("{} {owner}", self.tr("por", "by", "por")));
        let owner_line_height = owner.as_ref().map(|text| painter.layout_no_wrap(text.clone(), style::sans(13.), hero.muted).size().y).unwrap_or(0.);
        let hardware_text = card.hardware(self.locale);
        let status = if verified {
            format!(
                "{} · {}",
                self.tr("Instalado", "Installed", "Instalado"),
                self.tr("arquivo verificado", "file verified", "archivo verificado"),
            )
        } else if installed && target_state == HeroTelemetryState::Waiting && monitoring {
            self.tr("Instalado · aguardando medição", "Installed · waiting for data", "Instalado · esperando medición").to_owned()
        } else if installed {
            self.tr("Instalado", "Installed", "Instalado").to_owned()
        } else {
            self.tr("Não instalado", "Not installed", "No instalado").to_owned()
        };
        let hardware_size = painter.layout_no_wrap(hardware_text.to_owned(), style::sans_medium(15.), hero.text).size();
        let status_size = painter.layout_no_wrap(status.clone(), style::sans_medium(14.), hero.green).size();

        let base_gap = 12.;
        let base_project_gap = 22.;
        // Keep the attribution visually attached to the project title. The small negative
        // optical gap compensates for Space Grotesk's internal vertical leading.
        let owner_gap_base = if owner.is_some() { -4. } else { 0. };
        let base_gaps = base_gap * 5. + base_project_gap + owner_gap_base;
        let fixed_height = counter_size.y + top_size.y + box_height + stats_height
            + name_galley.size().y + owner_line_height + hardware_size.y + status_size.y;
        let available_height = (area.height() - 44.).max(1.);
        let gap_scale = if fixed_height + base_gaps > available_height {
            ((available_height - fixed_height).max(0.) / base_gaps.max(1.)).clamp(0., 1.)
        } else {
            1.
        };
        let gap = base_gap * gap_scale;
        let project_gap = base_project_gap * gap_scale;
        let owner_gap = owner_gap_base * gap_scale;
        let content_height = fixed_height + base_gaps * gap_scale;
        let y_start = (area.center().y - content_height / 2.).max(area.top() + 22_f32.min(area.height() * 0.06));
        let mut y = y_start;
        let _ = paint_hero_line(
            ui, &painter, &counter, style::doto(24.), hero.text,
            pos2(x, y), inner_width, Id::new(("home-hero", card.memory_filter_id(), "counter")), 0.,
        );
        y += counter_size.y + gap;

        let _ = paint_hero_line(
            ui, &painter, top_label, style::mono(12.), hero.muted,
            pos2(x, y), inner_width, Id::new(("home-hero", card.memory_filter_id(), "top-label")), 12. * 0.12,
        );
        y += top_size.y + gap;

        if no_data_state || live_fps.is_some() {
            s.beam = None;
            let wave_height = box_height + gap + stats_height;
            let wave = Rect::from_min_size(pos2(x, y), vec2(inner_width, (wave_height - 24.).max(1.)));
            let animate = monitoring && !quiet && ui.input(|i| i.focused);
            let phase = if animate { (hero_elapsed * 30.).floor() as f32 / 30. } else { 0. };
            let color = if monitoring { hero.green } else { hero.muted };
            paint_digital_wave(&painter, wave, phase, color.gamma_multiply(0.55 + 0.45 * hero_entry_progress(hero_elapsed, !animate)), live_fps);
            let note = if !monitoring {
                self.tr("Monitoramento desligado", "Monitoring off", "Monitorización desactivada").to_owned()
            } else if let Some(fps) = live_fps {
                format!("{fps:.1} FPS")
            } else { record_note.to_owned() };
            let (line, _) = elided(&painter, &note, style::sans(11.), hero.muted, inner_width);
            painter.galley(pos2(x + (inner_width - line.size().x) / 2., y + wave_height - line.size().y), line, hero.muted);
            if animate { ui.ctx().request_repaint_after(Duration::from_millis(33)); }
            y += box_height + gap;
        } else {
            let rect = Rect::from_min_size(pos2(x, y), vec2(box_width, box_height));
            // Keep the original box fill, border and radius unchanged.
            let (fill, edge) = if pal.dark {
                (Color32::from_black_alpha(89), Color32::from_white_alpha(20))
            } else {
                (Color32::from_white_alpha(215), pal.border)
            };
            painter.rect(rect, 14., fill, Stroke::new(1_f32, edge));
            let label_pos = pos2(rect.center().x - fps_label.size().x / 2., rect.top() + 8.);
            painter.galley(label_pos, fps_label.clone(), hero.box_label);
            let title_hit = Rect::from_min_size(pos2(rect.left() + 8., label_pos.y), vec2((box_width - 16.).max(1.), fps_label.size().y));
            let title_response = ui.interact(title_hit, Id::new(("home-hero", card.memory_filter_id(), "fps-title")), Sense::hover());
            let _title_response = if fps_title_clipped { title_response.on_hover_text(fps_title) } else { title_response };
            let number_pos = pos2(rect.center().x - number.size().x / 2., rect.bottom() - 8. - number.size().y);
            if metrics.best_fps.is_some() && pal.dark {
                // Preserve the original two-layer halo, its offsets, alpha and animation color.
                for (radius, alpha) in [(4., 0.05), (2., 0.09)] {
                    for step in 0..8 {
                        let offset = egui::Vec2::angled(step as f32 * std::f32::consts::FRAC_PI_4) * radius;
                        painter.galley_with_override_text_color(number_pos + offset, number.clone(), pal.success.gamma_multiply(alpha));
                    }
                }
            }
            if metrics.best_fps.is_some() {
                painter.galley(number_pos, number.clone(), hero.green);
            } else {
                // No record yet: keep the Doto placeholder softly defocused and non-numeric.
                for (offset, alpha) in [
                    (vec2(-1.1, 0.), 0.12),
                    (vec2(1.1, 0.), 0.12),
                    (vec2(0., -1.0), 0.10),
                    (vec2(0., 1.0), 0.10),
                    (vec2(-0.7, -0.7), 0.08),
                    (vec2(0.7, 0.7), 0.08),
                ] {
                    painter.galley(number_pos + offset, number.clone(), hero.green.gamma_multiply(alpha * waiting_pulse));
                }
                painter.galley(number_pos, number.clone(), hero.green.gamma_multiply(0.18 * waiting_pulse));
            }
            let number_hit = Rect::from_min_size(pos2(rect.left() + 8., number_pos.y), vec2((box_width - 16.).max(1.), number.size().y));
            let number_response = ui.interact(number_hit, Id::new(("home-hero", card.memory_filter_id(), "fps-value")), Sense::hover());
            let _number_response = if number_clipped { number_response.on_hover_text(&best_text) } else { number_response };

            // State copy, progress and telemetry badge mirror the supplied three-state HUD mockup.
            let state_color = if target_state == HeroTelemetryState::NotInstalled { hero.muted } else { hero.green };
            let state_y = rect.top() + 8.;
            let state_width = (record_text_width - 2.).max(1.);
            let state_dot_alpha = if target_state == HeroTelemetryState::Waiting { waiting_pulse } else { 0.78 };
            painter.circle_filled(pos2(record_text_x + 2.5, state_y + 5.0), 2.0, state_color.gamma_multiply(state_dot_alpha));
            let _ = paint_hero_line(
                ui, &painter, telemetry_label, style::mono(9.), state_color,
                pos2(record_text_x + 8.0, state_y), (state_width - 8.0).max(1.0),
                Id::new(("home-hero", card.memory_filter_id(), "telemetry-state")), 0.6,
            );
            let detail_y = state_y + 13.;
            let _ = paint_hero_line(
                ui, &painter, &telemetry_detail, style::sans(9.5), hero.muted,
                pos2(record_text_x, detail_y), state_width,
                Id::new(("home-hero", card.memory_filter_id(), "telemetry-detail")), 0.,
            );
            let percent_galley = painter.layout_no_wrap(progress_label.clone(), style::mono(8.), hero.muted).size();
            let track_width = (record_text_width - percent_galley.x - 10.).clamp(1., 132.);
            let progress_y = detail_y + 14.;
            let track = Rect::from_min_size(pos2(record_text_x, progress_y), vec2(track_width, 2.));
            painter.rect_filled(track, 1., hero.muted.gamma_multiply(if pal.dark { 0.22 } else { 0.18 }));
            if target_state == HeroTelemetryState::Measured {
                painter.rect_filled(
                    Rect::from_min_size(track.min, vec2(track.width() * progress_value, track.height())),
                    1.,
                    hero.green,
                );
            }
            painter.text(
                pos2(track.right() + 8., progress_y - 4.),
                egui::Align2::LEFT_TOP,
                &progress_label,
                style::mono(8.),
                hero.muted,
            );
            let badge_y = progress_y + 7.;
            let badge_text_x = record_text_x;
            let _ = paint_hero_line(
                ui, &painter, telemetry_badge, style::mono(7.5), state_color,
                pos2(badge_text_x, badge_y), (state_width - (badge_text_x - record_text_x)).max(1.0),
                Id::new(("home-hero", card.memory_filter_id(), "telemetry-badge")), 0.15,
            );
            // Keep the beam's timing, state, repaint cadence and original animation color unchanged.
            if metrics.best_fps.is_some() && !quiet {
                if !s.beam.is_some_and(|(c, _)| c == card) {
                    s.beam = Some((card, now));
                }
                let t = s.beam.map_or(1., |(_, start)| ((now - start) / BEAM_SECS) as f32);
                if t < 1. {
                    beam(&painter, rect, t.max(0.), pal.success);
                    ui.ctx().request_repaint();
                }
            } else if metrics.best_fps.is_none() {
                s.beam = None;
            }

            let note_width = record_text_width;
            let _ = paint_hero_line(
                ui, &painter, record_note, style::sans(13.), hero.muted,
                pos2(record_text_x, rect.bottom() - 8. - note_size.y), note_width,
                Id::new(("home-hero", card.memory_filter_id(), "record-note")), 0.,
            );
            y += box_height + gap;

            for index in 0..3 {
                let label_y = y;
                let _ = paint_hero_line(
                    ui, &painter, stat_labels[index], style::sans(13.), hero.muted,
                    pos2(column_x[index], label_y), column_width[index],
                    Id::new(("home-hero", card.memory_filter_id(), "metric-label", index)), 0.,
                );
                let value_y = y + stat_label_sizes[index].y + 4.;
                let value_pos = pos2(column_x[index], value_y);
                let value_id = Id::new(("home-hero", card.memory_filter_id(), "metric-value", index));
                if stat_missing[index] {
                    let _ = paint_hero_line_blurred(
                        ui, &painter, stat_values[index], style::doto(22.), stat_colors[index],
                        value_pos, column_width[index], value_id, waiting_pulse,
                    );
                } else {
                    let _ = paint_hero_line(
                        ui, &painter, stat_values[index], style::doto(22.), stat_colors[index],
                        value_pos, column_width[index], value_id, 0.,
                    );
                }
            }
        }
        y += stats_height + project_gap;

        let _ = paint_hero_line(
            ui, &painter, card.label(), name_font, hero.text,
            pos2(x, y), inner_width, Id::new(("home-hero", card.memory_filter_id(), "project-name")), 0.,
        );
        y += name_galley.size().y;
        if let Some(owner) = owner {
            y += owner_gap;
            let _ = paint_hero_line(
                ui, &painter, &owner, style::sans(13.), hero.muted,
                pos2(x, y), inner_width, Id::new(("home-hero", card.memory_filter_id(), "project-owner")), 0.,
            );
            // Account for the author row before placing hardware; otherwise the two lines overlap.
            y += owner_line_height;
        }
        y += gap;

        let _ = paint_hero_line(
            ui, &painter, hardware_text, style::sans_medium(15.), hero.text,
            pos2(x, y), inner_width, Id::new(("home-hero", card.memory_filter_id(), "hardware")), 0.,
        );
        y += hardware_size.y + gap;

        let status_color = if installed { hero.green } else { hero.muted };
        let status_icon_width = if verified { 20. } else { 0. };
        if verified {
            // Paint the verification check as a vector icon, never as a font glyph.
            let icon_rect = Rect::from_center_size(
                pos2(x + 7., y + status_size.y * 0.5),
                vec2(14., 14.),
            );
            style::icons::paint_icon(&painter, style::Icon::Check, icon_rect, hero.green);
        }
        let _ = paint_hero_line(
            ui, &painter, &status, style::sans_medium(14.), status_color,
            pos2(x + status_icon_width, y), (inner_width - status_icon_width).max(1.),
            Id::new(("home-hero", card.memory_filter_id(), "status")), 0.,
        );

        // Keep the carousel's original drag/navigation behavior: hero text does not
        // register pointer-down exclusions. Hover-only responses above provide tooltips.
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
            if hit.clicked() && !blocked && !s.dragged {
                s.go(i as f32, n, now, !self.config.reduce_motion);
            }
            // Keep the project name available to keyboard/mouse users without rendering
            // the text row below the segment indicators.
            hit.on_hover_text(card.label());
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
        // Reserve everything the bar paints, or the arrows run into the columns below.
        let bar_h = if n > 1 { BAR_GAP + BAR_H } else { 0. };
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
        let mut backdrop = [None; 2];
        if let Some((current, previous, start)) = s.amb {
            let t = ((now - start) / 0.4).clamp(0., 1.) as f32;
            let strength = if pal.dark { 0.45 } else { 0.18 };
            for (slot, (card, alpha)) in [(previous, 1. - t), (Some(current), t)].into_iter().enumerate() {
                let Some(card) = card.filter(|_| alpha > 0.) else { continue };
                let texture = s.blurred.entry(card).or_insert_with(|| {
                    ui.ctx().load_texture(format!("card-blur-{card:?}"), blurred_art(card), egui::TextureOptions::LINEAR)
                });
                let uv = cover_uv(texture.size_vec2(), stage.size(), false);
                backdrop[slot] = Some((texture.id(), uv, strength * alpha));
                egui::Image::new((texture.id(), stage.size()))
                    .uv(uv)
                    .tint(Color32::WHITE.gamma_multiply(strength * alpha))
                    .rounding(24.)
                    .paint_at(ui, stage);
            }
            if t < 1. {
                ui.ctx().request_repaint();
            }
        }

        // Left veil: solid under the info column / wave, gone before the centre card.
        // The narrow layout stacks them, so it needs none.
        let veil = (!narrow).then(|| {
            let card_left = flow.center().x - card_w / 2. - 8.;
            // 392 = where the wave ends: column offset, inner margin and wave width.
            let solid = (stage.left() + 392.).min(card_left - 120.);
            (solid, (solid + VEIL_FADE).min(card_left))
        });
        // Cards already hidden by the veil must not catch clicks.
        let mut clickable = stage;
        if let Some((solid, end)) = veil {
            clickable.min.x = (solid + end) / 2.;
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
            let hit = ui.interact(rect.intersect(if central { stage } else { clickable }), id, sense);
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
            // The project carousel intentionally has no Multi Card Glow Hover effect.
            // Its selected/hovered border below remains the only card emphasis.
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
        if let Some(edges) = veil {
            paint_left_veil(ui.painter(), stage, 24., edges, pal.surface, backdrop);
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
        let carousel_moving = carousel_transitioning(&s);
        let mut taken = self.hero_info(ui, &mut s, info, front, retained(cards, front), n, now, carousel_moving);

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
            let rect = Rect::from_min_size(pos2(stage.left(), stage.bottom() + BAR_GAP), vec2(w, BAR_H));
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
    fn left_veil_repaints_the_background_exactly() {
        assert_eq!(veil_mask(0., 100., 300.), 1.);
        assert_eq!(veil_mask(300., 100., 300.), 0.);
        let (surface, old, new, cards) = (0.1_f32, 0.8_f32, 0.3_f32, 0.9_f32);
        let alphas = [1., 0.27, 0.18];
        let over = |under: f32, color: f32, a: f32| under * (1. - a) + color * a;
        let background = over(over(surface, old, alphas[1]), new, alphas[2]);
        for mask in [0., 0.25, 0.5, 0.9, 1.] {
            let a = veil_alphas(alphas, mask);
            let out = over(over(over(cards, surface, a[0]), old, a[1]), new, a[2]);
            assert!((out - over(cards, background, mask)).abs() < 1e-5);
        }
    }

    #[test]
    fn no_data_hud_entry_replays_and_respects_reduce_motion() {
        assert_eq!(hero_entry_progress(0.0, false), 0.0);
        let middle = hero_entry_progress(HERO_ENTRY_SECS * 0.5, false);
        assert!(middle > 0.0 && middle < 1.0);
        assert_eq!(hero_entry_progress(HERO_ENTRY_SECS, false), 1.0);
        assert_eq!(hero_entry_progress(0.0, true), 1.0);
    }

    #[test]
    fn carousel_transition_status_tracks_glide_drag_and_wheel() {
        let mut state = State::default();
        assert!(!carousel_transitioning(&state));
        state.tween = Some(Tween { from: 0.0, start: 0.0, secs: 0.6, moving: false });
        assert!(carousel_transitioning(&state));
        state.tween = None;
        state.drag = Some(Drag { x: 0.0, origin: 0.0, unit: 10.0, moved: true });
        assert!(carousel_transitioning(&state));
        state.drag = None;
        state.wheel = Some(1.0);
        assert!(carousel_transitioning(&state));
        state.wheel = None;
        state.pos = 0.2;
        state.target = 0.0;
        assert!(carousel_transitioning(&state));
        state.pos = 0.0;
        assert!(!carousel_transitioning(&state));
    }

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
            ("https://git.gtahub.st/github/VGLALALA--vodka-rdna", Some("VGLALALA")),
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
    fn hero_panel_handles_missing_metrics_and_narrow_width() {
        let ctx = egui::Context::default();
        style::install_fonts(&ctx);
        let root = tempfile::tempdir().unwrap();
        let cfg = UserConfig {
            install_root: root.path().into(),
            reduce_motion: false,
            ..Default::default()
        };
        let mut app = RunnerAutoApp::new_with_config(&ctx, cfg, false);
        app.config.platform = TargetOs::Windows;

        let empty = crate::monitor::home_hero_metrics(
            &app.config,
            GpuVendor::Amd,
            HomeProjectCard::ProjectKovak,
        );
        assert!(empty.best_fps.is_none());
        assert!(empty.fps_average.is_none());
        assert!(empty.fps_1_percent_low.is_none());
        assert!(empty.score.is_none());

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(520., 520.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        for width in [390., 240.] {
                            let area = Rect::from_min_size(ui.min_rect().min, vec2(width, 360.));
                            let mut state = State::default();
                            let hits = app.hero_info(
                                ui,
                                &mut state,
                                area,
                                HomeProjectCard::ProjectKovak,
                                12,
                                14,
                                1.,
                                false,
                            );
                            assert!(hits.is_empty()); // preserve the original drag/navigation behavior
                            assert!(state.beam.is_none()); // no metrics: no halo or beam
                        }

                        let (long, clipped) = elided(
                            ui.painter(),
                            "A deliberately very long project title that must remain on one line",
                            style::sans_medium(30.),
                            Color32::WHITE,
                            90.,
                        );
                        assert!(clipped);
                        assert!(long.size().x <= 90.1);
                    });
            },
        );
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
