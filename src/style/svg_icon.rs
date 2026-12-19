//! Ícones vetoriais a partir dos SVGs em `assets/icons/svg`.
//!
//! Cada SVG é rasterizado no tamanho físico exato (respeitando a escala do Windows), em branco, e
//! tingido com a cor do tema na hora de desenhar. A textura fica em cache por ícone e tamanho.

use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Copy, Hash, Debug)]
pub enum SvgIcon {
    Database,
    Sliders,
    Gamepad,
    Github,
    Link,
    KeyboardEnter,
}

impl SvgIcon {
    pub const ALL: [Self; 6] = [Self::KeyboardEnter, Self::Database, Self::Sliders, Self::Gamepad, Self::Github, Self::Link];

    fn source(self) -> &'static str {
        match self {
            Self::Database => include_str!("../../assets/icons/svg/database.svg"),
            Self::Sliders => include_str!("../../assets/icons/svg/sliders.svg"),
            Self::Gamepad => include_str!("../../assets/icons/svg/gamepad.svg"),
            Self::Github => include_str!("../../assets/icons/svg/github.svg"),
            Self::KeyboardEnter => include_str!("../../assets/icons/svg/keyboard-enter.svg"),
            Self::Link => include_str!("../../assets/icons/svg/link.svg"),
        }
    }
}

fn rasterize(icon: SvgIcon, pixels: u32) -> Option<ColorImage> {
    let tree = usvg::Tree::from_str(&icon.source().replace("#464455", "#ffffff"), &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(pixels, pixels)?;
    let size = tree.size();
    let transform = tiny_skia::Transform::from_scale(pixels as f32 / size.width(), pixels as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([pixels as usize; 2], pixmap.data()))
}

pub(crate) fn paint(painter: &egui::Painter, icon: SvgIcon, rect: Rect, color: Color32) {
    let ctx = painter.ctx();
    let scale = ctx.pixels_per_point();
    let pixels = (rect.width().min(rect.height()) * scale).round().clamp(1.0, 256.0) as u32;
    let id = egui::Id::new(("runnerauto_svg_icon", icon, pixels));
    let texture = match ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        Some(texture) => texture,
        None => {
            let Some(image) = rasterize(icon, pixels) else { return };
            let texture = ctx.load_texture(format!("svg-{icon:?}-{pixels}"), image, TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        }
    };
    // Alinha à grade de pixels físicos para o traço não borrar.
    let side = pixels as f32 / scale;
    let corner = rect.center() - Vec2::splat(side / 2.0);
    let min = Pos2::new((corner.x * scale).round() / scale, (corner.y * scale).round() / scale);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(texture.id(), Rect::from_min_size(min, Vec2::splat(side)), uv, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_svg_icon_renders_visible_pixels() {
        for icon in SvgIcon::ALL {
            let image = rasterize(icon, 20).expect("SVG inválido");
            assert!(image.pixels.iter().any(|pixel| pixel.a() > 0), "{icon:?} ficou vazio");
        }
    }
}
