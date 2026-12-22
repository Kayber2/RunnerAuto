//! # Ícones do RunnerAuto Style
//!
//! Conjunto fechado de ícones geométricos desenhados com o `Painter` (sem imagens nem fontes de
//! ícones): traço de 1,5 px, cantos arredondados, legíveis de 14 a 20 px. Para um ícone novo,
//! acrescente a variante em [`Icon`] e o desenho em `paint_icon`.

use super::svg_icon::{self, SvgIcon};
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Search,
    None,
    /// Fechar/limpar: duas diagonais em traço.
    Close,
    Play,
    Stop,
    Download,
    External,
    /// Corrente: identifica links de repositórios.
    Link,
    KeyboardEnter,
    Gear,
    Back,
    /// Avançar: chevron espelhado de Back, para o controle à direita.
    Forward,
    /// Navegação vertical flutuante da página.
    ScrollUp,
    ScrollDown,
    Refresh,
    Undo,
    History,
    Benchmarks,
    Pin,
    Check,
    /// Tela inicial (casa em traço, sem preenchimento).
    Home,
    /// Instalados: controle de jogo (SVG).
    Gamepad,
    /// Cache/armazenamento: banco de dados em cilindro (SVG).
    Database,
    /// Central de notificações.
    Bell,
    /// Ajuda: círculo com ponto central, no espírito do pontilhado Nothing.
    Help,
    /// Pasta do jogo.
    Folder,
    /// Save/partida: disco com faixa.
    Save,
    /// Remover arquivo ou cache.
    Trash,
    /// Idioma: globo em traço.
    Language,
    /// Aparência: meia-lua.
    Moon,
    /// Comportamento: engrenagem sobre linha (automação).
    Behavior,
    /// Hardware: chip com pinos.
    Hardware,
    /// Computador de mesa: monitor com gabinete ao lado.
    Pc,
    /// Aparência: sol geométrico, legível em tamanhos pequenos.
    Appearance,
    /// Comportamento: três controles deslizantes independentes (SVG).
    Sliders,
    /// Instalação: pasta com seta de entrada.
    Install,
    /// Sobre: ponto de interrogação legível.
    About,
    /// Apoiar: xícara de café estilizada para o atalho Ko-fi.
    Coffee,
    /// Coração geométrico em traço.
    Heart,
    /// GitHub: marca oficial (SVG), para o link do repositório.
    Github,
}

pub(crate) fn paint_icon(p: &egui::Painter, icon: Icon, c: Rect, color: Color32) {
    let s = Stroke::new(1.65_f32, color);
    match icon {
        Icon::None => {}
        Icon::Search => {
            let r = c.width().min(c.height()) * 0.28;
            let center = c.center() - Vec2::splat(r * 0.34);
            p.circle_stroke(center, r, s);
            p.line_segment([center + Vec2::splat(r * 0.71), center + Vec2::splat(r * 1.58)], s);
        }
        Icon::Pin => {
            let x = c.center().x; let y = c.center().y; let r = c.width().min(c.height()) * 0.26;
            p.line_segment([Pos2::new(x-r,y-r),Pos2::new(x+r,y-r)],s);
            p.line_segment([Pos2::new(x-r*0.55,y-r),Pos2::new(x-r*0.55,y)],s);
            p.line_segment([Pos2::new(x+r*0.55,y-r),Pos2::new(x+r*0.55,y)],s);
            p.line_segment([Pos2::new(x-r,y),Pos2::new(x+r,y)],s);
            p.line_segment([Pos2::new(x,y),Pos2::new(x,y+r*1.6)],s);
        }
        Icon::Close => {
            let inset_x = c.width() * 0.27;
            let inset_y = c.height() * 0.27;
            p.line_segment(
                [
                    Pos2::new(c.left() + inset_x, c.top() + inset_y),
                    Pos2::new(c.right() - inset_x, c.bottom() - inset_y),
                ],
                s,
            );
            p.line_segment(
                [
                    Pos2::new(c.right() - inset_x, c.top() + inset_y),
                    Pos2::new(c.left() + inset_x, c.bottom() - inset_y),
                ],
                s,
            );
        }
        Icon::Play => {
            let pts = vec![c.left_top() + Vec2::new(2.0, 0.0), c.right_center(), c.left_bottom() + Vec2::new(2.0, 0.0)];
            p.add(Shape::closed_line(pts, s));
        }
        Icon::Stop => {
            p.rect_stroke(c.shrink(1.5), Rounding::ZERO, s);
        }
        Icon::Download => {
            let x = c.center().x;
            let tip = Pos2::new(x, c.bottom() - 4.0);
            p.line_segment([Pos2::new(x, c.top()), tip], s);
            p.line_segment([Pos2::new(x - 4.5, tip.y - 4.5), tip], s);
            p.line_segment([Pos2::new(x + 4.5, tip.y - 4.5), tip], s);
            p.line_segment([Pos2::new(c.left() + 1.0, c.bottom()), Pos2::new(c.right() - 1.0, c.bottom())], s);
        }
        Icon::Gear => {
            // Engrenagem compacta com dentes integrados ao contorno (evita aparência de estrela).
            let center = c.center();
            let base = c.width() * 0.31;
            let tooth = c.width() * 0.43;
            let mut points = Vec::with_capacity(48);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                for (offset, radius) in [
                    (-0.50_f32, base), (-0.30, base), (-0.23, tooth),
                    (0.23, tooth), (0.30, base), (0.50, base),
                ] {
                    let angle = a + offset * std::f32::consts::TAU / 8.0;
                    points.push(center + Vec2::angled(angle) * radius);
                }
            }
            p.add(Shape::closed_line(points, s));
            p.circle_stroke(center, c.width() * 0.145, s);
        }
        Icon::Undo => {
            let at = |x:f32,y:f32| c.min + Vec2::new(c.width()*x,c.height()*y);
            let stroke=Stroke::new(2.0_f32,color);
            let mut points=vec![at(0.15,0.34),at(0.60,0.34)];
            for n in 1..=18 {
                let angle=std::f32::consts::PI*(n as f32/18.-0.5);
                points.push(at(0.60+0.23*angle.cos(),0.57+0.23*angle.sin()));
            }
            points.push(at(0.32,0.8));
            p.add(Shape::line(points,stroke));
            p.add(Shape::line(vec![at(0.35,0.14),at(0.15,0.34),at(0.35,0.54)],stroke));
        }
        Icon::Refresh => {
            let center = c.center();
            let r = c.width() * 0.38;
            let start = -0.6_f32;
            let sweep = std::f32::consts::TAU * 0.82;
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let a = start + sweep * (i as f32 / 24.0);
                center + Vec2::new(a.cos(), a.sin()) * r
            }).collect();
            let end = *pts.last().unwrap();
            p.add(Shape::line(pts, s));
            let a_end = start + sweep;
            let tangent = Vec2::new(-a_end.sin(), a_end.cos());
            let normal = Vec2::new(a_end.cos(), a_end.sin());
            p.line_segment([end, end - tangent * 5.0 + normal * 3.5], s);
            p.line_segment([end, end - tangent * 5.0 - normal * 3.5], s);
        }
        Icon::Benchmarks => {
            let side = c.width().min(c.height());
            for (index, height) in [0.36, 0.76, 0.55].into_iter().enumerate() {
                let x = c.center().x + (index as f32 - 1.) * side * 0.29;
                let bottom = c.center().y + side * 0.38;
                p.line_segment([Pos2::new(x,bottom), Pos2::new(x,bottom-side*height)], Stroke::new(side*0.15,color));
            }
        }
        Icon::History => {
            let center = c.center();
            let r = c.width() * 0.38;
            let start = std::f32::consts::PI * 1.1;
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let a = start + std::f32::consts::TAU * 0.83 * i as f32 / 24.0;
                center + Vec2::new(a.cos(), a.sin()) * r
            }).collect();
            let tip = pts[0];
            p.add(Shape::line(pts, s));
            p.line_segment([tip, tip + Vec2::new(0.0, -4.0)], s);
            p.line_segment([tip, tip + Vec2::new(4.0, 0.0)], s);
            p.line_segment([center + Vec2::new(0.0, -4.0), center], s);
            p.line_segment([center, center + Vec2::new(3.5, 2.0)], s);
        }
        Icon::Check => {
            // Marca de confirmação enxuta, alinhada ao traço dos demais ícones.
            let a = Pos2::new(c.left() + 2.5, c.center().y);
            let b = Pos2::new(c.center().x - 1.0, c.bottom() - 3.0);
            let d = Pos2::new(c.right() - 2.0, c.top() + 3.0);
            p.line_segment([a, b], s);
            p.line_segment([b, d], s);
        }
        Icon::Back => {
            let pts = vec![
                Pos2::new(c.right() - 4.0, c.top() + 1.0),
                Pos2::new(c.left() + 4.0, c.center().y),
                Pos2::new(c.right() - 4.0, c.bottom() - 1.0),
            ];
            p.add(Shape::line(pts, s));
        }
        Icon::Forward => {
            // Mesmo chevron de Back, virado para a direita.
            let pts = vec![
                Pos2::new(c.left() + 4.0, c.top() + 1.0),
                Pos2::new(c.right() - 4.0, c.center().y),
                Pos2::new(c.left() + 4.0, c.bottom() - 1.0),
            ];
            p.add(Shape::line(pts, s));
        }
        Icon::ScrollUp | Icon::ScrollDown => {
            let up = icon == Icon::ScrollUp;
            let y = if up { c.center().y - 1.0 } else { c.center().y + 1.0 };
            let direction = if up { 1.0 } else { -1.0 };
            let pts = vec![
                Pos2::new(c.center().x - 5.0, y + 3.5 * direction),
                Pos2::new(c.center().x, y - 2.5 * direction),
                Pos2::new(c.center().x + 5.0, y + 3.5 * direction),
            ];
            p.add(Shape::line(pts, Stroke::new(1.8_f32, color)));
        }
        Icon::External => {
            let a = c.left_bottom() + Vec2::new(1.0, -1.0);
            let b = c.right_top() + Vec2::new(-1.0, 1.0);
            p.line_segment([a, b], s);
            p.line_segment([b - Vec2::new(6.0, 0.0), b], s);
            p.line_segment([b, b + Vec2::new(0.0, 6.0)], s);
        }
        Icon::KeyboardEnter => svg_icon::paint(p, SvgIcon::KeyboardEnter, c.expand(c.width() * 0.16), color),
        Icon::Link => svg_icon::paint(p, SvgIcon::Link, c, color),
        Icon::Home => {
            // Casa geométrica: telhado contínuo, paredes e porta central.
            let cx = c.center().x;
            let roof = Pos2::new(cx, c.top() + 1.5);
            let left = Pos2::new(c.left() + 1.5, c.center().y + 0.5);
            let right = Pos2::new(c.right() - 1.5, c.center().y + 0.5);
            p.add(Shape::line(vec![left, roof, right], s));
            let wall_top = c.center().y + 0.5;
            let wall_bottom = c.bottom() - 1.5;
            p.line_segment([Pos2::new(c.left() + 3.5, wall_top), Pos2::new(c.left() + 3.5, wall_bottom)], s);
            p.line_segment([Pos2::new(c.right() - 3.5, wall_top), Pos2::new(c.right() - 3.5, wall_bottom)], s);
            p.line_segment([Pos2::new(c.left() + 3.5, wall_bottom), Pos2::new(c.right() - 3.5, wall_bottom)], s);
            let door = Rect::from_min_max(Pos2::new(cx - 2.2, c.center().y + 3.2), Pos2::new(cx + 2.2, wall_bottom));
            p.line_segment([door.left_top(), door.right_top()], s);
            p.line_segment([door.left_top(), door.left_bottom()], s);
            p.line_segment([door.right_top(), door.right_bottom()], s);
        }
        Icon::Database => svg_icon::paint(p, SvgIcon::Database, c, color),
        Icon::Bell => {
            // Sino com cúpula contínua, base e badalo visível. A geometria acompanha
            // o retângulo para manter o mesmo peso visual em ícones de 18, 20 ou 22 px.
            let center = c.center();
            let scale = c.width() / 18.0;
            let point = |x: f32, y: f32| Pos2::new(center.x + x * scale, center.y + y * scale);
            let icon_stroke = Stroke::new(1.65 * scale, color);
            let bell = vec![
                point(-6.2, 3.1), point(-5.1, 1.5), point(-4.7, -2.1),
                point(-3.1, -5.1), point(0.0, -6.7), point(3.1, -5.1),
                point(4.7, -2.1), point(5.1, 1.5), point(6.2, 3.1),
            ];
            p.add(Shape::line(bell, icon_stroke));
            p.line_segment([point(-6.2, 3.1), point(6.2, 3.1)], icon_stroke);
            p.add(Shape::line(vec![
                point(-2.2, 5.0), point(-1.2, 6.0), point(1.2, 6.0), point(2.2, 5.0),
            ], icon_stroke));
        }
        Icon::Help => {
            let center = c.center();
            let scale = c.width() / 18.0;
            p.circle_stroke(center, c.width() * 0.42, Stroke::new(1.65 * scale, color));
            p.circle_filled(center, 1.6 * scale, color);
        }
        Icon::Folder => {
            // Silhueta de pasta com aba integrada e frente levemente inclinada.
            // As coordenadas são normalizadas para continuar legível em 14–22 px.
            let scale = (c.width().min(c.height()) / 18.0).max(0.65);
            let at = |x: f32, y: f32| Pos2::new(c.left() + x * scale, c.top() + y * scale);
            let folder_stroke = Stroke::new(1.55 * scale, color);
            let outline = vec![
                at(2.0, 5.0), at(2.0, 4.0), at(3.0, 3.0), at(7.3, 3.0),
                at(9.0, 5.0), at(15.5, 5.0), at(16.2, 5.8), at(15.2, 14.8),
                at(3.0, 14.8), at(2.0, 13.8), at(2.0, 5.0),
            ];
            p.add(Shape::line(outline, folder_stroke));
            p.line_segment([at(2.2, 7.0), at(16.0, 7.0)], Stroke::new(1.1 * scale, color));
        }
        Icon::Save => {
            // Disco: corpo com cantos cortados e faixa interna.
            p.rect_stroke(Rect::from_min_max(Pos2::new(c.left() + 1.5, c.top() + 1.5), Pos2::new(c.right() - 1.5, c.bottom() - 1.5)), Rounding::same(2.0), s);
            p.rect_stroke(Rect::from_min_max(Pos2::new(c.left() + 4.0, c.center().y + 1.0), Pos2::new(c.right() - 4.0, c.bottom() - 3.0)), Rounding::same(1.0), s);
        }
        Icon::Trash => {
            // Lixeira: tampa + corpo em traço.
            p.line_segment([Pos2::new(c.center().x - 3.0, c.top() + 1.5), Pos2::new(c.center().x + 3.0, c.top() + 1.5)], s);
            p.line_segment([Pos2::new(c.left() + 2.0, c.top() + 3.0), Pos2::new(c.right() - 2.0, c.top() + 3.0)], s);
            p.line_segment([Pos2::new(c.left() + 3.0, c.top() + 3.0), Pos2::new(c.left() + 3.5, c.bottom() - 1.5)], s);
            p.line_segment([Pos2::new(c.right() - 3.0, c.top() + 3.0), Pos2::new(c.right() - 3.5, c.bottom() - 1.5)], s);
            p.line_segment([Pos2::new(c.left() + 3.5, c.bottom() - 1.5), Pos2::new(c.right() - 3.5, c.bottom() - 1.5)], s);
        }
        Icon::Language => {
            // Globo com meridiano e paralelos curvos. Os traços permanecem separados
            // e centralizados, evitando o aspecto de alvo/cruz que aparecia em 20 px.
            let center = c.center();
            let r = c.width() * 0.39;
            p.circle_stroke(center, r, s);

            let meridian: Vec<Pos2> = (0..=24).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 24.0;
                Pos2::new(center.x + a.cos() * r * 0.48, center.y + a.sin() * r)
            }).collect();
            p.add(Shape::line(meridian, s));

            for sign in [-1.0_f32, 1.0_f32] {
                let offset = sign * r * 0.43;
                let latitude_radius = (r * r - offset * offset).sqrt() * 0.94;
                let latitude: Vec<Pos2> = (0..=16).map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 16.0;
                    Pos2::new(
                        center.x - latitude_radius * a.cos(),
                        center.y + offset + a.sin() * r * 0.055,
                    )
                }).collect();
                p.add(Shape::line(latitude, s));
            }
        }
        Icon::Moon => {
            // Crescente em traço: arco externo + arco interno, traçados como polilinha.
            let center = c.center();
            let r = c.width() * 0.42;
            let arc_pts = |radius: f32, a0: f32, a1: f32| -> Vec<Pos2> {
                (0..=16).map(|i| {
                    let a = a0 + (a1 - a0) * (i as f32 / 16.0);
                    center + Vec2::new(a.cos(), a.sin()) * radius
                }).collect()
            };
            p.add(Shape::line(arc_pts(r, std::f32::consts::FRAC_PI_2 * 0.35, std::f32::consts::FRAC_PI_2 * 1.75), s));
            p.add(Shape::line(arc_pts(r * 0.62, std::f32::consts::FRAC_PI_2 * 1.9, std::f32::consts::FRAC_PI_2 * 3.1), s));
        }
        Icon::Behavior => {
            let center = c.center();
            let r = c.width() * 0.30;
            p.circle_stroke(Pos2::new(center.x, center.y - r * 0.6), r, s);
            p.line_segment([Pos2::new(c.left() + 2.0, c.bottom() - 2.0), Pos2::new(c.right() - 2.0, c.bottom() - 2.0)], s);
            p.line_segment([Pos2::new(center.x, center.y + r * 0.4), Pos2::new(center.x, c.bottom() - 4.0)], s);
        }
        Icon::Pc => {
            let point = |x: f32, y: f32| Pos2::new(c.left() + c.width() * x, c.top() + c.height() * y);
            let monitor = Rect::from_min_max(point(0.04, 0.16), point(0.68, 0.63));
            p.rect_stroke(monitor, Rounding::same(2.0), s);
            p.line_segment([point(0.36, 0.63), point(0.36, 0.77)], s);
            p.line_segment([point(0.24, 0.77), point(0.48, 0.77)], s);
            let tower = Rect::from_min_max(point(0.76, 0.25), point(0.96, 0.85));
            p.rect_stroke(tower, Rounding::same(2.0), s);
            for y in [0.36, 0.46, 0.56] {
                p.circle_filled(point(0.86, y), 0.85, color);
            }
            p.line_segment([point(0.82, 0.73), point(0.90, 0.73)], s);
        }
        Icon::Hardware => {
            // Microchip simétrico: corpo com núcleo interno e três pinos por lado.
            let inner = c.shrink(4.0);
            p.rect_stroke(inner, Rounding::same(2.2), s);
            let pin_positions = [-4.0_f32, 0.0, 4.0];
            for offset in pin_positions {
                p.line_segment([
                    Pos2::new(inner.left() - 3.0, inner.center().y + offset),
                    Pos2::new(inner.left(), inner.center().y + offset),
                ], s);
                p.line_segment([
                    Pos2::new(inner.right(), inner.center().y + offset),
                    Pos2::new(inner.right() + 3.0, inner.center().y + offset),
                ], s);
                p.line_segment([
                    Pos2::new(inner.center().x + offset, inner.top() - 3.0),
                    Pos2::new(inner.center().x + offset, inner.top()),
                ], s);
                p.line_segment([
                    Pos2::new(inner.center().x + offset, inner.bottom()),
                    Pos2::new(inner.center().x + offset, inner.bottom() + 3.0),
                ], s);
            }
            p.rect_stroke(inner.shrink(3.1), Rounding::same(1.2), s);
        }
        Icon::Appearance => {
            // Sol: círculo central e oito raios de igual comprimento e espaçamento.
            let center = c.center();
            let core = c.width() * 0.22;
            let inner_r = c.width() * 0.35;
            let outer_r = c.width() * 0.46;
            p.circle_stroke(center, core, s);
            for i in 0..8 {
                let angle = std::f32::consts::TAU * i as f32 / 8.0;
                let direction = Vec2::angled(angle);
                p.line_segment([center + direction * inner_r, center + direction * outer_r], s);
            }
        }
        Icon::Sliders => svg_icon::paint(p, SvgIcon::Sliders, c, color),
        Icon::Gamepad => svg_icon::paint(p, SvgIcon::Gamepad, c, color),
        Icon::Install => {
            // Pasta de destino com seta descendente encaixada no corpo.
            let folder = vec![
                Pos2::new(c.left() + 1.5, c.top() + 5.0),
                Pos2::new(c.left() + 6.8, c.top() + 5.0),
                Pos2::new(c.left() + 8.6, c.top() + 7.0),
                Pos2::new(c.right() - 1.5, c.top() + 7.0),
                Pos2::new(c.right() - 2.0, c.bottom() - 1.7),
                Pos2::new(c.left() + 2.0, c.bottom() - 1.7),
                Pos2::new(c.left() + 1.5, c.top() + 5.0),
            ];
            p.add(Shape::line(folder, s));
            let x = c.center().x;
            let tip_y = c.bottom() - 4.5;
            p.line_segment([Pos2::new(x, c.top() + 8.5), Pos2::new(x, tip_y)], s);
            p.line_segment([Pos2::new(x - 2.7, tip_y - 2.7), Pos2::new(x, tip_y)], s);
            p.line_segment([Pos2::new(x + 2.7, tip_y - 2.7), Pos2::new(x, tip_y)], s);
        }
        Icon::Coffee => {
            // Usa o mesmo glifo ☕ destacado na página Apoiar, inclusive em tamanhos compactos.
            // A cadeia de fontes do egui mantém o fallback necessário para esse caractere.
            p.text(
                c.center(),
                egui::Align2::CENTER_CENTER,
                "☕",
                egui::FontId::new(c.width() * 0.95, egui::FontFamily::Proportional),
                color,
            );
        }
        Icon::Github => svg_icon::paint(p, SvgIcon::Github, c, color),
        Icon::Heart => {
            let center = c.center();
            let points = vec![
                Pos2::new(center.x, c.bottom() - 2.0),
                Pos2::new(c.left() + 2.0, center.y - 1.0),
                Pos2::new(c.left() + 2.0, c.top() + 4.0),
                Pos2::new(center.x - 1.0, c.top() + 2.0),
                Pos2::new(center.x, c.top() + 4.0),
                Pos2::new(center.x + 1.0, c.top() + 2.0),
                Pos2::new(c.right() - 2.0, c.top() + 4.0),
                Pos2::new(c.right() - 2.0, center.y - 1.0),
                Pos2::new(center.x, c.bottom() - 2.0),
            ];
            p.add(Shape::line(points, s));
        }
        Icon::About => {
            // Interrogação desenhada como traço; escala junto com o glifo do cabeçalho.
            let center = c.center();
            let scale = c.width() / 18.0;
            let point = |x: f32, y: f32| Pos2::new(center.x + x * scale, center.y + y * scale);
            let icon_stroke = Stroke::new(1.65 * scale, color);
            p.add(Shape::line(vec![
                point(-3.8, -3.0), point(-3.3, -5.0), point(-1.3, -6.3),
                point(1.6, -6.0), point(3.3, -4.1), point(3.1, -2.1),
                point(1.0, -0.2), point(0.0, 1.4),
            ], icon_stroke));
            p.circle_filled(point(0.0, 5.8), 1.1 * scale, color);
        }
    }
}

