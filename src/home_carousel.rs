//! Continuous project ring. Only a settled destination changes the active installation.
use super::*;
use egui::{vec2, Id, Key, Rect, Sense, Ui};
use std::time::Duration;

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
#[derive(Default)]
pub(super) struct State {
    pub blocked: bool,
    pub toolbar: Option<egui::Pos2>,
    anchor: Option<HomeProjectCard>,
    pos: f32,
    target: f32,
    drag: Option<(f32, f32)>,
    wheel: Option<f64>,
    settled: Option<f64>,
    fade: f64,
    next: Option<f64>,
}
impl State {
    pub fn reset(&mut self) {
        self.anchor = None;
    }
    fn go(&mut self, to: f32, n: usize) {
        self.target = self.pos + wrap(bounded(to, n) - self.pos, n);
        self.wheel = None;
        self.next = None;
        self.settled = None;
    }
}
fn label(r: &egui::Response, name: &str) {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if r.hovered() {
        r.clone().on_hover_text(name);
    }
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
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.config.carousel_seconds, 1.0..=30.)
                                .step_by(0.1)
                                .suffix(" s")
                                .text(title),
                        )
                        .changed();
                },
            );
        });
        if changed {
            self.carousel.reset();
            save_config(&self.config);
        }
    }
    pub(super) fn draw_ring(&mut self, ui: &mut Ui, cards: &[HomeProjectCard]) {
        let n = cards.len();
        let screen = ui.ctx().screen_rect();
        let w = ui.available_width();
        let inline = self.carousel.toolbar.take();
        let compact = screen.height() < 980.;
        let controls = if inline.is_some() { 0. } else { 34. };
        let gap = if compact {
            6.
        } else {
            style::central_vertical_margin(screen.width())
        };
        let mut size = style::project_carousel_metrics(w, screen.height());
        if compact && w >= 1000. {
            let reserve = if cfg!(target_os = "linux") {
                590.
            } else {
                550.
            };
            let cap = (screen.height() - reserve - controls
                + if self.config.smart_project_filter_enabled {
                    0.
                } else {
                    50.
                })
            .max(108.);
            size *= (cap / size.y).min(1.);
        }
        let step = size.x * 0.8;
        let (_, area) = ui.allocate_space(vec2(w, size.y + controls + gap));
        let strip = Rect::from_min_size(area.min, vec2(w, size.y));
        let focus = Id::new("home-ring-center");
        let now = ui.input(|i| i.time);
        let quiet = self.config.reduce_motion;
        let mut s = std::mem::take(&mut self.carousel);
        if s.anchor != Some(self.selected_home_project) {
            let k = retained(cards, self.selected_home_project);
            if cards[k] != self.selected_home_project {
                self.select_home_project(cards[k]);
            }
            s = State {
                anchor: Some(cards[k]),
                pos: k as f32,
                target: k as f32,
                fade: now,
                blocked: s.blocked,
                ..Default::default()
            };
        }
        let blocked = s.blocked
            || self.project_filter_panel_open
            || ui.memory(|m| m.any_popup_open())
            || self.hidden_to_tray
            || self.edge_dock.hidden()
            || !ui.input(|i| i.focused);
        let over = ui.rect_contains_pointer(strip);
        let paused = blocked
            || self.fps.pauses_carousel()
            || inline.is_some_and(|mid| {
                ui.rect_contains_pointer(Rect::from_center_size(mid, vec2(408., 40.)))
            })
            || ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .is_some_and(|p| p.y >= area.top() && p.x >= area.left() && p.x <= area.right())
            });
        let mut toggle = false;
        if !blocked {
            if ui.memory(|m| m.has_focus(focus)) {
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        focus,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            ..Default::default()
                        },
                    )
                });
                ui.input_mut(|i| {
                    for (key, dest) in [
                        (Key::ArrowLeft, s.target.round() - 1.),
                        (Key::ArrowRight, s.target.round() + 1.),
                        (Key::Home, 0.),
                        (Key::End, (n - 1) as f32),
                    ] {
                        if i.consume_key(egui::Modifiers::NONE, key) {
                            s.go(dest, n);
                        }
                    }
                    toggle = i.consume_key(egui::Modifiers::NONE, Key::Space);
                });
            }
            if over && n > 1 {
                let delta = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
                let v = if delta.x.abs() > delta.y.abs() {
                    delta.x
                } else {
                    delta.y
                };
                if v != 0. {
                    s.target = bounded(s.target - v / 100., n);
                    s.wheel = Some(now + 0.14);
                    s.next = None;
                    s.settled = None;
                }
                if ui.input(|i| i.pointer.primary_pressed()) {
                    s.drag = ui.input(|i| i.pointer.interact_pos()).map(|p| (p.x, s.pos));
                    ui.memory_mut(|m| m.request_focus(focus));
                }
            }
        } else {
            s.drag = None;
        }
        if let Some((x, origin)) = s.drag {
            let (p, down, v) = ui.input(|i| {
                (
                    i.pointer.interact_pos(),
                    i.pointer.primary_down(),
                    i.pointer.velocity().x,
                )
            });
            if let Some(p) = p.filter(|p| (p.x - x).abs() > 4.) {
                s.pos = bounded(origin + (x - p.x) / step, n);
                s.target = s.pos;
                s.wheel = None;
                s.settled = None;
                if !down {
                    s.go(snap(s.pos, -v / step, n), n);
                }
            }
            if !down {
                s.drag = None;
                if s.target.fract() != 0. {
                    s.go(s.target.round(), n);
                }
            }
        }
        if let Some(t) = s.wheel {
            if now >= t {
                s.go(s.target.round(), n);
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(t - now));
            }
        }
        let pal = self.pal;
        let mid = inline.unwrap_or(strip.center_bottom() + vec2(0., 17.));
        let active = index(s.pos, n);
        ui.painter().text(
            mid - vec2(154., 0.),
            egui::Align2::CENTER_CENTER,
            format!("{:02} / {:02}", active + 1, n),
            style::doto(17.),
            pal.text_primary,
        );
        for (i, card) in cards.iter().enumerate() {
            let c = mid + vec2((i as f32 - (n - 1) as f32 / 2.) * 13., 0.);
            let hit = ui.interact(
                Rect::from_center_size(c, vec2(13., 26.)),
                focus.with(("segment", i)),
                Sense::click(),
            );
            ui.painter().rect_filled(
                Rect::from_center_size(c, vec2(9., 9.)),
                1.,
                if active == i {
                    pal.success
                } else {
                    pal.border_visible
                },
            );
            label(&hit, card.label());
            if !blocked && hit.clicked() {
                s.go(i as f32, n);
            }
        }
        let playing = self.config.carousel_auto && n > 2 && !quiet;
        let names = [
            self.tr("Anterior", "Previous", "Anterior"),
            if playing {
                self.tr("Pausar", "Pause", "Pausar")
            } else {
                self.tr("Iniciar autoplay", "Start carousel autoplay", "Iniciar reproducción automática")
            },
            self.tr("Próximo projeto", "Next project", "Proyecto siguiente"),
        ];
        for (i, name) in names.into_iter().enumerate() {
            let c = mid + vec2(116. + i as f32 * 34., 0.);
            let play = i == 1;
            let enabled = if play {
                n > 2 && !quiet
            } else {
                n > 2 || if i == 0 { active > 0 } else { active + 1 < n }
            };
            let hit = ui.interact(
                Rect::from_center_size(c, vec2(31., 31.)),
                focus.with(("control", i)),
                Sense::click(),
            );
            label(&hit, name);
            let ink = if !enabled {
                pal.text_disabled
            } else if play {
                egui::Color32::BLACK
            } else {
                pal.text_primary
            };
            ui.painter().circle(
                c,
                if play { 15. } else { 12. },
                if play && enabled {
                    pal.success
                } else {
                    pal.surface
                },
                Stroke::new(
                    1_f32,
                    if hit.hovered() {
                        pal.success
                    } else {
                        pal.border_visible
                    },
                ),
            );
            if play && playing {
                for x in [-2., 2.] {
                    ui.painter().line_segment(
                        [c + vec2(x, -5.), c + vec2(x, 5.)],
                        Stroke::new(1.5_f32, ink),
                    );
                }
            } else {
                style::icons::paint_icon(
                    ui.painter(),
                    [style::Icon::Back, style::Icon::Play, style::Icon::Forward][i],
                    Rect::from_center_size(c, vec2(16., 16.)),
                    ink,
                );
            }
            if enabled && !blocked && hit.clicked() {
                if play {
                    toggle = true;
                } else {
                    s.go(s.target.round() + if i == 0 { -1. } else { 1. }, n);
                }
            }
        }
        if toggle && n > 2 && !quiet {
            self.config.carousel_auto = !self.config.carousel_auto;
            save_config(&self.config);
            ui.ctx().request_repaint();
        }
        if autoplay(
            n,
            self.config.carousel_auto,
            quiet,
            paused || s.drag.is_some() || s.wheel.is_some(),
        ) {
            let deadline = *s
                .next
                .get_or_insert(now + self.config.carousel_seconds.clamp(1., 30.) as f64);
            if now >= deadline {
                s.go(s.target.round() + 1., n);
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(deadline - now));
            }
        } else {
            s.next = None;
        }
        s.pos =
            Self::project_gallery_interpolate(s.pos, s.target, ui.input(|i| i.stable_dt), quiet);
        if (s.target - s.pos).abs() < 0.005 {
            s.pos = s.target;
        }
        if s.pos != s.target || s.drag.is_some() {
            s.settled = None;
            ui.ctx().request_repaint();
        } else if s.wheel.is_none() && !blocked {
            let k = index(s.pos, n);
            s.pos = k as f32;
            s.target = s.pos;
            if cards[k] != self.selected_home_project {
                let wait = *s.settled.get_or_insert(now + 0.15) - now;
                if wait <= 0. {
                    self.select_home_project(cards[k]);
                    s.anchor = Some(cards[k]);
                    ui.ctx().request_repaint();
                } else {
                    ui.ctx()
                        .request_repaint_after(Duration::from_secs_f64(wait));
                }
            }
        }
        let fade = if quiet {
            1.
        } else {
            ((now - s.fade) / 0.18).clamp(0., 1.) as f32
        };
        if fade < 1. {
            ui.ctx().request_repaint();
        }
        let mut order = [(0usize, 0f32); HomeProjectCard::ALL.len()];
        for (i, pair) in order[..n].iter_mut().enumerate() {
            *pair = (i, wrap(i as f32 - s.pos, n));
        }
        order[..n].sort_unstable_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let center = index(s.pos, n);
        for &(i, d) in &order[..n] {
            if d.abs() >= 5. {
                continue;
            }
            let (scale, light) = slot(d);
            let rect = Rect::from_center_size(strip.center() + vec2(d * step, 0.), size * scale);
            if rect.width() < 2. || !rect.intersects(strip) {
                continue;
            }
            let central = i == center;
            let mut sense = Sense::click();
            sense.focusable = central;
            let hit = ui.interact(
                rect,
                if central {
                    focus
                } else {
                    focus.with(("side", cards[i]))
                },
                sense,
            );
            let mut layer = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            layer.set_clip_rect(ui.clip_rect().intersect(strip.expand(4.)));
            layer.multiply_opacity(scale * if central { 1. } else { fade });
            self.tinted_art(&layer, rect, cards[i], light);
            layer.multiply_opacity(light);
            self.card_details(
                &layer,
                cards[i],
                &hit,
                central,
                rect.width() / style::PROJECT_CARD_REFERENCE_WIDTH,
                scale >= 0.5,
            );
            if !blocked && hit.clicked() && !toggle {
                s.go(i as f32, n);
                ui.memory_mut(|m| m.request_focus(focus));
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
    fn sizes() {
        for (w, h) in [(1280., 720.), (1366., 768.), (1600., 900.), (1920., 1080.)] {
            let m = style::project_carousel_metrics(w, h);
            assert!(m.y <= h * 0.26 + 0.01);
            assert!(m.y + 34. <= style::project_gallery_metrics(w, h).card_height + 48.01);
        }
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
        assert_eq!(app.selected_home_project, cards[0]);
        frame(&mut app, 0.20, vec![]);
        assert_eq!(app.selected_home_project, cards[2]);
        app.project_filter_panel_open = true;
        frame(&mut app, 0.22, key(Key::Home));
        frame(&mut app, 0.45, vec![]);
        assert_eq!(app.selected_home_project, cards[2]);
        app.project_filter_panel_open = false;
        let point = egui::pos2(640., 65.);
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let left = point - vec2(104., 0.);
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
