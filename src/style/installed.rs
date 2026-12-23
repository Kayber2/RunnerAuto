pub static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
use std::sync::atomic::Ordering::Relaxed;
use super::{glow, icons, sans, sans_medium, Icon};
use eframe::egui;
use eframe::egui::*;
#[allow(non_snake_case)]
pub fn BG() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(243,246,245) } else { Color32::BLACK } }
#[allow(non_snake_case)]
pub fn PANEL() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(255,255,255) } else { Color32::from_gray(17) } }
#[allow(non_snake_case)]
pub fn SELECT() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(228,240,235) } else { Color32::from_gray(26) } }
#[allow(non_snake_case)]
pub fn EDGE() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(203,214,209) } else { Color32::from_gray(38) } }
#[allow(non_snake_case)]
pub fn GREEN() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(0,122,90) } else { Color32::from_rgb(31, 245, 166) } }
#[allow(non_snake_case)]
pub fn RED() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(190,45,45) } else { Color32::from_rgb(255, 107, 107) } }
#[allow(non_snake_case)]
pub fn SUB() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(84,96,91) } else { Color32::from_rgb(154, 159, 156) } }
#[allow(non_snake_case)]
pub fn FG() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(17,25,22) } else { Color32::from_rgb(242, 244, 243) } }
#[allow(non_snake_case)]
pub fn WARN() -> Color32 { if LIGHT.load(Relaxed) { Color32::from_rgb(146,94,0) } else { Color32::from_rgb(242, 190, 87) } }
pub fn surface(ui: &Ui, r: Rect, selected: bool) {
    let p = ui.painter();
    p.rect(
        r,
        20.,
        if selected { SELECT() } else { PANEL() },
        Stroke::new(1_f32, if selected { GREEN() } else { EDGE() }),
    );
}
pub fn light(ui: &Ui, r: Rect, reduced: bool, key: Id) {
    if let Some(s) = glow::local_card(ui, r, key, reduced) {
        ui.painter().add(s);
    }
}
pub fn shell(ui: &Ui, r: Rect, selected: bool, reduced: bool, key: Id) {
    surface(ui, r, selected);
    light(ui, r, reduced, key);
}
/// Fade only the text side of the cover into the current surface.
pub fn fade(ui: &Ui, r: Rect) {
    let surface = PANEL();
    let mut mesh = Mesh::default();
    for (x, alpha) in [(r.left(), 255), (r.left() + r.width() * 0.40, 255), (r.left() + r.width() * 0.68, 0)] {
        for y in [r.top(), r.bottom()] {
            mesh.colored_vertex(pos2(x, y), super::tint(surface, alpha));
        }
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    ui.painter().add(mesh);
}
pub fn width(ui: &Ui, label: &str, icon: Icon) -> f32 {
    if label.is_empty() {
        super::CONTROL_HEIGHT
    } else {
        ui.painter()
            .layout_no_wrap(label.into(), sans_medium(super::FS_BUTTON), FG())
            .size()
            .x
            .ceil()
            + 28.
            + if icon == Icon::None { 0. } else { 19. }
    }
}
pub fn pill(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    hint: &str,
    color: Color32,
    enabled: bool,
    spin: bool,
) -> Response {
    let w = width(ui, label, icon);
    let (r, res) = ui.allocate_exact_size(
        vec2(w, super::CONTROL_HEIGHT),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let name = if hint.is_empty() { label } else { hint };
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    let p = ui.painter();
    let primary = color == GREEN() && enabled;
    let ink = if !enabled {
        SUB()
    } else if primary {
        BG()
    } else {
        color
    };
    p.rect(
        r,
        16.,
        if primary {
            GREEN()
        } else if enabled && res.hovered() {
            SELECT()
        } else {
            Color32::TRANSPARENT
        },
        Stroke::new(
            if res.has_focus() { 2_f32 } else { 1_f32 },
            if res.has_focus() {
                FG()
            } else if primary {
                GREEN()
            } else if enabled && color == RED() {
                RED().gamma_multiply(0.55)
            } else {
                EDGE()
            },
        ),
    );
    if icon != Icon::None {
        let center = if label.is_empty() {
            r.center()
        } else {
            r.left_center() + vec2(20., 0.)
        };
        if spin {
            let angle = ui.input(|i| i.time as f32 * 4.);
            for start in [angle, angle + std::f32::consts::PI] {
                let point = |a: f32| center + Vec2::angled(a) * 6.;
                let end = start + 2.45;
                p.add(Shape::line(
                    (0..=16)
                        .map(|i| point(start + i as f32 * 2.45 / 16.))
                        .collect(),
                    Stroke::new(1.8_f32, ink),
                ));
                p.add(Shape::convex_polygon(
                    vec![
                        point(end) + Vec2::angled(end + 1.57) * 3.,
                        point(end - 0.25) + Vec2::angled(end) * 3.,
                        point(end - 0.25) - Vec2::angled(end) * 3.,
                    ],
                    ink,
                    Stroke::NONE,
                ));
            }
            ui.ctx().request_repaint();
        } else if icon == Icon::External && label.is_empty() {
            for dx in [-6., 0., 6.] {
                p.circle_filled(center + vec2(dx, 0.), 1.5, ink);
            }
        } else {
            icons::paint_icon(p, icon, Rect::from_center_size(center, vec2(14., 14.)), ink);
        }
    }
    if !label.is_empty() {
        p.text(
            r.center() + vec2(if icon == Icon::None { 0. } else { 9. }, 0.),
            Align2::CENTER_CENTER,
            label,
            sans_medium(super::FS_BUTTON),
            ink,
        );
    }
    if hint.is_empty() {
        res
    } else {
        res.on_hover_text(hint).on_disabled_hover_text(hint)
    }
}
pub fn button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    pill(ui, label, Icon::None, "", FG(), enabled, false).clicked() && enabled
}
pub fn popup(ui: &mut Ui, r: &Response, body: impl FnOnce(&mut Ui)) {
    let id = r.id.with("menu");
    if r.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
        return;
    }
    let original = ui.style().clone();
    ui.visuals_mut().window_fill = SELECT();
    ui.visuals_mut().window_stroke = Stroke::new(1_f32, EDGE());
    ui.style_mut().override_font_id = Some(sans(super::FS_BUTTON));
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        r,
        if r.rect.bottom() + 330. > ui.ctx().screen_rect().bottom() {
            AboveOrBelow::Above
        } else {
            AboveOrBelow::Below
        },
        egui::popup::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_min_width(208.);
            ui.spacing_mut().interact_size = vec2(202., 32.);
            body(ui);
        },
    );
    ui.set_style(original);
}
#[derive(Clone, Default)]
struct Motion {
    from: f32,
    to: f32,
    t: f32,
    max: f32,
    offset: f32,
}
pub fn list(ui: &mut Ui, reduced: bool, body: impl FnOnce(&mut Ui)) {
    motion_list(ui, reduced, false, body)
}
pub fn motion_list(ui: &mut Ui, reduced: bool, hidden: bool, body: impl FnOnce(&mut Ui)) {
    use egui::scroll_area::ScrollBarVisibility;
    let id = ui.make_persistent_id(("installed-list-motion", hidden));
    let mut m = ui.data(|d| d.get_temp::<Motion>(id)).unwrap_or_default();
    let delta = if ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.input_mut(|i| {
            let dy = i.raw_scroll_delta.y;
            i.smooth_scroll_delta.y = 0.;
            dy
        })
    } else {
        0.
    };
    if delta != 0. {
        m.from = m.offset;
        m.to = (m.to - delta).clamp(0., m.max);
        m.t = 0.;
    }
    m.t = if reduced {
        1.
    } else {
        (m.t + ui.input(|i| i.stable_dt.min(0.05)) / 0.28).min(1.)
    };
    let t = m.t * m.t * (3. - 2. * m.t);
    let y = m.from + (m.to - m.from) * t;
    let out = ScrollArea::vertical()
        .scroll_bar_visibility(if hidden {
            ScrollBarVisibility::AlwaysHidden
        } else {
            ScrollBarVisibility::VisibleWhenNeeded
        })
        .id_salt("installed-project-list")
        .auto_shrink([false, false])
        .vertical_scroll_offset(y)
        .show(ui, body);
    m.max = (out.content_size.y - out.inner_rect.height()).max(0.);
    m.offset = out.state.offset.y.clamp(0., m.max);
    if (m.offset - y).abs() > 0.5 {
        m.to = m.offset;
        m.from = m.offset;
        m.t = 1.;
    }
    if m.t < 1. && (m.to - m.offset).abs() > 0.1 {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, m));
}
