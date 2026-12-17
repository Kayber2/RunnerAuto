//! Bandeiras SVG para o seletor de idioma. Os arquivos usam códigos ISO 3166-1 alpha-2.
//! Os desenhos do pacote são vetores compactos locais; não há consultas externas em runtime.
use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};

fn source(code: &str) -> Option<&'static str> {
    Some(match code {
        "br" => include_str!("../../assets/icons/flags/br.svg"),
        "us" => include_str!("../../assets/icons/flags/us.svg"),
        "es" => include_str!("../../assets/icons/flags/es.svg"),
        _ => return None,
    })
}

fn rasterize(code: &str, width: u32, height: u32) -> Option<ColorImage> {
    let tree = usvg::Tree::from_str(source(code)?, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let size = tree.size();
    let transform = tiny_skia::Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([width as usize, height as usize], pixmap.data()))
}

pub fn paint(painter: &egui::Painter, ctx: &egui::Context, code: &str, rect: Rect) {
    let scale = ctx.pixels_per_point();
    let width = (rect.width() * scale).round().clamp(1.0, 512.0) as u32;
    let height = (rect.height() * scale).round().clamp(1.0, 512.0) as u32;
    let id = egui::Id::new(("runnerauto_language_flag", code, width, height));
    let texture = match ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        Some(texture) => texture,
        None => {
            let Some(image) = rasterize(code, width, height) else { return; };
            let texture = ctx.load_texture(format!("language-flag-{code}-{width}x{height}"), image, TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        }
    };
    painter.rect_filled(rect.expand(1.0), 4.0, Color32::from_black_alpha(30));
    painter.image(texture.id(), rect, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    painter.rect_stroke(rect, 3.0, egui::Stroke::new(1.0_f32, Color32::from_black_alpha(54)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_flag_is_valid_svg() {
        for code in ["br","us","es"] {
            assert!(rasterize(code, 90, 60).is_some(), "invalid flag: {code}");
        }
    }
}
