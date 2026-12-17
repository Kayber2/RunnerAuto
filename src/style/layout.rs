//! # Layout e alinhamento do RunnerAuto Style
//!
//! Aqui vivem: margens da página, molduras (frames) de painéis e cartões, os pontos de quebra
//! da Home, a geometria do carrossel de projetos e os helpers de **alinhamento**.
//!
//! ## Estrutura da janela
//! ```text
//! ┌────────────────────────────────────────────────────────────┐
//! │ cabeçalho  (margem lateral = page_margin, vertical 12)     │
//! ├────────────────────────────────────────────────────────────┤
//! │ painel central rolável                                     │
//! │   margem esquerda = page_margin · direita 4 + conteúdo     │
//! │   topo 10 · base 8                                         │
//! │   Home: carrossel ─ central_vertical_margin ─ colunas      │
//! ├────────────────────────────────────────────────────────────┤
//! │ barra de status (margem lateral = page_margin, vertical 8) │
//! └────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Alinhamento
//! * Rótulo à esquerda, controle/valor à direita: [`trailing`] (direita→esquerda, centralizado
//!   na vertical).
//! * Itens em linha, centralizados na vertical: [`leading`].
//! * Bloco no canto superior direito (notificações): [`trailing_top`].
//! * Texto dentro de pílulas é sempre centralizado no retângulo (`paint_galley_centered`).

use super::color::Palette;
use super::metrics::*;
use eframe::egui::{self, Align, Frame, InnerResponse, Layout, Margin, Rounding, Stroke, Ui};

// ───────────────────────────── margens da janela ─────────────────────────────
/// Margem reduzida apenas para o carrossel, deixando os painéis com o recuo original.
pub const HOME_GALLERY_PAGE_MARGIN: f32 = 16.0;

/// Margem lateral do cabeçalho, do conteúdo e da barra de status: 3,5% da largura, entre 16 e 40 px.
pub fn page_margin(viewport_width: f32) -> f32 {
    (viewport_width * 0.035).clamp(16.0, 40.0)
}

/// Margem vertical do painel central. É usada ACIMA do carrossel (moldura do `CentralPanel`)
/// e ABAIXO dele (até as colunas), garantindo o mesmo respiro nos dois lados.
pub fn central_vertical_margin(viewport_width: f32) -> f32 {
    (viewport_width * 0.025).clamp(16.0, 32.0)
}

/// Respiro ao fim de TODA página (Início, Instalados, Preferências, Ajuda…): mantém o último
/// container afastado do rodapé do app, com o mesmo valor do respiro vertical do painel central.
pub fn page_bottom_gap(viewport_width: f32) -> f32 {
    central_vertical_margin(viewport_width)
}

/// Folga vertical do cabeçalho.
pub const HEADER_PAD_Y: f32 = 12.0;
/// Folga vertical da barra de status.
pub const STATUS_PAD_Y: f32 = 8.0;
/// Margem direita do painel central (a barra de rolagem flutuante usa esse espaço).
pub const CENTRAL_PAD_RIGHT: f32 = 4.0;
pub const CENTRAL_PAD_TOP: f32 = 10.0;
pub const CENTRAL_PAD_BOTTOM: f32 = 8.0;
/// Menor margem direita do conteúdo rolável.
pub const CONTENT_PAD_RIGHT_MIN: f32 = 12.0;

// ───────────────────────────── molduras ─────────────────────────────
/// Moldura do cabeçalho.
pub fn header_frame(pal: &Palette, viewport_width: f32) -> Frame {
    Frame { fill: pal.bg, inner_margin: Margin::symmetric(page_margin(viewport_width), HEADER_PAD_Y), ..Default::default() }
}

/// Moldura da barra de status.
pub fn status_frame(pal: &Palette, viewport_width: f32) -> Frame {
    Frame { fill: pal.bg, inner_margin: Margin::symmetric(page_margin(viewport_width), STATUS_PAD_Y), ..Default::default() }
}

/// Moldura do painel central.
pub fn central_frame(pal: &Palette, viewport_width: f32) -> Frame {
    Frame {
        fill: pal.bg,
        inner_margin: Margin {
            left: page_margin(viewport_width),
            right: CENTRAL_PAD_RIGHT,
            top: CENTRAL_PAD_TOP,
            bottom: CENTRAL_PAD_BOTTOM,
        },
        ..Default::default()
    }
}

/// Margem do conteúdo dentro da área rolável (reserva a faixa da barra flutuante).
pub fn scroll_content_frame(viewport_width: f32) -> Frame {
    Frame::none().inner_margin(Margin {
        right: (page_margin(viewport_width) - CENTRAL_PAD_RIGHT).max(CONTENT_PAD_RIGHT_MIN),
        ..Default::default()
    })
}

/// Escurecimento (alfa do preto, 0–255) aplicado sobre a imagem de fundo para preservar o contraste
/// dos textos.
pub const BACKDROP_DIM: u8 = 40;

// ═══════════════════════ CARTÕES E SUPERFÍCIES SÓLIDAS ═══════════════════════
/// Fundo das caixas internas (listas recolhíveis e filtros): sólido, com contraste estável.
pub fn inset_fill(pal: &Palette) -> egui::Color32 {
    pal.surface_raised
}

/// Marca (na memória temporária do egui) que o cartão atual agrupa cartões internos.
fn nested_card_id() -> egui::Id {
    egui::Id::new("runnerauto-card-nested")
}

/// Moldura reutilizável para cartões sólidos, sem transparência ou desfoque do fundo.
pub struct CardFrame {
    frame: Frame,
    stroke_overridden: bool,
    surface_raised: egui::Color32,
    border: egui::Color32,
    /// Brilho de borda/fundo individual (Multi Card Glow Hover), controlado pela preferência global.
    glow: bool,
}

impl CardFrame {
    pub fn inner_margin(mut self, margin: Margin) -> Self {
        self.frame.inner_margin = margin;
        self
    }

    /// Ajusta o preenchimento sem perder o contorno animado do Multi Card Glow Hover.
    pub fn fill(mut self, fill: egui::Color32) -> Self {
        self.frame.fill = fill;
        self
    }

    pub fn rounding(mut self, rounding: Rounding) -> Self {
        self.frame.rounding = rounding;
        self
    }

    /// Contorno próprio para destaque de estado, como cartão selecionado.
    pub fn stroke(mut self, stroke: Stroke) -> Self {
        self.frame.stroke = stroke;
        self.stroke_overridden = true;
        self
    }

    /// Painel agrupador: cartões internos recebem superfície secundária para criar hierarquia.
    pub fn show_panel<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show(ui, |ui| {
            let id = nested_card_id();
            let previous = ui.data(|data| data.get_temp::<bool>(id));
            ui.data_mut(|data| data.insert_temp(id, true));
            let result = add_contents(ui);
            ui.data_mut(|data| match previous {
                Some(value) => data.insert_temp(id, value),
                None => data.remove::<bool>(id),
            });
            result
        })
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let CardFrame { mut frame, stroke_overridden, surface_raised, border, glow } = self;
        let nested = ui.data(|data| data.get_temp::<bool>(nested_card_id())).unwrap_or(false);
        if nested {
            frame.rounding = Rounding::same(RADIUS_SURFACE);
            frame.fill = surface_raised;
            if !stroke_overridden {
                frame.stroke = Stroke::new(STROKE_HAIRLINE, border);
            }
        }
        if !glow {
            return frame.show(ui, add_contents);
        }
        // Brilho: o shape do efeito entra entre o fundo do cartão e o conteúdo, então o texto e os
        // controles continuam por cima. A posição é reservada antes do conteúdo ser desenhado.
        let radius = frame.rounding.nw;
        let mut prepared = frame.begin(ui);
        let slot = prepared.content_ui.painter().add(egui::Shape::Noop);
        let inner = add_contents(&mut prepared.content_ui);
        let card_rect = prepared.content_ui.min_rect() + prepared.frame.inner_margin;
        if ui.is_rect_visible(card_rect) {
            if let Some(shape) = super::glow::card_shape(ui.ctx(), card_rect, radius) {
                prepared.content_ui.painter().set(slot, shape);
            }
        }
        let response = prepared.end(ui);
        InnerResponse::new(inner, response)
    }
}

/// Cartão de superfície global: preenchimento sólido conforme o tema ativo.
pub fn card_frame(pal: &Palette) -> CardFrame {
    CardFrame {
        frame: Frame {
            fill: pal.surface,
            stroke: Stroke::new(STROKE_HAIRLINE, pal.border),
            rounding: Rounding::same(RADIUS_CARD),
            inner_margin: Margin::same(SP_LG),
            ..Default::default()
        },
        stroke_overridden: false,
        surface_raised: pal.surface_raised,
        border: pal.border,
        glow: true,
    }
}

/// Superfície comum do conteúdo das páginas de Preferências. No tema escuro usa `#1A1A1A`,
/// o mesmo preenchimento elevado da aba Support; no tema claro acompanha a paleta.
pub fn preferences_page_frame(pal: &Palette) -> Frame {
    Frame {
        fill: pal.surface_raised,
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border),
        rounding: Rounding::same(RADIUS_CARD),
        inner_margin: Margin::same(SP_LG),
        ..Default::default()
    }
}

/// Campo de valor somente leitura (por exemplo, o diretório de instalação).
pub fn value_field_frame(pal: &Palette) -> Frame {
    Frame {
        fill: pal.bg,
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border),
        rounding: Rounding::same(WIDGET_RADIUS),
        inner_margin: Margin::symmetric(SP_MD, SP_SM),
        ..Default::default()
    }
}

/// Cartão de linha de configuração (rótulo + controle): margem vertical menor.
pub fn row_card_frame(pal: &Palette) -> CardFrame {
    card_frame(pal).inner_margin(Margin::symmetric(SP_LG, SP_MD))
}

/// Cartão de item em lista (Instalados): margem enxuta.
pub fn list_card_frame(pal: &Palette) -> CardFrame {
    card_frame(pal).inner_margin(Margin::symmetric(SP_MD, SP_SM + SP_HALF))
}

/// Moldura de diálogo e janela flutuante: superfície com borda visível e canto de cartão.
pub fn dialog_frame(pal: &Palette) -> Frame {
    Frame {
        fill: pal.surface,
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border_visible),
        rounding: Rounding::same(RADIUS_CARD),
        inner_margin: Margin::same(SP_LG),
        ..Default::default()
    }
}

/// Moldura da central de notificações.
pub fn popover_frame(pal: &Palette) -> Frame {
    Frame {
        fill: pal.surface,
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border_visible),
        rounding: Rounding::same(RADIUS_SURFACE),
        inner_margin: Margin::same(14.0),
        ..Default::default()
    }
}

/// Painel de diagnóstico (Ctrl+D).
pub fn debug_frame(pal: &Palette) -> Frame {
    Frame {
        fill: pal.surface,
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border_visible),
        rounding: Rounding::same(RADIUS_BANNER),
        inner_margin: Margin::same(SP_MD),
        ..Default::default()
    }
}

/// Caixa recolhível de lista (OUTRAS VERSÕES, PRESET GRÁFICO): fundo da janela, contorno visível.
pub fn inset_frame(pal: &Palette) -> Frame {
    Frame {
        fill: inset_fill(pal),
        stroke: Stroke::new(STROKE_HAIRLINE, pal.border_visible),
        rounding: Rounding::same(RADIUS_SURFACE),
        inner_margin: Margin::same(SP_SM),
        ..Default::default()
    }
}

/// Faixa de estado (ícone + texto) com o tom `fill`/`line` já derivado da cor de estado.
pub fn banner_frame(fill: egui::Color32, line: egui::Color32) -> Frame {
    Frame {
        fill,
        stroke: Stroke::new(STROKE_HAIRLINE, line),
        rounding: Rounding::same(RADIUS_BANNER),
        inner_margin: Margin::symmetric(12.0, 10.0),
        ..Default::default()
    }
}

// ───────────────────────────── alinhamento ─────────────────────────────
/// Itens da direita para a esquerda, centralizados na vertical (valor/controle no fim da linha).
pub fn trailing<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.with_layout(Layout::right_to_left(Align::Center), add_contents)
}

/// Itens da esquerda para a direita, centralizados na vertical.
pub fn leading<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.with_layout(Layout::left_to_right(Align::Center), add_contents)
}

/// Itens da direita para a esquerda, alinhados ao topo (cabeçalhos de cartão com título alto).
pub fn trailing_top<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.with_layout(Layout::right_to_left(Align::TOP), add_contents)
}

// ───────────────────────────── pontos de quebra da Home ─────────────────────────────
/// Número de colunas dos painéis Versões / Perfil / Hardware conforme a largura útil.
pub fn home_columns_for_width(width: f32) -> u8 {
    if width >= 1120.0 { 3 } else if width >= 700.0 { 2 } else { 1 }
}

/// Espaço entre as colunas da Home.
pub fn home_column_gap(total: f32) -> f32 {
    if total < 520.0 { SP_SM } else if total < 900.0 { SP_MD } else { SP_LG }
}

/// Preenchimento interno das colunas da Home.
pub fn home_column_padding(total: f32) -> f32 {
    if total < 560.0 { SP_SM } else if total < 900.0 { SP_MD } else { SP_LG }
}

/// A máscara é concentrada nas extremidades, evitando escurecer os cartões centrais.
pub const HORIZONTAL_EDGE_FADE_FRACTION: f32 = 0.15;
pub const HORIZONTAL_EDGE_FADE_MAX: f32 = 160.0;

pub fn horizontal_edge_fade_width(width: f32) -> f32 {
    (width * HORIZONTAL_EDGE_FADE_FRACTION).min(HORIZONTAL_EDGE_FADE_MAX)
}

/// Aplica o Edge Fade Mask somente nas bordas esquerda e direita do viewport horizontal.
///
/// O `egui` não oferece `mask-image` CSS para widgets nativos. Esta malha interpola a cor do
/// fundo do tema (opaca na borda, transparente ao fim da faixa), reproduzindo visualmente a
/// máscara do CodePen sem introduzir HTML, CSS ou JavaScript no aplicativo Rust.
/// O retângulo passado também limita o clip; as bordas superior e inferior não são esmaecidas.
pub fn horizontal_edge_fade_mesh(
    viewport: egui::Rect,
    background: egui::Color32,
    strength: f32,
) -> Option<egui::Mesh> {
    if !viewport.is_positive() || !strength.is_finite() || strength <= 0.001 {
        return None;
    }

    let fade_width = horizontal_edge_fade_width(viewport.width());
    if !fade_width.is_finite() || fade_width <= 0.5 {
        return None;
    }

    // Smooth, stronger edge mask: retain more opacity through the outer section.
    // The center stays unmodified, and both edges reach full opacity immediately.
    let mut mesh = egui::Mesh::default();
    for left in [true, false] {
        let edge = if left { viewport.left() } else { viewport.right() };
        let direction = if left { 1.0 } else { -1.0 };
        let start = mesh.vertices.len() as u32;
        for (fraction, alpha) in [(0.0_f32, 1.0_f32), (0.30, 0.96), (0.65, 0.67), (1.0, 0.0)] {
            let x = edge + direction * fade_width * fraction;
            let opacity = (255.0 * strength.clamp(0.0, 1.0) * alpha).round() as u8;
            let color = egui::Color32::from_rgba_unmultiplied(background.r(), background.g(), background.b(), opacity);
            mesh.colored_vertex(egui::pos2(x, viewport.top()), color);
            mesh.colored_vertex(egui::pos2(x, viewport.bottom()), color);
        }
        for i in 0..3_u32 {
            let j = start + 2 * i;
            if left {
                mesh.add_triangle(j, j + 1, j + 2);
                mesh.add_triangle(j + 1, j + 3, j + 2);
            } else {
                mesh.add_triangle(j + 2, j + 1, j);
                mesh.add_triangle(j + 2, j + 3, j + 1);
            }
        }
    }

    Some(mesh)
}

/// Pinta a máscara horizontal com clip exato do viewport do carrossel.
/// Não altera o topo/rodapé e não alcança controles desenhados fora desse retângulo.
pub fn paint_horizontal_edge_fade(
    painter: &egui::Painter,
    viewport: egui::Rect,
    background: egui::Color32,
    strength: f32,
) {
    if let Some(mesh) = horizontal_edge_fade_mesh(viewport, background, strength) {
        painter.with_clip_rect(viewport).add(egui::Shape::mesh(mesh));
    }
}

// ───────────────────────────── carrossel de projetos ─────────────────────────────
/// Proporção altura/largura dos cards da galeria da Home.
pub const PROJECT_CARD_ASPECT: f32 = 0.75;
/// Largura de referência (janela padrão) usada para escalar os detalhes do card.
pub const PROJECT_CARD_REFERENCE_WIDTH: f32 = 212.0;
/// Menor largura de card: abaixo disso a galeria mostra menos de cinco cards.
pub const PROJECT_CARD_MIN_WIDTH: f32 = 116.0;
/// Fração máxima da altura da janela que um card pode ocupar.
pub const PROJECT_CARD_MAX_HEIGHT_RATIO: f32 = 0.23;

/// Medidas calculadas da faixa de projetos (ver [`project_gallery_metrics`]).
#[derive(Debug, Clone, Copy)]
pub struct ProjectGalleryMetrics {
    pub card_width: f32,
    pub card_height: f32,
    pub gallery_width: f32,
    pub gap: f32,
    pub arrow_gap: f32,
    pub arrow_width: f32,
    #[allow(dead_code)]
    pub block_width: f32,
}

/// Fator de escala dos detalhes desenhados dentro de cada card (selo, cantos, fontes, bordas).
/// 1,0 corresponde ao card da janela padrão (~212 px).
pub fn project_card_scale(card_width: f32) -> f32 {
    (card_width / PROJECT_CARD_REFERENCE_WIDTH).clamp(0.75, 3.2)
}

/// Raio dos cantos do card, proporcional ao tamanho.
pub fn project_card_rounding(card_width: f32) -> f32 {
    (10.0 * project_card_scale(card_width)).clamp(8.0, 24.0)
}

/// Medidas da faixa de projetos da Home. Tudo é proporcional à janela:
///
/// * a faixa usa toda a largura útil entre os controles laterais;
/// * a altura do card nunca passa de ~23% da altura da janela, para que as colunas abaixo
///   continuem visíveis em janelas largas e baixas;
/// * o espaço entre cards é compacto e proporcional (8 a 16 px);
/// * as setas recebem uma área lateral maior (34 a 44 px), com círculos de 30 a 36 px
///   e afastamento perceptível dos cards (8 a 14 px).
pub fn project_gallery_metrics(total: f32, viewport_height: f32) -> ProjectGalleryMetrics {
    // Reserva uma área lateral confortável para o círculo e o alvo de clique.
    let arrow_width = (total * 0.031).clamp(34.0, 44.0);
    // O espaço mantém o contorno circular visualmente separado das bordas dos cards.
    let arrow_gap = (total * 0.008).clamp(8.0, 14.0);
    let strip_width = (total - arrow_width * 2.0 - arrow_gap * 2.0).max(1.0);
    let gap_by_width = (strip_width * 0.009).clamp(8.0, 16.0);
    let fit_width = (strip_width - gap_by_width * 4.0) / 5.0;
    let height_cap_width = (viewport_height * PROJECT_CARD_MAX_HEIGHT_RATIO).max(1.0) / PROJECT_CARD_ASPECT;
    // `min` antes de `max`: o piso de largura vence, sem risco de panic do clamp.
    let card_width = fit_width.min(height_cap_width).max(PROJECT_CARD_MIN_WIDTH);
    let card_height = card_width * PROJECT_CARD_ASPECT;
    // Se a altura limitar os cards, o espaço entre eles continua proporcional.
    let gap = gap_by_width.min((card_width * 0.08).max(8.0));
    // A faixa usa toda a largura restante entre as setas, mesmo quando a altura
    // limita os cards. Isso evita um carrossel estreito e centralizado em telas largas.
    let gallery_width = strip_width;
    let block_width = gallery_width + arrow_width * 2.0 + arrow_gap * 2.0;
    ProjectGalleryMetrics { card_width, card_height, gallery_width, gap, arrow_gap, arrow_width, block_width }
}


#[cfg(test)]
mod solid_card_tests {
    use super::*;
    use crate::style::color::ThemeMode;

    #[test]
    fn card_frame_uses_opaque_theme_surface() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let pal = Palette::for_mode(mode);
            let card = card_frame(&pal);
            assert_eq!(card.frame.fill, pal.surface);
            assert_eq!(inset_fill(&pal), pal.surface_raised);
            assert!(card.glow, "Multi Card Glow Hover deve estar ativo em ambos os temas");
        }
    }

    #[test]
    fn preferences_page_uses_the_raised_surface_from_the_active_theme() {
        let dark = Palette::for_mode(ThemeMode::Dark);
        let frame = preferences_page_frame(&dark);
        assert_eq!(frame.fill, dark.surface_raised);
        assert_eq!(frame.fill, eframe::egui::Color32::from_rgb(26, 26, 26));

        let light = Palette::for_mode(ThemeMode::Light);
        assert_eq!(preferences_page_frame(&light).fill, light.surface_raised);
    }

    #[test]
    fn horizontal_edge_fade_uses_both_outer_sides_and_only_horizontal_edges() {
        let viewport = egui::Rect::from_min_size(
            egui::pos2(10.0, 20.0),
            egui::vec2(900.0, 300.0),
        );
        let background = egui::Color32::from_rgb(10, 12, 11);
        let mesh = horizontal_edge_fade_mesh(viewport, background, 1.0)
            .expect("a positive carousel viewport must produce an edge-fade mesh");

        assert_eq!(mesh.vertices.len(), 16);
        assert_eq!(mesh.indices.len(), 36);
        let fade_width = horizontal_edge_fade_width(viewport.width());
        assert!((fade_width - 135.0).abs() < 0.001);
        assert!((mesh.vertices[0].pos.x - viewport.left()).abs() < 0.001);
        assert!((mesh.vertices[6].pos.x - (viewport.left() + fade_width)).abs() < 0.001);
        assert!((mesh.vertices[8].pos.x - viewport.right()).abs() < 0.001);
        assert!((mesh.vertices[14].pos.x - (viewport.right() - fade_width)).abs() < 0.001);
        for base in [0, 8] {
            assert_eq!(mesh.vertices[base].color.a(), 255);
            assert!(mesh.vertices[base + 2].color.a() > 230);
            assert!(mesh.vertices[base + 4].color.a() > 150);
            assert_eq!(mesh.vertices[base + 6].color.a(), 0);
        }

        // A máscara só varia em X: as quatro linhas de vértices usam os limites Y do viewport.
        for vertex in &mesh.vertices {
            assert!(
                (vertex.pos.y - viewport.top()).abs() < 0.001
                    || (vertex.pos.y - viewport.bottom()).abs() < 0.001
            );
        }
    }

    #[test]
    fn horizontal_edge_fade_strength_controls_overlay_alpha() {
        let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 300.0));
        let color = egui::Color32::from_rgb(10, 15, 20);
        let mesh = horizontal_edge_fade_mesh(viewport, color, 0.4).expect("fade ativo");
        assert_eq!(mesh.vertices[0].color.a(), 102);
        assert_eq!(mesh.vertices[6].color.a(), 0);
        // Color32 stores premultiplied channels, not the original opaque RGB.
        assert_eq!(mesh.vertices[0].color, egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 102));
    }

    #[test]
    fn horizontal_edge_fade_skips_invalid_or_too_narrow_viewports() {
        let color = egui::Color32::BLACK;
        let empty = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(0.0, 20.0));
        let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 20.0));
        assert!(horizontal_edge_fade_mesh(empty, color, 1.0).is_none());
        assert!(horizontal_edge_fade_mesh(narrow, color, 1.0).is_none());
        assert!(horizontal_edge_fade_mesh(
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 300.0)),
            color, 0.0,
        ).is_none());
    }

    #[test]
    fn installation_value_field_uses_the_theme_background_and_standard_border() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let pal = Palette::for_mode(mode);
            let field = value_field_frame(&pal);
            assert_eq!(field.fill, pal.bg);
            assert_eq!(field.stroke.color, pal.border);
        }
    }
}
