//! # Tipografia do RunnerAuto Style
//!
//! Famílias de interface embutidas (OFL, funcionam offline) com papéis fixos:
//!
//! | Família | Papel | Função |
//! | --- | --- | --- |
//! | Space Grotesk Regular | texto corrido e UI | [`sans`] |
//! | Space Grotesk Medium | títulos curtos (único segundo peso permitido) | [`sans_medium`] |
//! | Space Mono | dados, rótulos em caixa alta, botões | [`mono`] |
//! | Doto (pontos redondos) | números de destaque, **36 px ou mais** | [`doto`] |
//! | Noto Sans CJK / Arabic / Thai / Devanagari | fallback para scripts internacionais | cadeia proporcional/mono |
//!
//! Os nomes dos projetos nos cartões da Home usam quatro fontes próprias (`CARD_*`):
//! Zilla Slab Bold, Poppins ExtraBold, Poppins BoldItalic e Russo One. A assinatura de marca
//! do cabeçalho reutiliza Poppins Bold Italic, já incluída no pacote, sem trocar as fontes de UI.
//!
//! ## Escala de tamanhos
//! Nenhuma tela escreve `mono(11.0)`: usa-se `mono(FS_11)`. A escala abaixo é a lista completa
//! dos tamanhos que o app usa; os apelidos de papel (`FS_LABEL`, `FS_BODY`…) são preferíveis aos
//! números quando o papel é claro.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, Context, FontFamily, FontId, Pos2, Rect, RichText, Ui};
use super::color::Palette;
use std::sync::Arc;

// ───────────────────────────── escala de tamanhos (pt lógicos do egui) ─────────────────────────────
// Lista completa dos tamanhos em uso. Os passos com meio ponto (9,5 · 10,5 · 11,5 · 12,5 · 13,5)
// existem por fidelidade ao desenho já ajustado; novos textos devem preferir os passos inteiros.
pub const FS_9: f32 = 9.0;
pub const FS_9_5: f32 = 9.5;
pub const FS_10: f32 = 10.0;
pub const FS_10_5: f32 = 10.5;
pub const FS_11: f32 = 11.0;
pub const FS_11_5: f32 = 11.5;
pub const FS_12: f32 = 12.0;
pub const FS_12_5: f32 = 12.5;
pub const FS_13: f32 = 13.0;
pub const FS_13_5: f32 = 13.5;
pub const FS_14: f32 = 14.0;
pub const FS_18: f32 = 18.0;
pub const FS_22: f32 = 22.0;
pub const FS_24: f32 = 24.0;
/// Doto só é legível a partir deste tamanho.
pub const FS_DISPLAY: f32 = 36.0;

// Apelidos de papel (preferir estes nos textos novos).
/// Rótulo de instrumento em caixa alta (`caps`), abas, controle segmentado, select.
pub const FS_LABEL: f32 = FS_11;
/// Texto corrido e linhas de lista.
pub const FS_BODY: f32 = FS_14;
/// Marcadores (chip) e metadados curtos em Space Mono.
pub const FS_MARKER: f32 = FS_10;
/// Rótulo do botão padrão.
pub const FS_BUTTON: f32 = FS_12_5;
/// Rótulo do botão denso.
pub const FS_BUTTON_DENSE: f32 = FS_10_5;
/// Subtítulo de seção e nome de projeto em listas.
pub const FS_TITLE: f32 = FS_18;
/// Título de tela e de diálogo (`TextStyle::Heading`).
pub const FS_HEADING: f32 = FS_24;

// ───────────────────────────── espaçamento entre letras (pt) ─────────────────────────────
/// Texto de status e metadados em Space Mono.
pub const LS_STATUS: f32 = 0.5;
/// Rótulos pequenos em caixa alta (linha de dado compacta).
pub const LS_LABEL_SM: f32 = 0.6;
/// Botões, abas e marcadores em caixa alta.
pub const LS_CAPS: f32 = 0.8;
/// Rótulos de instrumento (`caps`), títulos de cartão de escolha.
pub const LS_CAPS_WIDE: f32 = 0.9;
/// Título de painel em Space Mono.
pub const LS_TITLE: f32 = 1.0;
/// Selo de canal (Space Grotesk Medium).
pub const LS_BADGE: f32 = 0.2;

// ───────────────────────────── tipografia ─────────────────────────────
pub(super) const FAMILY_MEDIUM: &str = "grotesk-medium";
pub(super) const FAMILY_DOTO: &str = "doto";

/// Corpo / UI: Space Grotesk Regular.
pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
/// Títulos curtos: Space Grotesk Medium (o único segundo peso permitido).
pub fn sans_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_MEDIUM.into()))
}
/// Dados e rótulos: Space Mono.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}
/// Momento de destaque: Doto (matriz de pontos). Somente 36px ou mais.
pub fn doto(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_DOTO.into()))
}
/// Assinatura tipográfica do cabeçalho: Poppins Bold Italic (fonte OFL já empacotada).
/// Mantém a identidade inclinada e encorpada sem alterar a tipografia das demais telas.
pub fn brand(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(CARD_ITALIC.into()))
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    let data = |bytes: &'static [u8]| egui::FontData::from_static(bytes);
    fonts.font_data.insert("space-grotesk".into(), data(include_bytes!("../../assets/fonts/SpaceGrotesk-Regular.ttf")));
    fonts.font_data.insert("space-grotesk-medium".into(), data(include_bytes!("../../assets/fonts/SpaceGrotesk-Medium.ttf")));
    fonts.font_data.insert("space-mono".into(), data(include_bytes!("../../assets/fonts/SpaceMono-Regular.ttf")));
    fonts.font_data.insert("doto".into(), data(include_bytes!("../../assets/fonts/Doto-Round.ttf")));

    // Fallbacks embarcados para não depender das fontes instaladas no Windows do usuário.
    // São usados apenas quando Space Grotesk/Space Mono não possuem o glifo solicitado.
    for (family, bytes) in [
        ("noto-sans-core", &include_bytes!("../../assets/fonts/fallback/NotoSans-Regular.ttf")[..]),
        ("noto-cjk", &include_bytes!("../../assets/fonts/NotoSansCJK-JP.ttf")[..]),
        ("nanum-korean", &include_bytes!("../../assets/fonts/NanumGothic.ttf")[..]),
        ("noto-arabic", &include_bytes!("../../assets/fonts/NotoSansArabic.ttf")[..]),
        ("noto-thai", &include_bytes!("../../assets/fonts/NotoSansThai.ttf")[..]),
        ("noto-devanagari", &include_bytes!("../../assets/fonts/NotoSansDevanagari.ttf")[..]),
    ] {
        fonts.font_data.insert(family.into(), data(bytes));
    }

    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "space-grotesk".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "space-mono".into());
    // Noto Sans cobre latim/cirílico; Noto CJK cobre Han/kana; Nanum Gothic cobre Hangul.
    let script_fallbacks = ["noto-sans-core", "noto-cjk", "nanum-korean", "noto-arabic", "noto-thai", "noto-devanagari"];
    fonts.families.entry(FontFamily::Proportional).or_default().extend(script_fallbacks.iter().map(|s| (*s).into()));
    fonts.families.entry(FontFamily::Monospace).or_default().extend(script_fallbacks.iter().map(|s| (*s).into()));
    let proportional = fonts.families[&FontFamily::Proportional].clone();

    let mut medium = vec!["space-grotesk-medium".to_string()];
    medium.extend(proportional.iter().cloned());
    fonts.families.insert(FontFamily::Name(FAMILY_MEDIUM.into()), medium);

    let mut dot = vec!["doto".to_string(), "space-mono".to_string()];
    dot.extend(proportional.iter().cloned());
    fonts.families.insert(FontFamily::Name(FAMILY_DOTO.into()), dot);

    // Fontes dos nomes nos cards da Home (OFL, em assets/fonts).
    for (family, bytes) in [
        (CARD_SLAB, &include_bytes!("../../assets/fonts/ZillaSlab-Bold.ttf")[..]),
        (CARD_HEAVY, &include_bytes!("../../assets/fonts/Poppins-ExtraBold.ttf")[..]),
        (CARD_ITALIC, &include_bytes!("../../assets/fonts/Poppins-BoldItalic.ttf")[..]),
        (CARD_WIDE, &include_bytes!("../../assets/fonts/RussoOne-Regular.ttf")[..]),
    ] {
        fonts.font_data.insert(family.into(), data(bytes));
        let mut chain = vec![family.to_string()];
        chain.extend(proportional.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), chain);
    }

    ctx.set_fonts(fonts);
}

pub const CARD_SLAB: &str = "card-slab";
pub const CARD_HEAVY: &str = "card-heavy";
pub const CARD_ITALIC: &str = "card-italic";
pub const CARD_WIDE: &str = "card-wide";

/// Rótulo de instrumento: Space Mono, caixa alta, espaçado. Nível terciário.
pub fn caps(pal: &Palette, text: &str) -> RichText {
    RichText::new(text.to_uppercase()).font(mono(FS_LABEL)).extra_letter_spacing(LS_CAPS_WIDE).color(pal.text_secondary)
}

/// Título de seção das páginas de Preferências, no acento verde-água do RunnerAuto.
pub fn caps_accent(pal: &Palette, text: &str) -> RichText {
    RichText::new(text.to_uppercase()).font(mono(FS_LABEL)).extra_letter_spacing(LS_CAPS_WIDE).color(pal.success)
}

/// Texto de apoio (nível secundário).
pub fn body(pal: &Palette, text: impl Into<String>) -> RichText {
    RichText::new(text.into()).font(sans(FS_BODY)).color(pal.text_secondary)
}

pub(super) fn layout(ui: &Ui, text: &str, font: FontId, spacing: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat { font_id: font, color: Color32::WHITE, extra_letter_spacing: spacing, ..Default::default() },
    );
    job.wrap.max_width = f32::INFINITY;
    ui.fonts(|f| f.layout_job(job))
}

pub(super) fn paint_galley_centered(painter: &egui::Painter, rect: Rect, galley: Arc<egui::Galley>, color: Color32) {
    let pos = Pos2::new(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0);
    painter.galley_with_override_text_color(pos, galley, color);
}

