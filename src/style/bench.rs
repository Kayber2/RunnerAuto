use super::{installed::*, sans, sans_medium, Icon};
use egui::*;
pub fn rank(mode: usize, i: usize, count: usize) -> Color32 {
    let rgb = Color32::from_rgb;
    let (a, b) = match mode {
        1 => (rgb(39, 243, 248), rgb(83, 134, 255)),
        2 => (rgb(173, 117, 255), rgb(255, 116, 192)),
        3 => (rgb(255, 69, 77), rgb(255, 182, 43)),
        _ => (GREEN(), rgb(211, 251, 94)),
    };
    let color = super::mix(a, b, i as f32 / count.saturating_sub(1).max(1) as f32);
    if LIGHT.load(std::sync::atomic::Ordering::Relaxed) { super::mix(color, Color32::BLACK, 0.40) } else { color }
}
pub fn segment_bar(ui: &mut Ui, mode: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.), Sense::hover());
    let dx = (r.width() + 4.) / 20.;
    for i in 0..20 {
        ui.painter().rect_filled(
            Rect::from_min_size(r.min + vec2(i as f32 * dx, 0.), vec2(dx - 4., 10.)),
            2.,
            rank(mode, i, 20),
        );
    }
}
pub fn tab(ui: &mut Ui, title: &str, on: bool) -> bool {
    let (r, b) = ui.allocate_exact_size(vec2(width(ui, title, Icon::None), super::CONTROL_HEIGHT), Sense::click());
    ui.painter().rect(
        r,
        16.,
        if on {
            FG()
        } else if b.hovered() {
            SELECT()
        } else {
            BG()
        },
        Stroke::new(1_f32, if b.has_focus() { GREEN() } else { EDGE() }),
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        title,
        sans(super::FS_BUTTON),
        if on { BG() } else { FG() },
    );
    b.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, title));
    b.clicked()
}
pub fn select(
    ui: &mut Ui,
    id: &str,
    label: &str,
    options: &[String],
    at: &mut usize,
    w: f32,
) -> bool {
    let old = *at;
    let (r, b) = ui.allocate_exact_size(vec2(w.min(ui.max_rect().width()), super::SELECT_HEIGHT), Sense::click());
    let title = options.get(old).map(String::as_str).unwrap_or("—");
    let p = ui.painter();
    p.rect(
        r,
        12.,
        BG(),
        Stroke::new(
            1_f32,
            if b.has_focus() || b.hovered() {
                GREEN()
            } else {
                EDGE()
            },
        ),
    );
    let c = r.right_center() - vec2(14., 0.);
    p.add(Shape::convex_polygon(
        vec![c + vec2(-4., -2.), c + vec2(4., -2.), c + vec2(0., 3.)],
        FG(),
        Stroke::NONE,
    ));
    p.with_clip_rect(
        ui.clip_rect()
            .intersect(Rect::from_min_max(r.min, r.max - vec2(24., 0.))),
    )
    .text(
        r.left_center() + vec2(10., 0.),
        Align2::LEFT_CENTER,
        title,
        sans_medium(super::SELECT_FONT),
        FG(),
    );
    b.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, format!("{label} · {title}")));
    let b = b.on_hover_text(format!("{label} · {title}"));
    let key = ui.make_persistent_id(id);
    if b.clicked() {
        ui.memory_mut(|m| m.toggle_popup(key));
    }
    if ui.memory(|m| m.is_popup_open(key)) {
        let original = ui.style().clone();
        ui.visuals_mut().window_fill = SELECT();
        ui.visuals_mut().override_text_color = Some(FG());
        ui.visuals_mut().selection.bg_fill = EDGE();
        egui::popup::popup_above_or_below_widget(
            ui,
            key,
            &b,
            if r.bottom() + 210. > ui.ctx().screen_rect().bottom() && r.top() > 210. {
                AboveOrBelow::Above
            } else {
                AboveOrBelow::Below
            },
            egui::popup::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_width((w.max(240.) - 12.).min(ui.ctx().screen_rect().width() - 30.));
                ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                    for (i, t) in options.iter().enumerate() {
                        ui.selectable_value(
                            at,
                            i,
                            RichText::new(t).font(sans(14.)).color(if old == i {
                                GREEN()
                            } else {
                                FG()
                            }),
                        );
                    }
                });
            },
        );
        ui.set_style(original);
    }
    old != *at
}
pub fn child(ui: &mut Ui, r: Rect, id: &str) -> Ui {
    let mut sub = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    sub.set_clip_rect(ui.clip_rect().intersect(r));
    sub
}
pub fn block(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    let frame = Frame::none().fill(SELECT()).rounding(14.).inner_margin(14.);
    let mut prepared = frame.begin(ui);
    let slot = prepared.content_ui.painter().add(Shape::Noop);
    let width = prepared.content_ui.available_width();
    prepared.content_ui.set_width(width);
    contents(&mut prepared.content_ui);
    let rect = prepared.content_ui.min_rect() + prepared.frame.inner_margin;
    if ui.is_rect_visible(rect) {
        if let Some(light) = super::glow::card_shape(ui.ctx(), rect, 14.) {
            prepared.content_ui.painter().set(slot, light);
        }
    }
    prepared.end(ui);
}

pub fn share_button(ui: &mut Ui, title: &str, enabled: bool) -> bool {
    let (r, b) = ui.allocate_exact_size(
        vec2(width(ui, title, Icon::None), super::CONTROL_HEIGHT),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let color = if enabled { GREEN() } else { SUB() };
    ui.painter().rect(
        r,
        16.,
        if b.hovered() && enabled {
            SELECT()
        } else {
            PANEL()
        },
        Stroke::new(
            1_f32,
            if b.has_focus() {
                FG()
            } else {
                color.gamma_multiply(0.5)
            },
        ),
    );
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, title, sans(15.), color);
    b.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, title));
    enabled && b.clicked()
}
