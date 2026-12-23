//! Ícones de traço do mockup, rasterizados em branco e tingidos pelo tema.
use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Copy, Hash, Debug, PartialEq)]
pub enum Mock { Cube, Monitor, Chip, Sliders, Expand, Window, Star, Bolt, Layers, Frames, Gauge, Gear, Refresh }

pub fn paint(p: &egui::Painter, icon: Mock, rect: Rect, color: Color32, angle: f32) {
    let ctx = p.ctx();
    let px = (rect.width() * ctx.pixels_per_point()).round().clamp(8.0, 128.0) as u32;
    let id = egui::Id::new(("mock_icon", icon, px));
    let texture = match ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        Some(t) => t,
        None => {
            let body = match icon {
                Mock::Cube => r##"<path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"></path> <polyline points="3.27 6.96 12 12.01 20.73 6.96"></polyline> <line x1="12" y1="22.08" x2="12" y2="12"></line>"##,
                Mock::Monitor => r##"<rect x="2" y="3" width="20" height="14" rx="2" ry="2"></rect> <line x1="8" y1="21" x2="16" y2="21"></line> <line x1="12" y1="17" x2="12" y2="21"></line>"##,
                Mock::Chip => r##"<rect x="4" y="4" width="16" height="16" rx="2"></rect> <rect x="9" y="9" width="6" height="6"></rect> <path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"></path>"##,
                Mock::Sliders => r##"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"##,
                Mock::Expand => r##"<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>"##,
                Mock::Window => r##"<rect x="3" y="4" width="18" height="16" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/>"##,
                Mock::Star => r##"<path d="M12 3l1.9 5.8h6.1l-4.9 3.6 1.9 5.8L12 14.6l-5 3.6 1.9-5.8-4.9-3.6h6.1L12 3z"/>"##,
                Mock::Bolt => r##"<path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/>"##,
                Mock::Layers => r##"<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>"##,
                Mock::Frames => r##"<rect x="2" y="6" width="12" height="12" rx="2"/><path d="M18 8h2a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-2"/>"##,
                Mock::Gauge => r##"<path d="M12 14l4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>"##,
                Mock::Gear => r##"<circle cx="12" cy="12" r="3"></circle> <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"></path>"##,
                Mock::Refresh => r##"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path> <path d="M21 3v5h-5"></path>"##,
            };
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##);
            let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default()) else { return };
            let Some(mut map) = tiny_skia::Pixmap::new(px, px) else { return };
            resvg::render(&tree, tiny_skia::Transform::from_scale(px as f32 / 24.0, px as f32 / 24.0), &mut map.as_mut());
            let t = ctx.load_texture("mock-icon", ColorImage::from_rgba_premultiplied([px as usize; 2], map.data()), TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);
    if angle != 0.0 { mesh.rotate(egui::emath::Rot2::from_angle(angle), rect.center()); }
    p.add(egui::Shape::mesh(mesh));
}
